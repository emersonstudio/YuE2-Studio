import React, { useCallback, useEffect, useState } from 'react';

const PANEL_DIVIDER_WIDTH = 5;
const PANEL_KEY_STEP = 16;

/**
 * Accessible side panel resizer supporting pointer drag, arrow keys, Home/End,
 * double-click reset, and localStorage persistence.
 */
export function useResizablePanel(
  storageKey: string,
  defaultWidth: number,
  min: number,
  max: number,
  direction: 'left' | 'right' = 'right',
  ariaLabel = 'Resize panel',
  maxViewportShare = 0.45,
) {
  const limitNow = useCallback(
    () => Math.max(min, Math.min(max, Math.round(window.innerWidth * maxViewportShare))),
    [min, max, maxViewportShare],
  );

  const [width, setWidth] = useState<number>(() => {
    try {
      const saved = Number(localStorage.getItem(`panel-${storageKey}`));
      if (Number.isFinite(saved) && saved > 0) return saved;
    } catch {
      // Ignore storage errors.
    }
    return defaultWidth;
  });

  const [limit, setLimit] = useState<number>(limitNow);

  useEffect(() => {
    const onResize = () => setLimit(limitNow());
    onResize();
    window.addEventListener('resize', onResize);
    return () => window.removeEventListener('resize', onResize);
  }, [limitNow]);

  const shown = Math.min(Math.max(width, min), limit);

  const commit = useCallback(
    (next: number) => {
      const clamped = Math.min(limitNow(), Math.max(min, Math.round(next)));
      setWidth(clamped);
      try {
        localStorage.setItem(`panel-${storageKey}`, String(clamped));
      } catch {
        // Ignore storage errors.
      }
    },
    [storageKey, min, limitNow],
  );

  const onMouseDown = useCallback(
    (event: React.MouseEvent) => {
      const startX = event.clientX;
      const startWidth = shown;
      const bound = limitNow();
      document.body.style.cursor = 'col-resize';
      document.body.style.userSelect = 'none';

      const compute = (ev: MouseEvent) =>
        Math.min(
          bound,
          Math.max(min, startWidth + (direction === 'left' ? 1 : -1) * (ev.clientX - startX)),
        );

      const onMove = (ev: MouseEvent) => setWidth(compute(ev));
      const onUp = (ev: MouseEvent) => {
        commit(compute(ev));
        document.body.style.cursor = '';
        document.body.style.userSelect = '';
        document.removeEventListener('mousemove', onMove);
        document.removeEventListener('mouseup', onUp);
      };

      document.addEventListener('mousemove', onMove);
      document.addEventListener('mouseup', onUp);
    },
    [shown, min, direction, limitNow, commit],
  );

  const onKeyDown = useCallback(
    (event: React.KeyboardEvent) => {
      const grow = direction === 'left' ? 'ArrowRight' : 'ArrowLeft';
      const shrink = direction === 'left' ? 'ArrowLeft' : 'ArrowRight';
      const step = event.shiftKey ? PANEL_KEY_STEP * 4 : PANEL_KEY_STEP;
      const next =
        event.key === grow
          ? shown + step
          : event.key === shrink
            ? shown - step
            : event.key === 'Home'
              ? min
              : event.key === 'End'
                ? limitNow()
                : null;
      if (next === null) return;
      event.preventDefault();
      commit(next);
    },
    [shown, min, direction, limitNow, commit],
  );

  const handle = (
    <div
      role="separator"
      aria-orientation="vertical"
      aria-label={ariaLabel}
      aria-valuenow={shown}
      aria-valuemin={min}
      aria-valuemax={limit}
      tabIndex={0}
      onMouseDown={onMouseDown}
      onDoubleClick={() => {
        setWidth(defaultWidth);
        try {
          localStorage.removeItem(`panel-${storageKey}`);
        } catch {
          // Ignore storage errors.
        }
      }}
      onKeyDown={onKeyDown}
      style={{ width: PANEL_DIVIDER_WIDTH }}
      className="group relative z-20 hidden shrink-0 cursor-col-resize items-center justify-center bg-zinc-200/50 transition-colors hover:bg-pink-500/30 focus-visible:bg-pink-500/40 focus-visible:outline-hidden dark:bg-zinc-800 md:flex"
    >
      <div className="h-10 w-[3px] rounded-full bg-zinc-400/30 transition-colors group-hover:bg-pink-500 group-focus-visible:bg-pink-500 dark:bg-zinc-600/50" />
    </div>
  );

  return { width: shown, handle };
}
