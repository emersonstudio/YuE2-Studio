import React, { useEffect, useState } from 'react';
import { Settings } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useTheme } from '../context/ThemeContext';
import { LANGUAGE_NAMES, type Language } from '../i18n/translations';
import {
  useSaveStudioSettings,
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
  const health = useStudioHealth();

  const [tab, setTab] = useState<SettingsTab>('general');
  const [draft, setDraft] = useState<StudioSettings>({
    display_name: 'Local Studio',
    language,
    theme,
    telemetry_enabled: false,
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
      maxWidthClass="max-w-xl"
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
          <div className="space-y-4">
            <Notice tone="info" text={t('providersNotice')} role={null} />
            <div className="space-y-2.5">
              {draft.provider_selections.map((selection) => (
                <div
                  key={selection.capability}
                  className="flex flex-wrap items-center justify-between gap-3 rounded-xl border border-zinc-200 bg-zinc-50/70 px-3.5 py-3 dark:border-white/10 dark:bg-studio-card"
                >
                  <div>
                    <div className="font-mono text-xs font-semibold text-zinc-900 dark:text-white">
                      {selection.capability}
                    </div>
                    <div className="text-xs text-zinc-500 dark:text-zinc-400">
                      {selection.mode === 'local'
                        ? selection.local_engine ?? 'native-worker'
                        : selection.remote_provider ?? 'open_router'}
                    </div>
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
                    <option value="remote">{t('executionModeRemote')}</option>
                  </select>
                </div>
              ))}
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
