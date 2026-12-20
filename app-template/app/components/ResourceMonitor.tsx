import React, { useCallback, useRef, useState } from 'react';
import { createPortal } from 'react-dom';
import { Minimize2, Move, PictureInPicture2 } from 'lucide-react';
import { useI18n } from '../context/I18nContext';
import { useSystemResources } from '../services/queryClient';

const POSITION_KEY = 'studio.resourceMonitor.position';

function formatMb(megabytes: number): string {
  if (megabytes >= 1024) {
    return `${(megabytes / 1024).toFixed(1)} GB`;
  }
  return `${Math.round(megabytes)} MB`;
}

function heatColor(percent: number): string {
  if (percent >= 90) return '#ef4444';
  if (percent >= 70) return '#f59e0b';
  return '#22c55e';
}

function Dot({ percent }: { percent: number }) {
  const color = heatColor(percent);
  return (
    <span
      className="h-1.5 w-1.5 shrink-0 rounded-full"
      style={{ background: color, boxShadow: `0 0 8px ${color}` }}
    />
  );
}

function Bar({ label, percent, value }: { label: string; percent: number; value: string }) {
  const clamped = Math.max(0, Math.min(100, percent));
  const color = heatColor(clamped);
  return (
    <div>
      <div className="mb-1 flex items-baseline justify-between text-[10px]">
        <span className="text-zinc-500 dark:text-zinc-400">{label}</span>
        <span className="tabular-nums text-zinc-700 dark:text-zinc-200">{value}</span>
      </div>
      <div className="h-1.5 overflow-hidden rounded-full bg-zinc-200 dark:bg-white/10">
        <div
          className="h-full rounded-full transition-[width] duration-500 ease-out"
          style={{ width: `${clamped}%`, background: color }}
        />
      </div>
    </div>
  );
}

function readStoredPosition(): { x: number; y: number } {
  try {
    const raw = localStorage.getItem(POSITION_KEY);
    if (raw) {
      const parsed = JSON.parse(raw) as { x: number; y: number };
      if (Number.isFinite(parsed.x) && Number.isFinite(parsed.y)) return parsed;
    }
  } catch {
    // Ignore blocked storage.
  }
  return {
    x: typeof window !== 'undefined' ? Math.max(16, window.innerWidth - 280) : 16,
    y: 72,
  };
}

export const ResourceMonitor: React.FC<{ isOpen?: boolean }> = ({ isOpen = true }) => {
  const { t } = useI18n();
  const resources = useSystemResources();
  const snapshot = resources.data?.resources ?? null;
  const [floating, setFloating] = useState(false);
  const [position, setPosition] = useState(readStoredPosition);
  const dragOffset = useRef<{ x: number; y: number } | null>(null);

  const onDragStart = useCallback(
    (event: React.PointerEvent) => {
      dragOffset.current = { x: event.clientX - position.x, y: event.clientY - position.y };
      (event.target as HTMLElement).setPointerCapture(event.pointerId);
    },
    [position],
  );

  const onDragMove = useCallback((event: React.PointerEvent) => {
    if (!dragOffset.current) return;
    setPosition({
      x: Math.max(0, Math.min(window.innerWidth - 260, event.clientX - dragOffset.current.x)),
      y: Math.max(0, Math.min(window.innerHeight - 80, event.clientY - dragOffset.current.y)),
    });
  }, []);

  const onDragEnd = useCallback(() => {
    if (!dragOffset.current) return;
    dragOffset.current = null;
    try {
      localStorage.setItem(POSITION_KEY, JSON.stringify(position));
    } catch {
      // Ignore storage errors.
    }
  }, [position]);

  if (resources.isError || !snapshot) return null;

  const ramPercent =
    snapshot.ram_total_mb > 0 ? (snapshot.ram_used_mb / snapshot.ram_total_mb) * 100 : 0;
  const lead = Math.max(Math.round(snapshot.cpu_percent), Math.round(ramPercent));

  const body = (
    <div className="space-y-2.5">
      <Bar
        label="RAM"
        percent={ramPercent}
        value={`${formatMb(snapshot.ram_used_mb)} / ${formatMb(snapshot.ram_total_mb)}`}
      />
      <Bar
        label="CPU"
        percent={snapshot.cpu_percent}
        value={`${Math.round(snapshot.cpu_percent)}%`}
      />
      <div className="flex items-center justify-between text-[10px] text-zinc-500 dark:text-zinc-400">
        <span>{t('studioProcess')}</span>
        <span className="tabular-nums">{formatMb(snapshot.studio_process_mb)}</span>
      </div>
    </div>
  );

  if (floating) {
    return createPortal(
      <div
        className="fixed z-70 w-[248px] select-none"
        style={{ left: position.x, top: position.y }}
      >
        <div className="overflow-hidden rounded-xl border border-zinc-200 bg-white/95 shadow-2xl backdrop-blur-sm dark:border-white/10 dark:bg-zinc-900/95">
          <div
            onPointerDown={onDragStart}
            onPointerMove={onDragMove}
            onPointerUp={onDragEnd}
            className="flex cursor-grab items-center gap-2 border-b border-zinc-200 px-3 py-2 active:cursor-grabbing dark:border-white/5"
          >
            <Move size={12} className="text-zinc-400" />
            <Dot percent={lead} />
            <span className="min-w-0 flex-1 truncate text-[11px] font-semibold text-zinc-800 dark:text-zinc-100">
              {t('systemResources')}
            </span>
            <button
              type="button"
              onClick={() => setFloating(false)}
              title={t('dockMonitor')}
              aria-label={t('dockMonitor')}
              className="text-zinc-400 hover:text-pink-500"
            >
              <Minimize2 size={13} />
            </button>
          </div>
          <div className="px-3 pb-3 pt-2">{body}</div>
        </div>
      </div>,
      document.body,
    );
  }

  if (!isOpen) {
    return (
      <button
        type="button"
        onClick={() => setFloating(true)}
        title={`${t('systemResources')} · CPU ${Math.round(snapshot.cpu_percent)}% · RAM ${Math.round(ramPercent)}%`}
        aria-label={t('popOutMonitor')}
        className="flex w-full justify-center py-2"
      >
        <Dot percent={lead} />
      </button>
    );
  }

  return (
    <div className="rounded-xl border border-zinc-200/70 bg-zinc-50/80 px-3 py-2 dark:border-white/5 dark:bg-zinc-900/50">
      <div className="mb-2 flex items-center gap-2">
        <Dot percent={lead} />
        <span className="min-w-0 flex-1 truncate text-[10px] font-semibold uppercase tracking-wide text-zinc-500 dark:text-zinc-400">
          {t('systemResources')}
        </span>
        <button
          type="button"
          onClick={() => setFloating(true)}
          title={t('popOutMonitor')}
          aria-label={t('popOutMonitor')}
          className="-m-1.5 inline-flex size-6 shrink-0 items-center justify-center rounded-md text-zinc-400 hover:bg-zinc-100 hover:text-pink-500 dark:hover:bg-white/5"
        >
          <PictureInPicture2 size={12} />
        </button>
      </div>
      {body}
    </div>
  );
};
