export type ViewId = 'workspace' | 'journal';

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

export type ExecutionMode = 'local' | 'remote';

export interface ProviderSelection {
  capability: string;
  mode: ExecutionMode;
  local_engine?: string | null;
  remote_provider?: string | null;
  remote_model?: string | null;
}

export interface StudioSettings {
  display_name: string;
  language: string;
  theme: 'light' | 'dark';
  telemetry_enabled: boolean;
  provider_selections: ProviderSelection[];
}

export interface EngineDescriptor {
  id: string;
  display_name: string;
  capabilities: string[];
  execution_mode: ExecutionMode;
  installed: boolean;
  ready: boolean;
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
  | { type: 'journal_added'; entry: JournalEntry };
