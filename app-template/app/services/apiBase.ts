/**
 * Central resolution for the local studio service address.
 *
 * Inside the packaged Tauri shell, the UI loads from Tauri's asset protocol,
 * so relative paths like `/health` or `/v1/items` must be rewritten to the
 * verified loopback port injected by Rust (`window.__STUDIO_SERVICE_PORT__`).
 * During browser/Vite development, relative paths stay same-origin so Vite's
 * dev proxy forwards them to `127.0.0.1:8891`.
 */

const DEFAULT_BASE = 'http://127.0.0.1:8891';
const SERVICE_PREFIXES = ['/health', '/v1'];

export interface ApiBaseConfig {
  apiBase: string;
  blocked: boolean;
}

export function resolveApiBase(
  desktopPort: unknown = (globalThis as { __STUDIO_SERVICE_PORT__?: unknown }).__STUDIO_SERVICE_PORT__,
  envOverride: string | undefined = import.meta.env?.VITE_STUDIO_API_BASE,
  loc: { protocol: string; hostname: string } | undefined = typeof location !== 'undefined' ? location : undefined,
): ApiBaseConfig {
  const validDesktopPort =
    typeof desktopPort === 'number' &&
    Number.isInteger(desktopPort) &&
    desktopPort >= 1 &&
    desktopPort <= 65535;

  const blocked = desktopPort !== undefined && !validDesktopPort;
  if (validDesktopPort) {
    return { apiBase: `http://127.0.0.1:${desktopPort}`, blocked: false };
  }
  if (blocked) {
    return { apiBase: '', blocked: true };
  }
  if (envOverride) {
    return { apiBase: envOverride.replace(/\/$/, ''), blocked: false };
  }
  if (loc && /^https?:$/.test(loc.protocol) && loc.hostname !== 'tauri.localhost') {
    return { apiBase: '', blocked: false };
  }
  return { apiBase: DEFAULT_BASE, blocked: false };
}

const resolved = resolveApiBase();
export const API_BASE = resolved.apiBase;
export const STUDIO_API_BLOCKED = resolved.blocked;

export function isServicePath(pathname: string): boolean {
  return SERVICE_PREFIXES.some(
    (prefix) => pathname === prefix || pathname.startsWith(`${prefix}/`),
  );
}

export function apiUrl(path: string): string {
  if (!path.startsWith('/')) return path;
  if (STUDIO_API_BLOCKED) return 'about:blank';
  if (!API_BASE) return path;
  return `${API_BASE}${path}`;
}

/**
 * Rewrites relative service-owned `fetch()` requests once at startup so
 * components can always call clean paths like `fetch('/v1/items')`.
 */
export function installApiBase(): void {
  if (typeof window === 'undefined' || (!API_BASE && !STUDIO_API_BLOCKED)) return;
  const original = window.fetch.bind(window);
  window.fetch = (input: RequestInfo | URL, init?: RequestInit) => {
    const base = new URL(window.location.href);
    let url: URL;
    try {
      url = new URL(input instanceof Request ? input.url : String(input), base);
    } catch {
      return original(input, init);
    }
    const sameOrigin =
      url.origin === base.origin &&
      (base.origin !== 'null' || (url.protocol === base.protocol && url.host === base.host));

    if (sameOrigin && !url.username && !url.password && isServicePath(url.pathname)) {
      if (STUDIO_API_BLOCKED) {
        return Promise.reject(new TypeError('The local studio service is unavailable.'));
      }
      const target = apiUrl(url.pathname + url.search + url.hash);
      return original(input instanceof Request ? new Request(target, input) : target, init);
    }
    return original(input, init);
  };
}
