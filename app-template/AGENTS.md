# Studio Application Template — Guidelines for AI Agents

This directory (`app-template/`) is a standalone, reusable desktop application template extracted from the architecture and visual standard of YuE2 Studio, with zero dependency on music-generation engines.

Any AI agent building a new desktop studio application from this template **must** follow these rules.

---

## 1. Architecture & Technology Stack

Every application created from this template uses the exact same native stack:

| Layer | Directory | Technologies |
| --- | --- | --- |
| **Core Domain** | `crates/studio-core` | Rust (Edition 2024), `serde` — pure domain types, provider abstractions, and deterministic runtime path resolution |
| **Local Service** | `crates/studio-server` | Rust, Axum 0.8, Tokio, `rusqlite` (bundled SQLite), `tower-http`, `sysinfo`, `uuid` v7 |
| **Desktop Shell** | `desktop/src-tauri` | Tauri 2 (standalone Cargo workspace), embeds `studio-server` in-process on loopback `127.0.0.1` |
| **Frontend UI** | `app/` | React 19, TypeScript, Tailwind CSS 4 (`@tailwindcss/vite`), Vite, TanStack Query 5, Lucide icons, Vitest (`happy-dom`) |
| **Provider Config** | `config/` | Declarative JSON configuration (`provider-profiles.json`) |

### Non-Negotiable Runtime Invariants

- **Do not add Python or Node.js to the runtime path.** Node.js is strictly a build-time tool for bundling `app/dist`. At runtime, the packaged application is one native Tauri executable hosting the embedded Rust/Axum service.
- **No external network requirement for UI rendering.** All CSS, icons, and fonts must work completely offline. Never add Google Fonts, external CDN stylesheets, or runtime import maps pointing to remote hosts.
- **Zero music-generation coupling.** Keep domain logic generic or scoped exclusively to the new product's domain.
- **Preserve original credits and license.** Retain `LICENSE` and attribution notices when deriving projects from this template.

---

## 2. Layer Boundaries & Ownership

1. **`crates/studio-core/`**
   - Holds shared domain types, capability/provider selection models, and cross-platform data directory logic (`paths.rs`).
   - Must **not** depend on Axum, Tauri, or UI concerns.
2. **`crates/studio-server/`**
   - Exposes both a library (`serve_on_port`, `build_router`, `AppState`) for Tauri embedding and a standalone binary (`src/main.rs`) for headless development.
   - Owns all SQLite persistence (`db.rs`), HTTP routes (`routes.rs`), background jobs (`jobs.rs`), SSE streaming, and real system metrics (`resources.rs`).
3. **`desktop/src-tauri/`**
   - Deliberately declares its own `[workspace]` in `Cargo.toml` so desktop packaging dependencies remain isolated from core crates.
   - Resolves deterministic data directories before starting the embedded Axum service.
   - Verifies `/health` on loopback before creating the window; if another compatible instance is already listening (e.g., during development), attaches to it rather than spawning a duplicate.
   - Injects `window.__STUDIO_SERVICE_PORT__` via `initialization_script` before any frontend module runs. If startup fails, injects `null` so the frontend fails closed (`STUDIO_API_BLOCKED`).
4. **`app/`**
   - Never hardcode `http://127.0.0.1:<port>` inside components or views. Always call relative service paths (`/health`, `/v1/...`); `services/apiBase.ts` rewrites them centrally for Tauri and relies on Vite's proxy during web development.
   - Keep `services/initializeClient.ts` as the **first** import in `app/index.tsx`.
5. **`config/`**
   - Keep external/cloud provider identifiers and model names in `config/provider-profiles.json`, **never** hardcoded in Rust or TypeScript source code.

---

## 3. Backend Rules (Rust + Axum + SQLite)

- **API Versioning & Health Contract**:
  - `GET /health` must return `{ "status": "ok", "app": "<app-id>", "runtime": "native", "version": "...", "db_ready": true, ... }`. Tauri validates `app` and `status` to confirm the listener belongs to this application.
  - Place application endpoints under `/v1/*`.
- **SQLite Persistence (`crates/studio-server/src/db.rs`)**:
  - Always open SQLite with `PRAGMA journal_mode = WAL;`, `PRAGMA foreign_keys = ON;`, and `PRAGMA busy_timeout = 5000;`.
  - Every schema change must be added as a new numbered migration in `MIGRATIONS` (tracked in `schema_migrations`). Never mutate already-applied migration SQL in place.
  - Use UUID v7 (`uuid::Uuid::now_v7()`) for sortable primary keys and RFC 3339 / ISO 8601 UTC timestamps.
  - Never commit `.db`, `.sqlite`, `.db-wal`, `.db-shm`, or runtime `data/` files.
- **Error Handling (`crates/studio-server/src/error.rs`)**:
  - Return structured JSON errors (`{ "code": "...", "message": "...", "detail": ... }`) via `AppError`. Never panic inside HTTP handlers or leak raw stack traces/secrets.
- **Background Jobs & Adapters**:
  - Any long-running operation or local/remote engine adapter must expose install/readiness state, capability metadata, progress updates (SSE `/v1/events` + `GET /v1/jobs`), and cooperative cancellation (`POST /v1/jobs/{id}/cancel`) before reaching the UI.
- **Capability-Level Providers**:
  - Provider routing (e.g., `local` vs `open_router` or other remote provider) must be configurable independently per capability. No UI or server handler may hardcode a single model's behavior.
- **Real Measurements Only**:
  - System resource endpoints (`/v1/system/resources`) must report measured metrics only. If a hardware metric cannot be read, omit it (`null`) rather than fabricating zero.

---

## 4. Frontend & Visual Design System Rules

### Design Tokens & Styling (`app/src-styles.css`)

- **Dark-first Studio Chrome with Light Mode Support**:
  - Use Tailwind CSS 4 (`@import 'tailwindcss';` and `@custom-variant dark (&:is(.dark *));`).
  - Maintain the studio surface hierarchy:
    - Dark surfaces: `bg-studio` (`#09090b`), `bg-studio-sidebar` (`#000000`), `bg-studio-panel` (`#121214`), `bg-studio-card` (`#18181b`), `border-studio-border` (`#27272a`).
    - Light surfaces: `bg-white`, `bg-zinc-50`, `border-zinc-200`, `text-zinc-900`.
    - Accent tokens: `--color-accent` (`#db2777` light / `#ec4899` dark) and primary CTA gradient (`from-orange-500 to-pink-600`).
    - Semantic feedback tokens: `--color-good`, `--color-warn`, `--color-bad`, `--color-muted`.
  - Keep `cssTarget: 'chrome100'` and `cssMinify: 'lightningcss'` in `app/vite.config.ts` so Tailwind v4 `oklch()` colors remain compatible with older WebView2 builds on Windows.
- **Typography & Numbers**:
  - Use `tabular-nums` (or `.mono`) for all live counters, percentages, timestamps, and sizes so numbers never jitter.
- **Component Reuse (`app/components/kit/`)**:
  - Always reuse `PrimaryButton`, `SecondaryButton`, `CancelWorkButton`, `Dialog`, `Tabs`, `Switch`, `Notice`, `FieldLabel`, `Skeleton`, `ConfirmDialog`, and `Toast` instead of inventing inconsistent one-off controls.
  - Keep **one** `PrimaryButton` per card/form representing the primary action.
  - Error toasts (`type="error"`) **must not auto-dismiss** — users need time to read, copy, or inspect technical details.
- **Accessibility**:
  - Modals must trap focus, close on `Escape`, and restore focus to the opener on close.
  - Interactive icon-only buttons must include `aria-label` and `title`.
  - Custom controls (switches, tabs, resizable separators) must implement full ARIA roles and keyboard navigation.
- **Networking & Caching (`app/services/queryClient.ts`)**:
  - Keep `networkMode: 'always'` and `retry: false` on TanStack Query so loopback requests continue functioning when the host machine is offline.
  - Surface service disconnection cleanly with `<StudioOffline />` rather than infinite spinners.
- **Internationalization (`app/i18n/`)**:
  - Never hardcode user-facing copy directly in components; register every string in `app/i18n/en.ts` and `app/i18n/pt.ts` (and any added locales) so TypeScript enforces complete translations.
- **External Links**:
  - External `http(s)://` links are intercepted by `services/externalLinks.ts` and routed to Tauri's `opener` plugin so they never hijack the desktop webview.

---

## 5. Runtime Data & Security Hygiene

- **Deterministic Data Roots (`crates/studio-core/src/paths.rs`)**:
  1. Explicit environment override (`STUDIO_DATA_ROOT`)
  2. Portable mode (`portable.flag` or adjacent writable `data/` beside executable, except inside macOS `.app` bundles)
  3. OS profile directory (`LOCALAPPDATA`, `Application Support`, or `XDG_DATA_HOME`)
- **Secrets & User Data**:
  - Never store API keys in `localStorage` or commit `.env` files, model weights, media, or databases.
  - Store secrets only via OS-appropriate server-side storage or environment variables, and expose only boolean `configured: true/false` flags to the frontend.
- **Tauri Capabilities (`desktop/src-tauri/capabilities/default.json`)**:
  - Grant the minimum permissions required. Review every new Tauri plugin or command before exposing it to the webview.

---

## 6. Customizing This Template for a New App

When spinning up a new application from `app-template/`:

1. **Rename identifiers**:
   - Update `APP_ID` / `APP_NAME` in `crates/studio-core/src/lib.rs`, `crates/studio-server/src/lib.rs`, and `desktop/src-tauri/src/lib.rs`.
   - Update `productName`, `identifier`, `mainBinaryName`, and `version` in `desktop/src-tauri/tauri.conf.json`.
   - Update package names in `app/package.json`, `desktop/package.json`, and crate names in `Cargo.toml`.
   - Update default ports (`DEFAULT_SERVER_PORT` / Vite `server.port`) if running multiple studio apps simultaneously.
2. **Replace the sample domain**:
   - Replace or extend the sample `items` table in `crates/studio-server/src/db.rs` via new migrations.
   - Replace `WorkspaceView.tsx` with your product's domain views while keeping `Sidebar`, `ResourceMonitor`, `JournalView`, `SettingsModal`, `StudioOffline`, and `components/kit/*`.
3. **Configure providers**:
   - Edit `config/provider-profiles.json` to declare your application's capabilities and allowed providers.
4. **Add branding assets**:
   - Replace placeholder icons in `desktop/src-tauri/icons/` and `app/public/`.

---

## 7. Mandatory Verification Before Committing

Every agent modifying an app built from this template must run and pass all checks before finalizing:

```bash
# 1. Backend formatting, lint, and tests (SQLite + Axum integration)
cargo test --workspace
cargo clippy --workspace --all-targets

# 2. Frontend type-check, unit/component tests, and production bundle
cd app
npx tsc --noEmit
npm test
npm run build
```

When native desktop libraries (WebView2 on Windows, WebKitGTK on Linux, WebKit on macOS) are installed, also verify the Tauri shell:

```bash
cargo check --manifest-path desktop/src-tauri/Cargo.toml
```

Do not commit `node_modules/`, `target/`, `app/dist/`, `data/`, `.env`, or SQLite database files.
