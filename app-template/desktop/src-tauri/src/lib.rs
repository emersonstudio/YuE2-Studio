//! Native Tauri 2 desktop shell.
//!
//! Hosts the local Axum service in-process on loopback `127.0.0.1` so the
//! packaged application ships as a single executable with zero Node.js or
//! Python runtime dependencies. If a compatible service is already listening
//! (e.g., started separately during development), the shell attaches to it.

use std::{
    io::{Read, Write},
    net::{Ipv4Addr, SocketAddrV4, TcpStream},
    sync::OnceLock,
    time::{Duration, Instant},
};

use studio_core::{APP_ID, APP_NAME, PORT_ENV_VAR, parse_configured_port};
use tauri::{Manager, WebviewUrl, WebviewWindowBuilder};

static STUDIO_PORT: OnceLock<u16> = OnceLock::new();

fn studio_port() -> u16 {
    *STUDIO_PORT.get_or_init(|| {
        parse_configured_port(std::env::var(PORT_ENV_VAR).ok().as_deref())
    })
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum ServiceReadiness {
    NotListening,
    Compatible,
    UnknownListener,
}

fn is_compatible_health(body: &str) -> bool {
    serde_json::from_str::<serde_json::Value>(body).is_ok_and(|health| {
        health["status"] == "ok" && health["runtime"] == "native" && health["app"] == APP_ID
    })
}

fn probe_health(port: u16, timeout: Duration) -> ServiceReadiness {
    let addr = SocketAddrV4::new(Ipv4Addr::LOCALHOST, port);
    let Ok(mut stream) = TcpStream::connect_timeout(&addr.into(), timeout) else {
        return ServiceReadiness::NotListening;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));

    let request = format!(
        "GET /health HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    );
    if stream.write_all(request.as_bytes()).is_err() {
        return ServiceReadiness::UnknownListener;
    }

    let mut raw = String::new();
    if stream.read_to_string(&mut raw).is_err() {
        return ServiceReadiness::UnknownListener;
    }

    let Some((headers, body)) = raw.split_once("\r\n\r\n") else {
        return ServiceReadiness::UnknownListener;
    };

    if headers.starts_with("HTTP/1.1 200") || headers.starts_with("HTTP/1.0 200") {
        if is_compatible_health(body.trim()) {
            return ServiceReadiness::Compatible;
        }
    }

    ServiceReadiness::UnknownListener
}

fn wait_until_ready(port: u16, timeout: Duration) -> bool {
    let started = Instant::now();
    while started.elapsed() < timeout {
        if probe_health(port, Duration::from_millis(350)) == ServiceReadiness::Compatible {
            return true;
        }
        std::thread::sleep(Duration::from_millis(120));
    }
    false
}

/// Runs before the first frontend module executes.
/// Injecting `null` forces the frontend into fail-closed offline mode instead
/// of falling back to an unverified listener.
fn service_initialization_script(port: Option<u16>, dev_origin: Option<&str>) -> String {
    let port_json = serde_json::json!(port);
    let dev_origin_json = serde_json::json!(dev_origin);
    format!(
        r#"if (window === window.top && (
            location.hostname === 'tauri.localhost' ||
            (location.protocol === 'tauri:' && location.hostname === 'localhost') ||
            location.origin === {dev_origin_json}
        )) {{
            Object.defineProperty(window, '__STUDIO_SERVICE_PORT__', {{ value: {port_json} }});
        }}"#
    )
}

fn ensure_local_service(port: u16) -> Option<u16> {
    match probe_health(port, Duration::from_millis(400)) {
        ServiceReadiness::Compatible => return Some(port),
        ServiceReadiness::UnknownListener => {
            eprintln!(
                "[{APP_ID}] 127.0.0.1:{port} is already occupied by another process. \
                 Set {PORT_ENV_VAR} to a free port before relaunching."
            );
            return None;
        }
        ServiceReadiness::NotListening => {}
    }

    std::thread::spawn(move || {
        let runtime = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build();
        match runtime {
            Ok(rt) => {
                if let Err(err) = rt.block_on(studio_server::serve_on_port(port)) {
                    eprintln!("[{APP_ID}] embedded service stopped with error: {err:#}");
                }
            }
            Err(err) => {
                eprintln!("[{APP_ID}] failed to initialize Tokio runtime: {err}");
            }
        }
    });

    if wait_until_ready(port, Duration::from_secs(10)) {
        Some(port)
    } else {
        eprintln!("[{APP_ID}] embedded service did not become ready on 127.0.0.1:{port}");
        None
    }
}

#[tauri::command]
fn restart_service() -> Result<u16, String> {
    let port = studio_port();
    ensure_local_service(port)
        .ok_or_else(|| format!("Local studio service unavailable on 127.0.0.1:{port}"))
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let port = studio_port();
    let verified_port = ensure_local_service(port);
    let dev_origin = cfg!(debug_assertions).then_some("http://127.0.0.1:3891");
    let init_script = service_initialization_script(verified_port, dev_origin);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_single_instance::init(|app, _args, _cwd| {
            if let Some(window) = app.get_webview_window("main") {
                let _ = window.unminimize();
                let _ = window.show();
                let _ = window.set_focus();
            }
        }))
        .plugin(tauri_plugin_window_state::Builder::default().build())
        .invoke_handler(tauri::generate_handler![restart_service])
        .setup(move |app| {
            WebviewWindowBuilder::new(app, "main", WebviewUrl::App("index.html".into()))
                .title(APP_NAME)
                .inner_size(1360.0, 880.0)
                .min_inner_size(960.0, 640.0)
                .resizable(true)
                .initialization_script(&init_script)
                .build()?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running desktop studio shell");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn health_check_matches_only_this_app() {
        assert!(is_compatible_health(
            r#"{"status":"ok","runtime":"native","app":"studio-template"}"#
        ));
        assert!(!is_compatible_health(
            r#"{"status":"ok","runtime":"native","app":"other-app"}"#
        ));
        assert!(!is_compatible_health("not-json"));
    }

    #[test]
    fn initialization_script_embeds_verified_port_or_null() {
        let ok = service_initialization_script(Some(8891), Some("http://127.0.0.1:3891"));
        assert!(ok.contains("__STUDIO_SERVICE_PORT__"));
        assert!(ok.contains("8891"));

        let blocked = service_initialization_script(None, None);
        assert!(blocked.contains("value: null"));
    }
}
