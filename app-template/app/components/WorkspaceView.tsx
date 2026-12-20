import React, { useMemo, useState } from 'react';
import { Play, Plus, Search, Tag, Trash2 } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useResizablePanel } from '../hooks/useResizablePanel';
import {
  useBackgroundJobs,
  useCancelBackgroundJob,
  useCreateItem,
  useDeleteItem,
  useStartBackgroundJob,
  useUpdateItem,
  useWorkspaceItems,
} from '../services/queryClient';
import type { ItemStatus, WorkspaceItem } from '../types';
import { ConfirmDialog } from './ConfirmDialog';
import {
  CancelWorkButton,
  FieldLabel,
  INPUT_CLASS,
  PrimaryButton,
  SecondaryButton,
  Skeleton,
  Tabs,
} from './kit';
import type { ToastState } from './Toast';

interface WorkspaceViewProps {
  onNotify: (toast: ToastState) => void;
}

const STATUS_BADGES: Record<ItemStatus, string> = {
  draft: 'bg-zinc-200/80 text-zinc-700 dark:bg-zinc-800 dark:text-zinc-300',
  active: 'bg-emerald-500/15 text-emerald-700 dark:text-emerald-300',
  archived: 'bg-amber-500/15 text-amber-700 dark:text-amber-300',
};

export const WorkspaceView: React.FC<WorkspaceViewProps> = ({ onNotify }) => {
  const { t } = useI18n();
  const [search, setSearch] = useState('');
  const [statusFilter, setStatusFilter] = useState<ItemStatus | 'all'>('all');
  const [selectedId, setSelectedId] = useState<string | null>(null);
  const [creating, setCreating] = useState(false);
  const [deleteTarget, setDeleteTarget] = useState<WorkspaceItem | null>(null);

  // Form state for create / edit panel
  const [draftTitle, setDraftTitle] = useState('');
  const [draftSummary, setDraftSummary] = useState('');
  const [draftStatus, setDraftStatus] = useState<ItemStatus>('draft');
  const [draftTags, setDraftTags] = useState('');

  const itemsQuery = useWorkspaceItems(search, statusFilter);
  const jobsQuery = useBackgroundJobs();
  const createItem = useCreateItem();
  const updateItem = useUpdateItem();
  const deleteItem = useDeleteItem();
  const startJob = useStartBackgroundJob();
  const cancelJob = useCancelBackgroundJob();

  const detailPanel = useResizablePanel('workspace-detail', 380, 300, 560, 'right', 'Detail panel');

  const items = itemsQuery.data ?? [];
  const selectedItem = useMemo(
    () => items.find((item) => item.id === selectedId) ?? null,
    [items, selectedId],
  );

  const openCreateForm = () => {
    setCreating(true);
    setSelectedId(null);
    setDraftTitle('');
    setDraftSummary('');
    setDraftStatus('draft');
    setDraftTags('');
  };

  const selectItem = (item: WorkspaceItem) => {
    setCreating(false);
    setSelectedId(item.id);
    setDraftTitle(item.title);
    setDraftSummary(item.summary);
    setDraftStatus(item.status);
    setDraftTags(item.tags.join(', '));
  };

  const parseTags = (raw: string) =>
    raw
      .split(',')
      .map((s) => s.trim())
      .filter(Boolean);

  const handleSubmit = async (event: React.FormEvent) => {
    event.preventDefault();
    try {
      if (creating) {
        const created = await createItem.mutateAsync({
          title: draftTitle,
          summary: draftSummary,
          status: draftStatus,
          tags: parseTags(draftTags),
        });
        setCreating(false);
        setSelectedId(created.id);
        onNotify({ type: 'success', message: t('itemCreated') });
      } else if (selectedItem) {
        await updateItem.mutateAsync({
          id: selectedItem.id,
          patch: {
            title: draftTitle,
            summary: draftSummary,
            status: draftStatus,
            tags: parseTags(draftTags),
          },
        });
        onNotify({ type: 'success', message: t('itemUpdated') });
      }
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const handleConfirmDelete = async () => {
    if (!deleteTarget) return;
    try {
      await deleteItem.mutateAsync(deleteTarget.id);
      if (selectedId === deleteTarget.id) setSelectedId(null);
      setDeleteTarget(null);
      onNotify({ type: 'info', message: t('itemDeleted') });
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const handleStartSampleJob = async () => {
    try {
      await startJob.mutateAsync('Sync & index workspace');
      onNotify({ type: 'info', message: t('jobStarted') });
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const handleCancelJob = async (id: string) => {
    try {
      await cancelJob.mutateAsync(id);
      onNotify({ type: 'info', message: t('jobCancelled') });
    } catch (err) {
      onNotify({
        type: 'error',
        message: err instanceof Error ? err.message : String(err),
      });
    }
  };

  const jobs = jobsQuery.data ?? [];

  return (
    <div className="flex min-h-0 flex-1 overflow-hidden">
      {/* Main list column */}
      <div className="flex min-w-0 flex-1 flex-col overflow-y-auto px-6 py-6">
        <div className="mb-6 flex flex-wrap items-start justify-between gap-4">
          <div>
            <h1 className="text-2xl font-extrabold tracking-tight text-zinc-900 dark:text-white">
              {t('workspaceTitle')}
            </h1>
            <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
              {t('workspaceSubtitle')}
            </p>
          </div>
          <div className="flex items-center gap-2">
            <SecondaryButton onClick={() => void handleStartSampleJob()} disabled={startJob.isPending}>
              <Play size={14} />
              {t('startSampleJob')}
            </SecondaryButton>
            <PrimaryButton onClick={openCreateForm}>
              <Plus size={16} />
              {t('newItem')}
            </PrimaryButton>
          </div>
        </div>

        {/* Search & status filters */}
        <div className="mb-4 relative">
          <Search
            size={15}
            className="pointer-events-none absolute left-3 top-1/2 -translate-y-1/2 text-zinc-400"
          />
          <input
            type="search"
            value={search}
            onChange={(e) => setSearch(e.target.value)}
            placeholder={t('searchPlaceholder')}
            className={`${INPUT_CLASS} pl-9`}
          />
        </div>

        <Tabs
          label="Item status filter"
          value={statusFilter}
          onChange={setStatusFilter}
          className="mb-4"
          options={[
            { value: 'all', label: t('filterAll'), count: statusFilter === 'all' ? items.length : undefined },
            { value: 'draft', label: t('filterDraft') },
            { value: 'active', label: t('filterActive') },
            { value: 'archived', label: t('filterArchived') },
          ]}
        />

        {/* Items list */}
        <div className="space-y-2.5">
          {itemsQuery.isLoading ? (
            <>
              <Skeleton className="h-20 w-full rounded-xl" />
              <Skeleton className="h-20 w-full rounded-xl" />
              <Skeleton className="h-20 w-full rounded-xl" />
            </>
          ) : items.length === 0 ? (
            <div className="rounded-2xl border border-dashed border-zinc-300 bg-zinc-50/70 px-6 py-12 text-center dark:border-white/10 dark:bg-studio-panel/60">
              <p className="text-base font-bold text-zinc-900 dark:text-white">
                {t('emptyItemsTitle')}
              </p>
              <p className="mt-1 text-sm text-zinc-500 dark:text-zinc-400">
                {t('emptyItemsBody')}
              </p>
              <PrimaryButton className="mt-4" onClick={openCreateForm}>
                <Plus size={16} />
                {t('newItem')}
              </PrimaryButton>
            </div>
          ) : (
            items.map((item) => {
              const isSelected = !creating && item.id === selectedId;
              return (
                <button
                  key={item.id}
                  type="button"
                  onClick={() => selectItem(item)}
                  className={`w-full rounded-xl border p-4 text-left transition-all ${
                    isSelected
                      ? 'border-pink-500/70 bg-pink-500/5 dark:bg-pink-500/10'
                      : 'border-zinc-200 bg-white hover:border-zinc-300 dark:border-studio-border dark:bg-studio-card dark:hover:border-zinc-600'
                  }`}
                >
                  <div className="flex items-start justify-between gap-3">
                    <h3 className="truncate text-sm font-bold text-zinc-900 dark:text-white">
                      {item.title}
                    </h3>
                    <span
                      className={`shrink-0 rounded-full px-2 py-0.5 text-[11px] font-semibold capitalize ${STATUS_BADGES[item.status]}`}
                    >
                      {item.status}
                    </span>
                  </div>
                  {item.summary && (
                    <p className="mt-1 line-clamp-2 text-xs text-zinc-500 dark:text-zinc-400">
                      {item.summary}
                    </p>
                  )}
                  {item.tags.length > 0 && (
                    <div className="mt-2.5 flex flex-wrap gap-1.5">
                      {item.tags.map((tag) => (
                        <span
                          key={tag}
                          className="inline-flex items-center gap-1 rounded-md bg-zinc-100 px-2 py-0.5 text-[11px] font-medium text-zinc-600 dark:bg-white/5 dark:text-zinc-300"
                        >
                          <Tag size={10} />
                          {tag}
                        </span>
                      ))}
                    </div>
                  )}
                </button>
              );
            })
          )}
        </div>

        {/* Background Jobs panel (demonstrates progress + cancellation via SSE) */}
        <section className="mt-8 rounded-2xl border border-zinc-200 bg-zinc-50/70 p-4 dark:border-white/5 dark:bg-studio-panel">
          <div className="mb-3 flex items-center justify-between">
            <h2 className="text-xs font-bold uppercase tracking-wider text-zinc-500 dark:text-zinc-400">
              {t('jobsTitle')}
            </h2>
            <span className="text-[11px] tabular-nums text-zinc-400">{jobs.length}</span>
          </div>
          {jobs.length === 0 ? (
            <p className="text-xs text-zinc-500 dark:text-zinc-400">{t('noJobsYet')}</p>
          ) : (
            <div className="space-y-2">
              {jobs.slice(0, 4).map((job) => (
                <div
                  key={job.id}
                  className="flex items-center gap-3 rounded-xl border border-zinc-200 bg-white px-3 py-2.5 dark:border-white/5 dark:bg-studio-card"
                >
                  <div className="min-w-0 flex-1">
                    <div className="flex items-center justify-between gap-2 text-xs font-semibold text-zinc-900 dark:text-white">
                      <span className="truncate">{job.label}</span>
                      <span className="tabular-nums text-zinc-500 dark:text-zinc-400">
                        {job.progress}% · {job.status}
                      </span>
                    </div>
                    <div className="mt-1.5 h-1.5 overflow-hidden rounded-full bg-zinc-200 dark:bg-white/10">
                      <div
                        className="h-full rounded-full bg-linear-to-r from-orange-500 to-pink-600 transition-[width] duration-300"
                        style={{ width: `${job.progress}%` }}
                      />
                    </div>
                    <p className="mt-1 text-[11px] text-zinc-500 dark:text-zinc-400">
                      {job.message}
                    </p>
                  </div>
                  {(job.status === 'running' || job.status === 'queued') && (
                    <CancelWorkButton
                      label={t('cancelJob')}
                      onClick={() => void handleCancelJob(job.id)}
                    />
                  )}
                </div>
              ))}
            </div>
          )}
        </section>
      </div>

      {/* Resizable right detail / editor panel */}
      {detailPanel.handle}
      <aside
        style={{ width: detailPanel.width }}
        className="hidden shrink-0 flex-col overflow-y-auto border-l border-zinc-200 bg-zinc-50/50 p-5 dark:border-white/5 dark:bg-studio-panel md:flex"
      >
        {!creating && !selectedItem ? (
          <div className="flex flex-1 items-center justify-center text-center text-sm text-zinc-500 dark:text-zinc-400">
            {t('selectItemPrompt')}
          </div>
        ) : (
          <form onSubmit={(e) => void handleSubmit(e)} className="flex flex-1 flex-col gap-4">
            <div className="flex items-center justify-between">
              <h2 className="text-base font-bold text-zinc-900 dark:text-white">
                {creating ? t('newItem') : selectedItem?.title}
              </h2>
              {selectedItem && !creating && (
                <button
                  type="button"
                  onClick={() => setDeleteTarget(selectedItem)}
                  className="rounded-lg p-1.5 text-zinc-400 transition-colors hover:bg-rose-500/10 hover:text-rose-500"
                  title={t('deleteItem')}
                  aria-label={t('deleteItem')}
                >
                  <Trash2 size={16} />
                </button>
              )}
            </div>

            <div>
              <FieldLabel htmlFor="item-title" label={t('itemTitleLabel')} />
              <input
                id="item-title"
                required
                value={draftTitle}
                onChange={(e) => setDraftTitle(e.target.value)}
                placeholder={t('itemTitlePlaceholder')}
                className={INPUT_CLASS}
              />
            </div>

            <div>
              <FieldLabel htmlFor="item-summary" label={t('itemSummaryLabel')} />
              <textarea
                id="item-summary"
                rows={4}
                value={draftSummary}
                onChange={(e) => setDraftSummary(e.target.value)}
                placeholder={t('itemSummaryPlaceholder')}
                className={INPUT_CLASS}
              />
            </div>

            <div>
              <FieldLabel htmlFor="item-status" label={t('itemStatusLabel')} />
              <select
                id="item-status"
                value={draftStatus}
                onChange={(e) => setDraftStatus(e.target.value as ItemStatus)}
                className={INPUT_CLASS}
              >
                <option value="draft">{t('filterDraft')}</option>
                <option value="active">{t('filterActive')}</option>
                <option value="archived">{t('filterArchived')}</option>
              </select>
            </div>

            <div>
              <FieldLabel htmlFor="item-tags" label={t('itemTagsLabel')} />
              <input
                id="item-tags"
                value={draftTags}
                onChange={(e) => setDraftTags(e.target.value)}
                placeholder={t('itemTagsPlaceholder')}
                className={INPUT_CLASS}
              />
            </div>

            <div className="mt-auto flex items-center justify-end gap-2 pt-4">
              {creating && (
                <SecondaryButton onClick={() => setCreating(false)}>
                  {t('cancel')}
                </SecondaryButton>
              )}
              <PrimaryButton
                type="submit"
                disabled={createItem.isPending || updateItem.isPending || !draftTitle.trim()}
              >
                {creating ? t('createAction') : t('saveChanges')}
              </PrimaryButton>
            </div>
          </form>
        )}
      </aside>

      <ConfirmDialog
        isOpen={Boolean(deleteTarget)}
        title={t('deleteConfirmTitle')}
        message={t('deleteConfirmMessage')}
        onConfirm={() => void handleConfirmDelete()}
        onCancel={() => setDeleteTarget(null)}
      />
    </div>
  );
};
