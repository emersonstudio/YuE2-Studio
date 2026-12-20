//! End-to-end HTTP + SQLite integration tests for studio-server.

use std::time::Duration;

use axum::{
    body::Body,
    http::{Method, Request, StatusCode, header},
};
use serde_json::{Value, json};
use studio_core::{APP_ID, paths::RuntimePaths};
use studio_server::{AppState, build_router, db::Store};
use tower::ServiceExt;

fn test_app() -> (axum::Router, tempfile::TempDir) {
    let dir = tempfile::tempdir().expect("temp dir");
    let paths = RuntimePaths::from_root(dir.path().to_path_buf(), true);
    let store = Store::open_in_memory().expect("in-memory sqlite");
    (build_router(AppState::from_store(store, paths)), dir)
}

async fn json_body(response: axum::response::Response) -> Value {
    let bytes = axum::body::to_bytes(response.into_body(), usize::MAX)
        .await
        .expect("read body");
    serde_json::from_slice(&bytes).expect("parse json")
}

#[tokio::test]
async fn health_endpoint_reports_native_service_identity() {
    let (app, _dir) = test_app();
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
    assert!(body["models_dir"].as_str().is_some());
    assert!(!body["engines"].as_array().unwrap().is_empty());
}

#[tokio::test]
async fn items_crud_and_journal_flow() {
    let (app, _dir) = test_app();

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

    let journal_res = app
        .clone()
        .oneshot(Request::get("/v1/journal").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(journal_res.status(), StatusCode::OK);
    let journal = json_body(journal_res).await;
    assert!(!journal.as_array().unwrap().is_empty());

    let delete_req = Request::builder()
        .method(Method::DELETE)
        .uri(format!("/v1/items/{id}"))
        .body(Body::empty())
        .unwrap();
    let delete_res = app.clone().oneshot(delete_req).await.unwrap();
    assert_eq!(delete_res.status(), StatusCode::NO_CONTENT);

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
    let (app, _dir) = test_app();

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
                        "local_openai_base_url": "http://127.0.0.1:8080/v1",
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

#[tokio::test]
async fn ai_models_install_credentials_and_inference_flow() {
    let (app, dir) = test_app();

    // Place a local .gguf file in data/models/ and confirm /v1/ai/local/status discovers it
    let gguf_dir = dir.path().join("models").join("local-llama");
    std::fs::create_dir_all(&gguf_dir).unwrap();
    std::fs::write(gguf_dir.join("qwen-local.gguf"), b"GGUF-test-weights").unwrap();

    let local_status = json_body(
        app.clone()
            .oneshot(
                Request::get("/v1/ai/local/status")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap(),
    )
    .await;
    assert_eq!(local_status["discovered_models"].as_array().unwrap().len(), 1);
    assert_eq!(
        local_status["discovered_models"][0]["name"],
        "qwen-local.gguf"
    );

    // Hardware & catalog discovery
    let hw_res = app
        .clone()
        .oneshot(Request::get("/v1/ai/hardware").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(hw_res.status(), StatusCode::OK);
    let hw = json_body(hw_res).await;
    assert!(hw["cpu_cores"].as_u64().unwrap() >= 1);

    let models_res = app
        .clone()
        .oneshot(Request::get("/v1/ai/models").body(Body::empty()).unwrap())
        .await
        .unwrap();
    assert_eq!(models_res.status(), StatusCode::OK);
    let models = json_body(models_res).await;
    assert!(models.as_array().unwrap().len() >= 3);

    // Install catalog model and wait for completion
    let install_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/ai/models/local-llm-light-q4/install")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(install_res.status(), StatusCode::ACCEPTED);

    tokio::time::sleep(Duration::from_millis(600)).await;

    let models_after = json_body(
        app.clone()
            .oneshot(Request::get("/v1/ai/models").body(Body::empty()).unwrap())
            .await
            .unwrap(),
    )
    .await;
    let light = models_after
        .as_array()
        .unwrap()
        .iter()
        .find(|m| m["id"] == "local-llm-light-q4")
        .unwrap();
    assert_eq!(light["install_state"], "installed");

    // Spin up a real loopback stub mimicking local llama-server / Ollama /v1/chat/completions
    let fake_llama = axum::Router::new().route(
        "/v1/chat/completions",
        axum::routing::post(|| async {
            axum::Json(json!({
                "choices": [{
                    "message": { "role": "assistant", "content": "Hello from local model!" }
                }]
            }))
        }),
    );
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap();
    let addr = listener.local_addr().unwrap();
    tokio::spawn(async move {
        let _ = axum::serve(listener, fake_llama).await;
    });

    // Point settings.local_openai_base_url at our loopback model server while keeping mode = local
    let put_settings = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/v1/settings")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "display_name": "Local Studio",
                        "language": "en",
                        "theme": "dark",
                        "telemetry_enabled": false,
                        "local_context_size": 4096,
                        "local_openai_base_url": format!("http://{addr}/v1"),
                        "provider_selections": [{
                            "capability": "text_generation",
                            "mode": "local",
                            "local_engine": "local-llama",
                            "local_model": "qwen-local.gguf"
                        }]
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(put_settings.status(), StatusCode::OK);

    // Local inference talks over HTTP to the local model endpoint and persists run to SQLite
    let infer_res = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::POST)
                .uri("/v1/ai/infer")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(
                    json!({
                        "capability": "text_generation",
                        "prompt": "Summarize the desktop architecture."
                    })
                    .to_string(),
                ))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(infer_res.status(), StatusCode::OK);
    let run = json_body(infer_res).await;
    assert_eq!(run["execution_mode"], "local");
    assert_eq!(run["response"], "Hello from local model!");

    let runs_res = app
        .clone()
        .oneshot(Request::get("/v1/ai/runs").body(Body::empty()).unwrap())
        .await
        .unwrap();
    let runs = json_body(runs_res).await;
    assert_eq!(runs.as_array().unwrap().len(), 1);

    // Server-side credential status never returns raw API key
    let cred_put = app
        .clone()
        .oneshot(
            Request::builder()
                .method(Method::PUT)
                .uri("/v1/ai/credentials/local-openai")
                .header(header::CONTENT_TYPE, "application/json")
                .body(Body::from(json!({ "api_key": "sk-secret-local" }).to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(cred_put.status(), StatusCode::OK);
    let cred_body = json_body(cred_put).await;
    assert_eq!(cred_body["configured"], true);
    assert!(!cred_body.to_string().contains("sk-secret-local"));

    // Uninstall local catalog model cleanly
    let del_res = app
        .oneshot(
            Request::builder()
                .method(Method::DELETE)
                .uri("/v1/ai/models/local-llm-light-q4")
                .body(Body::empty())
                .unwrap(),
        )
        .await
        .unwrap();
    assert_eq!(del_res.status(), StatusCode::NO_CONTENT);
}
