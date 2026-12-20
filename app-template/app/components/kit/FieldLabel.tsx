export const FIELD_LABEL_TEXT = 'text-xs font-semibold text-zinc-700 dark:text-zinc-200';
export const FIELD_HINT_TEXT = 'text-xs text-zinc-500 dark:text-zinc-400';

export const INPUT_CLASS =
  'w-full rounded-lg border border-zinc-200 bg-white px-3 py-2 text-sm text-zinc-900 transition-colors focus:border-pink-500 focus:outline-hidden dark:border-white/10 dark:bg-studio-card dark:text-white';

export function FieldLabel({
  htmlFor,
  label,
  hint,
  className = '',
}: {
  htmlFor?: string;
  label: string;
  hint?: string;
  className?: string;
}) {
  return (
    <div className={`mb-1.5 ${className}`.trim()}>
      <label htmlFor={htmlFor} className={`block ${FIELD_LABEL_TEXT}`}>
        {label}
      </label>
      {hint && <p className={`mt-0.5 ${FIELD_HINT_TEXT}`}>{hint}</p>}
    </div>
  );
}
