//! Core domain contracts and AI capability routing shared between the desktop
//! shell and the local Axum service.
//!
//! Keep this crate free of HTTP, UI, and desktop framework dependencies so it
//! stays fast to compile and trivial to test.

pub mod paths;

use serde::{Deserialize, Serialize};

/// Stable application identifier used for `/health` verification and data paths.
/// Rename this constant when creating a new product from the template.
pub const APP_ID: &str = "studio-template";

/// Human-readable application name.
pub const APP_NAME: &str = "Studio Template";

/// Default loopback TCP port for the embedded Axum service.
pub const DEFAULT_SERVER_PORT: u16 = 8891;

/// Default context window size passed to the managed local `llama-server` sidecar.
pub const DEFAULT_LOCAL_CONTEXT_SIZE: u32 = 4096;

/// Default loopback URL for an optional external local OpenAI-compatible server
/// (for example Ollama, LM Studio, or a manually started `llama-server`).
pub const DEFAULT_LOCAL_OPENAI_URL: &str = "http://127.0.0.1:8080/v1";

/// Environment variable overriding the loopback TCP port.
pub const PORT_ENV_VAR: &str = "STUDIO_PORT";

/// Environment variable overriding the root runtime data directory.
pub const DATA_ROOT_ENV_VAR: &str = "STUDIO_DATA_ROOT";

/// Environment variable overriding where local AI model weights are stored.
pub const MODELS_ROOT_ENV_VAR: &str = "STUDIO_MODELS_ROOT";

/// Environment variable pointing directly to a local `llama-server` binary.
pub const LLAMA_SERVER_BIN_ENV_VAR: &str = "STUDIO_LLAMA_SERVER_BIN";

/// Environment variable pointing directly to a local `.gguf` model file.
pub const LOCAL_MODEL_PATH_ENV_VAR: &str = "STUDIO_LOCAL_MODEL_PATH";

/// Where an AI capability executes:
/// - `Local`: managed in-app native runtime (`llama-server` sidecar + local `.gguf` model)
/// - `LocalOpenAi`: external local OpenAI-compatible runtime (Ollama, LM Studio, custom server)
/// - `OpenRouter`: optional remote cloud multi-model gateway
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Local,
    LocalOpenAi,
    OpenRouter,
}

/// Capability-level provider routing entry.
/// Model identifiers live in `config/provider-profiles.json` or user settings,
/// never hardcoded inside source code.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProviderSelection {
    pub capability: String,
    pub mode: ExecutionMode,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_engine: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_model: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub openrouter_model: Option<String>,
}

/// Persisted application settings shared between the backend and frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioSettings {
    pub display_name: String,
    pub language: String,
    pub theme: String,
    pub telemetry_enabled: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_runtime_binary: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub local_model_path: Option<String>,
    #[serde(default = "default_local_context_size")]
    pub local_context_size: u32,
    #[serde(default = "default_local_openai_url")]
    pub local_openai_base_url: String,
    pub provider_selections: Vec<ProviderSelection>,
}

fn default_local_context_size() -> u32 {
    DEFAULT_LOCAL_CONTEXT_SIZE
}

fn default_local_openai_url() -> String {
    DEFAULT_LOCAL_OPENAI_URL.into()
}

impl Default for StudioSettings {
    fn default() -> Self {
        Self {
            display_name: "Local Studio".into(),
            language: "en".into(),
            theme: "dark".into(),
            telemetry_enabled: false,
            local_runtime_binary: None,
            local_model_path: None,
            local_context_size: DEFAULT_LOCAL_CONTEXT_SIZE,
            local_openai_base_url: DEFAULT_LOCAL_OPENAI_URL.into(),
            provider_selections: vec![
                ProviderSelection {
                    capability: "text_generation".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("local-llama".into()),
                    local_model: None,
                    openrouter_model: None,
                },
                ProviderSelection {
                    capability: "embeddings".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("local-llama".into()),
                    local_model: None,
                    openrouter_model: None,
                },
                ProviderSelection {
                    capability: "vision".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("local-llama".into()),
                    local_model: None,
                    openrouter_model: None,
                },
                ProviderSelection {
                    capability: "speech_to_text".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("onnx-asr".into()),
                    local_model: None,
                    openrouter_model: None,
                },
            ],
        }
    }
}

/// Install lifecycle state exposed by every local engine or model adapter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InstallState {
    NotInstalled,
    Installing,
    Installed,
    Error,
}

/// Metadata every AI engine adapter must expose before reaching the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineDescriptor {
    pub id: String,
    pub display_name: String,
    pub runtime_kind: String,
    pub capabilities: Vec<String>,
    pub execution_mode: ExecutionMode,
    pub install_state: InstallState,
    pub installed: bool,
    pub ready: bool,
    pub supports_streaming: bool,
    pub supports_cancellation: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub active_model_id: Option<String>,
}

/// Declarative entry from `config/model-catalog.json`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ModelCatalogEntry {
    pub id: String,
    pub display_name: String,
    pub engine_id: String,
    pub capability: String,
    pub format: String,
    pub filename: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub download_url: Option<String>,
    pub tier: String,
    pub size_mb: u64,
    pub min_vram_gb: f64,
    pub description: String,
}

/// Parse an optional port override string, rejecting port 0 so clients and
/// servers always agree on a concrete loopback port.
pub fn parse_configured_port(value: Option<&str>) -> u16 {
    value
        .and_then(|raw| raw.trim().parse::<u16>().ok())
        .filter(|&port| port != 0)
        .unwrap_or(DEFAULT_SERVER_PORT)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_configured_port_rejects_zero_and_invalid_values() {
        assert_eq!(parse_configured_port(None), DEFAULT_SERVER_PORT);
        assert_eq!(parse_configured_port(Some("0")), DEFAULT_SERVER_PORT);
        assert_eq!(parse_configured_port(Some("abc")), DEFAULT_SERVER_PORT);
        assert_eq!(parse_configured_port(Some(" 9123 ")), 9123);
    }

    #[test]
    fn default_settings_prefer_local_execution_and_roundtrip_json() {
        let settings = StudioSettings::default();
        assert!(
            settings
                .provider_selections
                .iter()
                .all(|s| s.mode == ExecutionMode::Local)
        );
        let encoded = serde_json::to_string(&settings).expect("serialize settings");
        let decoded: StudioSettings = serde_json::from_str(&encoded).expect("deserialize settings");
        assert_eq!(decoded, settings);
        assert_eq!(decoded.local_context_size, DEFAULT_LOCAL_CONTEXT_SIZE);
    }
}
