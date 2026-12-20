import path from 'path';
import { readFileSync } from 'fs';
import { defineConfig } from 'vite';
import react from '@vitejs/plugin-react';
import tailwindcss from '@tailwindcss/vite';

const tauriConfig = JSON.parse(
  readFileSync(path.resolve(import.meta.dirname, '../desktop/src-tauri/tauri.conf.json'), 'utf8'),
) as { version: string };

export default defineConfig({
  server: {
    port: 3891,
    host: '127.0.0.1',
    proxy: {
      '/health': {
        target: 'http://127.0.0.1:8891',
        changeOrigin: true,
      },
      '/v1': {
        target: 'http://127.0.0.1:8891',
        changeOrigin: true,
      },
    },
  },
  build: {
    // Tailwind CSS v4 uses oklch(); older WebView2 builds (< 111) drop oklch()
    // colors unless Lightning CSS lowers them with chrome100 as target.
    cssTarget: 'chrome100',
    cssMinify: 'lightningcss',
  },
  define: {
    __APP_VERSION__: JSON.stringify(tauriConfig.version),
  },
  plugins: [react(), tailwindcss()],
  resolve: {
    alias: {
      '@': path.resolve(import.meta.dirname, '.'),
    },
  },
});
