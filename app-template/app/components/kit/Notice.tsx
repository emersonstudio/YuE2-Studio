import { type ReactNode } from 'react';
import { Info, TriangleAlert, X } from 'lucide-react';
import { PrimaryButton, SecondaryButton } from './Buttons';

export interface NoticeAction {
  label: string;
  run: () => void;
  disabled?: boolean;
  primary?: boolean;
}

export function Notice({
  tone = 'info',
  variant = 'box',
  title,
  text,
  children,
  action,
  onClose,
  closeLabel,
  role = 'status',
}: {
  tone?: 'warn' | 'info';
  variant?: 'box' | 'plain';
  title?: string;
  text?: ReactNode;
  children?: ReactNode;
  action?: NoticeAction;
  onClose?: () => void;
  closeLabel?: string;
  role?: 'status' | 'alert' | null;
}) {
  const colour = tone === 'warn' ? 'text-[var(--color-warn)]' : 'text-[var(--color-muted)]';
  const Icon = tone === 'warn' ? TriangleAlert : Info;
  const ActionBtn = action?.primary ? PrimaryButton : SecondaryButton;
  const frame =
    variant === 'box'
      ? `rounded-lg border px-3 py-2.5 ${
          tone === 'warn'
            ? 'border-[var(--color-warn)]/40 bg-amber-500/10'
            : 'border-zinc-200 bg-zinc-50 dark:border-white/10 dark:bg-white/[0.03]'
        }`
      : '';

  return (
    <div role={role ?? undefined} className={`text-[13px] leading-[18px] text-[var(--color-text)] ${frame}`}>
      <div className="flex items-start gap-2.5">
        <Icon size={15} className={`mt-0.5 shrink-0 ${colour}`} aria-hidden="true" />
        <div className="min-w-0 flex-1">
          {title && <p className="text-sm font-semibold leading-5">{title}</p>}
          {text && <p className={title ? 'mt-0.5 text-[var(--color-muted)]' : 'text-[var(--color-muted)]'}>{text}</p>}
          {children && <div className="mt-1.5">{children}</div>}
          {action && (
            <div className="mt-2">
              <ActionBtn onClick={action.run} disabled={action.disabled}>
                {action.label}
              </ActionBtn>
            </div>
          )}
        </div>
        {onClose && (
          <button
            type="button"
            onClick={onClose}
            aria-label={closeLabel}
            className="-m-1 inline-flex size-7 shrink-0 items-center justify-center rounded text-[var(--color-muted)] hover:text-[var(--color-text)]"
          >
            <X size={14} aria-hidden="true" />
          </button>
        )}
      </div>
    </div>
  );
}
