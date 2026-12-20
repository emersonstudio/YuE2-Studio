/**
 * Routes external http(s) links to the OS browser via Tauri's opener plugin
 * so clicking an anchor inside the desktop webview never replaces the app.
 */

type TauriBridge = {
  opener?: { openUrl?: (url: string) => Promise<void> };
  core?: { invoke?: (command: string, args?: Record<string, unknown>) => Promise<unknown> };
};

function getTauriBridge(): TauriBridge | null {
  return (window as unknown as { __TAURI__?: TauriBridge }).__TAURI__ ?? null;
}

export function isDesktopShell(): boolean {
  return typeof window !== 'undefined' && Boolean(getTauriBridge());
}

export async function invokeDesktopCommand<T = unknown>(
  command: string,
  args?: Record<string, unknown>,
): Promise<T> {
  const invoke = getTauriBridge()?.core?.invoke;
  if (!invoke) {
    throw new Error('Desktop shell bridge is not available.');
  }
  return (await invoke(command, args)) as T;
}

export async function openExternal(url: string): Promise<void> {
  const tauri = getTauriBridge();
  if (tauri?.opener?.openUrl) {
    await tauri.opener.openUrl(url).catch(() => fallbackOpen(url));
    return;
  }
  if (tauri?.core?.invoke) {
    await tauri.core.invoke('plugin:opener|open_url', { url }).catch(() => fallbackOpen(url));
    return;
  }
  fallbackOpen(url);
}

function fallbackOpen(url: string): void {
  window.open(url, '_blank', 'noopener,noreferrer');
}

export function installExternalLinkHandler(): void {
  if (typeof document === 'undefined') return;
  document.addEventListener(
    'click',
    (event) => {
      if (event.defaultPrevented || event.button !== 0 || event.metaKey || event.ctrlKey) return;
      const anchor = (event.target as HTMLElement | null)?.closest?.('a');
      const href = anchor?.getAttribute('href');
      if (!href || !/^https?:\/\//i.test(href)) return;
      event.preventDefault();
      void openExternal(href);
    },
    true,
  );
}
