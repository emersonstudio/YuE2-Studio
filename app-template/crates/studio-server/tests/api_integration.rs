//! End-to-end HTTP + SQLite integration tests for studio-server.

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use studio_core::{APP_ID, paths::RuntimePaths};
use studio_server::{AppState, build_router, db::Store};
use tower::ServiceExt;

fn test_app() -> axum::Router {
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = RuntimePaths::from_root(dir.path().to_path_buf(), true);
    let store = Store::open_in_memory().expect("in-memory sqlite");
    build_router(AppState::from_store(store, paths))
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("parse json")
}

#[tokio::test]
async fn health_endpoint_reports_native_service_identity() {
    let app = test_app();
    let response = app
        .oneshot(Request::get("/health").body(Body::empty()).unwrap())
        .await
        .unwrap();

    assert_eq!(response.status(), StatusCode::OK);
    let body = json_body(response).await;
    assert_eq!(body["status"], "ok");
    assert_eq!(body["app"], APP_ID);
    assert_eq!(body["runtime"], "native");
    assert_eq!(body["db_ready"], true);
}

#[tokio::test]
async fn items_crud_and_journal_flow() {
    let app = test_app();

    // Create item
    let create_req = Request::builder()
        .method(Method::POST)
        .uri("/v1/items")
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(
            json!({
                "title": "Design system audit",
                "summary": "Verify dark and light tokens",
                "status": "active",
                "tags": ["ui", "tokens"]
            })
            .to_string(),
        ))
        .unwrap();
    let create_res = app.clone().oneshot(create_req).await.unwrap();
    assert_eq!(create_res.status(), StatusCode::CREATED);
    let created = json_body(create_res).await;
    let id = created["id"].as_str().expect("item id").to_string();
    assert_eq!(created["title"], "Design system audit");

    // List & filter
    let list_res = app
        .clone()
        .oneshot(
            Request::get("/v1/items?status=active&search=tokens")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(list_res.status(), StatusCode::OK);
    let listed = json_body(list_res).await;
    assert_eq!(listed.as_array().unwrap().len(), 1);

    // Patch item
    let patch_req = Request::builder()
        .method(Method::PATCH)
        .uri(format!("/v1/items/{id}"))
        .header(header::CONTENT_TYPE, "application/json")
        .body(Body::from(json!({ "status": "archived" }).to_string()))
        .unwrap();
    let patch_res = app.clone().oneshot(patch_req).await.unwrap();
    assert_eq!(patch_res.status(), StatusCode::OK);
    let patched = json_body(patch_res).await;
    assert_eq!(patched["status"], "archived");

    // Journal recorded creation
    let journal_res = app
        .clone()
        .oneshot(Request::get("/v1/journal").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(journal_res.status(), StatusCode::OK);
    let journal = json_body(journal_res).await;
    assert!(!journal.as_array().unwrap().is_empty());

    // Delete item
    let delete_req = Request::builder()
        .method(Method::DELETE)
        .uri(format!("/v1/items/{id}"))
        .body(Body::empty())
        .unwrap();
    let delete_res = app.clone().oneshot(delete_req).await.unwrap();
    assert_eq!(delete_res.status(), StatusCode::NO_CONTENT);

    // Confirm 404 after delete
    let get_res = app
        .oneshot(
            Request::get(format!("/v1/items/{id}"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(get_res.status(), StatusCode::NOT_FOUND);
}

#[tokio::test]
async fn settings_persist_and_background_jobs_support_cancellation() {
    let app = test_app();

    // Update settings
    let settings_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/v1/settings")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "display_name": "Emerson Studio",
                        "language": "pt",
                        "theme": "dark",
                        "telemetry_enabled": false,
                        "provider_selections": []
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(settings_res.status(), StatusCode::OK);

    let read_res = app
        .clone()
        .oneshot(Request::get("/v1/settings").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let settings = json_body(read_res).await;
    assert_eq!(settings["display_name"], "Emerson Studio");
    assert_eq!(settings["language"], "pt");

    // Start & cancel job
    let start_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/jobs")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({ "kind": "demo", "label": "Index workspace", "steps": 10 }).to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(start_res.status(), StatusCode::ACCEPTED);
    let started = json_body(start_res).await;
    let job_id = started["id"].as_str().unwrap();

    let cancel_res = app
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri(format!("/v1/jobs/{job_id}/cancel"))
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cancel_res.status(), StatusCode::OK);
    let cancelled = json_body(cancel_res).await;
    assert_eq!(cancelled["status"], "cancelled");
}
