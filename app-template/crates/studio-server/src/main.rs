//! Standalone entry point for the local studio service.
//!
//! The Tauri desktop application embeds `studio_server::serve_on_port` directly;
//! this binary exists for development and headless use.

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    studio_server::serve().await
}
