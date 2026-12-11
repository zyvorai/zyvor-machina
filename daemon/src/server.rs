// Copyright 2026 Zyvor AI Labs · https://zyvor.dev
// SPDX-License-Identifier: LicenseRef-Zyvor-Production-2.0

use axum::extract::Extension;
use axum::middleware;
use axum::Router;
use http::header;
use http::HeaderValue;
use machina_core::{LibvirtManager, MachinaConfig};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tokio::sync::Semaphore;
use tower::ServiceBuilder;
use tower_http::classify::ServerErrorsFailureClass;
use tower_http::services::{ServeDir, ServeFile};
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::trace::TraceLayer;

use crate::auth::{self, SessionStore};
use crate::daemon_stats::DaemonStats;
use crate::http_metrics::{self, HttpMetrics};
use crate::job_registry::JobRegistry;
use crate::metrics_history::MetricsHistoryStore;
use crate::obs_workers::ObservabilityWorkers;
use crate::routes;
use crate::sprite_registry::{self, SpriteRegistry};
use crate::terminal::{self, TerminalSessionStore};
use crate::vessel_handle::VesselHandle;

pub async fn create_app(manager: LibvirtManager, config: MachinaConfig) -> Router {
    let web_dir = find_web_dist();
    let mut session_store = SessionStore::new(
        config.auth.max_sessions_global,
        config.auth.max_sessions_per_user,
    );
    if let Some(path) = auth::session_file_from_env() {
        session_store = session_store.persist_to(path);
    }
    let daemon_stats = Arc::new(DaemonStats::new({
        let s = session_store.clone();
        move || s.active_session_count()
    }));
    let http_metrics = Arc::new(HttpMetrics::new());
    let metrics_history_store = MetricsHistoryStore::new(config.metrics_history.max_points);
    let obs_workers = Arc::new(ObservabilityWorkers::new());
    obs_workers.start(
        &manager,
        &config,
        &metrics_history_store,
        &daemon_stats,
        &http_metrics,
    );
    let terminal_store = TerminalSessionStore::new();
    let console_session_store = routes::consolehub::ConsoleSessionStore::new();
    let vessel_handle = VesselHandle::from_config(&config.vessel).await;
    let ssh_terminal_cfg = config.ssh_terminal.clone();
    let mut auth_cfg = config.auth.clone();
    // Mirrors main.rs's bind_rustls-vs-plain-TCP decision so `machina_session`'s `Secure`
    // attribute (see auth.rs cookie-setting handlers) matches how this instance is actually
    // being served — never set on plain HTTP (browsers would just drop the cookie), always
    // set when TLS is really on.
    auth_cfg.tls_enabled = config.tls.is_effectively_enabled();
    let k8s_inventory_history_cfg = Arc::new(config.k8s_inventory_history.clone());

    let terminal_api = terminal::http_routes()
        .layer(Extension(terminal_store.clone()))
        .layer(Extension(ssh_terminal_cfg.clone()));

    let job_registry = std::sync::Arc::new(JobRegistry::new());
    let event_bus = std::sync::Arc::new(crate::routes::events::EventBus::new(256));
    let vib_build_slots = Arc::new(Semaphore::new(
        config.libvirt.virt_image_build_max_concurrent.max(1),
    ));
    let sprite_registry = std::sync::Arc::new(SpriteRegistry::new());
    sprite_registry::spawn_reaper(manager.clone(), (*sprite_registry).clone());

    // All routes under /api/v1 — auth routes skip middleware internally
    let api = routes::api_routes()
        .merge(terminal_api)
        .merge(auth::auth_routes(session_store.clone(), auth_cfg))
        .layer(Extension(console_session_store.clone()))
        .layer(Extension(job_registry))
        .layer(Extension(sprite_registry))
        .layer(Extension(event_bus))
        .layer(Extension(vessel_handle.clone()))
        .layer(Extension(vib_build_slots))
        .layer(Extension(k8s_inventory_history_cfg.clone()))
        .layer(Extension(daemon_stats.clone()))
        .layer(Extension(http_metrics.clone()))
        .layer(Extension(metrics_history_store.clone()))
        .layer(Extension(obs_workers.clone()))
        .route_layer(middleware::from_fn_with_state(
            session_store.clone(),
            auth::auth_middleware,
        ))
        .with_state(manager.clone());

    // WebSocket routes use single-use token auth via ?token= query parameter.
    // Clients first POST /api/v1/ws-token to get a short-lived token.
    let ws = routes::websocket_routes()
        .route_layer(middleware::from_fn_with_state(
            session_store.clone(),
            auth::ws_auth_middleware,
        ))
        .layer(Extension(terminal_store))
        .layer(Extension(ssh_terminal_cfg))
        .layer(Extension(vessel_handle))
        .with_state(manager);

    let mut router = Router::new().nest("/api/v1", api).nest("/ws/v1", ws);

    if let Some(novnc_dir) = find_novnc() {
        tracing::info!("Serving noVNC from {}", novnc_dir.display());
        router = router.nest_service("/novnc", ServeDir::new(&novnc_dir));
    }

    // Serve spice-html5 for SPICE console
    if let Some(spice_dir) = find_spice_html5() {
        tracing::info!("Serving spice-html5 from {}", spice_dir.display());
        router = router.nest_service("/spice-html5", ServeDir::new(&spice_dir));
    }

    if let Some(dir) = web_dir {
        tracing::info!("Serving web UI from {}", dir.display());
        let index = dir.join("index.html");
        // Avoid stale SPA shells after upgrades (hashed asset names change; old index.html must not linger in cache).
        // `npm run build` writes a .br and .gz next to each text asset; ServeDir picks one when the browser accepts it.
        let static_ui = ServiceBuilder::new()
            .layer(middleware::from_fn(json_not_found_for_api_paths))
            .layer(middleware::from_fn(static_cache_control))
            .service(
                ServeDir::new(&dir)
                    .precompressed_br()
                    .precompressed_gzip()
                    .fallback(ServeFile::new(index)),
            );
        router = router.fallback_service(static_ui);
    } else {
        router = router.fallback(json_not_found_handler);
    }

    // Outermost layer is listed last: Trace → Extension → record_request → routes.
    router
        .layer(middleware::from_fn(http_metrics::record_request))
        .layer(Extension(http_metrics))
        .layer(middleware::from_fn(security_headers))
        .layer(middleware::from_fn(reject_nul_bytes))
        .layer(TraceLayer::new_for_http().on_failure(log_failed_response))
        // Prevent MIME-sniffing on API responses and served static assets.
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
}

/// True for the build's content-hashed files (`/assets/<name>-<hash>.<ext>`): their name changes whenever their bytes do.
fn is_hashed_asset(path: &str) -> bool {
    let Some(name) = path.strip_prefix("/assets/") else {
        return false;
    };
    if name.contains('/') {
        return false;
    }
    let stem = name.split('.').next().unwrap_or("");
    let hash = stem.rsplit('-').next().unwrap_or("");
    stem.contains('-')
        && hash.len() >= 8
        && hash.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Hashed assets are cached for a year; everything else (index.html, theme-boot.js, the SPA fallback) is revalidated so an
/// upgrade is picked up. Only a real file gets the long lifetime: not an error, and not the SPA's index.html fallback for a missing name.
async fn static_cache_control(
    req: http::Request<axum::body::Body>,
    next: middleware::Next,
) -> axum::response::Response {
    let immutable = is_hashed_asset(req.uri().path());
    let mut resp = next.run(req).await;
    // A missing asset falls back to index.html with a 200: that must not be cached as if it were the script.
    let is_html = resp
        .headers()
        .get(header::CONTENT_TYPE)
        .and_then(|v| v.to_str().ok())
        .is_some_and(|v| v.starts_with("text/html"));
    let value = if immutable && resp.status() == http::StatusCode::OK && !is_html {
        "public, max-age=31536000, immutable"
    } else {
        "no-cache, must-revalidate"
    };
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static(value));
    // The same URL is served as identity, gzip or brotli depending on the request, so a shared cache must key on it.
    let varies = resp.headers().get_all(header::VARY).iter().any(|v| {
        v.to_str()
            .is_ok_and(|v| v.to_ascii_lowercase().contains("accept-encoding"))
    });
    if !varies {
        resp.headers_mut()
            .append(header::VARY, HeaderValue::from_static("accept-encoding"));
    }
    resp
}

/// Content-Security-Policy for the embedded web UI and API responses. The UI ships no inline
/// scripts (the theme bootstrap is the external `/theme-boot.js`); inline *styles* are allowed
/// because React and the charting code set `style` attributes. `connect-src` allows
/// ws(s)/http(s) because the console and platform pages open WebSockets and may call a
/// direct controller URL saved in Platform Settings.
const UI_CSP: &str = "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data: blob:; font-src 'self' data:; \
connect-src 'self' ws: wss: http: https:; worker-src 'self' blob:; frame-src 'self'; \
object-src 'none'; base-uri 'self'; form-action 'self'; frame-ancestors 'none'";

/// Browser hardening headers on every response. `/spice-html5/` is the one same-origin page the
/// UI embeds in an iframe (and a third-party static bundle we do not control), so it is
/// frameable by this origin only and carries no CSP; everything else cannot be framed at all.
async fn security_headers(
    req: http::Request<axum::body::Body>,
    next: middleware::Next,
) -> axum::response::Response {
    let spice = req.uri().path().starts_with("/spice-html5");
    let mut resp = next.run(req).await;
    let h = resp.headers_mut();
    h.insert(
        header::X_FRAME_OPTIONS,
        HeaderValue::from_static(if spice { "SAMEORIGIN" } else { "DENY" }),
    );
    h.insert(
        header::REFERRER_POLICY,
        HeaderValue::from_static("no-referrer"),
    );
    if !spice {
        h.insert(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(UI_CSP),
        );
    }
    resp
}

/// True for paths that must never be answered with the SPA shell: the REST/WebSocket
/// namespaces (an unknown API path is a 404, not an HTML page) and the root `/metrics`
/// (the Prometheus scrape lives at the authenticated `/api/v1/prometheus`).
fn is_non_spa_path(path: &str) -> bool {
    ["/api", "/ws", "/metrics"].iter().any(|p| {
        path == *p
            || path
                .strip_prefix(p)
                .is_some_and(|rest| rest.starts_with('/'))
    })
}

/// True when the raw path or query carries a percent-encoded NUL (`%00`).
fn uri_has_nul(uri: &http::Uri) -> bool {
    let has = |s: &str| s.to_ascii_lowercase().contains("%00");
    has(uri.path()) || uri.query().is_some_and(has)
}

/// A NUL in a path or query reaches libvirt's C-string calls, where the `virt` crate unwraps
/// the conversion and panics the worker (HTTP 500 "task panicked"). No resource name or
/// filter can contain one, so refuse the request up front.
async fn reject_nul_bytes(
    req: axum::extract::Request,
    next: middleware::Next,
) -> axum::response::Response {
    use axum::response::IntoResponse;
    if uri_has_nul(req.uri()) {
        return (
            http::StatusCode::BAD_REQUEST,
            axum::Json(serde_json::json!({
                "error": "The request path or query contains a NUL character (%00)",
                "error_code": "invalid_request",
            })),
        )
            .into_response();
    }
    next.run(req).await
}

fn json_not_found() -> axum::response::Response {
    use axum::response::IntoResponse;
    (
        http::StatusCode::NOT_FOUND,
        axum::Json(serde_json::json!({
            "error": "Not found",
            "error_code": "not_found",
        })),
    )
        .into_response()
}

async fn json_not_found_handler() -> axum::response::Response {
    json_not_found()
}

/// Wraps the static/SPA service: unknown API-ish paths get the standard JSON error envelope
/// instead of `index.html`; real SPA client routes still fall through to the shell.
async fn json_not_found_for_api_paths(
    req: axum::extract::Request,
    next: middleware::Next,
) -> axum::response::Response {
    if is_non_spa_path(req.uri().path()) {
        return json_not_found();
    }
    next.run(req).await
}

/// Failure logger for the trace layer. 501/503 mean "this host lacks the tool/feature or the
/// dependency is not ready" (an environment fact, already explained in the JSON body), so they
/// log at WARN; every other 5xx and transport failures stay at ERROR.
fn log_failed_response(class: ServerErrorsFailureClass, latency: Duration, _span: &tracing::Span) {
    let ms = latency.as_millis();
    match class {
        ServerErrorsFailureClass::StatusCode(c)
            if c == http::StatusCode::NOT_IMPLEMENTED
                || c == http::StatusCode::SERVICE_UNAVAILABLE =>
        {
            tracing::warn!(
                status = c.as_u16(),
                latency_ms = ms as u64,
                "response unavailable on this host"
            );
        }
        other => {
            tracing::error!(classification = %other, latency_ms = ms as u64, "response failed")
        }
    }
}

fn find_web_dist() -> Option<PathBuf> {
    let exe_dir = std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.to_path_buf()));
    let mut candidates = vec![
        PathBuf::from("/usr/local/share/machina/web"),
        PathBuf::from("/usr/share/machina/web"),
    ];
    if let Some(ref exe) = exe_dir {
        candidates.push(exe.join("web/dist"));
    }
    candidates.push(PathBuf::from("web/dist"));
    candidates.push(PathBuf::from("../web/dist"));
    candidates
        .into_iter()
        .find(|p| p.join("index.html").exists())
}

fn find_spice_html5() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("/usr/share/spice-html5"),
        PathBuf::from("/usr/local/share/spice-html5"),
    ];
    candidates
        .into_iter()
        .find(|p| p.join("spice.html").exists() || p.join("spice_auto.html").exists())
}

fn find_novnc() -> Option<PathBuf> {
    let candidates = [
        PathBuf::from("/usr/share/novnc"),
        PathBuf::from("/usr/local/share/novnc"),
        PathBuf::from("/usr/share/noVNC"),
    ];
    candidates.into_iter().find(|p| p.join("vnc.html").exists())
}

#[cfg(test)]
mod tests {
    use super::*;
    use axum::body::Body;
    use axum::routing::get;
    use http::Request;
    use tower::ServiceExt;

    #[test]
    fn nul_in_path_or_query_is_detected() {
        for u in [
            "/api/v1/vms/%00",
            "/api/v1/vms/a%00b/snapshots",
            "/api/v1/vms?q=%00",
            "/x?a=1&b=%2500%00",
        ] {
            assert!(uri_has_nul(&u.parse().unwrap()), "{u}");
        }
        for u in [
            "/api/v1/vms/web-01",
            "/api/v1/vms?q=100%25",
            "/api/v1/vms/a%2000",
        ] {
            assert!(!uri_has_nul(&u.parse().unwrap()), "{u}");
        }
    }

    #[test]
    fn non_spa_paths() {
        for p in [
            "/api",
            "/api/v1/nope",
            "/api/v2/x",
            "/ws/v1/x",
            "/metrics",
            "/metrics/x",
        ] {
            assert!(is_non_spa_path(p), "{p}");
        }
        for p in [
            "/",
            "/vms",
            "/apiary",
            "/metrics-dashboard",
            "/settings/api",
            "/wsx",
        ] {
            assert!(!is_non_spa_path(p), "{p}");
        }
    }

    #[test]
    fn only_content_hashed_assets_are_immutable() {
        for p in [
            "/assets/index-BjK4hDE7.js",
            "/assets/vm-BRHi4g5F.js",
            "/assets/index-DEgF4ejb.css",
            "/assets/a-b-c_D1e2F3g4.js",
        ] {
            assert!(is_hashed_asset(p), "{p}");
        }
        for p in [
            "/",
            "/index.html",
            "/theme-boot.js",
            "/assets/",
            "/assets/x.js",
            "/assets/index-short.js",
            "/assets/sub/index-BjK4hDE7.js",
            "/novnc/app-BjK4hDE7.js",
            "/api/v1/assets/index-BjK4hDE7.js",
        ] {
            assert!(!is_hashed_asset(p), "{p}");
        }
    }

    #[tokio::test]
    async fn unknown_api_is_json_404_and_spa_routes_get_index() {
        let dir = std::env::temp_dir().join(format!("machina-spa-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("index.html"), "<html>spa</html>").unwrap();
        let static_ui = ServiceBuilder::new()
            .layer(middleware::from_fn(json_not_found_for_api_paths))
            .service(ServeDir::new(&dir).fallback(ServeFile::new(dir.join("index.html"))));
        let app = Router::new()
            .nest(
                "/api/v1",
                Router::new().route("/health", get(|| async { "ok" })),
            )
            .fallback_service(static_ui);
        let get_path = |p: &'static str| {
            let app = app.clone();
            async move {
                let resp = app
                    .oneshot(Request::builder().uri(p).body(Body::empty()).unwrap())
                    .await
                    .unwrap();
                let st = resp.status();
                let b = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
                (st, String::from_utf8_lossy(&b).to_string())
            }
        };
        let (st, body) = get_path("/api/v1/does-not-exist").await;
        assert_eq!(st, http::StatusCode::NOT_FOUND);
        let v: serde_json::Value = serde_json::from_str(&body).unwrap();
        assert_eq!(v["error_code"], "not_found");
        assert_eq!(
            get_path("/api/v1/health").await,
            (http::StatusCode::OK, "ok".into())
        );
        assert_eq!(get_path("/metrics").await.0, http::StatusCode::NOT_FOUND);
        let (st, body) = get_path("/vms/some-vm").await;
        assert_eq!(st, http::StatusCode::OK);
        assert!(body.contains("spa"));
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn static_ui_serves_precompressed_assets_and_caches_only_hashed_ones() {
        let dir = std::env::temp_dir().join(format!("machina-pre-test-{}", std::process::id()));
        std::fs::create_dir_all(dir.join("assets")).unwrap();
        std::fs::write(dir.join("index.html"), "<html>spa</html>").unwrap();
        std::fs::write(dir.join("assets/app-AbCd1234.js"), "plain js").unwrap();
        std::fs::write(dir.join("assets/app-AbCd1234.js.br"), "brotli bytes").unwrap();
        std::fs::write(dir.join("assets/app-AbCd1234.js.gz"), "gzip bytes").unwrap();
        let static_ui = ServiceBuilder::new()
            .layer(middleware::from_fn(json_not_found_for_api_paths))
            .layer(middleware::from_fn(static_cache_control))
            .service(
                ServeDir::new(&dir)
                    .precompressed_br()
                    .precompressed_gzip()
                    .fallback(ServeFile::new(dir.join("index.html"))),
            );
        let app = Router::new().fallback_service(static_ui);
        let get = |p: &'static str, enc: &'static str| {
            let app = app.clone();
            async move {
                let resp = app
                    .oneshot(
                        Request::builder()
                            .uri(p)
                            .header("accept-encoding", enc)
                            .body(Body::empty())
                            .unwrap(),
                    )
                    .await
                    .unwrap();
                let h = |n: &str| {
                    resp.headers()
                        .get(n)
                        .map(|v| v.to_str().unwrap().to_string())
                        .unwrap_or_default()
                };
                let out = (h("content-encoding"), h("cache-control"), h("content-type"));
                let body = axum::body::to_bytes(resp.into_body(), 4096).await.unwrap();
                (out, String::from_utf8_lossy(&body).to_string())
            }
        };
        let (h, body) = get("/assets/app-AbCd1234.js", "gzip, br").await;
        assert_eq!(h.0, "br");
        assert_eq!(body, "brotli bytes");
        assert_eq!(h.1, "public, max-age=31536000, immutable");
        assert!(h.2.contains("javascript"), "{}", h.2);
        let (h, body) = get("/assets/app-AbCd1234.js", "gzip").await;
        assert_eq!((h.0.as_str(), body.as_str()), ("gzip", "gzip bytes"));
        let (h, body) = get("/assets/app-AbCd1234.js", "identity").await;
        assert_eq!((h.0.as_str(), body.as_str()), ("", "plain js"));
        // the SPA shell and a missing asset are never pinned in a cache
        assert_eq!(get("/", "br").await.0 .1, "no-cache, must-revalidate");
        assert_eq!(
            get("/assets/gone-AbCd1234.js", "br").await.0 .1,
            "no-cache, must-revalidate"
        );
        // every response says it depends on Accept-Encoding, exactly once
        for (p, enc) in [
            ("/assets/app-AbCd1234.js", "br"),
            ("/assets/app-AbCd1234.js", "identity"),
            ("/", "gzip"),
        ] {
            let resp = app
                .clone()
                .oneshot(
                    Request::builder()
                        .uri(p)
                        .header("accept-encoding", enc)
                        .body(Body::empty())
                        .unwrap(),
                )
                .await
                .unwrap();
            let vary: Vec<_> = resp
                .headers()
                .get_all("vary")
                .iter()
                .map(|v| v.to_str().unwrap().to_ascii_lowercase())
                .collect();
            assert_eq!(
                vary.iter()
                    .filter(|v| v.contains("accept-encoding"))
                    .count(),
                1,
                "{p} {enc}: {vary:?}"
            );
        }
        std::fs::remove_dir_all(&dir).ok();
    }

    #[tokio::test]
    async fn security_headers_deny_framing_except_for_spice_and_set_csp() {
        let app = Router::new()
            .route("/", get(|| async { "ok" }))
            .route("/spice-html5/x", get(|| async { "ok" }))
            .layer(middleware::from_fn(security_headers));
        let hdrs = |p: &'static str| {
            let app = app.clone();
            async move {
                app.oneshot(Request::builder().uri(p).body(Body::empty()).unwrap())
                    .await
                    .unwrap()
                    .headers()
                    .clone()
            }
        };
        let h = hdrs("/").await;
        assert_eq!(h[header::X_FRAME_OPTIONS], "DENY");
        assert_eq!(h[header::REFERRER_POLICY], "no-referrer");
        let csp = h[header::CONTENT_SECURITY_POLICY].to_str().unwrap();
        assert!(csp.contains("script-src 'self';") || csp.contains("script-src 'self' "));
        assert!(csp.contains("frame-ancestors 'none'"));
        assert!(!csp.contains("script-src 'self' 'unsafe-inline'"));
        let h = hdrs("/spice-html5/x").await;
        assert_eq!(h[header::X_FRAME_OPTIONS], "SAMEORIGIN");
        assert!(h.get(header::CONTENT_SECURITY_POLICY).is_none());
    }
}
