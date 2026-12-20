import React, { useState } from 'react';
import {
  CheckCircle2,
  Cpu,
  Download,
  HardDrive,
  Play,
  RefreshCw,
  Square,
  Terminal,
  Trash2,
} from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import {
  useAiEngines,
  useAiHardware,
  useAiModels,
  useCancelAiModelInstall,
  useInstallAiModel,
  useLocalRuntimeStatus,
  useStartLocalRuntime,
  useStopLocalRuntime,
  useStudioHealth,
  useUninstallAiModel,
} from '../services/queryClient';
import {
  CancelWorkButton,
  FieldLabel,
  INPUT_CLASS,
  PrimaryButton,
  SecondaryButton,
  Skeleton,
} from './kit';
import type { ToastState } from './Toast';

interface ModelsViewProps {
  onNotify: (toast: ToastState) => void;
}

export const ModelsView: React.FC<ModelsViewProps> = ({ onNotify }) => {
  const { t } = useI18n();
  const hardware = useAiHardware();
  const localRuntime = useLocalRuntimeStatus();
  const startLocal = useStartLocalRuntime();
  const stopLocal = useStopLocalRuntime();
  const engines = useAiEngines();
  const models = useAiModels();
  const health = useStudioHealth();
  const installModel = useInstallAiModel();
  const cancelInstall = useCancelAiModelInstall();
  const uninstallModel = useUninstallAiModel();

  const [selectedGguf, setSelectedGguf] = useState('');
  const [contextSize, setContextSize] = useState(4096);

  const discovered = localRuntime.data?.discovered_models ?? [];
  const effectiveGguf = selectedGguf || discovered[0]?.path || '';

  const handleStartLocal = async () => {
    try {
      await startLocal.mutateAsync({
        model_path: effectiveGguf || undefined,
        context_size: contextSize,
      });
      onNotify({ type: 'success', message: t('localRuntimeStarted') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleStopLocal = async () => {
    try {
      await stopLocal.mutateAsync();
      onNotify({ type: 'info', message: t('localRuntimeStoppedMsg') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleInstall = async (modelId: string) => {
    try {
      await installModel.mutateAsync(modelId);
      onNotify({ type: 'info', message: t('modelInstallStarted') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleCancel = async (modelId: string) => {
    try {
      await cancelInstall.mutateAsync(modelId);
      onNotify({ type: 'info', message: t('modelInstallCancelled') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleRemove = async (modelId: string) => {
    try {
      await uninstallModel.mutateAsync(modelId);
      onNotify({ type: 'info', message: t('modelRemoved') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const runtimeRunning = localRuntime.data?.running === true;

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-6 py-6">
      <div className="mb-6">
        <h1 className="flex items-center gap-2 text-2xl font-extrabold tracking-tight text-zinc-900 dark:text-white">
          <Cpu size={22} className="text-pink-500" />
          {t('modelsTitle')}
        </h1>
        <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">{t('modelsSubtitle')}</p>
      </div>

      {/* Managed Local Model Runtime (llama.cpp GGUF sidecar) */}
      <section className="mb-8 rounded-2xl border border-pink-500/30 bg-zinc-50/70 p-5 dark:bg-studio-panel">
        <div className="mb-4 flex flex-wrap items-center justify-between gap-2">
          <div>
            <h2 className="text-sm font-bold text-zinc-900 dark:text-white">
              {t('localRuntimeTitle')}
            </h2>
            <p className="mt-0.5 font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
              {localRuntime.data?.binary_path
                ? `${t('localRuntimeBinaryFound')}: ${localRuntime.data.binary_path}`
                : t('localRuntimeBinaryMissing')}
            </p>
          </div>
          <span
            className={`rounded-full px-2.5 py-0.5 text-[11px] font-semibold ${
              runtimeRunning
                ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                : 'bg-zinc-200 text-zinc-600 dark:bg-white/10 dark:text-zinc-300'
            }`}
          >
            {runtimeRunning
              ? `${t('localRuntimeRunning')}${localRuntime.data?.active_model_name ? ` · ${localRuntime.data.active_model_name}` : ''}`
              : t('localRuntimeStopped')}
          </span>
        </div>

        <div className="grid grid-cols-1 gap-3 md:grid-cols-3">
          <div className="md:col-span-2">
            <FieldLabel htmlFor="local-gguf-select" label={t('localRuntimeSelectGguf')} />
            <select
              id="local-gguf-select"
              value={effectiveGguf}
              onChange={(e) => setSelectedGguf(e.target.value)}
              disabled={discovered.length === 0}
              className={INPUT_CLASS}
            >
              {discovered.length === 0 ? (
                <option value="">{t('localRuntimeNoGguf')}</option>
              ) : (
                discovered.map((file) => (
                  <option key={file.path} value={file.path}>
                    {file.name} ({(file.size_bytes / 1_048_576).toFixed(1)} MB)
                  </option>
                ))
              )}
            </select>
          </div>

          <div>
            <FieldLabel htmlFor="local-ctx-select" label={t('localRuntimeContextLabel')} />
            <select
              id="local-ctx-select"
              value={contextSize}
              onChange={(e) => setContextSize(Number(e.target.value))}
              className={INPUT_CLASS}
            >
              <option value={2048}>2048</option>
              <option value={4096}>4096</option>
              <option value={8192}>8192</option>
              <option value={16384}>16384</option>
            </select>
          </div>
        </div>

        <div className="mt-4 flex flex-wrap items-center justify-between gap-3">
          <SecondaryButton onClick={() => void localRuntime.refetch()}>
            <RefreshCw size={13} />
            {t('localRuntimeRefresh')}
          </SecondaryButton>

          <div className="flex items-center gap-2">
            {runtimeRunning ? (
              <SecondaryButton
                onClick={() => void handleStopLocal()}
                disabled={stopLocal.isPending}
              >
                <Square size={13} />
                {t('localRuntimeStop')}
              </SecondaryButton>
            ) : (
              <PrimaryButton
                onClick={() => void handleStartLocal()}
                disabled={
                  startLocal.isPending ||
                  !localRuntime.data?.binary_path ||
                  discovered.length === 0
                }
              >
                <Play size={14} />
                {t('localRuntimeStart')}
              </PrimaryButton>
            )}
          </div>
        </div>

        {localRuntime.data && localRuntime.data.log_tail.length > 0 && (
          <details className="mt-4 rounded-xl border border-zinc-200 bg-white px-3 py-2 text-xs dark:border-white/10 dark:bg-studio-card">
            <summary className="flex items-center gap-1.5 font-semibold text-zinc-600 dark:text-zinc-300">
              <Terminal size={13} />
              {t('localRuntimeLogs')}
            </summary>
            <pre className="mt-2 max-h-40 overflow-y-auto whitespace-pre-wrap font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
              {localRuntime.data.log_tail.join('\n')}
            </pre>
          </details>
        )}
      </section>

      {/* Hardware detection card */}
      <section className="mb-8 rounded-2xl border border-zinc-200 bg-zinc-50/70 p-5 dark:border-white/5 dark:bg-studio-panel">
        <div className="mb-3 flex items-center justify-between gap-2">
          <h2 className="text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
            {t('hardwareCardTitle')}
          </h2>
          {hardware.data && (
            <span className="rounded-full bg-pink-500/15 px-2.5 py-0.5 font-mono text-[11px] font-semibold uppercase text-pink-600 dark:text-pink-400">
              {hardware.data.recommended_backend} · {hardware.data.recommended_tier}
            </span>
          )}
        </div>

        {hardware.isLoading ? (
          <Skeleton className="h-16 w-full rounded-xl" />
        ) : hardware.data ? (
          <div className="grid grid-cols-1 gap-3 sm:grid-cols-2 lg:grid-cols-4">
            <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-white/5 dark:bg-studio-card">
              <div className="text-[11px] text-zinc-500 dark:text-zinc-400">
                {t('hardwareGpuLabel')}
              </div>
              <div className="mt-1 truncate text-xs font-semibold text-zinc-900 dark:text-white">
                {hardware.data.gpu_name ?? t('hardwareGpuNone')}
              </div>
              {hardware.data.vram_gb != null && (
                <div className="mt-0.5 font-mono text-[11px] tabular-nums text-zinc-400">
                  {hardware.data.vram_gb} GB VRAM
                </div>
              )}
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-white/5 dark:bg-studio-card">
              <div className="text-[11px] text-zinc-500 dark:text-zinc-400">
                {t('hardwareRamLabel')}
              </div>
              <div className="mt-1 font-mono text-sm font-bold tabular-nums text-zinc-900 dark:text-white">
                {hardware.data.total_ram_gb} GB
              </div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-white/5 dark:bg-studio-card">
              <div className="text-[11px] text-zinc-500 dark:text-zinc-400">
                {t('hardwareCpuLabel')}
              </div>
              <div className="mt-1 font-mono text-sm font-bold tabular-nums text-zinc-900 dark:text-white">
                {hardware.data.cpu_cores} ({hardware.data.arch})
              </div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-white p-3 dark:border-white/5 dark:bg-studio-card">
              <div className="flex items-center gap-1 text-[11px] text-zinc-500 dark:text-zinc-400">
                <HardDrive size={11} />
                {t('modelsDirLabel')}
              </div>
              <div
                className="mt-1 truncate font-mono text-[11px] text-zinc-700 dark:text-zinc-200"
                title={health.data?.models_dir}
              >
                {health.data?.models_dir ?? '—'}
              </div>
            </div>
          </div>
        ) : null}
      </section>

      {/* Registered Engine Adapters */}
      <section className="mb-8">
        <h2 className="mb-3 text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
          {t('enginesSectionTitle')}
        </h2>
        <div className="grid grid-cols-1 gap-3 md:grid-cols-2">
          {(engines.data ?? []).map((engine) => (
            <div
              key={engine.id}
              className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-studio-border dark:bg-studio-card"
            >
              <div className="flex items-start justify-between gap-2">
                <div className="min-w-0">
                  <h3 className="truncate text-sm font-bold text-zinc-900 dark:text-white">
                    {engine.display_name}
                  </h3>
                  <p className="mt-0.5 font-mono text-[11px] text-zinc-500 dark:text-zinc-400">
                    {engine.id} · {engine.runtime_kind}
                  </p>
                </div>
                <span
                  className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] font-semibold ${
                    engine.ready
                      ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                      : 'bg-amber-500/15 text-amber-700 dark:text-amber-300'
                  }`}
                >
                  {engine.ready ? t('engineReady') : t('engineNotInstalled')}
                </span>
              </div>
              <div className="mt-3 flex flex-wrap gap-1.5 text-[11px]">
                {engine.capabilities.map((cap) => (
                  <span
                    key={cap}
                    className="rounded-md bg-zinc-100 px-2 py-0.5 font-mono text-zinc-700 dark:bg-white/10 dark:text-zinc-300"
                  >
                    {cap}
                  </span>
                ))}
                {engine.supports_streaming && (
                  <span className="rounded-md bg-sky-500/10 px-2 py-0.5 text-sky-600 dark:text-sky-400">
                    {t('engineStreaming')}
                  </span>
                )}
                {engine.supports_cancellation && (
                  <span className="rounded-md bg-purple-500/10 px-2 py-0.5 text-purple-600 dark:text-purple-400">
                    {t('engineCancellable')}
                  </span>
                )}
              </div>
            </div>
          ))}
        </div>
      </section>

      {/* Local Model Catalog */}
      <section>
        <h2 className="mb-3 text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
          {t('catalogSectionTitle')}
        </h2>
        <div className="space-y-3">
          {models.isLoading ? (
            <>
              <Skeleton className="h-24 w-full rounded-xl" />
              <Skeleton className="h-24 w-full rounded-xl" />
            </>
          ) : (
            (models.data ?? []).map((model) => {
              const installing = model.install_state === 'installing';
              const installed = model.install_state === 'installed';
              return (
                <div
                  key={model.id}
                  className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-studio-border dark:bg-studio-card"
                >
                  <div className="flex flex-wrap items-center justify-between gap-3">
                    <div className="min-w-0 flex-1">
                      <div className="flex flex-wrap items-center gap-2">
                        <h3 className="text-sm font-bold text-zinc-900 dark:text-white">
                          {model.display_name}
                        </h3>
                        <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] uppercase text-zinc-600 dark:bg-white/10 dark:text-zinc-300">
                          {model.format}
                        </span>
                        <span className="rounded bg-pink-500/10 px-1.5 py-0.5 font-mono text-[10px] text-pink-600 dark:text-pink-400">
                          {model.capability}
                        </span>
                      </div>
                      <p className="mt-1 text-xs text-zinc-500 dark:text-zinc-400">
                        {model.description}
                      </p>
                      <p className="mt-1.5 font-mono text-[11px] tabular-nums text-zinc-400">
                        {model.filename} · {(model.size_mb / 1024).toFixed(2)} GB · min{' '}
                        {model.min_vram_gb} GB VRAM
                      </p>
                    </div>

                    <div className="flex items-center gap-2">
                      {installing ? (
                        <CancelWorkButton
                          label={t('modelCancelInstall')}
                          showLabel
                          onClick={() => void handleCancel(model.id)}
                        />
                      ) : installed ? (
                        <>
                          <span className="inline-flex items-center gap-1 rounded-full bg-emerald-500/15 px-2.5 py-1 text-xs font-semibold text-emerald-700 dark:text-emerald-300">
                            <CheckCircle2 size={14} />
                            {t('modelInstalled')}
                          </span>
                          <SecondaryButton
                            onClick={() => void handleRemove(model.id)}
                            disabled={uninstallModel.isPending}
                          >
                            <Trash2 size={13} />
                            {t('modelUninstall')}
                          </SecondaryButton>
                        </>
                      ) : (
                        <PrimaryButton
                          onClick={() => void handleInstall(model.id)}
                          disabled={installModel.isPending}
                        >
                          <Download size={14} />
                          {t('modelInstall')}
                        </PrimaryButton>
                      )}
                    </div>
                  </div>

                  {installing && (
                    <div className="mt-3">
                      <div className="mb-1 flex justify-between text-[11px] text-zinc-500 dark:text-zinc-400">
                        <span>{t('modelInstalling')}</span>
                        <span className="tabular-nums">{model.progress}%</span>
                      </div>
                      <div className="h-1.5 overflow-hidden rounded-full bg-zinc-200 dark:bg-white/10">
                        <div
                          className="h-full rounded-full bg-linear-to-r from-orange-500 to-pink-600 transition-[width] duration-300"
                          style={{ width: `${model.progress}%` }}
                        />
                      </div>
                    </div>
                  )}
                </div>
              );
            })
          )}
        </div>
      </section>
    </div>
  );
};
