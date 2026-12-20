import React, { useEffect, useState } from 'react';
import { KeyRound, Settings } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useTheme } from '../context/ThemeContext';
import { LANGUAGE_NAMES, type Language } from '../i18n/translations';
import {
  useAiCredentials,
  useSaveStudioSettings,
  useSetOpenRouterKey,
  useStudioHealth,
  useStudioSettings,
} from '../services/queryClient';
import type { ExecutionMode, StudioSettings } from '../types';
import {
  Dialog,
  FieldLabel,
  INPUT_CLASS,
  Notice,
  PrimaryButton,
  SecondaryButton,
  Switch,
  Tabs,
} from './kit';
import type { ToastState } from './Toast';

type SettingsTab = 'general' | 'providers' | 'runtime';

interface SettingsModalProps {
  onClose: () => void;
  onNotify: (toast: ToastState) => void;
}

export const SettingsModal: React.FC<SettingsModalProps> = ({ onClose, onNotify }) => {
  const { t, language, setLanguage } = useI18n();
  const { theme, setTheme } = useTheme();
  const settingsQuery = useStudioSettings();
  const saveSettings = useSaveStudioSettings();
  const credentials = useAiCredentials();
  const setOpenRouterKey = useSetOpenRouterKey();
  const health = useStudioHealth();

  const [tab, setTab] = useState<SettingsTab>('general');
  const [openRouterKeyDraft, setOpenRouterKeyDraft] = useState('');
  const [draft, setDraft] = useState<StudioSettings>({
    display_name: 'Local Studio',
    language,
    theme,
    telemetry_enabled: false,
    local_runtime_binary: null,
    local_model_path: null,
    local_context_size: 4096,
    local_openai_base_url: 'http://127.0.0.1:8080/v1',
    provider_selections: [],
  });

  useEffect(() => {
    if (settingsQuery.data) {
      setDraft(settingsQuery.data);
    }
  }, [settingsQuery.data]);

  const handleProviderModeChange = (capability: string, mode: ExecutionMode) => {
    setDraft((prev) => ({
      ...prev,
      provider_selections: prev.provider_selections.map((sel) =>
        sel.capability === capability ? { ...sel, mode } : sel,
      ),
    }));
  };

  const handleProviderModelChange = (capability: string, mode: ExecutionMode, model: string) => {
    const clean = model.trim() || null;
    setDraft((prev) => ({
      ...prev,
      provider_selections: prev.provider_selections.map((sel) => {
        if (sel.capability !== capability) return sel;
        if (mode === 'open_router') return { ...sel, openrouter_model: clean };
        return { ...sel, local_model: clean };
      }),
    }));
  };

  const handleSaveKey = async (apiKey: string | null) => {
    try {
      await setOpenRouterKey.mutateAsync(apiKey);
      setOpenRouterKeyDraft('');
      onNotify({ type: 'success', message: apiKey ? t('keySaved') : t('keyCleared') });
    } catch (err) {
      onNotify({ type: 'error', message: err instanceof Error ? err.message : String(err) });
    }
  };

  const handleSave = async () => {
    try {
      const saved = await saveSettings.mutateAsync(draft);
      if (saved.language === 'en' || saved.language === 'pt') {
        setLanguage(saved.language);
      }
      if (saved.theme === 'light' || saved.theme === 'dark') {
        setTheme(saved.theme);
      }
      onNotify({ type: 'success', message: t('settingsSaved') });
      onClose();
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const orCred = credentials.data?.openrouter;
  const keyStatusLabel =
    orCred?.source === 'environment'
      ? t('keySourceEnv')
      : orCred?.source === 'local_store'
        ? t('keySourceLocal')
        : t('keyNotSet');

  return (
    <Dialog
      title={
        <>
          <Settings size={17} className="text-pink-500" />
          {t('settingsTitle')}
        </>
      }
      closeLabel={t('close')}
      onClose={onClose}
      maxWidthClass="max-w-2xl"
    >
      <div className="flex-1 overflow-y-auto px-5 py-4">
        <Tabs
          label="Settings sections"
          value={tab}
          onChange={setTab}
          className="mb-5"
          options={[
            { value: 'general', label: t('settingsGeneralTab') },
            { value: 'providers', label: t('settingsProvidersTab') },
            { value: 'runtime', label: t('settingsRuntimeTab') },
          ]}
        />

        {tab === 'general' && (
          <div className="space-y-4">
            <div>
              <FieldLabel
                htmlFor="settings-display-name"
                label={t('displayNameLabel')}
                hint={t('displayNameHint')}
              />
              <input
                id="settings-display-name"
                value={draft.display_name}
                onChange={(e) => setDraft({ ...draft, display_name: e.target.value })}
                className={INPUT_CLASS}
              />
            </div>

            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <div>
                <FieldLabel htmlFor="settings-language" label={t('languageLabel')} />
                <select
                  id="settings-language"
                  value={draft.language}
                  onChange={(e) => setDraft({ ...draft, language: e.target.value as Language })}
                  className={INPUT_CLASS}
                >
                  {Object.entries(LANGUAGE_NAMES).map(([code, label]) => (
                    <option key={code} value={code}>
                      {label}
                    </option>
                  ))}
                </select>
              </div>

              <div>
                <FieldLabel htmlFor="settings-theme" label={t('themeLabel')} />
                <select
                  id="settings-theme"
                  value={draft.theme}
                  onChange={(e) =>
                    setDraft({ ...draft, theme: e.target.value as 'light' | 'dark' })
                  }
                  className={INPUT_CLASS}
                >
                  <option value="dark">{t('darkMode')}</option>
                  <option value="light">{t('lightMode')}</option>
                </select>
              </div>
            </div>

            <Switch
              checked={draft.telemetry_enabled}
              onChange={(checked) => setDraft({ ...draft, telemetry_enabled: checked })}
              label={t('telemetryLabel')}
              hint={t('telemetryHint')}
            />
          </div>
        )}

        {tab === 'providers' && (
          <div className="space-y-5">
            <Notice tone="info" text={t('providersNotice')} role={null} />

            {/* Managed local llama.cpp settings */}
            <div className="grid grid-cols-1 gap-4 sm:grid-cols-2">
              <div>
                <FieldLabel
                  htmlFor="settings-local-bin"
                  label={t('localBinarySettingLabel')}
                />
                <input
                  id="settings-local-bin"
                  value={draft.local_runtime_binary ?? ''}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      local_runtime_binary: e.target.value.trim() || null,
                    })
                  }
                  placeholder="llama-server"
                  className={`${INPUT_CLASS} font-mono text-xs`}
                />
              </div>

              <div>
                <FieldLabel
                  htmlFor="settings-local-ctx"
                  label={t('localContextSettingLabel')}
                />
                <input
                  id="settings-local-ctx"
                  type="number"
                  min={512}
                  max={131072}
                  step={512}
                  value={draft.local_context_size}
                  onChange={(e) =>
                    setDraft({
                      ...draft,
                      local_context_size: Number(e.target.value) || 4096,
                    })
                  }
                  className={`${INPUT_CLASS} font-mono text-xs`}
                />
              </div>
            </div>

            <div>
              <FieldLabel
                htmlFor="settings-local-model-path"
                label={t('localModelSettingLabel')}
              />
              <input
                id="settings-local-model-path"
                value={draft.local_model_path ?? ''}
                onChange={(e) =>
                  setDraft({
                    ...draft,
                    local_model_path: e.target.value.trim() || null,
                  })
                }
                placeholder="/path/to/model.gguf"
                className={`${INPUT_CLASS} font-mono text-xs`}
              />
            </div>

            {/* External local OpenAI-compatible runtime URL */}
            <div>
              <FieldLabel
                htmlFor="settings-local-openai-url"
                label={t('localOpenAiUrlLabel')}
                hint={t('localOpenAiUrlHint')}
              />
              <input
                id="settings-local-openai-url"
                value={draft.local_openai_base_url}
                onChange={(e) => setDraft({ ...draft, local_openai_base_url: e.target.value })}
                className={INPUT_CLASS}
              />
            </div>

            {/* Server-side OpenRouter API key */}
            <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card">
              <div className="mb-2 flex items-center justify-between gap-2">
                <span className="flex items-center gap-1.5 text-xs font-semibold text-zinc-800 dark:text-zinc-100">
                  <KeyRound size={14} className="text-pink-500" />
                  {t('openRouterKeyLabel')}
                </span>
                <span
                  className={`rounded-full px-2 py-0.5 text-[10px] font-semibold ${
                    orCred?.configured
                      ? 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300'
                      : 'bg-zinc-200 text-zinc-600 dark:bg-white/10 dark:text-zinc-400'
                  }`}
                >
                  {keyStatusLabel}
                </span>
              </div>
              <div className="flex gap-2">
                <input
                  type="password"
                  value={openRouterKeyDraft}
                  disabled={orCred?.source === 'environment'}
                  onChange={(e) => setOpenRouterKeyDraft(e.target.value)}
                  placeholder={t('openRouterKeyPlaceholder')}
                  className={INPUT_CLASS}
                />
                <SecondaryButton
                  disabled={
                    setOpenRouterKey.isPending ||
                    orCred?.source === 'environment' ||
                    !openRouterKeyDraft.trim()
                  }
                  onClick={() => void handleSaveKey(openRouterKeyDraft.trim())}
                >
                  {t('saveKeyAction')}
                </SecondaryButton>
                {orCred?.source === 'local_store' && (
                  <SecondaryButton
                    disabled={setOpenRouterKey.isPending}
                    onClick={() => void handleSaveKey(null)}
                  >
                    {t('clearKeyAction')}
                  </SecondaryButton>
                )}
              </div>
            </div>

            {/* Capability-level routing */}
            <div className="space-y-2.5">
              {draft.provider_selections.map((selection) => {
                const activeModelValue =
                  selection.mode === 'open_router'
                    ? selection.openrouter_model ?? ''
                    : selection.local_model ?? '';
                return (
                  <div
                    key={selection.capability}
                    className="space-y-2 rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card"
                  >
                    <div className="flex flex-wrap items-center justify-between gap-2">
                      <div className="font-mono text-xs font-semibold text-zinc-900 dark:text-white">
                        {selection.capability}
                      </div>
                      <select
                        aria-label={selection.capability}
                        value={selection.mode}
                        onChange={(e) =>
                          handleProviderModeChange(
                            selection.capability,
                            e.target.value as ExecutionMode,
                          )
                        }
                        className="rounded-lg border border-zinc-200 bg-white px-2.5 py-1.5 text-xs font-medium text-zinc-800 dark:border-white/10 dark:bg-zinc-900 dark:text-zinc-100"
                      >
                        <option value="local">{t('executionModeLocal')}</option>
                        <option value="local_open_ai">{t('executionModeLocalOpenAi')}</option>
                        <option value="open_router">{t('executionModeOpenRouter')}</option>
                      </select>
                    </div>
                    <input
                      value={activeModelValue}
                      onChange={(e) =>
                        handleProviderModelChange(
                          selection.capability,
                          selection.mode,
                          e.target.value,
                        )
                      }
                      placeholder={t('capabilityModelPlaceholder')}
                      className={`${INPUT_CLASS} text-xs font-mono`}
                    />
                  </div>
                );
              })}
            </div>
          </div>
        )}

        {tab === 'runtime' && (
          <div className="space-y-3 text-xs">
            <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card">
              <div className="text-zinc-500 dark:text-zinc-400">{t('runtimeDataDir')}</div>
              <div className="mt-1 break-all font-mono text-zinc-900 dark:text-white">
                {health.data?.data_dir ?? '—'}
              </div>
            </div>
            <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card">
              <div className="text-zinc-500 dark:text-zinc-400">{t('modelsDirLabel')}</div>
              <div className="mt-1 break-all font-mono text-zinc-900 dark:text-white">
                {health.data?.models_dir ?? '—'}
              </div>
            </div>
            <div className="grid grid-cols-2 gap-3">
              <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card">
                <div className="text-zinc-500 dark:text-zinc-400">{t('runtimeVersion')}</div>
                <div className="mt-1 font-mono tabular-nums text-zinc-900 dark:text-white">
                  {health.data?.version ?? __APP_VERSION__}
                </div>
              </div>
              <div className="rounded-xl border border-zinc-200 bg-zinc-50/70 p-3.5 dark:border-white/10 dark:bg-studio-card">
                <div className="text-zinc-500 dark:text-zinc-400">{t('runtimeMode')}</div>
                <div className="mt-1 font-mono text-zinc-900 dark:text-white">
                  {health.data?.runtime ?? 'native'}
                </div>
              </div>
            </div>
          </div>
        )}
      </div>

      <div className="flex justify-end gap-2 border-t border-zinc-200 px-5 py-3.5 dark:border-white/10">
        <SecondaryButton onClick={onClose}>{t('cancel')}</SecondaryButton>
        <PrimaryButton onClick={() => void handleSave()} disabled={saveSettings.isPending}>
          {t('save')}
        </PrimaryButton>
      </div>
    </Dialog>
  );
};
