import React, { useState } from 'react';
import { Plus } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useAppendJournal, useJournalEntries } from '../services/queryClient';
import { INPUT_CLASS, PrimaryButton, Skeleton } from './kit';
import type { ToastState } from './Toast';

interface JournalViewProps {
  onNotify: (toast: ToastState) => void;
}

export const JournalView: React.FC<JournalViewProps> = ({ onNotify }) => {
  const { t } = useI18n();
  const journal = useJournalEntries();
  const append = useAppendJournal();
  const [note, setNote] = useState('');

  const handleAdd = async (event: React.FormEvent) => {
    event.preventDefault();
    if (!note.trim()) return;
    try {
      await append.mutateAsync(note.trim());
      setNote('');
      onNotify({ type: 'success', message: t('journalAdded') });
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const entries = journal.data ?? [];

  return (
    <div className="flex min-h-0 flex-1 flex-col overflow-y-auto px-6 py-6">
      <div className="mb-6">
        <h1 className="text-2xl font-extrabold tracking-tight text-zinc-900 dark:text-white">
          {t('journalTitle')}
        </h1>
        <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">{t('journalSubtitle')}</p>
      </div>

      <form onSubmit={(e) => void handleAdd(e)} className="mb-6 flex gap-2">
        <input
          value={note}
          onChange={(e) => setNote(e.target.value)}
          placeholder={t('journalNotePlaceholder')}
          className={INPUT_CLASS}
        />
        <PrimaryButton type="submit" disabled={append.isPending || !note.trim()} className="shrink-0">
          <Plus size={16} />
          {t('journalAddAction')}
        </PrimaryButton>
      </form>

      <div className="space-y-2">
        {journal.isLoading ? (
          <>
            <Skeleton className="h-14 w-full rounded-xl" />
            <Skeleton className="h-14 w-full rounded-xl" />
          </>
        ) : entries.length === 0 ? (
          <div className="rounded-2xl border border-dashed border-zinc-300 px-6 py-10 text-center text-sm text-zinc-500 dark:border-white/10 dark:text-zinc-400">
            {t('journalEmpty')}
          </div>
        ) : (
          entries.map((entry) => (
            <div
              key={entry.id}
              className="flex items-start justify-between gap-4 rounded-xl border border-zinc-200 bg-white px-4 py-3 dark:border-white/5 dark:bg-studio-card"
            >
              <div className="min-w-0">
                <div className="flex items-center gap-2 text-xs">
                  <span className="rounded bg-zinc-100 px-1.5 py-0.5 font-mono text-[10px] uppercase text-zinc-600 dark:bg-white/10 dark:text-zinc-300">
                    {entry.source}
                  </span>
                  {entry.action && (
                    <span className="font-semibold text-pink-600 dark:text-pink-400">
                      {entry.action}
                    </span>
                  )}
                </div>
                <p className="mt-1 text-sm text-zinc-800 dark:text-zinc-100">{entry.text}</p>
              </div>
              <time className="shrink-0 font-mono text-[11px] tabular-nums text-zinc-400">
                {new Date(entry.at).toLocaleTimeString()}
              </time>
            </div>
          ))
        )}
      </div>
    </div>
  );
};
