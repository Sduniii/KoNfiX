pub mod auth;
pub mod routes_bus;
pub mod routes_catalog;
pub mod routes_knx;
pub mod routes_project;
pub mod routes_topology;

pub use auth::*;
pub use routes_bus::*;
pub use routes_catalog::*;
pub use routes_knx::*;
pub use routes_project::*;
pub use routes_topology::*;

use crate::diagnostics::DiagnosticsManager;
use crate::knxnet_ip::KnxNetManager;
use crate::knxprod::CatalogManager;
use crate::model::*;
use crate::programming::ProgrammingJobManager;
use crate::recorder::TelegramRecorder;
use crate::simulator::Simulator;
use crate::storage::StorageManager;
use axum::{
    http::{header, Method, StatusCode},
    response::IntoResponse,
    routing::{get, patch, post},
    Json, Router,
};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;

#[derive(Clone)]
pub struct AppState {
    pub project: Arc<RwLock<Project>>,
    pub simulator: Arc<Simulator>,
    pub knx_manager: Arc<KnxNetManager>,
    pub diagnostics: Arc<DiagnosticsManager>,
    pub catalog: Arc<CatalogManager>,
    pub programming: Arc<ProgrammingJobManager>,
    pub storage: Arc<StorageManager>,
    pub recorder: Arc<RwLock<TelegramRecorder>>,
    pub save_lock: Arc<tokio::sync::Mutex<()>>,
    pub save_pending: Arc<AtomicBool>,
    pub http_client: reqwest::Client,
}


pub fn create_router(state: AppState) -> Router {
    let api_token = std::env::var("KONFIX_API_TOKEN")
        .ok()
        .map(|t| t.trim().to_string())
        .filter(|t| !t.is_empty());
    create_router_with_token(state, api_token)
}

pub fn create_router_with_token(state: AppState, api_token: Option<String>) -> Router {
    let cors = CorsLayer::new()
        .allow_origin(AllowOrigin::predicate(|origin, _| {
            if let Ok(origin_str) = origin.to_str() {
                // Allow local loopback addresses on any port (Vite dev server, local access, Electron/Tauri)
                if origin_str.starts_with("http://localhost:")
                    || origin_str.starts_with("http://127.0.0.1:")
                    || origin_str.starts_with("http://[::1]:")
                    || origin_str.starts_with("https://localhost:")
                    || origin_str.starts_with("https://127.0.0.1:")
                    || origin_str.starts_with("tauri://")
                    || origin_str.starts_with("http://tauri.localhost")
                    || origin_str.starts_with("https://tauri.localhost")
                    || origin_str == "tauri://localhost"
                    || origin_str == "http://tauri.localhost"
                    || origin_str == "http://localhost"
                    || origin_str == "http://127.0.0.1"
                    || origin_str == "http://[::1]"
                {
                    return true;
                }
                // Allow custom allowed origins configured via environment variable
                if let Ok(allowed) = std::env::var("KONFIX_ALLOWED_ORIGINS") {
                    return allowed.split(',').any(|o| o.trim() == origin_str);
                }
            }
            false
        }))
        .allow_methods([
            Method::GET,
            Method::POST,
            Method::PATCH,
            Method::PUT,
            Method::DELETE,
            Method::OPTIONS,
        ])
        .allow_headers([
            header::CONTENT_TYPE,
            header::AUTHORIZATION,
            header::ACCEPT,
            header::ORIGIN,
        ]);

    let mut router = Router::new()
        .route("/api/version", get(handle_get_version))
        .route(
            "/api/project",
            get(get_project)
                .post(update_project)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/api/project/positions", patch(handle_patch_positions))
        .route("/api/project/blocks", post(handle_add_block))
        .route("/api/project/blocks/delete", post(handle_delete_blocks))
        .route("/api/project/summary", get(handle_project_summary))
        .route("/api/project/auto-route", post(trigger_auto_route))
        .route("/api/project/export/ets-csv", get(export_ets_csv))
        .route("/api/project/export/ets-xml", get(export_ets_xml))
        .route("/api/project/export/knxproj", get(export_knxproj_get).post(export_knxproj_post))
        .route("/api/devices/by-address/:address", get(handle_get_device_by_address))
        .route("/api/knx/read", post(handle_knx_read_group_address))
        .route("/api/storage/settings", get(handle_storage_get_settings).post(handle_storage_update_settings))
        .route("/api/storage/projects", get(handle_storage_list_projects))
        .route(
            "/api/storage/projects/save",
            post(handle_storage_save_project)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/api/storage/projects/load", post(handle_storage_load_project))
        .route("/api/storage/projects/new", post(handle_storage_new_project))
        .route("/api/storage/view", get(handle_storage_get_view).post(handle_storage_save_view))
        .route("/api/simulate/action", post(handle_simulate_action))
        .route("/api/knx/discover", get(handle_knx_discover))
        .route("/api/knx/connect", post(handle_knx_connect))
        .route("/api/knx/disconnect", post(handle_knx_disconnect))
        .route("/api/knx/status", get(handle_knx_status))
        .route("/api/knx/keyring/local-files", get(handle_keyring_local_files))
        .route("/api/knx/keyring/decrypt", post(handle_keyring_decrypt))
        .route("/api/knx/connect-keyring", post(handle_knx_connect_keyring))
        .route("/api/knx/import/local-files", get(handle_import_local_files))
        .route("/api/knx/import/csv", post(handle_import_csv))
        .route(
            "/api/knx/import/knxproj",
            post(handle_import_knxproj).layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route("/api/knx/send", post(handle_knx_send_telegram))
        .route("/api/diagnostics/results", get(handle_diag_results))
        .route("/api/diagnostics/progress", get(handle_diag_progress))
        .route("/api/diagnostics/scan/start", post(handle_diag_scan_start))
        .route("/api/diagnostics/scan/stop", post(handle_diag_scan_stop))
        .route("/api/diagnostics/prog-mode/scan", post(handle_diag_prog_mode_scan))
        .route("/api/diagnostics/prog-mode/devices", get(handle_diag_prog_mode_devices))
        .route("/api/diagnostics/device-info", post(handle_diag_device_info))
        .route("/api/diagnostics/program-address", post(handle_diag_program_address))
        .route("/api/catalog/products", get(handle_catalog_products))
        .route("/api/catalog/products/:id", get(handle_catalog_product_detail))
        .route(
            "/api/catalog/import-knxprod",
            post(handle_catalog_import_knxprod).layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route(
            "/api/catalog/import-yaml",
            post(handle_catalog_import_yaml).layer(axum::extract::DefaultBodyLimit::max(16 * 1024 * 1024)),
        )
        .route("/api/catalog/online/search", get(handle_catalog_online_search))
        .route("/api/catalog/online/import", post(handle_catalog_online_import))
        .route("/api/catalog/create-device", post(handle_catalog_create_device))
        .route("/api/catalog/download-default", post(handle_catalog_download_default))
        .route("/api/catalog/sync-project", post(handle_catalog_sync_project))
        .route("/api/devices/:device_id/kos/:ko_number/link-ga", post(handle_device_ko_link_ga))
        .route("/api/devices/:device_id/parameters", axum::routing::put(handle_device_update_parameters))
        .route("/api/devices/:device_id/channels/:channel_id", axum::routing::put(handle_device_update_channel))
        .route("/api/devices/:device_id/position", post(handle_device_position))
        .route("/api/wiring/connect", post(handle_wiring_connect))
        .route("/api/wiring/disconnect", post(handle_wiring_disconnect))
        .route("/api/wiring/disconnect-batch", post(handle_wiring_disconnect_batch))
        .route("/api/topology", get(handle_get_topology))
        .route("/api/topology/areas", post(handle_add_area))
        .route("/api/topology/lines", post(handle_add_line))
        .route("/api/topology/lines/:line_id", axum::routing::put(handle_update_line).delete(handle_delete_line))
        .route("/api/topology/lines/:line_id/filter-table", get(handle_get_filter_table))
        .route("/api/topology/lines/:line_id/audit-coupler", post(handle_audit_line_coupler))
        .route("/api/topology/devices/move", post(handle_move_device))
        .route("/api/topology/validate", get(handle_validate_topology))
        .route("/api/programming/jobs", get(handle_get_programming_jobs).post(handle_create_programming_job))
        .route("/api/programming/jobs/:job_id", axum::routing::delete(handle_cancel_programming_job))
        .route("/api/programming/lines/:line_id/flash-filter-table", post(handle_flash_filter_table))
        .route("/api/devices/:device_id/dirty", get(handle_device_dirty_state))
        .route("/api/devices/:device_id/read-state", post(handle_read_device_live_state))
        .route("/api/devices/:device_id/compare-live", post(handle_device_compare_live))
        .route("/api/devices/:device_id/merge-live", post(handle_device_merge_live))
        .route("/api/devices/:device_id/mark-synced", post(handle_mark_device_synced))
        .route("/api/devices/:device_id/security", post(handle_device_security))
        // Bus Monitor & Recorder
        .route("/api/bus/recorder/start", post(handle_recorder_start))
        .route("/api/bus/recorder/stop", post(handle_recorder_stop))
        .route("/api/bus/recorder/pause", post(handle_recorder_pause))
        .route("/api/bus/recorder/clear", post(handle_recorder_clear))
        .route("/api/bus/recorder/telegrams", get(handle_recorder_telegrams))
        .route("/api/bus/recorder/stats", get(handle_recorder_stats))
        .route("/api/bus/recorder/export", get(handle_recorder_export))
        .route("/api/bus/recorder/import", post(handle_recorder_import))
        // Hardware Diagnostics Wizard
        .route("/api/diagnostics/collisions", get(handle_diag_collisions))
        .route("/api/diagnostics/locate", post(handle_diag_locate))
        .route("/api/diagnostics/program-serial", post(handle_diag_program_serial))
        // Project Compare & Merge
        .route(
            "/api/project/parse-preview",
            post(handle_project_parse_preview)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route(
            "/api/project/compare",
            post(handle_project_compare)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        .route(
            "/api/project/merge",
            post(handle_project_merge)
                .layer(axum::extract::DefaultBodyLimit::max(128 * 1024 * 1024)),
        )
        // Topology Diagnostics
        .route("/api/topology/diagnostics", get(handle_topology_diagnostics))
        .route("/ws/bus", get(ws_bus_handler));

    let dist_candidates = ["apps/web/dist", "../apps/web/dist", "../../apps/web/dist", "dist"];
    for dist_dir in dist_candidates {
        if Path::new(dist_dir).exists() {
            router = router.fallback_service(ServeDir::new(dist_dir));
            break;
        }
    }

    let mut app = router
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024));

    if let Some(expected_token) = api_token.filter(|t| !t.is_empty()) {
        let token_arc = Arc::new(expected_token);
        app = app.layer(axum::middleware::from_fn(move |req: axum::extract::Request, next: axum::middleware::Next| {
            let token_arc = token_arc.clone();
            async move {
                let path = req.uri().path();
                let query = req.uri().query();
                let auth_header = req
                    .headers()
                    .get(header::AUTHORIZATION)
                    .and_then(|v| v.to_str().ok());
                if !check_api_token_authorized(path, req.method(), auth_header, query, &token_arc) {
                    return (
                        StatusCode::UNAUTHORIZED,
                        Json(serde_json::json!({ "error": "Nicht autorisiert: gültiges Bearer-Token erforderlich" })),
                    )
                        .into_response();
                }
                next.run(req).await
            }
        }));
    }

    app.layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(cors)
        .with_state(state)
}

pub(super) fn schedule_auto_save(state: &AppState) {
    state.save_pending.store(true, Ordering::SeqCst);
    let Ok(initial_guard) = state.save_lock.clone().try_lock_owned() else {
        return; // Running background save task will flush the pending update
    };
    let storage = state.storage.clone();
    let project_lock = state.project.clone();
    let save_pending = state.save_pending.clone();
    let save_lock = state.save_lock.clone();
    tokio::spawn(async move {
        let mut guard_opt = Some(initial_guard);
        while let Some(guard) = guard_opt.take() {
            while save_pending.swap(false, Ordering::SeqCst) {
                if !storage.get_settings().await.auto_save {
                    save_pending.store(false, Ordering::SeqCst);
                    return;
                }
                let snapshot = project_lock.read().await.clone();
                if let Err(e) = storage.save_project(&snapshot, None).await {
                    tracing::warn!("Auto-save failed: {}", e);
                }
            }
            drop(guard);
            if save_pending.load(Ordering::SeqCst) {
                guard_opt = save_lock.clone().try_lock_owned().ok();
            }
        }
    });
}

pub(super) async fn auto_save_if_enabled(state: &AppState, _proj: &Project) {
    schedule_auto_save(state);
}

pub(super) fn sanitize_ascii_filename(name: &str, ext: &str) -> String {
    let ascii: String = name
        .chars()
        .map(|c| {
            if c.is_ascii_alphanumeric() || c == '_' || c == '-' || c == '.' {
                c
            } else {
                '_'
            }
        })
        .collect();
    let trimmed = ascii.trim_matches(|c| c == '_' || c == '.');
    let base = if trimmed.is_empty() { "knx_project" } else { trimmed };
    format!("{}.{}", base, ext)
}


pub async fn build_app_state() -> (AppState, Router) {
    let storage = Arc::new(StorageManager::new());

    let initial_project = {
        let settings = storage.get_settings().await;
        let mut loaded = None;

        // 1. Try loading the active project from storage
        if let Some(active_name) = &settings.active_project_name {
            if let Ok(p) = storage.load_project(active_name).await {
                tracing::info!(
                    "Loaded active project '{}' from ~/.konfix ({} GAs, {} devices)",
                    p.name,
                    p.group_addresses.len(),
                    p.devices.len()
                );
                loaded = Some(p);
            }
        }

        // 2. If no active project, try the first project in storage
        if loaded.is_none() {
            if let Ok(projects) = storage.list_projects().await {
                if let Some(first) = projects.first() {
                    if let Ok(p) = storage.load_project(&first.name).await {
                        tracing::info!(
                            "Loaded most recent project '{}' from ~/.konfix ({} GAs)",
                            p.name,
                            p.group_addresses.len()
                        );
                        loaded = Some(p);
                    }
                }
            }
        }

        // 3. Optional initial project seeding via KONFIX_INITIAL_PROJECT env var
        if loaded.is_none() {
            if let Ok(initial_path) = std::env::var("KONFIX_INITIAL_PROJECT") {
                if std::path::Path::new(&initial_path).exists() {
                    if let Ok(bytes) = std::fs::read(&initial_path) {
                        let password = std::env::var("KONFIX_PROJECT_PASSWORD").ok();
                        match crate::ets_import::parse_knxproj_with_assets(&bytes, password.as_deref(), "Initiales Projekt") {
                            Ok((proj, assets_bytes)) => {
                                tracing::info!("Imported initial project from {} and saving...", initial_path);
                                if !assets_bytes.is_empty() {
                                    let _ = storage.save_project_assets_sync(&proj.name, &assets_bytes);
                                }
                                let _ = storage.save_project(&proj, Some(&proj.name)).await;
                                loaded = Some(proj);
                            }
                            Err(e) => {
                                tracing::warn!("Could not parse initial project {}: {}", initial_path, e);
                            }
                        }
                    }
                }
            }
        }

        // 4. Fallback to demo project and save
        match loaded {
            Some(p) => p,
            None => {
                let demo = crate::sample_data::create_demo_project();
                let _ = storage.save_project(&demo, Some("Demo")).await;
                demo
            }
        }
    };

    let project = Arc::new(RwLock::new(initial_project));
    let simulator = Arc::new(Simulator::new(project.clone()));
    let knx_manager = Arc::new(KnxNetManager::new(simulator.clone()));
    let diagnostics = Arc::new(DiagnosticsManager::new(
        knx_manager.clone(),
        project.clone(),
        simulator.clone(),
    ));
    let catalog = Arc::new(CatalogManager::new());
    let programming = ProgrammingJobManager::new(
        project.clone(),
        knx_manager.clone(),
        Some(storage.clone()),
    );

    let recorder = Arc::new(RwLock::new(TelegramRecorder::new(10_000)));
    let http_client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(15))
        .build()
        .unwrap_or_else(|_| reqwest::Client::new());

    let app_state = AppState {
        project,
        simulator,
        knx_manager,
        diagnostics,
        catalog,
        programming,
        storage,
        recorder,
        save_lock: Arc::new(tokio::sync::Mutex::new(())),
        save_pending: Arc::new(AtomicBool::new(false)),
        http_client,
    };

    // Background task: stream all simulated & gateway telegrams into the TelegramRecorder
    {
        let recorder = app_state.recorder.clone();
        let mut rx = app_state.simulator.tx_telegram.subscribe();
        tokio::spawn(async move {
            loop {
                match rx.recv().await {
                    Ok(tlg) => {
                        let mut rec = recorder.write().await;
                        rec.record(tlg);
                    }
                    Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(tokio::sync::broadcast::error::RecvError::Closed) => break,
                }
            }
        });
    }

    // Auto-connect to physical KNX IP Secure gateway if gateway.knxkeys or KONFIX_KEYRING_PATH is present
    {
        let knx_mgr_init = app_state.knx_manager.clone();
        tokio::spawn(async move {
            let mut keyring_candidates = Vec::new();
            if let Ok(path) = std::env::var("KONFIX_KEYRING_PATH") {
                keyring_candidates.push(path);
            }
            if let Ok(home) = std::env::var("HOME") {
                keyring_candidates.push(format!("{}/.konfix/gateway.knxkeys", home));
            }
            keyring_candidates.push("gateway.knxkeys".to_string());

            let pass_env = std::env::var("KONFIX_KEYRING_PASSWORD").ok();
            let passwords = if let Some(p) = pass_env {
                vec![p]
            } else {
                vec!["".to_string()]
            };

            'outer: for keyring_path in keyring_candidates {
                if std::path::Path::new(&keyring_path).exists() {
                    if let Ok(xml_text) = std::fs::read_to_string(&keyring_path) {
                        for password in &passwords {
                            if let Ok(decrypted) = crate::keyring::parse_and_decrypt_knxkeys(&xml_text, password) {
                                if let Some(tunnel) = decrypted.tunnels.iter().find(|t| t.user_id == 3).or_else(|| decrypted.tunnels.first()) {
                                    let creds = crate::knx_secure::KnxSecureCredentials {
                                        user_id: tunnel.user_id,
                                        user_password: tunnel.password.clone(),
                                        device_authentication: tunnel.authentication.clone(),
                                    };
                                    let gw_ip = std::env::var("KONFIX_GATEWAY_IP").unwrap_or_else(|_| "192.168.1.120".to_string());
                                    let gw_port: u16 = std::env::var("KONFIX_GATEWAY_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(3671);
                                    tracing::info!("Auto-connecting to KNX IP Secure Gateway {}:{} (Tunnel IA: {}, User ID: {})...", gw_ip, gw_port, tunnel.individual_address, tunnel.user_id);
                                    match knx_mgr_init.connect(&gw_ip, gw_port, Some(creds)).await {
                                        Ok(msg) => tracing::info!("KNX IP Secure auto-connected successfully: {}", msg),
                                        Err(e) => tracing::info!("KNX IP Secure auto-connect result: {}", e),
                                    }
                                    break 'outer;
                                }
                            }
                        }
                    }
                }
            }
        });
    }

    // Background automation tick loop (every 5 seconds)
    let sim_tick = app_state.simulator.clone();
    let knx_mgr_tick = app_state.knx_manager.clone();
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_secs(5));
        let mut last_values: std::collections::HashMap<String, serde_json::Value> = std::collections::HashMap::new();
        loop {
            interval.tick().await;
            let emitted = sim_tick.tick_automation().await;
            if !emitted.is_empty() {
                let knx_status = knx_mgr_tick.get_status().await;
                if knx_status.connected {
                    for t in emitted {
                        let val = automation_telegram_to_json_value(&t.dpt, &t.value_formatted);
                        if last_values.get(&t.destination) != Some(&val) {
                            last_values.insert(t.destination.clone(), val.clone());
                            let _ = knx_mgr_tick.send_telegram(&t.destination, &t.dpt, &val).await;
                        }
                    }
                }
            }
        }
    });

    let router = create_router(app_state.clone());
    (app_state, router)
}

pub async fn bind_server(port: u16) -> Result<tokio::net::TcpListener, std::io::Error> {
    let addr = resolve_bind_addr(port);
    tokio::net::TcpListener::bind(addr).await
}

pub async fn serve_with_listener(listener: tokio::net::TcpListener) -> Result<(), Box<dyn std::error::Error>> {
    let (_app_state, router) = build_app_state().await;
    if let Ok(local_addr) = listener.local_addr() {
        tracing::info!("KNX Config Server listening on http://{}", local_addr);
    }
    axum::serve(listener, router).await?;
    Ok(())
}

pub async fn start_server(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let listener = bind_server(port).await?;
    serve_with_listener(listener).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use uuid::Uuid;

    #[tokio::test]
    async fn test_version_endpoint() {
        let res = handle_get_version().await;
        assert_eq!(res.0.version, "2026.12.2");
        assert_eq!(res.0.name, "knx-core");
    }

    fn create_test_app_state() -> AppState {
        let test_dir = std::env::temp_dir().join(format!("konfix_server_test_{}", Uuid::new_v4()));
        let storage = Arc::new(StorageManager::with_dir(test_dir).expect("test storage dir"));
        let project = Arc::new(RwLock::new(Project::default()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator.clone()));
        let diagnostics = Arc::new(DiagnosticsManager::new(
            knx_manager.clone(),
            project.clone(),
            simulator.clone(),
        ));
        let catalog = Arc::new(CatalogManager::new_in_memory());
        let programming = ProgrammingJobManager::new(
            project.clone(),
            knx_manager.clone(),
            Some(storage.clone()),
        );
        AppState {
            project,
            simulator,
            knx_manager,
            diagnostics,
            catalog,
            programming,
            storage,
            recorder: Arc::new(RwLock::new(TelegramRecorder::new(1000))),
            save_lock: Arc::new(tokio::sync::Mutex::new(())),
            save_pending: Arc::new(AtomicBool::new(false)),
            http_client: reqwest::Client::new(),
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_security_headers_present() {
        use tower::util::ServiceExt;
        let state = create_test_app_state();
        let app = create_router(state);

        let req = axum::http::Request::builder()
            .uri("/api/version")
            .method("GET")
            .body(axum::body::Body::empty())
            .unwrap();

        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);

        let headers = res.headers();
        assert_eq!(headers.get("x-content-type-options").unwrap(), "nosniff");
        assert_eq!(headers.get("x-frame-options").unwrap(), "SAMEORIGIN");
        assert_eq!(headers.get("referrer-policy").unwrap(), "strict-origin-when-cross-origin");
        assert!(headers.get("content-security-policy").unwrap().to_str().unwrap().contains("default-src 'self'"));
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_cors_local_allowed_and_external_blocked() {
        use tower::util::ServiceExt;
        let state = create_test_app_state();
        let app = create_router(state);

        // 1. Allowed: localhost:5173
        let req_local = axum::http::Request::builder()
            .uri("/api/version")
            .method("OPTIONS")
            .header("Origin", "http://localhost:5173")
            .header("Access-Control-Request-Method", "GET")
            .body(axum::body::Body::empty())
            .unwrap();

        let res_local = app.clone().oneshot(req_local).await.unwrap();
        assert_eq!(
            res_local.headers().get("access-control-allow-origin").and_then(|v| v.to_str().ok()),
            Some("http://localhost:5173")
        );

        // 2. Blocked: malicious external domain
        let req_malicious = axum::http::Request::builder()
            .uri("/api/version")
            .method("OPTIONS")
            .header("Origin", "https://malicious-attacker.com")
            .header("Access-Control-Request-Method", "GET")
            .body(axum::body::Body::empty())
            .unwrap();

        let res_malicious = app.clone().oneshot(req_malicious).await.unwrap();
        assert!(res_malicious.headers().get("access-control-allow-origin").is_none());

        // 3. Blocked: Origin: null (sandboxed iframe / data: / file://)
        let req_null = axum::http::Request::builder()
            .uri("/api/version")
            .method("OPTIONS")
            .header("Origin", "null")
            .header("Access-Control-Request-Method", "GET")
            .body(axum::body::Body::empty())
            .unwrap();

        let res_null = app.oneshot(req_null).await.unwrap();
        assert!(
            res_null.headers().get("access-control-allow-origin").is_none(),
            "Origin: null must be blocked by CORS"
        );
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_catalog_import_yaml_endpoint() {
        use tower::util::ServiceExt;
        let state = create_test_app_state();
        let app = create_router(state);

        let yaml_sample = r#"
$schema: https://konfix.sduni.de/schemas/konfix-device-v1.json
konfix_version: '1.0'
manufacturer:
  code: abb
  name: ABB
device:
  order_number: SA/S8.16.6.2
  name: Schaltaktor 8-fach C-Last
application:
  name: Schalten 8f
  mask_version: MV-07B0
communication_objects:
- number: 1
  name: Kanal A Schalten
  function: Schalten Ein/Aus
  dpt: '1.001'
"#;

        let body = serde_json::to_string(&serde_json::json!({
            "yaml_text": yaml_sample
        })).unwrap();

        let req = axum::http::Request::builder()
            .uri("/api/catalog/import-yaml")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(body))
            .unwrap();

        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delta_positions_blocks_and_slim_auto_route() {
        use axum::body::to_bytes;
        use tower::util::ServiceExt;

        let state = create_test_app_state();
        // Hold save_lock so background auto-save does not touch ~/.konfix during unit tests
        let _hold_save = state.save_lock.clone().lock_owned().await;
        let app = create_router(state.clone());

        // 1. Add a block via POST /api/project/blocks
        let block = FunctionBlock {
            id: Uuid::new_v4(),
            name: "Test Logik".to_string(),
            block_type: FunctionBlockType::LogicGate,
            room_id: None,
            position: Position { x: 100.0, y: 200.0 },
            inputs: vec![],
            outputs: vec![BlockPin {
                id: "out".to_string(),
                name: "OUT".to_string(),
                description: "Ausgang".to_string(),
                dpt: DptType::Dpt1_001,
                direction: PinDirection::Output,
                group_address_id: None,
            }],
            state: serde_json::json!({}),
            parameters: serde_json::json!({}),
        };
        let block_id = block.id;
        let add_req = axum::http::Request::builder()
            .uri("/api/project/blocks")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(serde_json::to_string(&block).unwrap()))
            .unwrap();
        let add_res = app.clone().oneshot(add_req).await.unwrap();
        assert_eq!(add_res.status(), StatusCode::OK);
        let add_bytes = to_bytes(add_res.into_body(), usize::MAX).await.unwrap();
        let add_json: serde_json::Value = serde_json::from_slice(&add_bytes).unwrap();
        assert_eq!(add_json["block"]["id"], block_id.to_string());
        assert!(add_json["group_addresses"].as_array().is_some_and(|a| !a.is_empty()));

        // 2. Patch positions via PATCH /api/project/positions
        let patch_req = axum::http::Request::builder()
            .uri("/api/project/positions")
            .method("PATCH")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "positions": [{ "id": block_id, "x": 420.0, "y": 510.0 }]
                })
                .to_string(),
            ))
            .unwrap();
        let patch_res = app.clone().oneshot(patch_req).await.unwrap();
        assert_eq!(patch_res.status(), StatusCode::OK);
        let patch_bytes = to_bytes(patch_res.into_body(), usize::MAX).await.unwrap();
        let patch_json: serde_json::Value = serde_json::from_slice(&patch_bytes).unwrap();
        assert_eq!(patch_json["ok"], true);
        assert_eq!(patch_json["updated"], 1);
        {
            let p = state.project.read().await;
            let b = p.blocks.iter().find(|b| b.id == block_id).unwrap();
            assert_eq!(b.position.x, 420.0);
            assert_eq!(b.position.y, 510.0);
        }

        // 3. Slim auto-route returns delta fields without full project
        let route_req = axum::http::Request::builder()
            .uri("/api/project/auto-route?slim=1")
            .method("POST")
            .body(axum::body::Body::empty())
            .unwrap();
        let route_res = app.oneshot(route_req).await.unwrap();
        assert_eq!(route_res.status(), StatusCode::OK);
        let route_bytes = to_bytes(route_res.into_body(), usize::MAX).await.unwrap();
        let route_json: serde_json::Value = serde_json::from_slice(&route_bytes).unwrap();
        assert!(route_json.get("devices").is_none());
        assert!(route_json["blocks"].is_array());
        assert!(route_json["group_addresses"].is_array());
    }

    static IMPORT_DIR_ENV_LOCK: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

    struct ImportDirEnvGuard(Option<String>);
    impl Drop for ImportDirEnvGuard {
        fn drop(&mut self) {
            if let Some(ref prev) = self.0 {
                std::env::set_var("KONFIX_IMPORT_DIR", prev);
            } else {
                std::env::remove_var("KONFIX_IMPORT_DIR");
            }
        }
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_local_file_path_lfi_rejected_and_allowed_dirs_accepted() {
        use tower::util::ServiceExt;

        let state = create_test_app_state();
        let data_dir = std::path::PathBuf::from(state.storage.get_settings().await.data_dir);
        let app = create_router(state.clone());

        // 1. Unauthorized paths (/etc/passwd, traversal ..) MUST be rejected with 403 FORBIDDEN across all 6 endpoints
        let endpoints_with_bodies: Vec<(&str, serde_json::Value)> = vec![
            (
                "/api/knx/keyring/decrypt",
                serde_json::json!({ "file_path": "/etc/passwd", "password": "pw" }),
            ),
            (
                "/api/knx/connect-keyring",
                serde_json::json!({ "ip": "127.0.0.1", "file_path": "/etc/passwd", "password": "pw" }),
            ),
            (
                "/api/knx/import/csv",
                serde_json::json!({ "file_path": "/etc/passwd" }),
            ),
            (
                "/api/knx/import/knxproj",
                serde_json::json!({ "file_path": "/etc/passwd" }),
            ),
            (
                "/api/catalog/import-knxprod",
                serde_json::json!({ "file_path": "/etc/passwd" }),
            ),
            (
                "/api/catalog/import-yaml",
                serde_json::json!({ "file_path": "/etc/passwd" }),
            ),
        ];

        for (uri, payload) in endpoints_with_bodies {
            let req = axum::http::Request::builder()
                .uri(uri)
                .method("POST")
                .header("Content-Type", "application/json")
                .body(axum::body::Body::from(payload.to_string()))
                .unwrap();
            let res = app.clone().oneshot(req).await.unwrap();
            assert_eq!(
                res.status(),
                StatusCode::FORBIDDEN,
                "Expected 403 FORBIDDEN for /etc/passwd on {}",
                uri
            );
        }

        // Also reject '..' traversal even if prefixed with allowed data_dir
        let traversal_path = format!("{}/../../../etc/passwd", data_dir.display());
        let traversal_req = axum::http::Request::builder()
            .uri("/api/knx/import/csv")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({ "file_path": traversal_path }).to_string(),
            ))
            .unwrap();
        let traversal_res = app.clone().oneshot(traversal_req).await.unwrap();
        assert_eq!(traversal_res.status(), StatusCode::FORBIDDEN);

        // 2. Allowed file inside state.storage data_dir MUST succeed
        let csv_path = data_dir.join("allowed_test.csv");
        fs::write(&csv_path, "Main;Middle;Sub;Address;Central;Unfiltered;Description;DatapointType\nBeleuchtung;;;;;;;\n;EG;;;;;;\n;;Deckenlicht;4/0/1;;;;DPST-1-1\n").unwrap();

        let allowed_csv_req = axum::http::Request::builder()
            .uri("/api/knx/import/csv")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({ "file_path": csv_path.to_string_lossy() }).to_string(),
            ))
            .unwrap();
        let allowed_csv_res = app.clone().oneshot(allowed_csv_req).await.unwrap();
        assert_eq!(allowed_csv_res.status(), StatusCode::OK);

        // 3. Allowed file inside KONFIX_IMPORT_DIR MUST succeed
        let import_dir = std::env::temp_dir().join(format!("konfix_import_dir_{}", Uuid::new_v4()));
        fs::create_dir_all(&import_dir).unwrap();
        let yaml_path = import_dir.join("device.yaml");
        fs::write(
            &yaml_path,
            r#"
$schema: https://konfix.sduni.de/schemas/konfix-device-v1.json
konfix_version: '1.0'
manufacturer:
  code: abb
  name: ABB
device:
  order_number: SA/S4.16.6.2
  name: Schaltaktor 4-fach
application:
  name: Schalten 4f
  mask_version: MV-07B0
communication_objects:
- number: 1
  name: Kanal A Schalten
  function: Schalten Ein/Aus
  dpt: '1.001'
"#,
        )
        .unwrap();

        {
            let _lock = IMPORT_DIR_ENV_LOCK.lock().await;
            let prev = std::env::var("KONFIX_IMPORT_DIR").ok();
            let _guard = ImportDirEnvGuard(prev);
            std::env::set_var("KONFIX_IMPORT_DIR", &import_dir);

            let allowed_yaml_req = axum::http::Request::builder()
                .uri("/api/catalog/import-yaml")
                .method("POST")
                .header("Content-Type", "application/json")
                .body(axum::body::Body::from(
                    serde_json::json!({ "file_path": yaml_path.to_string_lossy() }).to_string(),
                ))
                .unwrap();
            let allowed_yaml_res = app.clone().oneshot(allowed_yaml_req).await.unwrap();
            assert_eq!(allowed_yaml_res.status(), StatusCode::OK);
        }

        let _ = fs::remove_dir_all(&import_dir);
        let _ = fs::remove_dir_all(&data_dir);
    }

    #[test]
    fn test_automation_telegram_to_json_value() {
        // Percentages / scaling (DPT 5.001)
        let pct = automation_telegram_to_json_value("5.001", "50 %");
        assert_eq!(pct.as_f64(), Some(50.0));
        assert_eq!(pct.as_u64(), Some(50));

        // Booleans (DPT 1.xxx)
        assert_eq!(
            automation_telegram_to_json_value("1.001", "EIN (1)"),
            serde_json::json!(true)
        );
        assert_eq!(
            automation_telegram_to_json_value("1.001", "true"),
            serde_json::json!(true)
        );
        assert_eq!(
            automation_telegram_to_json_value("1.001", "AUS (0)"),
            serde_json::json!(false)
        );
        assert_eq!(
            automation_telegram_to_json_value("1.001", "false"),
            serde_json::json!(false)
        );
        assert_eq!(
            automation_telegram_to_json_value("1.008", "Ab (1)"),
            serde_json::json!(true)
        );
        assert_eq!(
            automation_telegram_to_json_value("1.008", "Auf (0)"),
            serde_json::json!(false)
        );

        // Temperature / float (DPT 9.001)
        assert_eq!(
            automation_telegram_to_json_value("9.001", "21.5 °C").as_f64(),
            Some(21.5)
        );
        assert_eq!(
            automation_telegram_to_json_value("9.001", "-4.2 °C").as_f64(),
            Some(-4.2)
        );

        // Scene control (DPT 17.001 & 18.001)
        let scene17_disp = automation_telegram_to_json_value("17.001", "Szene 3 (DPT 17.001)");
        assert_eq!(scene17_disp.as_u64(), Some(2));
        let scene17_raw = automation_telegram_to_json_value("17.001", "0");
        assert_eq!(scene17_raw.as_u64(), Some(0));
        let scene = automation_telegram_to_json_value("18.001", "Szene 3 (DPT 18.001)");
        assert_eq!(scene.as_u64(), Some(3));
    }

    #[test]
    fn test_resolve_bind_addr_defaults_to_loopback_and_supports_lan_opt_in() {
        assert_eq!(
            resolve_bind_addr_from_env(8080, None, None),
            std::net::SocketAddr::from(([127, 0, 0, 1], 8080))
        );
        assert_eq!(
            resolve_bind_addr_from_env(8080, None, Some("1")),
            std::net::SocketAddr::from(([0, 0, 0, 0], 8080))
        );
        assert_eq!(
            resolve_bind_addr_from_env(8080, None, Some("true")),
            std::net::SocketAddr::from(([0, 0, 0, 0], 8080))
        );
        assert_eq!(
            resolve_bind_addr_from_env(9090, Some("192.168.1.50"), None),
            std::net::SocketAddr::from(([192, 168, 1, 50], 9090))
        );
    }

    #[tokio::test]
    async fn test_bearer_token_auth_middleware() {
        use axum::body::Body;
        use axum::http::Request;
        use tower::ServiceExt;

        let state = create_test_app_state();
        let app = create_router_with_token(state, Some("secret-token-123".to_string()));

        // /api/version remains reachable for health checks without token
        let ver_resp = app
            .clone()
            .oneshot(Request::builder().uri("/api/version").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(ver_resp.status(), StatusCode::OK);

        // Protected endpoint without token -> 401
        let unauth_resp = app
            .clone()
            .oneshot(Request::builder().uri("/api/project").body(Body::empty()).unwrap())
            .await
            .unwrap();
        assert_eq!(unauth_resp.status(), StatusCode::UNAUTHORIZED);

        // Protected endpoint with wrong token -> 401
        let wrong_resp = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/project")
                    .header(header::AUTHORIZATION, "Bearer wrong")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(wrong_resp.status(), StatusCode::UNAUTHORIZED);

        // Protected endpoint with valid Bearer token -> 200
        let ok_header = app
            .clone()
            .oneshot(
                Request::builder()
                    .uri("/api/project")
                    .header(header::AUTHORIZATION, "Bearer secret-token-123")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_header.status(), StatusCode::OK);

        // Protected endpoint with valid query token (e.g. WebSocket / downloads) -> 200
        let ok_query = app
            .oneshot(
                Request::builder()
                    .uri("/api/project?token=secret-token-123")
                    .body(Body::empty())
                    .unwrap(),
            )
            .await
            .unwrap();
        assert_eq!(ok_query.status(), StatusCode::OK);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_delete_blocks_delta_and_protection() {
        use axum::body::to_bytes;
        use tower::util::ServiceExt;

        let state = create_test_app_state();
        let data_dir = std::path::PathBuf::from(state.storage.get_settings().await.data_dir);
        // Hold save_lock so background auto-save does not race test cleanup
        let _hold_save = state.save_lock.clone().lock_owned().await;
        let app = create_router(state.clone());

        let block_a_id = Uuid::new_v4();
        let block_b_id = Uuid::new_v4();
        let device_id = Uuid::new_v4();
        let unknown_uuid = Uuid::new_v4();

        let make_block = |id: Uuid, name: &str| FunctionBlock {
            id,
            name: name.to_string(),
            block_type: FunctionBlockType::LogicGate,
            room_id: None,
            position: Position { x: 10.0, y: 20.0 },
            inputs: vec![],
            outputs: vec![],
            state: serde_json::json!({}),
            parameters: serde_json::json!({}),
        };

        let conn_a_out = WireConnection {
            id: Uuid::new_v4(),
            from_node_id: block_a_id,
            from_pin: "out".to_string(),
            to_node_id: device_id,
            to_pin: "in".to_string(),
        };
        let conn_a_in = WireConnection {
            id: Uuid::new_v4(),
            from_node_id: block_b_id,
            from_pin: "out".to_string(),
            to_node_id: block_a_id,
            to_pin: "in".to_string(),
        };
        let conn_other = WireConnection {
            id: Uuid::new_v4(),
            from_node_id: block_b_id,
            from_pin: "out".to_string(),
            to_node_id: device_id,
            to_pin: "in".to_string(),
        };

        let ga_auto_a = GroupAddress {
            id: Uuid::new_v4(),
            address: "1/1/1".to_string(),
            main: 1,
            middle: 1,
            sub: 1,
            name: "Auto A".to_string(),
            dpt: "1.001".to_string(),
            description: String::new(),
            origin_block_id: Some(block_a_id),
            origin_pin_name: Some("out".to_string()),
            is_custom: false,
            ..Default::default()
        };
        let ga_custom_ets = GroupAddress {
            id: Uuid::new_v4(),
            address: "4/0/15".to_string(),
            main: 4,
            middle: 0,
            sub: 15,
            name: "ETS Custom".to_string(),
            dpt: "1.001".to_string(),
            description: String::new(),
            origin_block_id: None,
            origin_pin_name: None,
            is_custom: true,
            ..Default::default()
        };
        let ga_custom_locked_on_a = GroupAddress {
            id: Uuid::new_v4(),
            address: "4/0/16".to_string(),
            main: 4,
            middle: 0,
            sub: 16,
            name: "Custom Locked On A".to_string(),
            dpt: "1.001".to_string(),
            description: String::new(),
            origin_block_id: Some(block_a_id),
            origin_pin_name: Some("out".to_string()),
            is_custom: true,
            ..Default::default()
        };
        let ga_manual_unattached = GroupAddress {
            id: Uuid::new_v4(),
            address: "1/1/2".to_string(),
            main: 1,
            middle: 1,
            sub: 2,
            name: "Manual Unattached".to_string(),
            dpt: "1.001".to_string(),
            description: String::new(),
            origin_block_id: None,
            origin_pin_name: None,
            is_custom: false,
            ..Default::default()
        };
        let ga_auto_b = GroupAddress {
            id: Uuid::new_v4(),
            address: "1/1/3".to_string(),
            main: 1,
            middle: 1,
            sub: 3,
            name: "Auto B".to_string(),
            dpt: "1.001".to_string(),
            description: String::new(),
            origin_block_id: Some(block_b_id),
            origin_pin_name: Some("out".to_string()),
            is_custom: false,
            ..Default::default()
        };

        let dummy_device = KnxDevice {
            id: device_id,
            individual_address: "1.1.1".to_string(),
            name: "Test Aktor".to_string(),
            ..Default::default()
        };

        {
            let mut proj = state.project.write().await;
            proj.blocks = vec![make_block(block_a_id, "Block A"), make_block(block_b_id, "Block B")];
            proj.devices = vec![dummy_device];
            proj.connections = vec![conn_a_out.clone(), conn_a_in.clone(), conn_other.clone()];
            proj.group_addresses = vec![
                ga_auto_a.clone(),
                ga_custom_ets.clone(),
                ga_custom_locked_on_a.clone(),
                ga_manual_unattached.clone(),
                ga_auto_b.clone(),
            ];
        }

        // Delete block_a (with duplicate and non-existent ID)
        let req = axum::http::Request::builder()
            .uri("/api/project/blocks/delete")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({
                    "block_ids": [block_a_id, block_a_id, unknown_uuid]
                })
                .to_string(),
            ))
            .unwrap();
        let res = app.clone().oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let json: serde_json::Value = serde_json::from_slice(&bytes).unwrap();

        assert_eq!(
            json["removed_block_ids"],
            serde_json::json!([block_a_id.to_string()])
        );
        let removed_conns = json["removed_connection_ids"].as_array().unwrap();
        assert_eq!(removed_conns.len(), 2);
        assert!(removed_conns.contains(&serde_json::json!(conn_a_out.id.to_string())));
        assert!(removed_conns.contains(&serde_json::json!(conn_a_in.id.to_string())));
        assert_eq!(
            json["removed_ga_ids"],
            serde_json::json!([ga_auto_a.id.to_string()])
        );

        {
            let proj = state.project.read().await;
            assert_eq!(proj.blocks.len(), 1);
            assert_eq!(proj.blocks[0].id, block_b_id);
            assert_eq!(proj.devices.len(), 1);
            assert_eq!(proj.devices[0].id, device_id);
            assert_eq!(proj.connections.len(), 1);
            assert_eq!(proj.connections[0].id, conn_other.id);

            let remaining_ga_ids: Vec<Uuid> = proj.group_addresses.iter().map(|g| g.id).collect();
            assert_eq!(remaining_ga_ids.len(), 4);
            assert!(!remaining_ga_ids.contains(&ga_auto_a.id));
            assert!(remaining_ga_ids.contains(&ga_custom_ets.id));
            assert!(remaining_ga_ids.contains(&ga_custom_locked_on_a.id));
            assert!(remaining_ga_ids.contains(&ga_manual_unattached.id));
            assert!(remaining_ga_ids.contains(&ga_auto_b.id));
        }

        // Empty block_ids should return 200 OK with empty arrays and leave save_pending unchanged
        state.save_pending.store(false, Ordering::SeqCst);
        let empty_req = axum::http::Request::builder()
            .uri("/api/project/blocks/delete")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({ "block_ids": [] }).to_string(),
            ))
            .unwrap();
        let empty_res = app.oneshot(empty_req).await.unwrap();
        assert_eq!(empty_res.status(), StatusCode::OK);
        let empty_bytes = to_bytes(empty_res.into_body(), usize::MAX).await.unwrap();
        let empty_json: serde_json::Value = serde_json::from_slice(&empty_bytes).unwrap();
        assert_eq!(empty_json["removed_block_ids"], serde_json::json!([]));
        assert_eq!(empty_json["removed_connection_ids"], serde_json::json!([]));
        assert_eq!(empty_json["removed_ga_ids"], serde_json::json!([]));
        assert!(!state.save_pending.load(Ordering::SeqCst));

        let _ = fs::remove_dir_all(&data_dir);
    }

    #[tokio::test(flavor = "multi_thread")]
    async fn test_storage_save_project_without_body_snapshots_and_releases_lock() {
        use axum::body::to_bytes;
        use tower::util::ServiceExt;

        let state = create_test_app_state();
        let data_dir = std::path::PathBuf::from(state.storage.get_settings().await.data_dir);
        let app = create_router(state.clone());

        let seeded = Project {
            id: Uuid::new_v4(),
            name: "SnapshotSaveTest".to_string(),
            devices: vec![KnxDevice {
                id: Uuid::new_v4(),
                individual_address: "1.1.10".to_string(),
                name: "Test Device".to_string(),
                ..Default::default()
            }],
            group_addresses: vec![GroupAddress {
                id: Uuid::new_v4(),
                address: "1/0/1".to_string(),
                main: 1,
                middle: 0,
                sub: 1,
                name: "Licht".to_string(),
                dpt: "1.001".to_string(),
                is_custom: true,
                ..Default::default()
            }],
            ..Default::default()
        };

        {
            let mut proj = state.project.write().await;
            *proj = seeded.clone();
        }

        let req = axum::http::Request::builder()
            .uri("/api/storage/projects/save")
            .method("POST")
            .header("Content-Type", "application/json")
            .body(axum::body::Body::from(
                serde_json::json!({ "name": "SnapshotSaveTest" }).to_string(),
            ))
            .unwrap();
        let res = app.oneshot(req).await.unwrap();
        assert_eq!(res.status(), StatusCode::OK);
        assert!(
            state.project.try_write().is_ok(),
            "state.project lock must be released after save"
        );
        assert!(
            state.save_lock.try_lock().is_ok(),
            "state.save_lock must be released after save"
        );

        let bytes = to_bytes(res.into_body(), usize::MAX).await.unwrap();
        let meta: crate::storage::ProjectMetadata = serde_json::from_slice(&bytes).unwrap();
        assert_eq!(meta.name, "SnapshotSaveTest");

        let loaded = state
            .storage
            .load_project("SnapshotSaveTest")
            .await
            .expect("saved project must load from disk");
        assert_eq!(
            serde_json::to_value(&loaded).unwrap(),
            serde_json::to_value(&seeded).unwrap()
        );

        let _ = fs::remove_dir_all(&data_dir);
    }
}
