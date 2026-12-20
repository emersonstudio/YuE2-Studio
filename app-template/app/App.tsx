import React, { useState } from 'react';
import { QueryClientProvider } from '@tanstack/react-query';
import { Menu } from 'lucide-react';
import { I18nProvider, useI18n } from './context/I18nContext';
import { ResponsiveProvider, useResponsive } from './context/ResponsiveContext';
import { ThemeProvider } from './context/ThemeContext';
import { AiPlaygroundView } from './components/AiPlaygroundView';
import { JournalView } from './components/JournalView';
import { ModelsView } from './components/ModelsView';
import { SettingsModal } from './components/SettingsModal';
import { Sidebar } from './components/Sidebar';
import { StudioOffline } from './components/StudioOffline';
import { Toast, type ToastState } from './components/Toast';
import { WorkspaceView } from './components/WorkspaceView';
import { STUDIO_API_BLOCKED } from './services/apiBase';
import {
  queryClient,
  useJournalEntries,
  useStudioEventStream,
  useStudioHealth,
} from './services/queryClient';
import type { ViewId } from './types';

const StudioShell: React.FC = () => {
  const { t } = useI18n();
  const { isMobile } = useResponsive();
  const [view, setView] = useState<ViewId>('ai');
  const [sidebarOpen, setSidebarOpen] = useState(!isMobile);
  const [settingsOpen, setSettingsOpen] = useState(false);
  const [toast, setToast] = useState<ToastState | null>(null);

  const health = useStudioHealth();
  const online = !STUDIO_API_BLOCKED && health.data?.status === 'ok';
  useStudioEventStream(online);

  const journal = useJournalEntries();
  const offline = STUDIO_API_BLOCKED || health.isError;

  return (
    <div className="flex h-screen w-screen overflow-hidden bg-white text-zinc-900 dark:bg-studio dark:text-white">
      <Sidebar
        currentView={view}
        onNavigate={(next) => {
          setView(next);
          if (isMobile) setSidebarOpen(false);
        }}
        onOpenSettings={() => setSettingsOpen(true)}
        isOpen={sidebarOpen}
        onToggle={() => setSidebarOpen((open) => !open)}
        journalCount={journal.data?.length}
      />

      <main className="flex min-w-0 flex-1 flex-col overflow-hidden">
        {isMobile && (
          <header className="flex h-12 shrink-0 items-center gap-3 border-b border-zinc-200 px-4 dark:border-white/5">
            <button
              type="button"
              onClick={() => setSidebarOpen(true)}
              aria-label={t('expandSidebar')}
              className="rounded-lg p-1.5 text-zinc-600 hover:bg-zinc-100 dark:text-zinc-300 dark:hover:bg-white/10"
            >
              <Menu size={18} />
            </button>
            <span className="text-sm font-bold">{t('appName')}</span>
          </header>
        )}

        {offline ? (
          <StudioOffline />
        ) : view === 'ai' ? (
          <AiPlaygroundView onNotify={setToast} onOpenSettings={() => setSettingsOpen(true)} />
        ) : view === 'models' ? (
          <ModelsView onNotify={setToast} />
        ) : view === 'workspace' ? (
          <WorkspaceView onNotify={setToast} />
        ) : (
          <JournalView onNotify={setToast} />
        )}
      </main>

      {settingsOpen && (
        <SettingsModal onClose={() => setSettingsOpen(false)} onNotify={setToast} />
      )}

      <Toast toast={toast} onClose={() => setToast(null)} />
    </div>
  );
};

export default function App() {
  return (
    <QueryClientProvider client={queryClient}>
      <ThemeProvider>
        <I18nProvider>
          <ResponsiveProvider>
            <StudioShell />
          </ResponsiveProvider>
        </I18nProvider>
      </ThemeProvider>
    </QueryClientProvider>
  );
}
