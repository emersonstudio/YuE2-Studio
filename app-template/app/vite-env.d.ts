/// <reference types="vite/client" />

declare const __APP_VERSION__: string;

interface Window {
  __STUDIO_SERVICE_PORT__?: number | null;
}
