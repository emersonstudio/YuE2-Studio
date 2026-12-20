//! Request, response, and persistence models for the studio service.

use serde::{Deserialize, Serialize};
use serde_json::Value;
use studio_core::{EngineDescriptor, ExecutionMode, InstallState, ModelCatalogEntry};

/// `GET /health` payload validated by the Tauri desktop shell and frontend.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HealthResponse {
    pub status: String,
    pub app: String,
    pub app_name: String,
    pub runtime: String,
    pub version: String,
    pub db_ready: bool,
    pub portable: bool,
    pub data_dir: String,
    pub models_dir: String,
    pub engines: Vec<EngineDescriptor>,
}

/// Generic workspace item stored in SQLite.
/// Replace or extend this entity when adapting the template to a new product.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct WorkspaceItem {
    pub id: String,
    pub title: String,
    pub summary: String,
    pub status: ItemStatus,
    pub tags: Vec<String>,
    pub metadata: Value,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ItemStatus {
    Draft,
    Active,
    Archived,
}

impl ItemStatus {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Draft => "draft",
            Self::Active => "active",
            Self::Archived => "archived",
        }
    }

    pub fn parse(value: &str) -> Option<Self> {
        match value {
            "draft" => Some(Self::Draft),
            "active" => Some(Self::Active),
            "archived" => Some(Self::Archived),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateItemRequest {
    pub title: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default = "default_item_status")]
    pub status: ItemStatus,
    #[serde(default)]
    pub tags: Vec<String>,
    #[serde(default = "default_metadata")]
    pub metadata: Value,
}

#[derive(Debug, Clone, Deserialize)]
pub struct UpdateItemRequest {
    pub title: Option<String>,
    pub summary: Option<String>,
    pub status: Option<ItemStatus>,
    pub tags: Option<Vec<String>>,
    pub metadata: Option<Value>,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct ListItemsQuery {
    pub search: Option<String>,
    pub status: Option<ItemStatus>,
    pub limit: Option<usize>,
}

/// Persistent activity journal record stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct JournalEntry {
    pub id: i64,
    pub at: String,
    pub source: String,
    pub tone: String,
    pub action: String,
    pub target: String,
    pub text: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct CreateJournalRequest {
    #[serde(default = "default_journal_source")]
    pub source: String,
    #[serde(default = "default_journal_tone")]
    pub tone: String,
    #[serde(default)]
    pub action: String,
    #[serde(default)]
    pub target: String,
    pub text: String,
}

/// Background job state exposed via REST and Server-Sent Events (`/v1/events`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum JobStatus {
    Queued,
    Running,
    Completed,
    Cancelled,
    Failed,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BackgroundJob {
    pub id: String,
    pub kind: String,
    pub label: String,
    pub status: JobStatus,
    pub progress: u8,
    pub message: String,
    pub created_at: String,
    pub updated_at: String,
}

#[derive(Debug, Clone, Deserialize)]
pub struct StartJobRequest {
    #[serde(default = "default_job_kind")]
    pub kind: String,
    pub label: String,
    #[serde(default = "default_job_steps")]
    pub steps: u8,
}

/// Installed local model record stored in SQLite.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstalledModelRecord {
    pub model_id: String,
    pub engine_id: String,
    pub capability: String,
    pub local_path: String,
    pub size_bytes: u64,
    pub status: InstallState,
    pub installed_at: String,
}

/// Combined catalog entry + local install state returned by `GET /v1/ai/models`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ModelStatusView {
    #[serde(flatten)]
    pub catalog: ModelCatalogEntry,
    pub install_state: InstallState,
    pub progress: u8,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub local_path: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub installed_at: Option<String>,
}

/// Request sent to `POST /v1/ai/infer` and `POST /v1/ai/infer/stream`.
#[derive(Debug, Clone, Deserialize)]
pub struct AiInferRequest {
    #[serde(default = "default_capability")]
    pub capability: String,
    pub prompt: String,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub mode_override: Option<ExecutionMode>,
    #[serde(default)]
    pub model_override: Option<String>,
    #[serde(default)]
    pub temperature: Option<f32>,
    #[serde(default)]
    pub max_tokens: Option<u32>,
}

/// Persisted AI inference run stored in SQLite `ai_runs`.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AiRunRecord {
    pub id: String,
    pub capability: String,
    pub execution_mode: ExecutionMode,
    pub engine_id: String,
    pub model_id: String,
    pub prompt: String,
    pub response: String,
    pub status: String,
    pub latency_ms: u64,
    pub created_at: String,
}

#[derive(Debug, Clone, Default, Deserialize)]
pub struct StartLocalRuntimeRequest {
    #[serde(default)]
    pub model_path: Option<String>,
    #[serde(default)]
    pub context_size: Option<u32>,
}

#[derive(Debug, Clone, Deserialize)]
pub struct SetCredentialRequest {
    pub api_key: Option<String>,
}

/// Real-time server event streamed over `GET /v1/events`.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum StudioEvent {
    JobUpdated { job: BackgroundJob },
    ItemChanged { action: String, item_id: String },
    JournalAdded { entry: JournalEntry },
    ModelUpdated { model_id: String, install_state: InstallState, progress: u8 },
    AiRunCompleted { run: AiRunRecord },
}

fn default_item_status() -> ItemStatus {
    ItemStatus::Draft
}

fn default_metadata() -> Value {
    Value::Object(serde_json::Map::new())
}

fn default_journal_source() -> String {
    "ui".into()
}

fn default_journal_tone() -> String {
    "info".into()
}

fn default_job_kind() -> String {
    "sample_task".into()
}

fn default_job_steps() -> u8 {
    5
}

fn default_capability() -> String {
    "text_generation".into()
}
