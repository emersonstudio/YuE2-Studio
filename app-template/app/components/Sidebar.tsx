import React from 'react';
import {
  ChevronLeft,
  ChevronRight,
  Cpu,
  LayoutGrid,
  Moon,
  ScrollText,
  Settings,
  Sparkles,
  Sun,
} from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useTheme } from '../context/ThemeContext';
import {
  useAiModels,
  useLocalRuntimeStatus,
  useStudioHealth,
  useStudioSettings,
} from '../services/queryClient';
import type { ViewId } from '../types';
import { ResourceMonitor } from './ResourceMonitor';

interface SidebarProps {
  currentView: ViewId;
  onNavigate: (view: ViewId) => void;
  onOpenSettings: () => void;
  isOpen: boolean;
  onToggle: () => void;
  journalCount?: number;
}

const StatusLine: React.FC<{ active: boolean; pending?: boolean; label: string }> = ({
  active,
  pending,
  label,
}) => (
  <div className="flex min-w-0 items-center gap-1.5 text-zinc-500 dark:text-zinc-400" title={label}>
    <span
      className={`h-1.5 w-1.5 shrink-0 rounded-full ${
        active
          ? 'bg-emerald-500'
          : pending
            ? 'animate-pulse bg-amber-400'
            : 'bg-zinc-400 dark:bg-zinc-600'
      }`}
    />
    <span className="truncate">{label}</span>
  </div>
);

const ServiceWidget: React.FC<{ isOpen: boolean }> = ({ isOpen }) => {
  const { t } = useI18n();
  const health = useStudioHealth();
  const local = useLocalRuntimeStatus();
  const ready = health.data?.status === 'ok';
  const dbReady = health.data?.db_ready === true;
  const localRunning = local.data?.running === true && local.data?.ready === true;
  const localAvailable =
    Boolean(local.data?.binary_path) && (local.data?.discovered_models.length ?? 0) > 0;
  const localLabel = localRunning
    ? t('localModelRunningBadge', { model: local.data?.active_model_name ?? 'GGUF' })
    : localAvailable
      ? t('localModelReadyBadge')
      : t('localModelStoppedBadge');
  const unreachable = health.isError;

  if (!isOpen) {
    return (
      <div
        className="flex w-full justify-center py-2"
        title={unreachable ? t('serviceUnavailable') : `${t('serviceReady')} · ${localLabel}`}
      >
        <span
          className={`h-2 w-2 rounded-full ${
            ready && dbReady
              ? 'bg-emerald-500'
              : unreachable
                ? 'bg-rose-500'
                : 'animate-pulse bg-amber-400'
          }`}
        />
      </div>
    );
  }

  if (unreachable) {
    return (
      <div className="space-y-1.5 rounded-xl border border-rose-500/30 bg-rose-500/10 px-3 py-2 text-[10px]">
        <StatusLine active={false} label={t('serviceUnavailable')} />
      </div>
    );
  }

  return (
    <div className="space-y-1.5 rounded-xl border border-zinc-200/70 bg-zinc-50/80 px-3 py-2 text-[10px] dark:border-white/5 dark:bg-zinc-900/50">
      <StatusLine
        active={ready}
        pending={!ready && !unreachable}
        label={ready ? t('serviceReady') : t('serviceConnecting')}
      />
      <StatusLine
        active={dbReady}
        pending={!ready && !unreachable}
        label={dbReady ? t('databaseReady') : t('databaseOffline')}
      />
      <StatusLine active={localRunning || localAvailable} label={localLabel} />
    </div>
  );
};

interface NavItemProps {
  icon: React.ReactNode;
  label: string;
  active: boolean;
  onClick: () => void;
  isExpanded: boolean;
  badge?: number;
}

const NavItem: React.FC<NavItemProps> = ({ icon, label, active, onClick, isExpanded, badge }) => (
  <button
    type="button"
    onClick={onClick}
    aria-current={active ? 'page' : undefined}
    className={`group relative flex w-full shrink-0 items-center gap-3 overflow-hidden rounded-xl transition-all duration-200 ${
      isExpanded ? 'justify-start px-3 py-2' : 'aspect-square justify-center'
    } ${
      active
        ? 'bg-zinc-100 text-black dark:bg-white/10 dark:text-white'
        : 'text-zinc-500 hover:bg-zinc-100 hover:text-black dark:text-zinc-400 dark:hover:bg-white/5 dark:hover:text-white'
    }`}
    title={label}
  >
    {active && (
      <span className="absolute left-0 top-1/2 h-7 w-1 -translate-y-1/2 rounded-r-full bg-pink-500" />
    )}
    <span className="relative shrink-0">{icon}</span>
    {isExpanded && <span className="min-w-0 flex-1 truncate text-left text-sm font-medium">{label}</span>}
    {Boolean(badge) && isExpanded && (
      <span className="shrink-0 rounded-full bg-pink-600/15 px-1.5 py-0.5 text-[10px] font-bold tabular-nums text-pink-600 dark:text-pink-400">
        {badge! > 99 ? '99+' : badge}
      </span>
    )}
  </button>
);

export const Sidebar: React.FC<SidebarProps> = ({
  currentView,
  onNavigate,
  onOpenSettings,
  isOpen,
  onToggle,
  journalCount,
}) => {
  const { t } = useI18n();
  const { theme, toggleTheme } = useTheme();
  const health = useStudioHealth();
  const settings = useStudioSettings();
  const models = useAiModels();
  const displayName = settings.data?.display_name || 'Local Studio';
  const installedModelsCount = (models.data ?? []).filter(
    (m) => m.install_state === 'installed',
  ).length;

  return (
    <>
      {isOpen && (
        <div
          className="fixed inset-0 z-40 bg-black/60 backdrop-blur-xs md:hidden"
          onClick={onToggle}
        />
      )}

      <aside
        className={`fixed inset-y-0 left-0 z-50 flex h-full min-h-0 shrink-0 flex-col overflow-hidden border-r border-zinc-200 bg-white py-4 transition-[width,transform] duration-300 dark:border-white/5 dark:bg-studio-sidebar md:relative md:inset-auto ${
          isOpen
            ? 'w-[min(20rem,calc(var(--vw)*100-2.5rem))] md:w-[220px]'
            : 'w-[72px] max-md:-translate-x-full'
        }`}
      >
        <div className="mb-6 flex min-w-0 items-center justify-between gap-2 px-3">
          <div className="flex min-w-0 items-center gap-3">
            <button
              type="button"
              onClick={() => onNavigate('ai')}
              className="flex h-9 w-9 shrink-0 items-center justify-center rounded-[11px] bg-linear-to-br from-orange-500 to-pink-600 shadow-xs transition-transform hover:scale-105"
              title={t('appName')}
            >
              <span className="h-3.5 w-3.5 rounded-[4px] bg-studio-panel" />
            </button>
            {isOpen && (
              <span className="flex min-w-0 flex-col">
                <span className="truncate text-[13px] font-bold leading-[1.15] text-zinc-900 dark:text-white">
                  {t('appName')}
                </span>
                <span className="flex flex-wrap gap-x-1.5 text-[10px] font-medium leading-4 text-zinc-500 dark:text-zinc-400">
                  <span className="tabular-nums">v{__APP_VERSION__}</span>
                  {health.data?.portable && <span>{t('portableEdition')}</span>}
                </span>
              </span>
            )}
          </div>
          <button
            type="button"
            onClick={onToggle}
            className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg text-zinc-500 transition-colors hover:bg-zinc-100 hover:text-black dark:text-zinc-400 dark:hover:bg-white/10 dark:hover:text-white"
            title={isOpen ? t('collapseSidebar') : t('expandSidebar')}
            aria-label={isOpen ? t('collapseSidebar') : t('expandSidebar')}
          >
            {isOpen ? <ChevronLeft size={16} /> : <ChevronRight size={16} />}
          </button>
        </div>

        <nav className="flex min-h-0 w-full flex-1 flex-col gap-1.5 overflow-y-auto px-3">
          <NavItem
            icon={<Sparkles size={19} />}
            label={t('navAi')}
            active={currentView === 'ai'}
            onClick={() => onNavigate('ai')}
            isExpanded={isOpen}
          />
          <NavItem
            icon={<LayoutGrid size={19} />}
            label={t('navWorkspace')}
            active={currentView === 'workspace'}
            onClick={() => onNavigate('workspace')}
            isExpanded={isOpen}
          />
          <NavItem
            icon={<Cpu size={19} />}
            label={t('navModels')}
            active={currentView === 'models'}
            onClick={() => onNavigate('models')}
            isExpanded={isOpen}
            badge={installedModelsCount || undefined}
          />
          <NavItem
            icon={<ScrollText size={19} />}
            label={t('navJournal')}
            active={currentView === 'journal'}
            onClick={() => onNavigate('journal')}
            isExpanded={isOpen}
            badge={journalCount}
          />

          <div className="mt-auto flex flex-col gap-2 pt-4">
            <ResourceMonitor isOpen={isOpen} />
            <ServiceWidget isOpen={isOpen} />

            <button
              type="button"
              onClick={toggleTheme}
              className={`flex w-full items-center gap-3 rounded-xl text-zinc-500 transition-all duration-200 hover:bg-zinc-100 hover:text-black dark:text-zinc-400 dark:hover:bg-white/5 dark:hover:text-white ${
                isOpen ? 'justify-start px-3 py-2' : 'aspect-square justify-center'
              }`}
              title={theme === 'dark' ? t('lightMode') : t('darkMode')}
              aria-label={theme === 'dark' ? t('lightMode') : t('darkMode')}
            >
              <span className="shrink-0">{theme === 'dark' ? <Sun size={19} /> : <Moon size={19} />}</span>
              {isOpen && (
                <span className="truncate text-sm font-medium">
                  {theme === 'dark' ? t('lightMode') : t('darkMode')}
                </span>
              )}
            </button>

            <button
              type="button"
              onClick={onOpenSettings}
              className={`flex w-full items-center gap-3 rounded-xl text-zinc-500 transition-all duration-200 hover:bg-zinc-100 hover:text-black dark:text-zinc-400 dark:hover:bg-white/5 dark:hover:text-white ${
                isOpen ? 'justify-start px-3 py-2' : 'aspect-square justify-center'
              }`}
              title={`${displayName} · ${t('settings')}`}
              aria-label={t('settings')}
            >
              <span className="flex h-6 w-6 shrink-0 items-center justify-center rounded-full border border-white/20 bg-linear-to-br from-orange-500 to-pink-600 text-xs font-bold text-white">
                {displayName.charAt(0).toUpperCase()}
              </span>
              {isOpen && (
                <span className="min-w-0 flex-1 truncate text-left text-sm font-medium">
                  {displayName}
                </span>
              )}
              {isOpen && <Settings size={15} className="shrink-0 opacity-60" />}
            </button>
          </div>
        </nav>
      </aside>
    </>
  );
};
