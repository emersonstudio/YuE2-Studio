//! Local native HTTP/SSE service backed by Axum and SQLite.
//!
//! Embedded directly inside the Tauri desktop shell via [`serve_on_port`], and
//! also runnable as a standalone binary for development or headless workflows.

pub mod ai;
pub mod credentials;
pub mod db;
pub mod error;
pub mod hardware;
pub mod jobs;
pub mod local_runtime;
pub mod models;
pub mod resources;
pub mod routes;

use std::net::{Ipv4Addr, SocketAddr};

use anyhow::Context;
use axum::{
    Router,
    http::{HeaderValue, Method},
    routing::{delete, get, post, put},
};
use studio_core::{
    DEFAULT_SERVER_PORT, PORT_ENV_VAR, parse_configured_port, paths::RuntimePaths,
};
use tokio::sync::broadcast;
use tower_http::cors::{Any, CorsLayer};

use crate::{ai::AiService, db::Store, jobs::JobManager, models::StudioEvent};

pub const DEFAULT_PORT: u16 = DEFAULT_SERVER_PORT;

#[derive(Clone)]
pub struct AppState {
    pub store: Store,
    pub paths: RuntimePaths,
    pub jobs: JobManager,
    pub ai: AiService,
    pub events: broadcast::Sender<StudioEvent>,
}

impl AppState {
    pub fn open(paths: RuntimePaths) -> anyhow::Result<Self> {
        let store = Store::open(&paths.database_path)?;
        Ok(Self::from_store(store, paths))
    }

    pub fn from_store(store: Store, paths: RuntimePaths) -> Self {
        let (events, _) = broadcast::channel(128);
        let jobs = JobManager::new(events.clone());
        let ai = AiService::new(store.clone(), paths.clone(), events.clone());
        Self {
            store,
            paths,
            jobs,
            ai,
            events,
        }
    }
}

/// Construct the full Axum router with CORS configured for Tauri WebView and Vite dev origins.
pub fn build_router(state: AppState) -> Router {
    let cors = CorsLayer::new()
        .allow_origin([
            HeaderValue::from_static("http://localhost:3891"),
            HeaderValue::from_static("http://127.0.0.1:3891"),
            HeaderValue::from_static("http://tauri.localhost"),
            HeaderValue::from_static("https://tauri.localhost"),
            HeaderValue::from_static("tauri://localhost"),
        ])
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PUT,
            Method::PATCH,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers(Any);

    Router::new()
        .route("/health", get(routes::health))
        .route("/v1/system/resources", get(routes::system_resources))
        // AI models, local llama.cpp runtime, hardware & inference
        .route("/v1/ai/hardware", get(routes::ai_hardware))
        .route("/v1/ai/local/status", get(routes::ai_local_status))
        .route("/v1/ai/local/start", post(routes::ai_local_start))
        .route("/v1/ai/local/stop", post(routes::ai_local_stop))
        .route("/v1/ai/engines", get(routes::ai_engines))
        .route("/v1/ai/models", get(routes::ai_models))
        .route("/v1/ai/models/{id}/install", post(routes::ai_install_model))
        .route(
            "/v1/ai/models/{id}/cancel",
            post(routes::ai_cancel_model_install),
        )
        .route("/v1/ai/models/{id}", delete(routes::ai_uninstall_model))
        .route("/v1/ai/credentials", get(routes::ai_credentials_status))
        .route(
            "/v1/ai/credentials/openrouter",
            put(routes::ai_set_openrouter_key),
        )
        .route(
            "/v1/ai/credentials/local-openai",
            put(routes::ai_set_local_openai_key),
        )
        .route("/v1/ai/runs", get(routes::ai_list_runs))
        .route("/v1/ai/infer", post(routes::ai_infer))
        // Workspace CRUD, settings, journal, background jobs, SSE
        .route("/v1/items", get(routes::list_items).post(routes::create_item))
        .route(
            "/v1/items/{id}",
            get(routes::get_item)
                .patch(routes::update_item)
                .delete(routes::delete_item),
        )
        .route(
            "/v1/settings",
            get(routes::get_settings).put(routes::update_settings),
        )
        .route(
            "/v1/journal",
            get(routes::list_journal).post(routes::append_journal),
        )
        .route("/v1/jobs", get(routes::list_jobs).post(routes::start_job))
        .route("/v1/jobs/{id}/cancel", post(routes::cancel_job))
        .route("/v1/events", get(routes::events))
        .layer(cors)
        .with_state(state)
}

/// Serve using `STUDIO_PORT` or [`DEFAULT_PORT`].
pub async fn serve() -> anyhow::Result<()> {
    let port = parse_configured_port(std::env::var(PORT_ENV_VAR).ok().as_deref());
    serve_on_port(port).await
}

/// Serve on `127.0.0.1:<port>` with graceful shutdown on Ctrl-C.
pub async fn serve_on_port(port: u16) -> anyhow::Result<()> {
    let paths = RuntimePaths::resolve();
    let state = AppState::open(paths.clone())?;
    let app = build_router(state);
    let addr = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let listener = tokio::net::TcpListener::bind(addr)
        .await
        .with_context(|| format!("bind studio-server on {addr}"))?;

    eprintln!(
        "[studio-server] listening on http://{addr} (data_dir={}, models_dir={})",
        paths.data_root.display(),
        paths.models_dir.display()
    );

    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .context("run studio-server")
}

async fn shutdown_signal() {
    let _ = tokio::signal::ctrl_c().await;
}
