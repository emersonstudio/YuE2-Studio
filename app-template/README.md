# Desktop Studio Application Template

A standalone, production-ready native desktop application template built on the same architecture and visual design standard as **YuE2 Studio**, with zero coupling to music-generation engines.

## Stack

- **Frontend**: React 19, TypeScript, Tailwind CSS 4 (`@tailwindcss/vite`), Vite, TanStack Query 5, Lucide icons, Vitest (`happy-dom`)
- **Backend Service**: Rust (Edition 2024), Axum 0.8, Tokio, `rusqlite` (bundled SQLite with WAL + versioned migrations), `tower-http`, `sysinfo`
- **Desktop Shell**: Tauri 2 (single native executable hosting the embedded Axum service on loopback `127.0.0.1`)
- **Configuration**: Declarative capability-level provider profiles in `config/provider-profiles.json`

## Directory Structure

```text
app-template/
├── AGENTS.md                       # Mandatory rules and playbook for AI agents
├── Cargo.toml                      # Rust workspace (studio-core + studio-server)
├── rust-toolchain.toml             # Cross-platform Rust toolchain definition
├── LICENSE                         # MIT license preserving original YuE2 Studio credits
├── config/
│   └── provider-profiles.json      # Capability-level provider/model configuration
├── crates/
│   ├── studio-core/                # Shared domain types, provider config, runtime paths
│   └── studio-server/              # Axum 0.8 HTTP + SSE API, SQLite store, job queue, sysinfo
├── app/                            # React 19 + TypeScript + Tailwind CSS 4 + Vite UI
└── desktop/                        # Tauri 2 desktop shell embedding studio-server
```

## Included Features Out of the Box

- **Embedded Loopback Architecture**: Tauri boots the Axum service in-process (or attaches to a dev instance verified via `GET /health`) and injects `window.__STUDIO_SERVICE_PORT__` before frontend scripts execute.
- **SQLite Persistence**: Bundled SQLite with `WAL` mode, `foreign_keys = ON`, `busy_timeout = 5000`, and numbered idempotent migrations (`items`, `settings`, `journal`).
- **Real-Time Events & Background Jobs**: Cooperative cancellation + progress tracking (`POST /v1/jobs`, `POST /v1/jobs/{id}/cancel`) streamed via Server-Sent Events (`GET /v1/events`).
- **Live Resource Monitor**: Measured CPU, RAM, and server process memory (`GET /v1/system/resources`) with a draggable floating pop-out widget.
- **Studio Design System**: Dark-first chrome with light mode toggle, collapsible sidebar, resizable split pane, accessible UI kit (`Buttons`, `Dialog`, `Tabs`, `Switch`, `Notice`, `FieldLabel`, `Skeleton`, `ConfirmDialog`, `Toast`), offline recovery screen, and EN / PT-BR i18n.
- **WebView2 Compatibility**: Vite builds CSS with `cssTarget: 'chrome100'` and `cssMinify: 'lightningcss'` so Tailwind v4 `oklch()` colors render consistently across WebView2 versions.

## Quick Start (Development)

### 1. Start the Rust / Axum backend

```bash
cargo run -p studio-server
```

By default the service listens on `http://127.0.0.1:8891` (override via `STUDIO_PORT`).

### 2. Start the React / Vite frontend

```bash
cd app
npm install
npm run dev
```

The Vite dev server runs on `http://127.0.0.1:3891` and proxies `/health` and `/v1/*` to `http://127.0.0.1:8891`.

### 3. Run the Tauri 2 desktop shell (requires platform WebView prerequisites)

```bash
cd desktop
npm install
npm run dev
```

## Verification & Tests

```bash
# Backend unit + Axum/SQLite integration tests
cargo test --workspace
cargo clippy --workspace --all-targets

# Frontend type-check, Vitest suite, and production build
cd app
npx tsc --noEmit
npm test
npm run build
```

## Credits & License

Architecture and visual design standard derived from **YuE2 Studio** (Copyright (c) 2025-2026 Ilya Timonin / Nerual Dreming).
Licensed under the MIT License — see [LICENSE](./LICENSE).
