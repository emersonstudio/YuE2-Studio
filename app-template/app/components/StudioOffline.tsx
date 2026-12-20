import React, { useEffect, useState } from 'react';
import { PlugZap, RefreshCw } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { invokeDesktopCommand, isDesktopShell } from '../services/externalLinks';
import { queryClient, queryKeys } from '../services/queryClient';

export const StudioOffline: React.FC = () => {
  const { t } = useI18n();
  const [seconds, setSeconds] = useState(0);
  const [checking, setChecking] = useState(false);
  const [errorText, setErrorText] = useState<string | null>(null);
  const desktop = isDesktopShell();

  useEffect(() => {
    const started = Date.now();
    const timer = window.setInterval(() => {
      setSeconds(Math.round((Date.now() - started) / 1000));
    }, 1000);
    return () => window.clearInterval(timer);
  }, []);

  const handleRetry = async () => {
    setChecking(true);
    setErrorText(null);
    try {
      if (desktop) {
        await invokeDesktopCommand('restart_service');
      }
      await queryClient.refetchQueries({ queryKey: queryKeys.health });
    } catch (err) {
      setErrorText(err instanceof Error ? err.message : String(err));
    } finally {
      setChecking(false);
    }
  };

  return (
    <div className="flex h-full w-full items-center justify-center bg-white px-5 py-10 dark:bg-studio">
      <div className="w-full max-w-md text-center">
        <div className="mx-auto flex h-12 w-12 items-center justify-center rounded-full bg-rose-500/10 text-rose-500">
          <PlugZap size={22} />
        </div>
        <h2 className="mt-4 text-2xl font-extrabold tracking-tight text-zinc-900 dark:text-white">
          {t('offlineTitle')}
        </h2>
        <p className="mt-3 text-sm leading-6 text-zinc-500 dark:text-zinc-400">
          {t('offlineBody')}
        </p>
        <p className="mt-2 text-xs tabular-nums text-zinc-400">
          {t('offlineRetrying')} · {t('offlineElapsed', { seconds })}
        </p>
        <button
          type="button"
          disabled={checking}
          onClick={() => void handleRetry()}
          className="mt-5 inline-flex items-center gap-2 rounded-xl border border-zinc-300 px-4 py-2.5 text-sm font-semibold text-zinc-700 transition-colors hover:border-pink-400 hover:text-pink-600 dark:border-white/15 dark:text-zinc-200"
        >
          <RefreshCw size={15} className={checking ? 'animate-spin' : undefined} />
          {desktop ? t('offlineRestartDesktop') : t('offlineRetry')}
        </button>
        {errorText && (
          <p className="mt-3 rounded-lg border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-left text-xs text-rose-400">
            {errorText}
          </p>
        )}
      </div>
    </div>
  );
};
