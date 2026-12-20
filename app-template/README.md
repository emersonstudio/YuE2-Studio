# AI Desktop Studio Application Template

A standalone, production-ready **native AI desktop studio template** built on the same architecture and visual design standard as **YuE2 Studio**, designed to run **AI models directly inside the app** (local native engines, local OpenAI-compatible runtimes, and OpenRouter cloud models) with zero coupling to music-generation features.

## Stack

- **Frontend**: React 19, TypeScript, Tailwind CSS 4 (`@tailwindcss/vite`), Vite, TanStack Query 5, Lucide icons, Vitest (`happy-dom`)
- **Backend Service**: Rust (Edition 2024), Axum 0.8, Tokio, `rusqlite` (bundled SQLite with WAL + versioned migrations), `reqwest` (rustls), `tower-http`, `sysinfo`
- **Desktop Shell**: Tauri 2 (single native executable hosting the embedded Axum service on loopback `127.0.0.1`)
- **AI Configuration**: Declarative capability routing (`config/provider-profiles.json`) and local model catalog (`config/model-catalog.json`)

## Directory Structure

```text
app-template/
├── AGENTS.md                       # Mandatory rules and AI-engine playbook for future agents
├── Cargo.toml                      # Rust workspace (studio-core + studio-server)
├── rust-toolchain.toml             # Cross-platform Rust toolchain definition
├── LICENSE                         # MIT license preserving original YuE2 Studio credits
├── config/
│   ├── provider-profiles.json      # Capability-level provider routing (local / local_open_ai / open_router)
│   └── model-catalog.json          # Declarative local AI model catalog (GGUF / ONNX profiles)
├── crates/
│   ├── studio-core/                # Shared domain types, AI capability contracts, runtime/model paths
│   └── studio-server/              # Axum 0.8 API, SQLite store, AI registry, hardware probe, credentials, SSE
├── app/                            # React 19 + TypeScript + Tailwind CSS 4 + Vite UI
└── desktop/                        # Tauri 2 desktop shell embedding studio-server
```

## Included Features Out of the Box

- **In-App AI Studio (`AI Studio` view)**: Run AI inference directly inside the desktop app with capability-level routing (`Local native adapter`, `Local OpenAI server` like `llama.cpp` / Ollama / LM Studio, or `OpenRouter`), optional per-run model overrides, and SQLite-persisted inference history (`ai_runs`).
- **Models & Engines Manager (`Models` view)**: Live hardware detection (`GET /v1/ai/hardware` — CPU cores, RAM, NVIDIA GPU/VRAM or Apple Silicon Metal, recommended tier), registered engine adapter cards (install state, capabilities, streaming & cancellation flags), and cancellable local model installation into `data/models/` with live SSE progress.
- **Secure Server-Side Credentials (`Settings → AI Providers`)**: `OPENROUTER_API_KEY` and `LOCAL_OPENAI_API_KEY` live exclusively on the server side (environment variable overrides local file storage) and are never stored in `localStorage` or returned in API payloads.
- **Embedded Loopback Architecture**: Tauri boots the Axum service in-process (or attaches to a compatible dev server verified via `GET /health`) and injects `window.__STUDIO_SERVICE_PORT__` before frontend scripts execute.
- **SQLite Persistence**: Bundled SQLite with `WAL` mode, `foreign_keys = ON`, `busy_timeout = 5000`, and numbered idempotent migrations (`workspace_items`, `app_settings`, `journal_entries`, `installed_models`, `ai_runs`).
- **Studio Design System**: Dark-first chrome with light mode toggle, collapsible sidebar, live Resource Monitor (with floating pop-out), resizable split panels, accessible UI kit (`Buttons`, `Dialog`, `Tabs`, `Switch`, `Notice`, `FieldLabel`, `Skeleton`, `ConfirmDialog`, `Toast`), offline recovery screen, and EN / PT-BR i18n.

## Quick Start (Development)

### 1. Start the Rust / Axum AI service

```bash
cargo run -p studio-server
```

Listens on `http://127.0.0.1:8891` by default (override via `STUDIO_PORT`, `STUDIO_DATA_ROOT`, `STUDIO_MODELS_ROOT`, `OPENROUTER_API_KEY`).

### 2. Start the React / Vite frontend

```bash
cd app
npm install
npm run dev
```

Runs on `http://127.0.0.1:3891` and proxies `/health` and `/v1/*` to `http://127.0.0.1:8891`.

### 3. Run the Tauri 2 desktop shell

```bash
cd desktop
npm install
npm run dev
```

## Verification & Tests

```bash
# Backend unit + Axum/SQLite/AI integration tests & strict clippy
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# Frontend type-check, Vitest suite, and production build
cd app
npm run typecheck
npm test
npm run build
```

## Credits & License

Architecture and visual design standard derived from **YuE2 Studio** (Copyright (c) 2025-2026 Ilya Timonin / Nerual Dreming).
Licensed under the MIT License — see [LICENSE](./LICENSE).
