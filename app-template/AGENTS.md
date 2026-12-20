# AI Desktop Studio Application Template — Guidelines for AI Agents

This directory (`app-template/`) is a standalone, reusable **native AI desktop studio template** derived from the architecture and visual design standard of YuE2 Studio, keeping the full local + cloud AI model execution architecture while removing all music-generation coupling.

Any AI agent building a new AI-powered desktop application from this template **must** follow these rules.

---

## 1. Architecture & Technology Stack

Every application created from this template uses the exact same native stack:

| Layer | Directory | Technologies |
| --- | --- | --- |
| **Core Domain** | `crates/studio-core` | Rust (Edition 2024), `serde` — pure domain contracts, AI capability routing (`Local`, `LocalOpenAi`, `OpenRouter`), engine & model descriptors, deterministic runtime/model paths |
| **Local AI Service** | `crates/studio-server` | Rust, Axum 0.8, Tokio, `rusqlite` (bundled SQLite), `reqwest` (rustls), `tower-http`, `sysinfo`, `uuid` v7 |
| **Desktop Shell** | `desktop/src-tauri` | Tauri 2 (standalone Cargo workspace), embeds `studio-server` in-process on loopback `127.0.0.1` |
| **Frontend UI** | `app/` | React 19, TypeScript, Tailwind CSS 4 (`@tailwindcss/vite`), Vite, TanStack Query 5, Lucide icons, Vitest (`happy-dom`) |
| **AI Configuration** | `config/` | Declarative `provider-profiles.json` and `model-catalog.json` |

### Non-Negotiable Runtime Invariants

- **Do not add Python or Node.js to the runtime path.** Node.js is strictly a build-time tool for bundling `app/dist`. At runtime, the packaged application is one native Tauri executable hosting the embedded Rust/Axum service and any native local AI engine binaries (C++/CUDA/Vulkan/Metal/ONNX/GGUF).
- **Model engines are adapters; no UI or server code may hardcode one model's behavior.** Always register local/remote runtimes through `crates/studio-server/src/ai.rs` and declare model profiles in `config/model-catalog.json` and `config/provider-profiles.json`.
- **Provider choice is capability-level.** Each AI capability (`text_generation`, `embeddings`, `vision`, `speech_to_text`, or custom domain capabilities) must independently choose between:
  1. `local` — native in-app engine adapter (e.g., `llama.cpp`, `whisper.cpp`, `onnxruntime`, `stable-diffusion.cpp`)
  2. `local_open_ai` — local OpenAI-compatible runtime on loopback (e.g., `llama-server`, Ollama, LM Studio)
  3. `open_router` — remote cloud multi-model gateway via OpenRouter
- **Keep OpenRouter and external model identifiers in configuration or user settings, never hardcoded in source code.**
- **Every local AI engine must expose install state, capability metadata, cancellation, and progress before it reaches the UI** (`EngineDescriptor`, `ModelStatusView`, SSE `model_updated` events, and `/v1/ai/models/{id}/cancel`).
- **No external network requirement for UI chrome.** All CSS, icons, and fonts must render identically offline. Never add Google Fonts, external CDN stylesheets, or remote runtime import maps.
- **Zero music-generation coupling.** Keep domain logic generic or scoped strictly to the new application's domain.
- **Preserve original credits and license.** Retain `LICENSE` and attribution notices when deriving projects from this template.

---

## 2. Layer Boundaries & Ownership

1. **`crates/studio-core/`**
   - Holds shared domain types, `ExecutionMode`, `ProviderSelection`, `EngineDescriptor`, `ModelCatalogEntry`, `InstallState`, and cross-platform data & model directory resolution (`paths.rs`).
   - Must **not** depend on Axum, Tauri, HTTP clients, or UI concerns.
2. **`crates/studio-server/`**
   - Exposes both a library (`serve_on_port`, `build_router`, `AppState`) for Tauri embedding and a standalone binary (`src/main.rs`) for headless development.
   - Owns:
     - `db.rs`: SQLite persistence (`workspace_items`, `app_settings`, `journal_entries`, `installed_models`, `ai_runs`).
     - `ai.rs`: Model-agnostic AI engine registry, local model catalog installer/uninstaller, and capability-level inference router (`Local`, `LocalOpenAi`, `OpenRouter`).
     - `hardware.rs`: Measured host hardware probe (CPU cores, RAM, GPU/VRAM via `nvidia-smi` or Apple Silicon Metal, recommended backend & local model tier).
     - `credentials.rs`: Server-side API key storage for `OPENROUTER_API_KEY` and `LOCAL_OPENAI_API_KEY`.
     - `jobs.rs` & `resources.rs`: Cancellable background jobs, SSE events (`/v1/events`), and measured host resource telemetry (`/v1/system/resources`).
3. **`desktop/src-tauri/`**
   - Declares its own `[workspace]` in `Cargo.toml` so desktop packaging dependencies stay decoupled from backend crates.
   - Verifies `/health` on loopback before creating the window; attaches to an existing compatible instance in development instead of spawning a duplicate.
   - Injects `window.__STUDIO_SERVICE_PORT__` via `initialization_script` before frontend modules run. If startup fails, injects `null` so the frontend fails closed (`STUDIO_API_BLOCKED`).
4. **`app/`**
   - Never hardcode `http://127.0.0.1:<port>` inside components. Always call relative service paths (`/health`, `/v1/...`); `services/apiBase.ts` rewrites them centrally for Tauri and uses Vite's proxy during web development.
   - Keep `services/initializeClient.ts` as the **first** import in `app/index.tsx`.
5. **`config/`**
   - `config/provider-profiles.json`: Declares capability defaults and provider endpoints.
   - `config/model-catalog.json`: Declares downloadable/installable local model profiles (format, quantization, disk size, minimum VRAM, target engine).

---

## 3. Running Local AI Models (`crates/studio-server/src/local_runtime.rs`)

Local execution (`ExecutionMode::Local`) is the **default** mode for every capability.

- **Built-in `llama-server` (`llama.cpp`) Sidecar Supervisor**:
  - `LocalModelRuntime` discovers `llama-server[.exe]` from Settings (`local_runtime_binary`), `STUDIO_LLAMA_SERVER_BIN`, `<models_dir>/runtime/`, or `PATH`.
  - Automatically scans `<models_dir>/` for `.gguf` model weights (or reads `STUDIO_LOCAL_MODEL_PATH` / `local_model_path`), spawns `llama-server` on a free loopback port, waits for `/health`, logs stderr to `<data_root>/logs/llama-server.log`, and terminates the child process cleanly on `POST /v1/ai/local/stop` and on `Drop`.
  - If `llama-server` is not installed inside `<models_dir>/runtime/`, `ExecutionMode::Local` can also connect seamlessly to any running loopback OpenAI-compatible local runtime (`settings.local_openai_base_url`, e.g., Ollama or LM Studio).
- **Adding Custom Native Local Engines** (e.g., `whisper.cpp`, `onnxruntime`, `stable-diffusion.cpp`, CUDA/Vulkan C++ binaries):
  1. Register the engine in `AiService::list_engines()` with accurate `id`, `runtime_kind`, `capabilities`, `install_state`, `ready`, `supports_streaming`, and `supports_cancellation`.
  2. Store model weights exclusively inside `paths.models_dir` (`<data_root>/models/<engine_id>/`, overridable via `STUDIO_MODELS_ROOT`). Never write weights into the repository or process working directory.
  3. Set `download_url` and `filename` in `config/model-catalog.json` to enable streaming `.part` downloads with live SSE progress and cooperative cancellation.
  4. Supervise child engine processes cleanly so closing the desktop app never leaves orphaned GPU processes holding VRAM.
  5. Never fabricate hardware metrics in `hardware.rs` or `resources.rs`: if GPU or VRAM cannot be measured, return `null` (`None`).

---

## 4. Backend Rules (Rust + Axum + SQLite)

- **API Versioning & Health Contract**:
  - `GET /health` must return `{ "status": "ok", "app": "<app-id>", "runtime": "native", "version": "...", "db_ready": true, "models_dir": "...", "engines": [...] }`.
  - Place application endpoints under `/v1/*` and AI endpoints under `/v1/ai/*`.
- **SQLite Persistence (`crates/studio-server/src/db.rs`)**:
  - Always open SQLite with `PRAGMA journal_mode = WAL;`, `PRAGMA foreign_keys = ON;`, and `PRAGMA busy_timeout = 5000;`.
  - Add every new schema change as a new numbered entry in `MIGRATIONS` (`schema_migrations`). Never mutate already-applied migration SQL in place.
  - Use UUID v7 (`uuid::Uuid::now_v7()`) for sortable primary keys and RFC 3339 UTC timestamps.
- **Error Handling (`crates/studio-server/src/error.rs`)**:
  - Return structured JSON errors (`{ "code": "...", "message": "...", "detail": ... }`) via `AppError`. Never panic in handlers or leak API keys in error messages or logs.

---

## 5. Frontend & Visual Design System Rules

- **Dark-first Studio Chrome (`app/src-styles.css`)**:
  - Use Tailwind CSS 4 (`@import 'tailwindcss';` and `@custom-variant dark (&:is(.dark *));`).
  - Maintain surface hierarchy (`bg-studio`, `bg-studio-sidebar`, `bg-studio-panel`, `bg-studio-card`, `border-studio-border`) and accent tokens (`--color-accent`, primary CTA `from-orange-500 to-pink-600`).
  - Keep `cssTarget: 'chrome100'` and `cssMinify: 'lightningcss'` in `app/vite.config.ts` for WebView2 compatibility.
- **Component Reuse (`app/components/kit/`)**:
  - Always reuse `PrimaryButton`, `SecondaryButton`, `CancelWorkButton`, `Dialog`, `Tabs`, `Switch`, `Notice`, `FieldLabel`, `Skeleton`, `ConfirmDialog`, and `Toast`.
  - Keep at most **one** `PrimaryButton` per card/form.
  - Error toasts (`type="error"`) **must not auto-dismiss**.
- **AI UI Surfaces**:
  - Keep AI inference views (`AiPlaygroundView.tsx`) and model/hardware management (`ModelsView.tsx`) decoupled from specific model implementations — read capabilities, engines, and models dynamically from `/v1/ai/*`.
- **Networking & Caching (`app/services/queryClient.ts`)**:
  - Keep `networkMode: 'always'` and `retry: false` on TanStack Query so loopback requests keep working completely offline.
  - Surface service outages with `<StudioOffline />`.
- **Internationalization (`app/i18n/`)**:
  - Never hardcode user-facing copy directly in components; register every key in `en.ts` and `pt.ts` (and any added locales).

---

## 6. Runtime Data & Credential Security Hygiene

- **Deterministic Data & Model Roots (`crates/studio-core/src/paths.rs`)**:
  1. Explicit overrides (`STUDIO_DATA_ROOT`, `STUDIO_MODELS_ROOT`)
  2. Portable mode (`portable.flag` or writable adjacent `data/` beside executable, except inside macOS `.app` bundles)
  3. OS profile directory (`LOCALAPPDATA`, `Application Support`, or `XDG_DATA_HOME`)
- **Secrets & Runtime User Data**:
  - Model weights, API keys, media, databases, and caches are runtime user data — **never commit them**.
  - Never store API keys in `localStorage` or return raw secrets in HTTP responses. Environment variables (`OPENROUTER_API_KEY`, `LOCAL_OPENAI_API_KEY`) always win over stored files (`credentials.rs`).
- **Tauri Capabilities (`desktop/src-tauri/capabilities/default.json`)**:
  - Grant the minimum permissions required.

---

## 7. Mandatory Verification Before Committing

Every agent modifying an app built from this template must run and pass all checks before finalizing:

```bash
# 1. Backend tests (SQLite migrations, AI catalog/routing/credentials, Axum integration) and lint
cargo test --workspace
cargo clippy --workspace --all-targets -- -D warnings

# 2. Frontend type-check, Vitest suite, and production bundle
cd app
npm run typecheck
npm test
npm run build
```

When native desktop WebView libraries are available on the build host, also verify the Tauri shell:

```bash
cargo check --manifest-path desktop/src-tauri/Cargo.toml
```

Do not commit `node_modules/`, `target/`, `app/dist/`, `data/`, `models/`, `.env`, or SQLite database files.
