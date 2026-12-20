//! Model-agnostic AI engine registry, local model catalog manager, managed
//! `llama-server` sidecar runtime, and capability-level inference router
//! (`Local`, `LocalOpenAi`, `OpenRouter`).

use std::{
    collections::HashMap,
    fs,
    io::Write,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use chrono::Utc;
use futures_util::StreamExt;
use serde::Deserialize;
use serde_json::{Value, json};
use studio_core::{
    EngineDescriptor, ExecutionMode, InstallState, ModelCatalogEntry, StudioSettings,
    paths::RuntimePaths,
};
use tokio::sync::{RwLock, broadcast};
use uuid::Uuid;

use crate::{
    credentials,
    db::Store,
    error::AppError,
    local_runtime::{LocalModelRuntime, LocalRuntimeStatus},
    models::{
        AiInferRequest, AiRunRecord, CreateJournalRequest, InstalledModelRecord, ModelStatusView,
        StartLocalRuntimeRequest, StudioEvent,
    },
};

const EMBEDDED_MODEL_CATALOG: &str = include_str!("../../../config/model-catalog.json");

#[derive(Debug, Deserialize)]
struct CatalogFile {
    models: Vec<ModelCatalogEntry>,
}

struct ActiveInstall {
    progress: u8,
    cancelled: Arc<AtomicBool>,
}

#[derive(Clone)]
pub struct AiService {
    store: Store,
    paths: RuntimePaths,
    http: reqwest::Client,
    local_runtime: LocalModelRuntime,
    catalog: Arc<Vec<ModelCatalogEntry>>,
    installs: Arc<RwLock<HashMap<String, ActiveInstall>>>,
    events: broadcast::Sender<StudioEvent>,
}

impl AiService {
    pub fn new(
        store: Store,
        paths: RuntimePaths,
        events: broadcast::Sender<StudioEvent>,
    ) -> Self {
        let catalog = load_catalog();
        let http = reqwest::Client::builder()
            .timeout(Duration::from_secs(120))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());
        let local_runtime = LocalModelRuntime::new(paths.clone(), http.clone());

        Self {
            store,
            paths,
            http,
            local_runtime,
            catalog: Arc::new(catalog),
            installs: Arc::new(RwLock::new(HashMap::new())),
            events,
        }
    }

    pub async fn local_status(&self) -> Result<LocalRuntimeStatus, AppError> {
        let settings = self.store.get_settings()?;
        Ok(self.local_runtime.status(&settings).await)
    }

    pub async fn start_local_runtime(
        &self,
        request: StartLocalRuntimeRequest,
    ) -> Result<LocalRuntimeStatus, AppError> {
        let settings = self.store.get_settings()?;
        let (_, model_name) = self
            .local_runtime
            .ensure_running(
                &settings,
                request.model_path.as_deref(),
                request.context_size,
            )
            .await
            .map_err(|err| AppError::BadRequest(err.to_string()))?;

        let _ = self.store.append_journal(CreateJournalRequest {
            source: "ai".into(),
            tone: "success".into(),
            action: "start_local_model".into(),
            target: model_name.clone(),
            text: format!("Started local llama-server with '{model_name}'"),
        });

        Ok(self.local_runtime.status(&settings).await)
    }

    pub async fn stop_local_runtime(&self) -> Result<LocalRuntimeStatus, AppError> {
        self.local_runtime.stop().await;
        let settings = self.store.get_settings()?;
        let _ = self.store.append_journal(CreateJournalRequest {
            source: "ai".into(),
            tone: "info".into(),
            action: "stop_local_model".into(),
            target: "local-llama".into(),
            text: "Stopped local llama-server sidecar".into(),
        });
        Ok(self.local_runtime.status(&settings).await)
    }

    /// Expose install state, capabilities, streaming, and cancellation metadata
    /// for every local and cloud engine adapter before it reaches the UI.
    pub async fn list_engines(&self) -> Result<Vec<EngineDescriptor>, AppError> {
        let installed = self.store.list_installed_models()?;
        let creds = credentials::status(&self.paths.data_root);
        let settings = self.store.get_settings()?;
        let local_status = self.local_runtime.status(&settings).await;

        let has_binary = local_status.binary_path.is_some();
        let has_gguf = !local_status.discovered_models.is_empty();
        let local_installed = has_binary && has_gguf;
        let asr_model = installed
            .iter()
            .find(|m| m.engine_id == "onnx-asr" && m.status == InstallState::Installed);

        Ok(vec![
            EngineDescriptor {
                id: "local-llama".into(),
                display_name: "Managed Local Runtime (llama.cpp GGUF)".into(),
                runtime_kind: "llama_cpp_sidecar".into(),
                capabilities: vec![
                    "text_generation".into(),
                    "embeddings".into(),
                    "vision".into(),
                ],
                execution_mode: ExecutionMode::Local,
                install_state: if local_installed {
                    InstallState::Installed
                } else {
                    InstallState::NotInstalled
                },
                installed: local_installed,
                ready: local_status.ready || local_installed,
                supports_streaming: true,
                supports_cancellation: true,
                active_model_id: local_status.active_model_name.or_else(|| {
                    local_status
                        .discovered_models
                        .first()
                        .map(|m| m.name.clone())
                }),
            },
            EngineDescriptor {
                id: "onnx-asr".into(),
                display_name: "Local Speech-to-Text Adapter (ONNX / whisper.cpp)".into(),
                runtime_kind: "native_asr_adapter".into(),
                capabilities: vec!["speech_to_text".into()],
                execution_mode: ExecutionMode::Local,
                install_state: if asr_model.is_some() {
                    InstallState::Installed
                } else {
                    InstallState::NotInstalled
                },
                installed: asr_model.is_some(),
                ready: asr_model.is_some(),
                supports_streaming: false,
                supports_cancellation: true,
                active_model_id: asr_model.map(|m| m.model_id.clone()),
            },
            EngineDescriptor {
                id: "local-openai".into(),
                display_name: format!(
                    "External Local Server ({})",
                    settings.local_openai_base_url
                ),
                runtime_kind: "openai_compatible_loopback".into(),
                capabilities: vec![
                    "text_generation".into(),
                    "embeddings".into(),
                    "vision".into(),
                ],
                execution_mode: ExecutionMode::LocalOpenAi,
                install_state: InstallState::Installed,
                installed: true,
                ready: !settings.local_openai_base_url.trim().is_empty(),
                supports_streaming: true,
                supports_cancellation: true,
                active_model_id: None,
            },
            EngineDescriptor {
                id: "openrouter".into(),
                display_name: "OpenRouter Cloud Gateway (Optional)".into(),
                runtime_kind: "openrouter_http".into(),
                capabilities: vec![
                    "text_generation".into(),
                    "embeddings".into(),
                    "vision".into(),
                    "speech_to_text".into(),
                ],
                execution_mode: ExecutionMode::OpenRouter,
                install_state: if creds.openrouter.configured {
                    InstallState::Installed
                } else {
                    InstallState::NotInstalled
                },
                installed: creds.openrouter.configured,
                ready: creds.openrouter.configured,
                supports_streaming: true,
                supports_cancellation: true,
                active_model_id: None,
            },
        ])
    }

    pub async fn list_models(&self) -> Result<Vec<ModelStatusView>, AppError> {
        let installed_map: HashMap<String, InstalledModelRecord> = self
            .store
            .list_installed_models()?
            .into_iter()
            .map(|rec| (rec.model_id.clone(), rec))
            .collect();
        let active = self.installs.read().await;

        let views = self
            .catalog
            .iter()
            .map(|entry| {
                let expected_file = self
                    .paths
                    .models_dir
                    .join(&entry.engine_id)
                    .join(&entry.filename);
                if let Some(in_progress) = active.get(&entry.id) {
                    ModelStatusView {
                        catalog: entry.clone(),
                        install_state: InstallState::Installing,
                        progress: in_progress.progress,
                        local_path: None,
                        installed_at: None,
                    }
                } else if let Some(rec) = installed_map.get(&entry.id) {
                    ModelStatusView {
                        catalog: entry.clone(),
                        install_state: rec.status,
                        progress: if rec.status == InstallState::Installed {
                            100
                        } else {
                            0
                        },
                        local_path: Some(rec.local_path.clone()),
                        installed_at: Some(rec.installed_at.clone()),
                    }
                } else if expected_file.is_file() {
                    ModelStatusView {
                        catalog: entry.clone(),
                        install_state: InstallState::Installed,
                        progress: 100,
                        local_path: Some(expected_file.display().to_string()),
                        installed_at: None,
                    }
                } else {
                    ModelStatusView {
                        catalog: entry.clone(),
                        install_state: InstallState::NotInstalled,
                        progress: 0,
                        local_path: None,
                        installed_at: None,
                    }
                }
            })
            .collect();

        Ok(views)
    }

    /// Starts a cancellable installation workflow for a catalog model.
    /// - If `download_url` is configured in `config/model-catalog.json`, streams
    ///   the real GGUF/ONNX file into `<models_dir>/<engine_id>/<filename>.part`
    ///   with live byte progress and atomic rename.
    /// - Otherwise, registers an already-present local file or prepares the
    ///   model directory with a manifest for drop-in `.gguf` installation.
    pub async fn install_model(&self, model_id: &str) -> Result<ModelStatusView, AppError> {
        let entry = self
            .catalog
            .iter()
            .find(|m| m.id == model_id)
            .cloned()
            .ok_or_else(|| AppError::NotFound(format!("Model '{model_id}' is not in catalog.")))?;

        let cancelled = Arc::new(AtomicBool::new(false));
        {
            let mut guard = self.installs.write().await;
            if guard.contains_key(model_id) {
                return Err(AppError::Conflict(format!(
                    "Model '{model_id}' is already installing."
                )));
            }
            guard.insert(
                model_id.to_string(),
                ActiveInstall {
                    progress: 5,
                    cancelled: cancelled.clone(),
                },
            );
        }

        let _ = self.events.send(StudioEvent::ModelUpdated {
            model_id: entry.id.clone(),
            install_state: InstallState::Installing,
            progress: 5,
        });

        let service = self.clone();
        let model_entry = entry.clone();
        tokio::spawn(async move {
            let target_dir = service.paths.models_dir.join(&model_entry.engine_id);
            let target_file = target_dir.join(&model_entry.filename);

            let outcome: anyhow::Result<(PathBuf, u64)> =
                if let Some(url) = model_entry.download_url.as_deref() {
                    service
                        .download_model_file(
                            &model_entry.id,
                            url,
                            &target_file,
                            cancelled.clone(),
                        )
                        .await
                } else {
                    for pct in [30u8, 70, 100] {
                        tokio::time::sleep(Duration::from_millis(120)).await;
                        if cancelled.load(Ordering::Relaxed) {
                            service.installs.write().await.remove(&model_entry.id);
                            let _ = service.events.send(StudioEvent::ModelUpdated {
                                model_id: model_entry.id.clone(),
                                install_state: InstallState::NotInstalled,
                                progress: 0,
                            });
                            return;
                        }
                        if let Some(state) = service.installs.write().await.get_mut(&model_entry.id)
                        {
                            state.progress = pct;
                        }
                        if pct < 100 {
                            let _ = service.events.send(StudioEvent::ModelUpdated {
                                model_id: model_entry.id.clone(),
                                install_state: InstallState::Installing,
                                progress: pct,
                            });
                        }
                    }

                    let manifest_dir = target_dir.join(&model_entry.id);
                    let manifest_path = manifest_dir.join("model-manifest.json");
                    fs::create_dir_all(&manifest_dir)
                        .and_then(|()| {
                            let manifest = json!({
                                "id": model_entry.id,
                                "engine_id": model_entry.engine_id,
                                "capability": model_entry.capability,
                                "format": model_entry.format,
                                "expected_weights": target_file.display().to_string(),
                                "installed_at": Utc::now().to_rfc3339(),
                            });
                            fs::write(&manifest_path, manifest.to_string())
                        })
                        .map(|()| {
                            let bytes = fs::metadata(&target_file)
                                .map(|m| m.len())
                                .unwrap_or(model_entry.size_mb * 1_048_576);
                            let path = if target_file.is_file() {
                                target_file
                            } else {
                                manifest_path
                            };
                            (path, bytes)
                        })
                        .map_err(Into::into)
                };

            service.installs.write().await.remove(&model_entry.id);

            match outcome {
                Ok((local_path, size_bytes)) => {
                    let record = InstalledModelRecord {
                        model_id: model_entry.id.clone(),
                        engine_id: model_entry.engine_id.clone(),
                        capability: model_entry.capability.clone(),
                        local_path: local_path.display().to_string(),
                        size_bytes,
                        status: InstallState::Installed,
                        installed_at: Utc::now().to_rfc3339(),
                    };
                    let _ = service.store.upsert_installed_model(&record);
                    let _ = service.store.append_journal(CreateJournalRequest {
                        source: "ai".into(),
                        tone: "success".into(),
                        action: "install_model".into(),
                        target: model_entry.id.clone(),
                        text: format!("Registered local AI model '{}'", model_entry.display_name),
                    });
                    let _ = service.events.send(StudioEvent::ModelUpdated {
                        model_id: model_entry.id,
                        install_state: InstallState::Installed,
                        progress: 100,
                    });
                }
                Err(_) => {
                    let _ = service.events.send(StudioEvent::ModelUpdated {
                        model_id: model_entry.id,
                        install_state: InstallState::Error,
                        progress: 0,
                    });
                }
            }
        });

        Ok(ModelStatusView {
            catalog: entry,
            install_state: InstallState::Installing,
            progress: 5,
            local_path: None,
            installed_at: None,
        })
    }

    async fn download_model_file(
        &self,
        model_id: &str,
        url: &str,
        target_file: &PathBuf,
        cancelled: Arc<AtomicBool>,
    ) -> anyhow::Result<(PathBuf, u64)> {
        if let Some(parent) = target_file.parent() {
            fs::create_dir_all(parent)?;
        }
        let part_path = target_file.with_extension("part");
        let response = self.http.get(url).send().await?.error_for_status()?;
        let total = response.content_length().unwrap_or(0);
        let mut file = fs::File::create(&part_path)?;
        let mut downloaded: u64 = 0;
        let mut last_pct: u8 = 5;
        let mut stream = response.bytes_stream();

        while let Some(chunk) = stream.next().await {
            if cancelled.load(Ordering::Relaxed) {
                drop(file);
                let _ = fs::remove_file(&part_path);
                anyhow::bail!("download cancelled by user");
            }
            let bytes = chunk?;
            file.write_all(&bytes)?;
            downloaded += bytes.len() as u64;
            if let Some(ratio) = downloaded.saturating_mul(100).checked_div(total) {
                let pct = ratio.min(99) as u8;
                if pct > last_pct {
                    last_pct = pct;
                    if let Some(state) = self.installs.write().await.get_mut(model_id) {
                        state.progress = pct;
                    }
                    let _ = self.events.send(StudioEvent::ModelUpdated {
                        model_id: model_id.to_string(),
                        install_state: InstallState::Installing,
                        progress: pct,
                    });
                }
            }
        }
        drop(file);
        fs::rename(&part_path, target_file)?;
        Ok((target_file.clone(), downloaded))
    }

    pub async fn cancel_model_install(&self, model_id: &str) -> Result<(), AppError> {
        let guard = self.installs.read().await;
        if let Some(active) = guard.get(model_id) {
            active.cancelled.store(true, Ordering::Relaxed);
            Ok(())
        } else {
            Err(AppError::NotFound(format!(
                "No active install for model '{model_id}'."
            )))
        }
    }

    pub async fn uninstall_model(&self, model_id: &str) -> Result<(), AppError> {
        if let Some(active) = self.installs.read().await.get(model_id) {
            active.cancelled.store(true, Ordering::Relaxed);
        }
        if let Some(local_path) = self.store.delete_installed_model(model_id)? {
            let path = PathBuf::from(local_path);
            if path.starts_with(&self.paths.models_dir) {
                if path.file_name().and_then(|n| n.to_str()) == Some("model-manifest.json") {
                    if let Some(dir) = path.parent()
                        && dir.starts_with(&self.paths.models_dir)
                    {
                        let _ = fs::remove_dir_all(dir);
                    }
                } else {
                    let _ = fs::remove_file(&path);
                }
            }
        }
        let _ = self.events.send(StudioEvent::ModelUpdated {
            model_id: model_id.to_string(),
            install_state: InstallState::NotInstalled,
            progress: 0,
        });
        Ok(())
    }

    /// Execute capability-routed inference preferring real local models:
    /// - `Local`: starts/uses the managed `llama-server` sidecar with a local
    ///   `.gguf` file; if not installed yet, falls back to a running local
    ///   OpenAI-compatible server on `local_openai_base_url` before returning
    ///   actionable local setup instructions.
    /// - `LocalOpenAi`: sends directly to `settings.local_openai_base_url`.
    /// - `OpenRouter`: sends to OpenRouter using server-side credentials.
    pub async fn infer(&self, request: AiInferRequest) -> Result<AiRunRecord, AppError> {
        let prompt = request.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(AppError::BadRequest("Prompt cannot be empty.".into()));
        }

        let settings = self.store.get_settings()?;
        let (mode, mut engine_id, mut model_id) = self.resolve_route(&settings, &request)?;
        let started = Instant::now();

        let response_text = match mode {
            ExecutionMode::Local => {
                self.run_local_model(
                    &settings,
                    &request,
                    &prompt,
                    &mut engine_id,
                    &mut model_id,
                )
                .await?
            }
            ExecutionMode::LocalOpenAi => {
                self.run_openai_compatible(
                    &settings.local_openai_base_url,
                    credentials::read_local_openai_key(&self.paths.data_root)
                        .map(|(k, _)| k)
                        .as_deref(),
                    &model_id,
                    request.system_prompt.as_deref(),
                    &prompt,
                    request.temperature,
                    request.max_tokens,
                    false,
                )
                .await?
            }
            ExecutionMode::OpenRouter => {
                let (api_key, _) = credentials::read_openrouter_key(&self.paths.data_root)
                    .ok_or_else(|| {
                        AppError::BadRequest(
                            "OpenRouter API key is not configured. Save it in Settings → AI Providers or set OPENROUTER_API_KEY."
                                .into(),
                        )
                    })?;
                self.run_openai_compatible(
                    "https://openrouter.ai/api/v1",
                    Some(&api_key),
                    &model_id,
                    request.system_prompt.as_deref(),
                    &prompt,
                    request.temperature,
                    request.max_tokens,
                    true,
                )
                .await?
            }
        };

        let run = AiRunRecord {
            id: Uuid::now_v7().to_string(),
            capability: request.capability,
            execution_mode: mode,
            engine_id,
            model_id,
            prompt,
            response: response_text,
            status: "completed".into(),
            latency_ms: started.elapsed().as_millis() as u64,
            created_at: Utc::now().to_rfc3339(),
        };

        self.store.insert_ai_run(&run)?;
        let _ = self.store.append_journal(CreateJournalRequest {
            source: "ai".into(),
            tone: "success".into(),
            action: "infer".into(),
            target: run.model_id.clone(),
            text: format!(
                "Completed {} inference locally/remotely via {} ({} ms)",
                run.capability, run.engine_id, run.latency_ms
            ),
        });
        let _ = self.events.send(StudioEvent::AiRunCompleted {
            run: run.clone(),
        });

        Ok(run)
    }

    async fn run_local_model(
        &self,
        settings: &StudioSettings,
        request: &AiInferRequest,
        prompt: &str,
        engine_id: &mut String,
        model_id: &mut String,
    ) -> Result<String, AppError> {
        let requested_model = request
            .model_override
            .as_deref()
            .filter(|s| !s.trim().is_empty());

        // 1. If the managed llama-server sidecar is already running and matches, use it directly.
        if let Some((base_url, active_name)) = self.local_runtime.active_base_url().await
            && requested_model.is_none()
        {
            *engine_id = "local-llama".into();
            *model_id = active_name;
            return self
                .run_openai_compatible(
                    &base_url,
                    None,
                    model_id,
                    request.system_prompt.as_deref(),
                    prompt,
                    request.temperature,
                    request.max_tokens,
                    false,
                )
                .await;
        }

        // 2. If a real llama-server binary and a local .gguf file exist on disk, launch the sidecar.
        let has_binary = self.local_runtime.find_binary(settings).is_some();
        let has_gguf = self
            .local_runtime
            .resolve_model_path(settings, requested_model)
            .is_some();
        if has_binary && has_gguf {
            let (base_url, model_name) = self
                .local_runtime
                .ensure_running(settings, requested_model, None)
                .await
                .map_err(|err| AppError::BadRequest(err.to_string()))?;
            *engine_id = "local-llama".into();
            *model_id = model_name;
            return self
                .run_openai_compatible(
                    &base_url,
                    None,
                    model_id,
                    request.system_prompt.as_deref(),
                    prompt,
                    request.temperature,
                    request.max_tokens,
                    false,
                )
                .await;
        }

        // 3. Otherwise, try an already-running local OpenAI-compatible runtime on loopback
        // (e.g., Ollama, LM Studio, or user-launched llama-server on settings.local_openai_base_url).
        let local_url = settings.local_openai_base_url.trim();
        if !local_url.is_empty() {
            let target_model = requested_model
                .map(String::from)
                .unwrap_or_else(|| model_id.clone());
            if let Ok(answer) = self
                .run_openai_compatible(
                    local_url,
                    credentials::read_local_openai_key(&self.paths.data_root)
                        .map(|(k, _)| k)
                        .as_deref(),
                    &target_model,
                    request.system_prompt.as_deref(),
                    prompt,
                    request.temperature,
                    request.max_tokens,
                    false,
                )
                .await
            {
                *engine_id = "local-openai".into();
                *model_id = target_model;
                return Ok(answer);
            }
        }

        Err(AppError::BadRequest(format!(
            "No local AI model runtime is ready yet. To run a local model: (1) drop a .gguf model file into '{}', and (2) place 'llama-server' in '{}/runtime/' (or start Ollama / LM Studio / llama-server at '{}').",
            self.paths.models_dir.display(),
            self.paths.models_dir.display(),
            settings.local_openai_base_url
        )))
    }

    fn resolve_route(
        &self,
        settings: &StudioSettings,
        request: &AiInferRequest,
    ) -> Result<(ExecutionMode, String, String), AppError> {
        let selection = settings
            .provider_selections
            .iter()
            .find(|s| s.capability == request.capability);

        let mode = request
            .mode_override
            .or_else(|| selection.map(|s| s.mode))
            .unwrap_or(ExecutionMode::Local);

        match mode {
            ExecutionMode::Local => {
                let engine = selection
                    .and_then(|s| s.local_engine.clone())
                    .unwrap_or_else(|| "local-llama".into());
                let model = request
                    .model_override
                    .clone()
                    .or_else(|| selection.and_then(|s| s.local_model.clone()))
                    .unwrap_or_else(|| "local-model".into());
                Ok((mode, engine, model))
            }
            ExecutionMode::LocalOpenAi => {
                let model = request
                    .model_override
                    .clone()
                    .or_else(|| selection.and_then(|s| s.local_model.clone()))
                    .filter(|s| !s.trim().is_empty())
                    .unwrap_or_else(|| "default".into());
                Ok((mode, "local-openai".into(), model))
            }
            ExecutionMode::OpenRouter => {
                let model = request
                    .model_override
                    .clone()
                    .or_else(|| selection.and_then(|s| s.openrouter_model.clone()))
                    .filter(|s| !s.trim().is_empty())
                    .ok_or_else(|| {
                        AppError::BadRequest(format!(
                            "No OpenRouter model identifier configured for capability '{}'. Configure it in Settings → AI Providers.",
                            request.capability
                        ))
                    })?;
                Ok((mode, "openrouter".into(), model))
            }
        }
    }

    #[allow(clippy::too_many_arguments)]
    async fn run_openai_compatible(
        &self,
        base_url: &str,
        api_key: Option<&str>,
        model: &str,
        system_prompt: Option<&str>,
        prompt: &str,
        temperature: Option<f32>,
        max_tokens: Option<u32>,
        is_openrouter: bool,
    ) -> Result<String, AppError> {
        let endpoint = format!("{}/chat/completions", base_url.trim_end_matches('/'));
        let mut messages = Vec::new();
        if let Some(sys) = system_prompt.map(str::trim).filter(|s| !s.is_empty()) {
            messages.push(json!({ "role": "system", "content": sys }));
        }
        messages.push(json!({ "role": "user", "content": prompt }));

        let mut payload = json!({
            "model": model,
            "messages": messages,
        });
        if let Some(temp) = temperature {
            payload["temperature"] = json!(temp);
        }
        if let Some(tokens) = max_tokens {
            payload["max_tokens"] = json!(tokens);
        }

        let mut req = self.http.post(&endpoint).json(&payload);
        if let Some(key) = api_key {
            req = req.bearer_auth(key);
        }
        if is_openrouter {
            req = req.header("X-Title", studio_core::APP_NAME);
        }

        let response = req.send().await.map_err(|err| {
            AppError::BadRequest(format!(
                "Could not reach AI runtime at {endpoint}: {err}"
            ))
        })?;

        let status = response.status();
        let body: Value = response.json().await.map_err(|err| {
            AppError::Internal(anyhow::anyhow!("invalid JSON response from provider: {err}"))
        })?;

        if !status.is_success() {
            let msg = body["error"]["message"]
                .as_str()
                .unwrap_or("AI runtime returned an error.");
            return Err(AppError::BadRequest(format!(
                "AI runtime error ({status}): {msg}"
            )));
        }

        let content = body["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| {
                AppError::Internal(anyhow::anyhow!(
                    "AI runtime response did not include choices[0].message.content"
                ))
            })?;

        Ok(content.to_string())
    }
}

fn load_catalog() -> Vec<ModelCatalogEntry> {
    let disk_candidate = PathBuf::from("config/model-catalog.json");
    let raw = fs::read_to_string(&disk_candidate)
        .unwrap_or_else(|_| EMBEDDED_MODEL_CATALOG.to_string());
    serde_json::from_str::<CatalogFile>(&raw)
        .map(|file| file.models)
        .unwrap_or_default()
}
