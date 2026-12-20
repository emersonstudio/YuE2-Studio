import React, { useEffect, useRef } from 'react';
import { AlertCircle, CheckCircle, X } from 'lucide-react';
import { useI18n } from '../context/I18nContext';

export type ToastType = 'success' | 'error' | 'info';

export interface ToastState {
  message: string;
  detail?: string;
  type: ToastType;
}

interface ToastProps {
  toast: ToastState | null;
  onClose: () => void;
  duration?: number;
}

export const Toast: React.FC<ToastProps> = ({ toast, onClose, duration = 3500 }) => {
  const { t } = useI18n();
  const onCloseRef = useRef(onClose);
  useEffect(() => {
    onCloseRef.current = onClose;
  }, [onClose]);

  // Error toasts persist until explicitly dismissed so users can read and inspect details.
  useEffect(() => {
    if (toast && duration > 0 && toast.type !== 'error') {
      const timer = window.setTimeout(() => onCloseRef.current(), duration);
      return () => window.clearTimeout(timer);
    }
  }, [toast, duration]);

  if (!toast) return null;

  const borders: Record<ToastType, string> = {
    success: 'bg-zinc-900 border-emerald-500/50 text-white',
    error: 'bg-zinc-900 border-rose-500/50 text-white',
    info: 'bg-zinc-900 border-sky-500/50 text-white',
  };

  const icons: Record<ToastType, React.ReactNode> = {
    success: <CheckCircle className="shrink-0 text-emerald-400" size={18} />,
    error: <AlertCircle className="shrink-0 text-rose-400" size={18} />,
    info: <AlertCircle className="shrink-0 text-sky-400" size={18} />,
  };

  return (
    <div className="pointer-events-none fixed inset-x-3 top-3 z-100 flex justify-center sm:top-5">
      <div
        role={toast.type === 'error' ? 'alert' : 'status'}
        className={`anim-pop pointer-events-auto flex max-w-lg items-center gap-3 rounded-2xl border px-4 py-3 shadow-2xl ${borders[toast.type]}`}
      >
        {icons[toast.type]}
        <div className="min-w-0 max-h-40 overflow-y-auto break-words select-text text-sm font-medium">
          <div>{toast.message}</div>
          {toast.detail && toast.detail !== toast.message && (
            <details className="mt-1 text-xs text-zinc-300">
              <summary className="cursor-pointer">{t('technicalDetails')}</summary>
              <p className="mt-1 whitespace-pre-wrap font-mono text-[11px]">{toast.detail}</p>
            </details>
          )}
        </div>
        <button
          type="button"
          onClick={onClose}
          className="ml-1 shrink-0 rounded-full p-1 text-zinc-300 transition-colors hover:bg-white/10 hover:text-white"
          aria-label={t('closeNotification')}
        >
          <X size={15} />
        </button>
      </div>
    </div>
  );
};
