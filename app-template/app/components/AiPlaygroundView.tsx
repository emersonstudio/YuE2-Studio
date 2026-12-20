import React, { useMemo, useState } from 'react';
import { Clock, Cpu, Send, Settings, Sparkles } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import {
  useAiRuns,
  useRunAiInference,
  useStudioSettings,
} from '../services/queryClient';
import type { ExecutionMode } from '../types';
import {
  FieldLabel,
  INPUT_CLASS,
  Notice,
  PrimaryButton,
  SecondaryButton,
  Skeleton,
} from './kit';
import type { ToastState } from './Toast';

interface AiPlaygroundViewProps {
  onNotify: (toast: ToastState) => void;
  onOpenSettings: () => void;
}

const CAPABILITIES = ['text_generation', 'embeddings', 'vision', 'speech_to_text'] as const;

export const AiPlaygroundView: React.FC<AiPlaygroundViewProps> = ({
  onNotify,
  onOpenSettings,
}) => {
  const { t } = useI18n();
  const settings = useStudioSettings();
  const runs = useAiRuns();
  const infer = useRunAiInference();

  const [capability, setCapability] = useState<string>('text_generation');
  const [modeOverride, setModeOverride] = useState<ExecutionMode | 'default'>('default');
  const [modelOverride, setModelOverride] = useState('');
  const [systemPrompt, setSystemPrompt] = useState('');
  const [prompt, setPrompt] = useState('');

  const configuredSelection = useMemo(
    () => settings.data?.provider_selections.find((sel) => sel.capability === capability),
    [settings.data, capability],
  );

  const effectiveMode: ExecutionMode =
    modeOverride === 'default' ? configuredSelection?.mode ?? 'local' : modeOverride;

  const handleRun = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!prompt.trim()) return;
    try {
      await infer.mutateAsync({
        capability,
        prompt: prompt.trim(),
        system_prompt: systemPrompt.trim() || undefined,
        mode_override: modeOverride === 'default' ? undefined : modeOverride,
        model_override: modelOverride.trim() || undefined,
      });
      setPrompt('');
      onNotify({ type: 'success', message: t('aiRunCompleted') });
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const modeLabel = (mode: ExecutionMode) =>
    mode === 'local'
      ? t('executionModeLocal')
      : mode === 'local_open_ai'
        ? t('executionModeLocalOpenAi')
        : t('executionModeOpenRouter');

  const history = runs.data ?? [];

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-6 py-6">
      <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
        <div>
          <h1 className="flex items-center gap-2 text-2xl font-extrabold tracking-tight text-zinc-900 dark:text-white">
            <Sparkles size={22} className="text-pink-500" />
            {t('aiTitle')}
          </h1>
          <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">{t('aiSubtitle')}</p>
        </div>
        <SecondaryButton onClick={onOpenSettings}>
          <Settings size={14} />
          {t('settings')}
        </SecondaryButton>
      </div>

      <form
        onSubmit={(e) => void handleRun(e)}
        className="mb-8 rounded-2xl border border-zinc-200 bg-zinc-50/70 p-5 dark:border-white/5 dark:bg-studio-panel"
      >
        <div className="mb-4 grid grid-cols-1 gap-4 md:grid-cols-3">
          <div>
            <FieldLabel htmlFor="ai-capability" label={t('aiCapabilityLabel')} />
            <select
              id="ai-capability"
              value={capability}
              onChange={(e) => setCapability(e.target.value)}
              className={INPUT_CLASS}
            >
              {CAPABILITIES.map((cap) => (
                <option key={cap} value={cap}>
                  {cap}
                </option>
              ))}
            </select>
          </div>

          <div>
            <FieldLabel htmlFor="ai-mode" label={t('aiExecutionModeLabel')} />
            <select
              id="ai-mode"
              value={modeOverride}
              onChange={(e) => setModeOverride(e.target.value as ExecutionMode | 'default')}
              className={INPUT_CLASS}
            >
              <option value="default">
                Default ({modeLabel(configuredSelection?.mode ?? 'local')})
              </option>
              <option value="local">{t('executionModeLocal')}</option>
              <option value="local_open_ai">{t('executionModeLocalOpenAi')}</option>
              <option value="open_router">{t('executionModeOpenRouter')}</option>
            </select>
          </div>

          <div>
            <FieldLabel htmlFor="ai-model-override" label={t('aiModelOverrideLabel')} />
            <input
              id="ai-model-override"
              value={modelOverride}
              onChange={(e) => setModelOverride(e.target.value)}
              placeholder={t('aiModelOverridePlaceholder')}
              className={INPUT_CLASS}
            />
          </div>
        </div>

        <div className="mb-4">
          <FieldLabel htmlFor="ai-system-prompt" label={t('aiSystemPromptLabel')} />
          <input
            id="ai-system-prompt"
            value={systemPrompt}
            onChange={(e) => setSystemPrompt(e.target.value)}
            placeholder={t('aiSystemPromptPlaceholder')}
            className={INPUT_CLASS}
          />
        </div>

        <div className="mb-4">
          <FieldLabel htmlFor="ai-prompt" label={t('aiPromptLabel')} />
          <textarea
            id="ai-prompt"
            rows={4}
            required
            value={prompt}
            onChange={(e) => setPrompt(e.target.value)}
            placeholder={t('aiPromptPlaceholder')}
            className={INPUT_CLASS}
          />
        </div>

        <div className="flex flex-wrap items-center justify-between gap-3">
          <span className="inline-flex items-center gap-1.5 rounded-full border border-zinc-200 bg-white px-3 py-1 text-xs font-medium text-zinc-600 dark:border-white/10 dark:bg-studio-card dark:text-zinc-300">
            <Cpu size={13} className="text-pink-500" />
            {modeLabel(effectiveMode)}
          </span>
          <PrimaryButton type="submit" disabled={infer.isPending || !prompt.trim()}>
            <Send size={15} />
            {infer.isPending ? t('aiRunning') : t('aiRunAction')}
          </PrimaryButton>
        </div>
      </form>

      <div className="mb-4">
        <Notice tone="info" text={t('aiOpenSettingsHint')} role={null} />
      </div>

      <section className="space-y-3">
        <h2 className="text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
          {t('aiHistoryTitle')}
        </h2>

        {runs.isLoading ? (
          <>
            <Skeleton className="h-24 w-full rounded-xl" />
            <Skeleton className="h-24 w-full rounded-xl" />
          </>
        ) : history.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-zinc-300 px-6 py-10 text-center text-sm text-zinc-500 dark:border-white/10 dark:text-zinc-400">
            {t('aiHistoryEmpty')}
          </div>
        ) : (
          history.map((run) => (
            <article
              key={run.id}
              className="rounded-2xl border border-zinc-200 bg-white p-4 dark:border-studio-border dark:bg-studio-card"
            >
              <div className="mb-2 flex flex-wrap items-center justify-between gap-2 text-xs">
                <div className="flex flex-wrap items-center gap-2">
                  <span className="rounded-md bg-pink-500/15 px-2 py-0.5 font-mono text-[11px] font-semibold text-pink-600 dark:text-pink-400">
                    {run.capability}
                  </span>
                  <span className="rounded-md bg-zinc-100 px-2 py-0.5 font-mono text-[11px] text-zinc-700 dark:bg-white/10 dark:text-zinc-300">
                    {run.engine_id} · {run.model_id}
                  </span>
                </div>
                <span className="inline-flex items-center gap-1 font-mono text-[11px] tabular-nums text-zinc-400">
                  <Clock size={12} />
                  {run.latency_ms} ms
                </span>
              </div>
              <p className="mb-2 text-xs font-semibold text-zinc-700 dark:text-zinc-200">
                {run.prompt}
              </p>
              <pre className="whitespace-pre-wrap rounded-xl bg-zinc-50 p-3 font-sans text-xs leading-relaxed text-zinc-700 dark:bg-studio-panel dark:text-zinc-200">
                {run.response}
              </pre>
            </article>
          ))
        )}
      </section>
    </div>
  );
};
