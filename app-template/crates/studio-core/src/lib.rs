//! Core domain contracts and runtime configuration shared between the desktop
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

/// Environment variable overriding the loopback TCP port.
pub const PORT_ENV_VAR: &str = "STUDIO_PORT";

/// Environment variable overriding the root runtime data directory.
pub const DATA_ROOT_ENV_VAR: &str = "STUDIO_DATA_ROOT";

/// Where a capability executes: locally on the user's machine or via a remote provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ExecutionMode {
    Local,
    Remote,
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
    pub remote_provider: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub remote_model: Option<String>,
}

/// Persisted application settings shared between the backend and frontend.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StudioSettings {
    pub display_name: String,
    pub language: String,
    pub theme: String,
    pub telemetry_enabled: bool,
    pub provider_selections: Vec<ProviderSelection>,
}

impl Default for StudioSettings {
    fn default() -> Self {
        Self {
            display_name: "Local Studio".into(),
            language: "en".into(),
            theme: "dark".into(),
            telemetry_enabled: false,
            provider_selections: vec![
                ProviderSelection {
                    capability: "primary_processing".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("native-worker".into()),
                    remote_provider: None,
                    remote_model: None,
                },
                ProviderSelection {
                    capability: "text_assistant".into(),
                    mode: ExecutionMode::Remote,
                    local_engine: None,
                    remote_provider: Some("open_router".into()),
                    remote_model: None,
                },
                ProviderSelection {
                    capability: "document_indexing".into(),
                    mode: ExecutionMode::Local,
                    local_engine: Some("sqlite-fts".into()),
                    remote_provider: None,
                    remote_model: None,
                },
            ],
        }
    }
}

/// Descriptor exposed by every local or remote adapter before it reaches the UI.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EngineDescriptor {
    pub id: String,
    pub display_name: String,
    pub capabilities: Vec<String>,
    pub execution_mode: ExecutionMode,
    pub installed: bool,
    pub ready: bool,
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
    fn default_settings_roundtrip_json() {
        let settings = StudioSettings::default();
        let encoded = serde_json::to_string(&settings).expect("serialize settings");
        let decoded: StudioSettings = serde_json::from_str(&encoded).expect("deserialize settings");
        assert_eq!(decoded, settings);
    }
}
