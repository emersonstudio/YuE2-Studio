import { QueryClient, useMutation, useQuery } from '@tanstack/react-query';
import { useEffect } from 'react';
import { apiUrl, STUDIO_API_BLOCKED } from './apiBase';
import type {
  AiInferRequest,
  AiRunRecord,
  BackgroundJob,
  CreateItemPayload,
  CredentialsStatus,
  EngineDescriptor,
  HardwareProfile,
  HealthResponse,
  ItemStatus,
  JournalEntry,
  LocalRuntimeStatus,
  ModelStatusView,
  ProviderCredentialStatus,
  ResourceResponse,
  StudioEvent,
  StudioSettings,
  UpdateItemPayload,
  WorkspaceItem,
} from '../types';

/**
 * Shared TanStack Query client tuned for a local-first loopback service:
 * - `networkMode: 'always'` ensures queries still execute when the host has no internet.
 * - `retry: false` prevents hidden retry loops against a local process.
 */
export const queryClient = new QueryClient({
  defaultOptions: {
    queries: {
      retry: false,
      refetchOnWindowFocus: false,
      networkMode: 'always',
    },
    mutations: {
      networkMode: 'always',
    },
  },
});

export class ApiError extends Error {
  status: number;
  code: string;
  detail?: string;

  constructor(status: number, code: string, message: string, detail?: string) {
    super(message);
    this.name = 'ApiError';
    this.status = status;
    this.code = code;
    this.detail = detail;
  }
}

export async function requestJson<T>(path: string, init?: RequestInit): Promise<T> {
  const response = await fetch(path, {
    ...init,
    headers: {
      'Content-Type': 'application/json',
      ...(init?.headers ?? {}),
    },
  });

  if (!response.ok) {
    let code = 'http_error';
    let message = `Request to ${path} failed (${response.status})`;
    let detail: string | undefined;
    try {
      const body = (await response.json()) as {
        code?: string;
        message?: string;
        detail?: string;
      };
      if (body.code) code = body.code;
      if (body.message) message = body.message;
      if (body.detail) detail = body.detail;
    } catch {
      // Non-JSON error response.
    }
    throw new ApiError(response.status, code, message, detail);
  }

  if (response.status === 204) {
    return undefined as T;
  }

  return (await response.json()) as T;
}

export const queryKeys = {
  health: ['studio-health'] as const,
  resources: ['studio-resources'] as const,
  hardware: ['ai-hardware'] as const,
  localRuntime: ['ai-local-runtime'] as const,
  engines: ['ai-engines'] as const,
  models: ['ai-models'] as const,
  credentials: ['ai-credentials'] as const,
  aiRuns: ['ai-runs'] as const,
  items: (search: string, status: ItemStatus | 'all') => ['items', search, status] as const,
  settings: ['studio-settings'] as const,
  journal: ['studio-journal'] as const,
  jobs: ['studio-jobs'] as const,
};

export function useStudioHealth() {
  return useQuery({
    queryKey: queryKeys.health,
    queryFn: () => requestJson<HealthResponse>('/health'),
    refetchInterval: 4_000,
  });
}

export function useSystemResources() {
  return useQuery({
    queryKey: queryKeys.resources,
    queryFn: () => requestJson<ResourceResponse>('/v1/system/resources'),
    refetchInterval: (query) => query.state.data?.poll_interval_ms ?? 2_500,
  });
}

export function useAiHardware() {
  return useQuery({
    queryKey: queryKeys.hardware,
    queryFn: () => requestJson<HardwareProfile>('/v1/ai/hardware'),
    staleTime: 60_000,
  });
}

export function useLocalRuntimeStatus() {
  return useQuery({
    queryKey: queryKeys.localRuntime,
    queryFn: () => requestJson<LocalRuntimeStatus>('/v1/ai/local/status'),
    refetchInterval: 5_000,
  });
}

export function useStartLocalRuntime() {
  return useMutation({
    mutationFn: (payload: { model_path?: string; context_size?: number }) =>
      requestJson<LocalRuntimeStatus>('/v1/ai/local/start', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    onSuccess: (status) => {
      queryClient.setQueryData(queryKeys.localRuntime, status);
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useStopLocalRuntime() {
  return useMutation({
    mutationFn: () =>
      requestJson<LocalRuntimeStatus>('/v1/ai/local/stop', {
        method: 'POST',
      }),
    onSuccess: (status) => {
      queryClient.setQueryData(queryKeys.localRuntime, status);
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useAiEngines() {
  return useQuery({
    queryKey: queryKeys.engines,
    queryFn: () => requestJson<EngineDescriptor[]>('/v1/ai/engines'),
  });
}

export function useAiModels() {
  return useQuery({
    queryKey: queryKeys.models,
    queryFn: () => requestJson<ModelStatusView[]>('/v1/ai/models'),
  });
}

export function useInstallAiModel() {
  return useMutation({
    mutationFn: (modelId: string) =>
      requestJson<ModelStatusView>(`/v1/ai/models/${encodeURIComponent(modelId)}/install`, {
        method: 'POST',
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.models });
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
    },
  });
}

export function useCancelAiModelInstall() {
  return useMutation({
    mutationFn: (modelId: string) =>
      requestJson<void>(`/v1/ai/models/${encodeURIComponent(modelId)}/cancel`, {
        method: 'POST',
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.models });
    },
  });
}

export function useUninstallAiModel() {
  return useMutation({
    mutationFn: (modelId: string) =>
      requestJson<void>(`/v1/ai/models/${encodeURIComponent(modelId)}`, {
        method: 'DELETE',
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.models });
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
    },
  });
}

export function useAiCredentials() {
  return useQuery({
    queryKey: queryKeys.credentials,
    queryFn: () => requestJson<CredentialsStatus>('/v1/ai/credentials'),
  });
}

export function useSetOpenRouterKey() {
  return useMutation({
    mutationFn: (apiKey: string | null) =>
      requestJson<ProviderCredentialStatus>('/v1/ai/credentials/openrouter', {
        method: 'PUT',
        body: JSON.stringify({ api_key: apiKey }),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.credentials });
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
    },
  });
}

export function useAiRuns() {
  return useQuery({
    queryKey: queryKeys.aiRuns,
    queryFn: () => requestJson<AiRunRecord[]>('/v1/ai/runs?limit=50'),
  });
}

export function useRunAiInference() {
  return useMutation({
    mutationFn: (request: AiInferRequest) =>
      requestJson<AiRunRecord>('/v1/ai/infer', {
        method: 'POST',
        body: JSON.stringify(request),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.aiRuns });
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useWorkspaceItems(search: string, status: ItemStatus | 'all') {
  return useQuery({
    queryKey: queryKeys.items(search, status),
    queryFn: () => {
      const params = new URLSearchParams();
      if (search.trim()) params.set('search', search.trim());
      if (status !== 'all') params.set('status', status);
      const qs = params.toString();
      return requestJson<WorkspaceItem[]>(`/v1/items${qs ? `?${qs}` : ''}`);
    },
  });
}

export function useCreateItem() {
  return useMutation({
    mutationFn: (payload: CreateItemPayload) =>
      requestJson<WorkspaceItem>('/v1/items', {
        method: 'POST',
        body: JSON.stringify(payload),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['items'] });
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useUpdateItem() {
  return useMutation({
    mutationFn: ({ id, patch }: { id: string; patch: UpdateItemPayload }) =>
      requestJson<WorkspaceItem>(`/v1/items/${encodeURIComponent(id)}`, {
        method: 'PATCH',
        body: JSON.stringify(patch),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['items'] });
    },
  });
}

export function useDeleteItem() {
  return useMutation({
    mutationFn: (id: string) =>
      requestJson<void>(`/v1/items/${encodeURIComponent(id)}`, { method: 'DELETE' }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: ['items'] });
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useStudioSettings() {
  return useQuery({
    queryKey: queryKeys.settings,
    queryFn: () => requestJson<StudioSettings>('/v1/settings'),
  });
}

export function useSaveStudioSettings() {
  return useMutation({
    mutationFn: (settings: StudioSettings) =>
      requestJson<StudioSettings>('/v1/settings', {
        method: 'PUT',
        body: JSON.stringify(settings),
      }),
    onSuccess: (saved) => {
      queryClient.setQueryData(queryKeys.settings, saved);
      void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
    },
  });
}

export function useJournalEntries() {
  return useQuery({
    queryKey: queryKeys.journal,
    queryFn: () => requestJson<JournalEntry[]>('/v1/journal?limit=100'),
  });
}

export function useAppendJournal() {
  return useMutation({
    mutationFn: (text: string) =>
      requestJson<JournalEntry>('/v1/journal', {
        method: 'POST',
        body: JSON.stringify({
          source: 'user',
          tone: 'info',
          action: 'note',
          target: 'workspace',
          text,
        }),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
    },
  });
}

export function useBackgroundJobs() {
  return useQuery({
    queryKey: queryKeys.jobs,
    queryFn: () => requestJson<BackgroundJob[]>('/v1/jobs'),
  });
}

export function useStartBackgroundJob() {
  return useMutation({
    mutationFn: (label: string) =>
      requestJson<BackgroundJob>('/v1/jobs', {
        method: 'POST',
        body: JSON.stringify({ kind: 'sample_task', label, steps: 6 }),
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.jobs });
    },
  });
}

export function useCancelBackgroundJob() {
  return useMutation({
    mutationFn: (id: string) =>
      requestJson<BackgroundJob>(`/v1/jobs/${encodeURIComponent(id)}/cancel`, {
        method: 'POST',
      }),
    onSuccess: () => {
      void queryClient.invalidateQueries({ queryKey: queryKeys.jobs });
    },
  });
}

/**
 * Subscribes to `/v1/events` SSE stream and invalidates affected React Query
 * caches automatically when background jobs, AI models, or records change.
 */
export function useStudioEventStream(enabled: boolean): void {
  useEffect(() => {
    if (!enabled || STUDIO_API_BLOCKED || typeof EventSource === 'undefined') return;
    const source = new EventSource(apiUrl('/v1/events'));
    source.onmessage = (message) => {
      try {
        const event = JSON.parse(message.data) as StudioEvent;
        if (event.type === 'job_updated') {
          void queryClient.invalidateQueries({ queryKey: queryKeys.jobs });
        } else if (event.type === 'item_changed') {
          void queryClient.invalidateQueries({ queryKey: ['items'] });
        } else if (event.type === 'journal_added') {
          void queryClient.invalidateQueries({ queryKey: queryKeys.journal });
        } else if (event.type === 'model_updated') {
          void queryClient.invalidateQueries({ queryKey: queryKeys.models });
          void queryClient.invalidateQueries({ queryKey: queryKeys.engines });
        } else if (event.type === 'ai_run_completed') {
          void queryClient.invalidateQueries({ queryKey: queryKeys.aiRuns });
        }
      } catch {
        // Ignore malformed or keep-alive payloads.
      }
    };
    return () => source.close();
  }, [enabled]);
}
