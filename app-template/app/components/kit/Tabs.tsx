const tabId = (label: string | undefined, value: string) =>
  `tab-${label ?? 'tabs'}-${value}`.replace(/\s+/g, '-');

/** Keyboard-navigable horizontal tab bar with optional counts. */
export function Tabs<T extends string>({
  value,
  options,
  onChange,
  label,
  className = 'mb-6',
}: {
  value: T;
  options: { value: T; label: string; count?: number }[];
  onChange: (value: T) => void;
  label?: string;
  className?: string;
}) {
  const move = (index: number, step: number) => {
    const next = options[(index + step + options.length) % options.length];
    onChange(next.value);
    requestAnimationFrame(() => document.getElementById(tabId(label, next.value))?.focus());
  };

  return (
    <div
      role="tablist"
      aria-label={label}
      className={`flex min-w-0 flex-wrap items-center gap-x-5 gap-y-1 border-b border-zinc-200 pb-1 dark:border-white/10 ${className}`.trim()}
    >
      {options.map((option, index) => {
        const active = option.value === value;
        return (
          <button
            key={option.value}
            id={tabId(label, option.value)}
            type="button"
            role="tab"
            aria-selected={active}
            tabIndex={active ? 0 : -1}
            onClick={() => onChange(option.value)}
            onKeyDown={(event) => {
              if (event.key === 'ArrowRight') {
                event.preventDefault();
                move(index, 1);
              }
              if (event.key === 'ArrowLeft') {
                event.preventDefault();
                move(index, -1);
              }
            }}
            className={`relative whitespace-nowrap pb-2.5 text-sm font-bold transition-colors max-md:min-h-11 ${
              active
                ? 'text-zinc-900 dark:text-white'
                : 'text-zinc-500 hover:text-zinc-900 dark:hover:text-white'
            }`}
          >
            {option.label}
            {option.count !== undefined && (
              <span className="ml-1.5 text-xs font-medium tabular-nums text-zinc-400">
                {option.count}
              </span>
            )}
            {active && (
              <div className="absolute bottom-0 left-0 right-0 h-0.5 rounded-full bg-pink-500" />
            )}
          </button>
        );
      })}
    </div>
  );
}
