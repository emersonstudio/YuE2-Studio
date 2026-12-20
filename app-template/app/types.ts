export type ViewId = 'workspace' | 'ai' | 'models' | 'journal';

export type ItemStatus = 'draft' | 'active' | 'archived';

export interface WorkspaceItem {
  id: string;
  title: string;
  summary: string;
  status: ItemStatus;
  tags: string[];
  metadata: Record<string, unknown>;
  created_at: string;
  updated_at: string;
}

export interface CreateItemPayload {
  title: string;
  summary?: string;
  status?: ItemStatus;
  tags?: string[];
  metadata?: Record<string, unknown>;
}

export interface UpdateItemPayload {
  title?: string;
  summary?: string;
  status?: ItemStatus;
  tags?: string[];
  metadata?: Record<string, unknown>;
}

export type ExecutionMode = 'local' | 'local_open_ai' | 'open_router';
export type InstallState = 'not_installed' | 'installing' | 'installed' | 'error';

export interface ProviderSelection {
  capability: string;
  mode: ExecutionMode;
  local_engine?: string | null;
  local_model?: string | null;
  openrouter_model?: string | null;
}

export interface StudioSettings {
  display_name: string;
  language: string;
  theme: 'light' | 'dark';
  telemetry_enabled: boolean;
  local_runtime_binary?: string | null;
  local_model_path?: string | null;
  local_context_size: number;
  local_openai_base_url: string;
  provider_selections: ProviderSelection[];
}

export interface LocalModelFile {
  name: string;
  path: string;
  size_bytes: number;
}

export interface LocalRuntimeStatus {
  running: boolean;
  ready: boolean;
  binary_path?: string | null;
  active_model_path?: string | null;
  active_model_name?: string | null;
  base_url?: string | null;
  pid?: number | null;
  context_size: number;
  models_dir: string;
  discovered_models: LocalModelFile[];
  log_tail: string[];
}

export interface EngineDescriptor {
  id: string;
  display_name: string;
  runtime_kind: string;
  capabilities: string[];
  execution_mode: ExecutionMode;
  install_state: InstallState;
  installed: boolean;
  ready: boolean;
  supports_streaming: boolean;
  supports_cancellation: boolean;
  active_model_id?: string | null;
}

export interface HardwareProfile {
  os: string;
  arch: string;
  cpu_cores: number;
  total_ram_gb: number;
  gpu_name?: string | null;
  vram_gb?: number | null;
  recommended_backend: string;
  recommended_tier: string;
}

export interface ModelStatusView {
  id: string;
  display_name: string;
  engine_id: string;
  capability: string;
  format: string;
  filename: string;
  download_url?: string | null;
  tier: string;
  size_mb: number;
  min_vram_gb: number;
  description: string;
  install_state: InstallState;
  progress: number;
  local_path?: string | null;
  installed_at?: string | null;
}

export interface ProviderCredentialStatus {
  configured: boolean;
  source?: 'environment' | 'local_store' | null;
}

export interface CredentialsStatus {
  openrouter: ProviderCredentialStatus;
  local_openai: ProviderCredentialStatus;
}

export interface AiInferRequest {
  capability: string;
  prompt: string;
  system_prompt?: string;
  mode_override?: ExecutionMode;
  model_override?: string;
  temperature?: number;
  max_tokens?: number;
}

export interface AiRunRecord {
  id: string;
  capability: string;
  execution_mode: ExecutionMode;
  engine_id: string;
  model_id: string;
  prompt: string;
  response: string;
  status: string;
  latency_ms: number;
  created_at: string;
}

export interface HealthResponse {
  status: string;
  app: string;
  app_name: string;
  runtime: string;
  version: string;
  db_ready: boolean;
  portable: boolean;
  data_dir: string;
  models_dir: string;
  engines: EngineDescriptor[];
}

export interface ResourceSnapshot {
  cpu_percent: number;
  ram_used_mb: number;
  ram_total_mb: number;
  studio_process_mb: number;
}

export interface ResourceResponse {
  poll_interval_ms: number;
  resources: ResourceSnapshot;
}

export interface JournalEntry {
  id: number;
  at: string;
  source: string;
  tone: string;
  action: string;
  target: string;
  text: string;
}

export type JobStatus = 'queued' | 'running' | 'completed' | 'cancelled' | 'failed';

export interface BackgroundJob {
  id: string;
  kind: string;
  label: string;
  status: JobStatus;
  progress: number;
  message: string;
  created_at: string;
  updated_at: string;
}

export type StudioEvent =
  | { type: 'job_updated'; job: BackgroundJob }
  | { type: 'item_changed'; action: string; item_id: string }
  | { type: 'journal_added'; entry: JournalEntry }
  | { type: 'model_updated'; model_id: string; install_state: InstallState; progress: number }
  | { type: 'ai_run_completed'; run: AiRunRecord };
