//! Model-agnostic AI engine registry, local model catalog manager, and
//! capability-level inference router (`Local`, `LocalOpenAi`, `OpenRouter`).
//!
//! No handler or UI component hardcodes a single model's behavior:
//! - Model profiles come from `config/model-catalog.json` (bundled as fallback)
//! - Capability routing comes from `StudioSettings` (SQLite)
//! - Remote API keys come exclusively from server-side `credentials`

use std::{
    collections::HashMap,
    fs,
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    time::{Duration, Instant},
};

use chrono::Utc;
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
    models::{
        AiInferRequest, AiRunRecord, CreateJournalRequest, InstalledModelRecord, ModelStatusView,
        StudioEvent,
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
            .timeout(Duration::from_secs(90))
            .build()
            .unwrap_or_else(|_| reqwest::Client::new());

        Self {
            store,
            paths,
            http,
            catalog: Arc::new(catalog),
            installs: Arc::new(RwLock::new(HashMap::new())),
            events,
        }
    }

    /// Expose install state, capabilities, streaming, and cancellation metadata
    /// for every local and cloud engine adapter before it reaches the UI.
    pub async fn list_engines(&self) -> Result<Vec<EngineDescriptor>, AppError> {
        let installed = self.store.list_installed_models()?;
        let creds = credentials::status(&self.paths.data_root);
        let settings = self.store.get_settings()?;

        let local_llm_model = installed
            .iter()
            .find(|m| m.engine_id == "local-runtime" && m.status == InstallState::Installed);
        let asr_model = installed
            .iter()
            .find(|m| m.engine_id == "onnx-asr" && m.status == InstallState::Installed);

        Ok(vec![
            EngineDescriptor {
                id: "local-runtime".into(),
                display_name: "Native Local Runtime (GGUF / ONNX)".into(),
                runtime_kind: "native_adapter".into(),
                capabilities: vec!["text_generation".into(), "embeddings".into()],
                execution_mode: ExecutionMode::Local,
                install_state: if local_llm_model.is_some() {
                    InstallState::Installed
                } else {
                    InstallState::NotInstalled
                },
                installed: local_llm_model.is_some(),
                ready: true,
                supports_streaming: true,
                supports_cancellation: true,
                active_model_id: local_llm_model.map(|m| m.model_id.clone()),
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
                    "Local OpenAI-Compatible Server ({})",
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
                display_name: "OpenRouter Cloud Gateway".into(),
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
    /// In derived apps, replace the staged manifest write with the actual
    /// checksum-verified GGUF/ONNX download into `paths.models_dir`.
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
            for pct in [25u8, 55, 85, 100] {
                tokio::time::sleep(Duration::from_millis(180)).await;
                if cancelled.load(Ordering::Relaxed) {
                    service.installs.write().await.remove(&model_entry.id);
                    let _ = service.events.send(StudioEvent::ModelUpdated {
                        model_id: model_entry.id.clone(),
                        install_state: InstallState::NotInstalled,
                        progress: 0,
                    });
                    return;
                }
                if let Some(state) = service.installs.write().await.get_mut(&model_entry.id) {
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

            let target_dir = service
                .paths
                .models_dir
                .join(&model_entry.engine_id)
                .join(&model_entry.id);
            let manifest_path = target_dir.join("model-manifest.json");
            let write_result = fs::create_dir_all(&target_dir).and_then(|()| {
                let manifest = json!({
                    "id": model_entry.id,
                    "engine_id": model_entry.engine_id,
                    "capability": model_entry.capability,
                    "format": model_entry.format,
                    "installed_at": Utc::now().to_rfc3339(),
                    "note": "Template manifest stub. Replace installer step with verified weight download for production engines."
                });
                fs::write(&manifest_path, manifest.to_string())
            });

            service.installs.write().await.remove(&model_entry.id);

            match write_result {
                Ok(()) => {
                    let record = InstalledModelRecord {
                        model_id: model_entry.id.clone(),
                        engine_id: model_entry.engine_id.clone(),
                        capability: model_entry.capability.clone(),
                        local_path: manifest_path.display().to_string(),
                        size_bytes: model_entry.size_mb * 1_048_576,
                        status: InstallState::Installed,
                        installed_at: Utc::now().to_rfc3339(),
                    };
                    let _ = service.store.upsert_installed_model(&record);
                    let _ = service.store.append_journal(CreateJournalRequest {
                        source: "ai".into(),
                        tone: "success".into(),
                        action: "install_model".into(),
                        target: model_entry.id.clone(),
                        text: format!("Installed local AI model '{}'", model_entry.display_name),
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
            if let Some(dir) = path.parent()
                && dir.starts_with(&self.paths.models_dir)
            {
                let _ = fs::remove_dir_all(dir);
            }
        }
        let _ = self.events.send(StudioEvent::ModelUpdated {
            model_id: model_id.to_string(),
            install_state: InstallState::NotInstalled,
            progress: 0,
        });
        Ok(())
    }

    /// Execute capability-routed inference using the user's selected mode
    /// (`Local`, `LocalOpenAi`, or `OpenRouter`) and persist the run to SQLite.
    pub async fn infer(&self, request: AiInferRequest) -> Result<AiRunRecord, AppError> {
        let prompt = request.prompt.trim().to_string();
        if prompt.is_empty() {
            return Err(AppError::BadRequest("Prompt cannot be empty.".into()));
        }

        let settings = self.store.get_settings()?;
        let (mode, engine_id, model_id) = self.resolve_route(&settings, &request)?;
        let started = Instant::now();

        let response_text = match mode {
            ExecutionMode::Local => {
                self.run_local_adapter(&request.capability, &model_id, &prompt)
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
                            "OpenRouter API key is not configured. Save it in Settings → Providers or set OPENROUTER_API_KEY."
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
                "Completed {} inference via {} ({} ms)",
                run.capability, run.engine_id, run.latency_ms
            ),
        });
        let _ = self.events.send(StudioEvent::AiRunCompleted {
            run: run.clone(),
        });

        Ok(run)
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
                    .unwrap_or_else(|| "local-runtime".into());
                let model = request
                    .model_override
                    .clone()
                    .or_else(|| selection.and_then(|s| s.local_model.clone()))
                    .unwrap_or_else(|| "local-llm-light-q4".into());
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
                            "No OpenRouter model identifier configured for capability '{}'. Configure it in Settings → Providers or config/provider-profiles.json.",
                            request.capability
                        ))
                    })?;
                Ok((mode, "openrouter".into(), model))
            }
        }
    }

    /// Reference local adapter implementation.
    /// Derived apps replace this method with a real native FFI/process bridge
    /// (e.g., `llama.cpp`, `whisper.cpp`, `onnxruntime`, or CUDA/Vulkan engine).
    async fn run_local_adapter(
        &self,
        capability: &str,
        model_id: &str,
        prompt: &str,
    ) -> Result<String, AppError> {
        tokio::time::sleep(Duration::from_millis(80)).await;
        let installed = self
            .store
            .list_installed_models()?
            .into_iter()
            .any(|m| m.model_id == model_id && m.status == InstallState::Installed);

        let install_note = if installed {
            format!("Model '{model_id}' is installed in local storage.")
        } else {
            format!(
                "Model '{model_id}' is not installed yet (template offline preview). Install it in Models & Engines or connect a native llama.cpp / ONNX binary."
            )
        };

        Ok(format!(
            "[local-runtime · {capability} · {model_id}]\n{install_note}\n\nReceived prompt ({} chars):\n> {}",
            prompt.chars().count(),
            prompt
        ))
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
                "Could not reach AI provider at {endpoint}: {err}"
            ))
        })?;

        let status = response.status();
        let body: Value = response.json().await.map_err(|err| {
            AppError::Internal(anyhow::anyhow!("invalid JSON response from provider: {err}"))
        })?;

        if !status.is_success() {
            let msg = body["error"]["message"]
                .as_str()
                .unwrap_or("AI provider returned an error.");
            return Err(AppError::BadRequest(format!(
                "AI provider error ({status}): {msg}"
            )));
        }

        let content = body["choices"][0]["message"]["content"]
            .as_str()
            .ok_or_else(|| {
                AppError::Internal(anyhow::anyhow!(
                    "AI provider response did not include choices[0].message.content"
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
