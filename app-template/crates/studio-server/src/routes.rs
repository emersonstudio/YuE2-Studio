//! Axum HTTP and Server-Sent Events route handlers.

use std::{convert::Infallible, time::Duration};

use axum::{
    Json,
    extract::{Path, Query, State},
    http::StatusCode,
    response::sse::{Event, KeepAlive, Sse},
};
use futures_util::stream::Stream;
use serde::Deserialize;
use studio_core::{APP_ID, APP_NAME, EngineDescriptor, ExecutionMode, StudioSettings};
use tokio_stream::{StreamExt, wrappers::BroadcastStream};

use crate::{
    AppState,
    error::AppError,
    models::{
        BackgroundJob, CreateItemRequest, CreateJournalRequest, HealthResponse, JournalEntry,
        ListItemsQuery, StartJobRequest, StudioEvent, UpdateItemRequest, WorkspaceItem,
    },
    resources::{self, ResourceResponse},
};

pub async fn health(State(state): State<AppState>) -> Json<HealthResponse> {
    Json(HealthResponse {
        status: "ok".into(),
        app: APP_ID.into(),
        app_name: APP_NAME.into(),
        runtime: "native".into(),
        version: env!("CARGO_PKG_VERSION").into(),
        db_ready: state.store.is_healthy(),
        portable: state.paths.portable,
        data_dir: state.paths.data_root.display().to_string(),
        engines: vec![EngineDescriptor {
            id: "native-worker".into(),
            display_name: "Built-in Native Worker".into(),
            capabilities: vec!["primary_processing".into(), "document_indexing".into()],
            execution_mode: ExecutionMode::Local,
            installed: true,
            ready: true,
        }],
    })
}

pub async fn system_resources() -> Json<ResourceResponse> {
    let snapshot = tokio::task::spawn_blocking(resources::snapshot)
        .await
        .unwrap_or(resources::ResourceSnapshot {
            cpu_percent: 0.0,
            ram_used_mb: 0,
            ram_total_mb: 0,
            studio_process_mb: 0,
        });
    Json(ResourceResponse {
        poll_interval_ms: 2_500,
        resources: snapshot,
    })
}

pub async fn list_items(
    State(state): State<AppState>,
    Query(query): Query<ListItemsQuery>,
) -> Result<Json<Vec<WorkspaceItem>>, AppError> {
    let items = state.store.list_items(&query)?;
    Ok(Json(items))
}

pub async fn get_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<WorkspaceItem>, AppError> {
    let item = state.store.get_item(&id)?;
    Ok(Json(item))
}

pub async fn create_item(
    State(state): State<AppState>,
    Json(input): Json<CreateItemRequest>,
) -> Result<(StatusCode, Json<WorkspaceItem>), AppError> {
    let item = state.store.create_item(input)?;
    let _ = state.events.send(StudioEvent::ItemChanged {
        action: "created".into(),
        item_id: item.id.clone(),
    });
    if let Ok(entry) = state.store.append_journal(CreateJournalRequest {
        source: "service".into(),
        tone: "success".into(),
        action: "create_item".into(),
        target: item.title.clone(),
        text: format!("Created workspace item '{}'", item.title),
    }) {
        let _ = state.events.send(StudioEvent::JournalAdded { entry });
    }
    Ok((StatusCode::CREATED, Json(item)))
}

pub async fn update_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
    Json(patch): Json<UpdateItemRequest>,
) -> Result<Json<WorkspaceItem>, AppError> {
    let item = state.store.update_item(&id, patch)?;
    let _ = state.events.send(StudioEvent::ItemChanged {
        action: "updated".into(),
        item_id: item.id.clone(),
    });
    Ok(Json(item))
}

pub async fn delete_item(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<StatusCode, AppError> {
    let existing = state.store.get_item(&id)?;
    state.store.delete_item(&id)?;
    let _ = state.events.send(StudioEvent::ItemChanged {
        action: "deleted".into(),
        item_id: id,
    });
    if let Ok(entry) = state.store.append_journal(CreateJournalRequest {
        source: "service".into(),
        tone: "info".into(),
        action: "delete_item".into(),
        target: existing.title.clone(),
        text: format!("Deleted workspace item '{}'", existing.title),
    }) {
        let _ = state.events.send(StudioEvent::JournalAdded { entry });
    }
    Ok(StatusCode::NO_CONTENT)
}

pub async fn get_settings(State(state): State<AppState>) -> Result<Json<StudioSettings>, AppError> {
    let settings = state.store.get_settings()?;
    Ok(Json(settings))
}

pub async fn update_settings(
    State(state): State<AppState>,
    Json(settings): Json<StudioSettings>,
) -> Result<Json<StudioSettings>, AppError> {
    let saved = state.store.save_settings(&settings)?;
    Ok(Json(saved))
}

#[derive(Debug, Default, Deserialize)]
pub struct JournalQuery {
    pub limit: Option<usize>,
}

pub async fn list_journal(
    State(state): State<AppState>,
    Query(query): Query<JournalQuery>,
) -> Result<Json<Vec<JournalEntry>>, AppError> {
    let entries = state.store.list_journal(query.limit.unwrap_or(100))?;
    Ok(Json(entries))
}

pub async fn append_journal(
    State(state): State<AppState>,
    Json(input): Json<CreateJournalRequest>,
) -> Result<(StatusCode, Json<JournalEntry>), AppError> {
    let entry = state.store.append_journal(input)?;
    let _ = state.events.send(StudioEvent::JournalAdded {
        entry: entry.clone(),
    });
    Ok((StatusCode::CREATED, Json(entry)))
}

pub async fn list_jobs(State(state): State<AppState>) -> Json<Vec<BackgroundJob>> {
    Json(state.jobs.list().await)
}

pub async fn start_job(
    State(state): State<AppState>,
    Json(request): Json<StartJobRequest>,
) -> Result<(StatusCode, Json<BackgroundJob>), AppError> {
    let job = state.jobs.start(request).await?;
    Ok((StatusCode::ACCEPTED, Json(job)))
}

pub async fn cancel_job(
    State(state): State<AppState>,
    Path(id): Path<String>,
) -> Result<Json<BackgroundJob>, AppError> {
    let job = state.jobs.cancel(&id).await?;
    Ok(Json(job))
}

pub async fn events(
    State(state): State<AppState>,
) -> Sse<impl Stream<Item = Result<Event, Infallible>>> {
    let rx = state.events.subscribe();
    let stream = BroadcastStream::new(rx).filter_map(|item| match item {
        Ok(event) => serde_json::to_string(&event)
            .ok()
            .map(|payload| Ok(Event::default().data(payload))),
        Err(_) => None,
    });

    Sse::new(stream).keep_alive(
        KeepAlive::new()
            .interval(Duration::from_secs(15))
            .text("keep-alive"),
    )
}
