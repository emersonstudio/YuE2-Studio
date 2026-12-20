//! Managed native local AI runtime (`llama-server` / `llama.cpp` sidecar).
//!
//! Runs local `.gguf` models inside the desktop application with zero Python
//! or Node.js dependencies:
//! - Discovers `llama-server` from settings, `STUDIO_LLAMA_SERVER_BIN`,
//!   `<models_dir>/runtime/`, or `PATH`.
//! - Scans `<models_dir>/` recursively for `.gguf` weights so users can drop
//!   any local model directly into the models folder or download one via the catalog.
//! - Spawns `llama-server` on an ephemeral loopback port (`127.0.0.1`), waits
//!   for `/health`, captures stderr logs, and guarantees child cleanup on stop/Drop.

use std::{
    fs,
    net::TcpListener,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use studio_core::{
    DEFAULT_LOCAL_CONTEXT_SIZE, LLAMA_SERVER_BIN_ENV_VAR, LOCAL_MODEL_PATH_ENV_VAR, StudioSettings,
    paths::RuntimePaths,
};
use tokio::sync::Mutex;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocalModelFile {
    pub name: String,
    pub path: String,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LocalRuntimeStatus {
    pub running: bool,
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub binary_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_model_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub active_model_name: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub base_url: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub pid: Option<u32>,
    pub context_size: u32,
    pub models_dir: String,
    pub discovered_models: Vec<LocalModelFile>,
    pub log_tail: Vec<String>,
}

struct RunningSidecar {
    child: Child,
    model_path: PathBuf,
    context_size: u32,
    base_url: String,
    ready: bool,
}

impl RunningSidecar {
    fn is_alive(&mut self) -> bool {
        matches!(self.child.try_wait(), Ok(None))
    }
}

impl Drop for RunningSidecar {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

#[derive(Clone)]
pub struct LocalModelRuntime {
    paths: RuntimePaths,
    http: reqwest::Client,
    sidecar: Arc<Mutex<Option<RunningSidecar>>>,
}

impl LocalModelRuntime {
    pub fn new(paths: RuntimePaths, http: reqwest::Client) -> Self {
        Self {
            paths,
            http,
            sidecar: Arc::new(Mutex::new(None)),
        }
    }

    pub fn log_path(&self) -> PathBuf {
        self.paths.data_root.join("logs").join("llama-server.log")
    }

    /// Scan `<models_dir>` for `.gguf` files (up to 3 levels deep).
    pub fn discover_gguf_models(&self) -> Vec<LocalModelFile> {
        let mut found = Vec::new();
        collect_gguf(&self.paths.models_dir, 0, 3, &mut found);
        found.sort_by(|a, b| a.name.cmp(&b.name));
        found
    }

    /// Resolve the `llama-server` executable from settings, env, local runtime dir, or `PATH`.
    pub fn find_binary(&self, settings: &StudioSettings) -> Option<PathBuf> {
        if let Some(configured) = settings
            .local_runtime_binary
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let path = PathBuf::from(configured);
            if path.is_file() {
                return Some(path);
            }
        }

        if let Some(env_bin) = std::env::var_os(LLAMA_SERVER_BIN_ENV_VAR) {
            let path = PathBuf::from(env_bin);
            if path.is_file() {
                return Some(path);
            }
        }

        let exe_name = if cfg!(windows) {
            "llama-server.exe"
        } else {
            "llama-server"
        };

        let local_candidates = [
            self.paths.models_dir.join("runtime").join(exe_name),
            self.paths.models_dir.join("runtime").join("cuda").join(exe_name),
            self.paths.models_dir.join("runtime").join("vulkan").join(exe_name),
            self.paths.models_dir.join("runtime").join("cpu").join(exe_name),
            self.paths.data_root.join("runtime").join(exe_name),
        ];
        for candidate in local_candidates {
            if candidate.is_file() {
                return Some(candidate);
            }
        }

        find_in_path(exe_name)
    }

    /// Resolve which `.gguf` file should be loaded when starting the local model.
    pub fn resolve_model_path(
        &self,
        settings: &StudioSettings,
        requested_model: Option<&str>,
    ) -> Option<PathBuf> {
        if let Some(requested) = requested_model.map(str::trim).filter(|s| !s.is_empty()) {
            let direct = PathBuf::from(requested);
            if direct.is_file() {
                return Some(direct);
            }
            // Match by filename or model id stem inside discovered `.gguf` files.
            let discovered = self.discover_gguf_models();
            if let Some(matched) = discovered.iter().find(|m| {
                m.name == requested
                    || m.name.trim_end_matches(".gguf") == requested
                    || m.path == requested
            }) {
                return Some(PathBuf::from(&matched.path));
            }
        }

        if let Some(env_model) = std::env::var_os(LOCAL_MODEL_PATH_ENV_VAR) {
            let path = PathBuf::from(env_model);
            if path.is_file() {
                return Some(path);
            }
        }

        if let Some(configured) = settings
            .local_model_path
            .as_deref()
            .map(str::trim)
            .filter(|s| !s.is_empty())
        {
            let path = PathBuf::from(configured);
            if path.is_file() {
                return Some(path);
            }
        }

        self.discover_gguf_models()
            .into_iter()
            .next()
            .map(|m| PathBuf::from(m.path))
    }

    pub async fn status(&self, settings: &StudioSettings) -> LocalRuntimeStatus {
        let mut guard = self.sidecar.lock().await;
        if guard.as_mut().is_some_and(|s| !s.is_alive()) {
            *guard = None;
        }
        let binary_path = self.find_binary(settings).map(|p| p.display().to_string());
        let discovered_models = self.discover_gguf_models();
        let (running, ready, active_model_path, active_model_name, base_url, pid, context_size) =
            match guard.as_ref() {
                Some(sidecar) => (
                    true,
                    sidecar.ready,
                    Some(sidecar.model_path.display().to_string()),
                    sidecar
                        .model_path
                        .file_name()
                        .map(|n| n.to_string_lossy().into_owned()),
                    Some(sidecar.base_url.clone()),
                    Some(sidecar.child.id()),
                    sidecar.context_size,
                ),
                None => (
                    false,
                    false,
                    None,
                    None,
                    None,
                    None,
                    settings.local_context_size.max(512),
                ),
            };
        drop(guard);

        LocalRuntimeStatus {
            running,
            ready,
            binary_path,
            active_model_path,
            active_model_name,
            base_url,
            pid,
            context_size,
            models_dir: self.paths.models_dir.display().to_string(),
            discovered_models,
            log_tail: read_log_tail(&self.log_path(), 30),
        }
    }

    /// Ensure `llama-server` is running with `model_path` and return its OpenAI-compatible `base_url` (`http://127.0.0.1:<port>/v1`).
    pub async fn ensure_running(
        &self,
        settings: &StudioSettings,
        requested_model: Option<&str>,
        context_size_override: Option<u32>,
    ) -> Result<(String, String)> {
        let binary = self.find_binary(settings).ok_or_else(|| {
            anyhow::anyhow!(
                "Local runtime binary 'llama-server' was not found. Place llama-server in '{}/runtime/', install llama.cpp on PATH, or set {LLAMA_SERVER_BIN_ENV_VAR}.",
                self.paths.models_dir.display()
            )
        })?;

        let model_path = self
            .resolve_model_path(settings, requested_model)
            .ok_or_else(|| {
                anyhow::anyhow!(
                    "No local .gguf model file found. Drop any .gguf model into '{}' or configure local_model_path in Settings.",
                    self.paths.models_dir.display()
                )
            })?;

        let context_size = context_size_override
            .unwrap_or(settings.local_context_size)
            .clamp(512, 131_072);
        let model_name = model_path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_else(|| "local.gguf".into());

        {
            let mut guard = self.sidecar.lock().await;
            if let Some(existing) = guard.as_mut()
                && existing.is_alive()
                && existing.ready
                && existing.model_path == model_path
                && existing.context_size == context_size
            {
                return Ok((existing.base_url.clone(), model_name));
            }
            // Drop any previous sidecar before spawning the newly requested model.
            *guard = None;
        }

        let port = pick_free_loopback_port()?;
        let base_url = format!("http://127.0.0.1:{port}/v1");

        if let Some(log_dir) = self.log_path().parent() {
            let _ = fs::create_dir_all(log_dir);
        }

        let mut command = Command::new(&binary);
        command
            .arg("--model")
            .arg(&model_path)
            .arg("--host")
            .arg("127.0.0.1")
            .arg("--port")
            .arg(port.to_string())
            .arg("--ctx-size")
            .arg(context_size.to_string())
            .arg("--jinja")
            .arg("--log-colors")
            .arg("off")
            .stdin(Stdio::null())
            .stdout(Stdio::null());

        if let Ok(log_file) = fs::File::create(self.log_path()) {
            command.stderr(Stdio::from(log_file));
        } else {
            command.stderr(Stdio::null());
        }

        let child = command
            .spawn()
            .with_context(|| format!("start local llama-server '{}'", binary.display()))?;

        {
            let mut guard = self.sidecar.lock().await;
            *guard = Some(RunningSidecar {
                child,
                model_path: model_path.clone(),
                context_size,
                base_url: base_url.clone(),
                ready: false,
            });
        }

        self.wait_ready(&base_url, Duration::from_secs(120)).await?;
        Ok((base_url, model_name))
    }

    pub async fn stop(&self) {
        let mut guard = self.sidecar.lock().await;
        *guard = None;
    }

    pub async fn active_base_url(&self) -> Option<(String, String)> {
        let mut guard = self.sidecar.lock().await;
        if guard.as_mut().is_some_and(|s| !s.is_alive()) {
            *guard = None;
        }
        guard.as_ref().filter(|s| s.ready).map(|s| {
            let name = s
                .model_path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_else(|| "local.gguf".into());
            (s.base_url.clone(), name)
        })
    }

    async fn wait_ready(&self, base_url: &str, timeout: Duration) -> Result<()> {
        let health_url = format!("{}/health", base_url.trim_end_matches("/v1"));
        let deadline = Instant::now() + timeout;

        while Instant::now() < deadline {
            let healthy = self
                .http
                .get(&health_url)
                .timeout(Duration::from_secs(2))
                .send()
                .await
                .is_ok_and(|res| res.status().is_success());

            let mut guard = self.sidecar.lock().await;
            let Some(sidecar) = guard.as_mut() else {
                bail!("Local llama-server was stopped while loading the model.");
            };
            if !sidecar.is_alive() {
                *guard = None;
                let tail = read_log_tail(&self.log_path(), 15).join("\n");
                bail!("Local llama-server exited before becoming ready.\n{tail}");
            }
            if healthy {
                sidecar.ready = true;
                return Ok(());
            }
            drop(guard);
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        self.stop().await;
        bail!("Local llama-server did not become ready within {}s.", timeout.as_secs())
    }
}

fn pick_free_loopback_port() -> Result<u16> {
    let listener = TcpListener::bind(("127.0.0.1", 0)).context("allocate free loopback port")?;
    Ok(listener.local_addr()?.port())
}

fn collect_gguf(dir: &Path, depth: usize, max_depth: usize, out: &mut Vec<LocalModelFile>) {
    if depth > max_depth || !dir.is_dir() {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            collect_gguf(&path, depth + 1, max_depth, out);
        } else if path
            .extension()
            .and_then(|e| e.to_str())
            .is_some_and(|e| e.eq_ignore_ascii_case("gguf"))
        {
            let size_bytes = entry.metadata().map(|m| m.len()).unwrap_or(0);
            if size_bytes > 0 {
                let name = path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                out.push(LocalModelFile {
                    name,
                    path: path.display().to_string(),
                    size_bytes,
                });
            }
        }
    }
}

fn find_in_path(binary: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(binary);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

fn read_log_tail(path: &Path, max_lines: usize) -> Vec<String> {
    let Ok(content) = fs::read_to_string(path) else {
        return Vec::new();
    };
    let lines: Vec<String> = content.lines().map(String::from).collect();
    let start = lines.len().saturating_sub(max_lines);
    lines[start..].to_vec()
}

pub fn default_context_size() -> u32 {
    DEFAULT_LOCAL_CONTEXT_SIZE
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn discovers_gguf_files_inside_models_directory() {
        let dir = tempfile::tempdir().expect("tempdir");
        let paths = RuntimePaths::from_root(dir.path().to_path_buf(), true);
        let sub = paths.models_dir.join("local-llama");
        fs::create_dir_all(&sub).expect("create models dir");
        fs::write(sub.join("tiny-model.gguf"), b"GGUF-stub-bytes").expect("write gguf");
        fs::write(sub.join("notes.txt"), b"ignored").expect("write txt");

        let runtime = LocalModelRuntime::new(paths, reqwest::Client::new());
        let found = runtime.discover_gguf_models();
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].name, "tiny-model.gguf");
        assert!(found[0].size_bytes > 0);
    }
}
