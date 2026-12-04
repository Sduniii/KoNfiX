use crate::ets_import::{
    find_local_import_files, parse_ets_csv, parse_knxproj, DetectedImportFile, ImportSummary,
};
use crate::auto_ga::AutoGaRouter;
use crate::ets_export::EtsExporter;
use crate::knxnet_ip::{KnxNetManager, KNX_PORT};
use crate::model::*;
use crate::simulator::{SimulateAction, Simulator};
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Path as AxPath, Query, State,
    },
    http::{header, HeaderMap, Method, StatusCode},
    response::{IntoResponse, Response},
    routing::{get, patch, post},
    Json, Router,
};
use base64::prelude::*;
use chrono::Utc;
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;
use std::fs;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::sync::RwLock;
use tower_http::cors::{AllowOrigin, CorsLayer};
use tower_http::services::ServeDir;
use uuid::Uuid;

use crate::diagnostics::{
    AddressCollisionInfo, DeviceDetailedInfo, DeviceProgModeInfo, DiagnosticsManager,
    LineScanProgress, LocateDeviceRequest, ProgramAddressRequest, ProgramAddressResult,
    ProgramBySerialRequest, ScannedAddressInfo,
};
use crate::knxprod::CatalogManager;
use crate::topology::{TopologyHealthReport, TopologyManager};
use crate::programming::ProgrammingJobManager;
use crate::storage::{ProjectMetadata, StorageManager, StorageSettings};
use crate::recorder::{BusStatistics, TelegramFilter, TelegramRecorder};
use crate::project_compare::{MergeSummary, ProjectComparer, ProjectDiff, SelectiveMergeRequest};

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

async fn security_headers_middleware(
    req: axum::extract::Request,
    next: axum::middleware::Next,
) -> axum::response::Response {
    let mut response = next.run(req).await;
    let headers = response.headers_mut();
    headers.insert(header::X_CONTENT_TYPE_OPTIONS, "nosniff".parse().unwrap());
    headers.insert(header::X_FRAME_OPTIONS, "SAMEORIGIN".parse().unwrap());
    headers.insert(header::REFERRER_POLICY, "strict-origin-when-cross-origin".parse().unwrap());
    headers.insert(
        header::CONTENT_SECURITY_POLICY,
        "default-src 'self'; script-src 'self' 'wasm-unsafe-eval'; style-src 'self' 'unsafe-inline'; connect-src 'self' ws: wss: http://127.0.0.1:* http://localhost:* ws://127.0.0.1:* ws://localhost:*; img-src 'self' data: blob:; font-src 'self' data:; frame-ancestors 'self';"
            .parse()
            .unwrap(),
    );
    response
}

pub fn create_router(state: AppState) -> Router {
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
                    || origin_str == "null"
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

    router
        .layer(axum::extract::DefaultBodyLimit::max(8 * 1024 * 1024))
        .layer(axum::middleware::from_fn(security_headers_middleware))
        .layer(cors)
        .with_state(state)
}

fn schedule_auto_save(state: &AppState) {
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

async fn auto_save_if_enabled(state: &AppState, _proj: &Project) {
    schedule_auto_save(state);
}

fn sanitize_ascii_filename(name: &str, ext: &str) -> String {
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

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppVersionInfo {
    pub version: &'static str,
    pub name: &'static str,
}

async fn handle_get_version() -> Json<AppVersionInfo> {
    Json(AppVersionInfo {
        version: env!("CARGO_PKG_VERSION"),
        name: env!("CARGO_PKG_NAME"),
    })
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ProjectSummaryResponse {
    pub project_name: String,
    pub building_count: usize,
    pub floor_count: usize,
    pub room_count: usize,
    pub rooms: Vec<RoomSummaryItem>,
    pub device_count: usize,
    pub group_address_count: usize,
    pub gateway_connected: bool,
    pub gateway_ip: Option<String>,
    pub individual_address: Option<String>,
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct RoomSummaryItem {
    pub id: Uuid,
    pub name: String,
    pub device_count: usize,
}

async fn handle_project_summary(State(state): State<AppState>) -> Json<ProjectSummaryResponse> {
    let proj = state.project.read().await;
    let knx_status = state.knx_manager.get_status().await;

    let rooms = proj.rooms.iter().map(|r| {
        let dev_count = proj.devices.iter().filter(|d| d.room_id == Some(r.id)).count();
        RoomSummaryItem {
            id: r.id,
            name: r.name.clone(),
            device_count: dev_count,
        }
    }).collect();

    Json(ProjectSummaryResponse {
        project_name: proj.name.clone(),
        building_count: proj.buildings.len(),
        floor_count: proj.floors.len(),
        room_count: proj.rooms.len(),
        rooms,
        device_count: proj.devices.len(),
        group_address_count: proj.group_addresses.len(),
        gateway_connected: knx_status.connected,
        gateway_ip: knx_status.gateway_ip,
        individual_address: knx_status.individual_address,
    })
}

async fn handle_get_device_by_address(
    State(state): State<AppState>,
    axum::extract::Path(address): axum::extract::Path<String>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let proj = state.project.read().await;
    let clean = address.trim();
    if let Some(dev) = proj.devices.iter().find(|d| d.individual_address == clean) {
        Ok(Json(dev.clone()))
    } else {
        Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": format!("Gerät mit Adresse '{}' nicht gefunden", clean) })),
        ))
    }
}

async fn get_project(State(state): State<AppState>) -> Json<Project> {
    let proj = state.project.read().await;
    Json(proj.clone())
}

async fn update_project(
    State(state): State<AppState>,
    Json(mut updated): Json<Project>,
) -> Json<Project> {
    AutoGaRouter::route_project(&mut updated);
    let mut proj = state.project.write().await;
    *proj = updated.clone();
    drop(proj);

    auto_save_if_enabled(&state, &updated).await;

    Json(updated)
}

#[derive(Debug, serde::Deserialize, Default)]
struct SlimQuery {
    #[serde(default)]
    slim: Option<u8>,
}

#[derive(Debug, serde::Serialize)]
pub struct DeviceKoLinksDelta {
    pub device_id: Uuid,
    pub ko_number: u32,
    pub group_addresses: Vec<String>,
    pub group_address_ids: Vec<Uuid>,
}

fn collect_device_ko_links(proj: &Project) -> Vec<DeviceKoLinksDelta> {
    let mut links = Vec::new();
    for dev in &proj.devices {
        for ko in &dev.communication_objects {
            if !ko.group_addresses.is_empty() || !ko.group_address_ids.is_empty() {
                links.push(DeviceKoLinksDelta {
                    device_id: dev.id,
                    ko_number: ko.number,
                    group_addresses: ko.group_addresses.clone(),
                    group_address_ids: ko.group_address_ids.clone(),
                });
            }
        }
    }
    links
}

#[derive(Debug, serde::Deserialize)]
struct NodePositionPatch {
    id: Uuid,
    x: f64,
    y: f64,
}

#[derive(Debug, serde::Deserialize)]
struct PatchPositionsRequest {
    positions: Vec<NodePositionPatch>,
}

#[derive(Debug, serde::Serialize)]
struct PatchPositionsResponse {
    ok: bool,
    updated: usize,
}

async fn handle_patch_positions(
    State(state): State<AppState>,
    Json(req): Json<PatchPositionsRequest>,
) -> Json<PatchPositionsResponse> {
    if req.positions.is_empty() {
        return Json(PatchPositionsResponse { ok: true, updated: 0 });
    }
    let pos_map: HashMap<Uuid, Position> = req
        .positions
        .into_iter()
        .map(|p| (p.id, Position { x: p.x, y: p.y }))
        .collect();

    let mut updated = 0usize;
    {
        let mut proj = state.project.write().await;
        for b in &mut proj.blocks {
            if let Some(pos) = pos_map.get(&b.id) {
                b.position = pos.clone();
                updated += 1;
            }
        }
        for d in &mut proj.devices {
            if let Some(pos) = pos_map.get(&d.id) {
                d.position = Some(pos.clone());
                updated += 1;
            }
            for ch in &mut d.channels {
                if let Some(pos) = pos_map.get(&ch.id) {
                    ch.position = Some(pos.clone());
                    updated += 1;
                }
            }
        }
    }

    if updated > 0 {
        schedule_auto_save(&state);
    }

    Json(PatchPositionsResponse { ok: true, updated })
}

#[derive(Debug, serde::Serialize)]
struct AddBlockResponse {
    block: FunctionBlock,
    group_addresses: Vec<GroupAddress>,
}

async fn handle_add_block(
    State(state): State<AppState>,
    Json(block): Json<FunctionBlock>,
) -> Json<AddBlockResponse> {
    let block_id = block.id;
    let (saved_block, group_addresses) = {
        let mut proj = state.project.write().await;
        proj.blocks.push(block);
        AutoGaRouter::route_project(&mut proj);
        let saved_block = proj
            .blocks
            .iter()
            .find(|b| b.id == block_id)
            .cloned()
            .expect("newly inserted block must exist");
        let gas = proj.group_addresses.clone();
        (saved_block, gas)
    };

    schedule_auto_save(&state);

    Json(AddBlockResponse {
        block: saved_block,
        group_addresses,
    })
}

#[derive(Debug, serde::Serialize)]
struct AutoRouteSlimResponse {
    blocks: Vec<FunctionBlock>,
    connections: Vec<WireConnection>,
    group_addresses: Vec<GroupAddress>,
    device_ko_links: Vec<DeviceKoLinksDelta>,
}

async fn trigger_auto_route(
    State(state): State<AppState>,
    Query(q): Query<SlimQuery>,
) -> Response {
    if q.slim == Some(1) {
        let slim_resp = {
            let mut proj = state.project.write().await;
            AutoGaRouter::route_project(&mut proj);
            AutoRouteSlimResponse {
                blocks: proj.blocks.clone(),
                connections: proj.connections.clone(),
                group_addresses: proj.group_addresses.clone(),
                device_ko_links: collect_device_ko_links(&proj),
            }
        };
        schedule_auto_save(&state);
        return Json(slim_resp).into_response();
    }

    let mut proj = state.project.write().await;
    AutoGaRouter::route_project(&mut proj);
    let cloned = proj.clone();
    drop(proj);

    schedule_auto_save(&state);

    Json(cloned).into_response()
}

async fn export_ets_csv(State(state): State<AppState>) -> impl IntoResponse {
    let proj = state.project.read().await;
    let csv_content = EtsExporter::to_ets_csv(&proj);

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "text/csv; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        "attachment; filename=\"knx_group_addresses.csv\""
            .parse()
            .unwrap(),
    );

    (headers, csv_content)
}

async fn export_ets_xml(State(state): State<AppState>) -> impl IntoResponse {
    let proj = state.project.read().await;
    let xml_content = EtsExporter::to_ets_xml(&proj);

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "application/xml; charset=utf-8".parse().unwrap(),
    );
    headers.insert(
        header::CONTENT_DISPOSITION,
        "attachment; filename=\"knx_project_export.xml\""
            .parse()
            .unwrap(),
    );

    (headers, xml_content)
}

#[derive(serde::Deserialize)]
struct ExportKnxprojParams {
    password: Option<String>,
    signing_key: Option<String>,
}

async fn export_knxproj_get(
    State(state): State<AppState>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let proj_clone = {
        let proj = state.project.read().await;
        proj.clone()
    };
    let filename = sanitize_ascii_filename(&proj_clone.name, "knxproj");
    let bytes = tokio::task::spawn_blocking(move || {
        EtsExporter::export_knxproj(&proj_clone, None, None)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "application/octet-stream".parse().unwrap(),
    );
    let disp = format!("attachment; filename=\"{}\"", filename)
        .parse()
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment; filename=\"knx_project.knxproj\""));
    headers.insert(header::CONTENT_DISPOSITION, disp);

    Ok((headers, bytes))
}

async fn export_knxproj_post(
    State(state): State<AppState>,
    Json(params): Json<ExportKnxprojParams>,
) -> Result<impl IntoResponse, (StatusCode, String)> {
    let proj_clone = {
        let proj = state.project.read().await;
        proj.clone()
    };
    let filename = sanitize_ascii_filename(&proj_clone.name, "knxproj");
    let password = params.password;
    let signing_key = params.signing_key;
    let bytes = tokio::task::spawn_blocking(move || {
        EtsExporter::export_knxproj(&proj_clone, password.as_deref(), signing_key.as_deref())
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    let mut headers = HeaderMap::new();
    headers.insert(
        header::CONTENT_TYPE,
        "application/octet-stream".parse().unwrap(),
    );
    let disp = format!("attachment; filename=\"{}\"", filename)
        .parse()
        .unwrap_or_else(|_| axum::http::HeaderValue::from_static("attachment; filename=\"knx_project.knxproj\""));
    headers.insert(header::CONTENT_DISPOSITION, disp);

    Ok((headers, bytes))
}

#[derive(serde::Deserialize)]
struct UpdateStorageSettingsReq {
    data_dir: Option<String>,
    migrate: Option<bool>,
    #[serde(default)]
    signing_key: Option<Option<String>>,
    online_catalog_url: Option<String>,
}

#[derive(serde::Deserialize)]
struct SaveProjectReq {
    name: Option<String>,
    project: Option<Project>,
}

#[derive(serde::Deserialize)]
struct LoadProjectReq {
    name: String,
}

#[derive(serde::Deserialize)]
struct NewProjectReq {
    name: String,
}

async fn handle_storage_get_settings(State(state): State<AppState>) -> Json<StorageSettings> {
    let mut settings = state.storage.get_settings().await;
    // Redact raw private key for API security
    if settings.signing_key.is_some() {
        settings.signing_key = Some("configured".to_string());
    }
    Json(settings)
}

async fn handle_storage_update_settings(
    State(state): State<AppState>,
    Json(req): Json<UpdateStorageSettingsReq>,
) -> Result<Json<StorageSettings>, (StatusCode, String)> {
    let mut settings = state
        .storage
        .update_storage_settings(
            req.data_dir.as_deref(),
            req.migrate.unwrap_or(true),
            req.signing_key,
            req.online_catalog_url,
        )
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, e))?;

    // Redact raw private key for API security
    if settings.signing_key.is_some() {
        settings.signing_key = Some("configured".to_string());
    }
    Ok(Json(settings))
}

async fn handle_storage_list_projects(
    State(state): State<AppState>,
) -> Result<Json<Vec<ProjectMetadata>>, (StatusCode, String)> {
    let storage = state.storage.clone();
    let rt_handle = tokio::runtime::Handle::current();
    tokio::task::spawn_blocking(move || rt_handle.block_on(storage.list_projects()))
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e.to_string()))?
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))
}

async fn handle_storage_save_project(
    State(state): State<AppState>,
    Json(req): Json<SaveProjectReq>,
) -> Result<Json<ProjectMetadata>, (StatusCode, String)> {
    if let Some(ref new_proj) = req.project {
        let mut proj_lock = state.project.write().await;
        *proj_lock = new_proj.clone();
    }
    let proj = state.project.read().await;
    let meta = state
        .storage
        .save_project(&proj, req.name.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(meta))
}

async fn handle_storage_load_project(
    State(state): State<AppState>,
    Json(req): Json<LoadProjectReq>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let loaded = state
        .storage
        .load_project(&req.name)
        .await
        .map_err(|e| (StatusCode::NOT_FOUND, e))?;

    let mut proj = state.project.write().await;
    *proj = loaded.clone();
    drop(proj);

    Ok(Json(loaded))
}

async fn handle_storage_new_project(
    State(state): State<AppState>,
    Json(req): Json<NewProjectReq>,
) -> Result<Json<Project>, (StatusCode, String)> {
    let building_id = Uuid::new_v4();
    let new_proj = Project {
        id: Uuid::new_v4(),
        name: req.name.clone(),
        ga_scheme: GaScheme::TradeRoomFunction,
        buildings: vec![Building {
            id: building_id,
            name: "Hauptgebäude".to_string(),
        }],
        floors: vec![Floor {
            id: Uuid::new_v4(),
            building_id,
            name: "Erdgeschoss".to_string(),
            level: 0,
        }],
        rooms: vec![],
        devices: vec![],
        blocks: vec![],
        connections: vec![],
        group_addresses: vec![],
        topology: None,
        ..Default::default()
    };

    let _ = state
        .storage
        .save_project(&new_proj, Some(&req.name))
        .await;

    let mut proj = state.project.write().await;
    *proj = new_proj.clone();
    drop(proj);

    Ok(Json(new_proj))
}

async fn handle_storage_get_view(
    State(state): State<AppState>,
    Query(params): Query<std::collections::HashMap<String, String>>,
) -> Json<Option<serde_json::Value>> {
    let s = state.storage.get_settings().await;
    let name = params
        .get("project")
        .cloned()
        .or(s.active_project_name)
        .unwrap_or_else(|| "default".to_string());
    Json(state.storage.load_view(&name).await)
}

async fn handle_storage_save_view(
    State(state): State<AppState>,
    Json(payload): Json<serde_json::Value>,
) -> Result<Json<serde_json::Value>, (StatusCode, String)> {
    let s = state.storage.get_settings().await;
    let proj_name = payload
        .get("project")
        .and_then(|v| v.as_str())
        .map(|s| s.to_string())
        .or(s.active_project_name)
        .unwrap_or_else(|| "default".to_string());

    state
        .storage
        .save_view(&proj_name, payload.clone())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;

    Ok(Json(payload))
}

async fn handle_simulate_action(
    State(state): State<AppState>,
    Json(action): Json<SimulateAction>,
) -> Json<Vec<KnxTelegram>> {
    let emitted = state.simulator.handle_action(action.clone()).await;

    // If a physical KNXnet/IP tunnel is active, forward the telegram live to the bus!
    let knx_status = state.knx_manager.get_status().await;
    if knx_status.connected {
        let proj = state.project.read().await;
        let ga_opt = proj
            .group_addresses
            .iter()
            .find(|g| {
                g.origin_block_id == Some(action.source_node_id)
                    && g.origin_pin_name.as_deref() == Some(&action.pin)
            })
            .or_else(|| {
                if action.pin == "t" || action.pin == "p" {
                    proj.group_addresses.iter().find(|g| {
                        g.origin_block_id == Some(action.source_node_id)
                            && g.origin_pin_name.as_deref() == Some("sw")
                    })
                } else if action.pin == "up" || action.pin == "down" {
                    proj.group_addresses.iter().find(|g| {
                        g.origin_block_id == Some(action.source_node_id)
                            && g.origin_pin_name.as_deref() == Some("move")
                    })
                } else {
                    None
                }
            })
            .cloned()
            .or_else(|| {
                // Check if source_node_id is a KnxDevice with a KO!
                let ko_num = if let Some(rest) = action.pin.strip_prefix("ko-") {
                    rest.parse::<u32>().ok()
                } else {
                    action.pin.parse::<u32>().ok()
                };
                if let Some(dev) = proj.devices.iter().find(|d| d.id == action.source_node_id) {
                    if let Some(num) = ko_num {
                        if let Some(ko) = dev.communication_objects.iter().find(|k| k.number == num) {
                            if let Some(addr) = ko.group_addresses.first() {
                                return proj.group_addresses.iter().find(|g| &g.address == addr).cloned();
                            }
                        }
                    }
                }
                None
            });

        if let Some(ga) = ga_opt {
            let _ = state
                .knx_manager
                .send_telegram(&ga.address, &ga.dpt, &action.value)
                .await;
        }
    }

    Json(emitted)
}

async fn handle_knx_discover(State(state): State<AppState>) -> Json<Vec<DiscoveredGateway>> {
    let gateways = state.knx_manager.discover(1800).await;
    Json(gateways)
}

async fn handle_knx_connect(
    State(state): State<AppState>,
    Json(req): Json<GatewayConnectRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let port = req.port.unwrap_or(KNX_PORT);
    match state.knx_manager.connect(&req.ip, port, req.secure).await {
        Ok(msg) => Ok(Json(serde_json::json!({
            "success": true,
            "message": msg
        }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "success": false,
                "error": err
            })),
        )),
    }
}

async fn handle_knx_disconnect(State(state): State<AppState>) -> Json<serde_json::Value> {
    let _ = state.knx_manager.disconnect().await;
    Json(serde_json::json!({ "success": true }))
}

async fn handle_knx_status(State(state): State<AppState>) -> Json<GatewayConnectionStatus> {
    let status = state.knx_manager.get_status().await;
    Json(status)
}

#[derive(serde::Deserialize)]
pub struct KeyringDecryptReq {
    pub file_path: Option<String>,
    pub content: Option<String>,
    pub password: String,
}

#[derive(serde::Deserialize)]
pub struct ConnectKeyringReq {
    pub ip: String,
    pub port: Option<u16>,
    pub file_path: Option<String>,
    pub content: Option<String>,
    pub password: String,
    pub user_id: Option<u8>,
}

async fn handle_keyring_local_files() -> Json<Vec<String>> {
    Json(crate::keyring::find_local_knxkeys_files())
}

async fn handle_keyring_decrypt(
    Json(req): Json<KeyringDecryptReq>,
) -> Result<Json<crate::keyring::DecryptedKeyring>, (StatusCode, Json<serde_json::Value>)> {
    let xml_text = if let Some(path) = req.file_path {
        std::fs::read_to_string(&path)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": format!("Fehler beim Lesen der Datei {}: {}", path, e) }))))?
    } else if let Some(content) = req.content {
        content
    } else {
        return Err((StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "Weder Datei noch Inhalt übergeben." }))));
    };

    match crate::keyring::parse_and_decrypt_knxkeys(&xml_text, &req.password) {
        Ok(decrypted) => Ok(Json(decrypted)),
        Err(err) => Err((StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": err })))),
    }
}

async fn handle_knx_connect_keyring(
    State(state): State<AppState>,
    Json(req): Json<ConnectKeyringReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let xml_text = if let Some(path) = req.file_path {
        std::fs::read_to_string(&path)
            .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": format!("Fehler beim Lesen der Datei {}: {}", path, e) }))))?
    } else if let Some(content) = req.content {
        content
    } else {
        return Err((StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "Weder Datei noch Inhalt übergeben." }))));
    };

    let decrypted = crate::keyring::parse_and_decrypt_knxkeys(&xml_text, &req.password)
        .map_err(|err| (StatusCode::UNAUTHORIZED, Json(serde_json::json!({ "error": err }))))?;

    if decrypted.tunnels.is_empty() {
        return Err((StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "Keine Tunneling-Verbindungen im Schlüsselbund gefunden." }))));
    }

    // Pick tunnel: prefer requested user_id, or user_id 3, 4, 5, then 2
    let chosen_tunnel = if let Some(uid) = req.user_id {
        decrypted.tunnels.iter().find(|t| t.user_id == uid)
    } else {
        decrypted.tunnels.iter().find(|t| t.user_id == 3)
            .or_else(|| decrypted.tunnels.iter().find(|t| t.user_id == 4))
            .or_else(|| decrypted.tunnels.iter().find(|t| t.user_id == 5))
            .or_else(|| decrypted.tunnels.iter().find(|t| t.user_id == 2))
            .or_else(|| decrypted.tunnels.first())
    }.ok_or_else(|| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "Gewählter Tunnel nicht gefunden." }))))?;

    let secure_creds = KnxSecureCredentials {
        user_id: chosen_tunnel.user_id,
        user_password: chosen_tunnel.password.clone(),
        device_authentication: chosen_tunnel.authentication.clone(),
    };

    let port = req.port.unwrap_or(KNX_PORT);
    match state.knx_manager.connect(&req.ip, port, Some(secure_creds)).await {
        Ok(msg) => Ok(Json(serde_json::json!({
            "success": true,
            "message": msg,
            "tunnel_used": chosen_tunnel.user_id,
            "tunnel_ia": chosen_tunnel.individual_address,
            "project": decrypted.project_name
        }))),
        Err(err) => Err((StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({
            "success": false,
            "error": err
        })))),
    }
}

async fn ws_bus_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

async fn handle_socket(mut socket: WebSocket, state: AppState) {
    let mut rx = state.simulator.tx_telegram.subscribe();
    let mut diag_rx = state.diagnostics.tx_events.subscribe();

    // Send recent history to newly connected client (snapshot under short read lock)
    let history_snapshot: Vec<KnxTelegram> = {
        let history = state.simulator.telegram_history.read().await;
        history.iter().cloned().collect()
    };
    for telegram in history_snapshot {
        if let Ok(msg) = serde_json::to_string(&telegram) {
            if socket.send(Message::Text(msg)).await.is_err() {
                return;
            }
        }
    }

    let (mut sender, mut receiver) = socket.split();

    // Task to forward telegrams and diagnostics events to client
    let mut send_task = tokio::spawn(async move {
        loop {
            tokio::select! {
                res = rx.recv() => {
                    match res {
                        Ok(telegram) => {
                            if let Ok(msg) = serde_json::to_string(&telegram) {
                                if sender.send(Message::Text(msg)).await.is_err() {
                                    break;
                                }
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
                res = diag_rx.recv() => {
                    match res {
                        Ok(diag_event) => {
                            if let Ok(msg) = serde_json::to_string(&diag_event) {
                                if sender.send(Message::Text(msg)).await.is_err() {
                                    break;
                                }
                            }
                        }
                        Err(tokio::sync::broadcast::error::RecvError::Lagged(_)) => continue,
                        Err(_) => break,
                    }
                }
            }
        }
    });

    // Task to receive incoming client actions
    let sim = state.simulator.clone();
    let mut recv_task = tokio::spawn(async move {
        while let Some(Ok(msg)) = receiver.next().await {
            match msg {
                Message::Text(text) => {
                    if let Ok(action) = serde_json::from_str::<SimulateAction>(&text) {
                        sim.handle_action(action).await;
                    }
                }
                Message::Close(_) => break,
                _ => {}
            }
        }
    });

    tokio::select! {
        _ = (&mut send_task) => recv_task.abort(),
        _ = (&mut recv_task) => send_task.abort(),
    };
}

#[derive(Debug, serde::Deserialize)]
pub struct ImportCsvRequest {
    pub file_path: Option<String>,
    pub content: Option<String>,
    pub project_name: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ImportKnxprojRequest {
    pub file_path: Option<String>,
    pub content_base64: Option<String>,
    pub password: Option<String>,
    pub project_name: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct SendTelegramRequest {
    pub destination: String,
    pub dpt: String,
    pub value: serde_json::Value,
}

async fn handle_import_local_files() -> Json<Vec<DetectedImportFile>> {
    Json(find_local_import_files())
}

async fn handle_import_csv(
    State(state): State<AppState>,
    Json(req): Json<ImportCsvRequest>,
) -> Result<Json<ImportSummary>, (StatusCode, Json<serde_json::Value>)> {
    let content = if let Some(path_str) = req.file_path.as_deref() {
        let bytes = fs::read(path_str).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({"error": format!("Konnte Datei nicht lesen: {}", e)})),
            )
        })?;
        match String::from_utf8(bytes.clone()) {
            Ok(s) => s,
            Err(_) => bytes.iter().map(|&b| b as char).collect(),
        }
    } else if let Some(c) = req.content {
        c
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({"error": "Weder file_path noch content angegeben."})),
        ));
    };

    let p_name = req
        .project_name
        .as_deref()
        .unwrap_or("KNX Importiertes Projekt");
    let imported_project = parse_ets_csv(&content, p_name)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": e}))))?;

    let ga_count = imported_project.group_addresses.len();
    let room_count = imported_project.rooms.len();
    let floor_count = imported_project.floors.len();
    let block_count = imported_project.blocks.len();
    let file_name = req
        .file_path
        .unwrap_or_else(|| "ETS CSV Upload".to_string());

    {
        let mut proj = state.project.write().await;
        *proj = imported_project;
    }

    Ok(Json(ImportSummary {
        success: true,
        file_name,
        project_name: p_name.to_string(),
        group_address_count: ga_count,
        room_count,
        floor_count,
        block_count,
        message: format!(
            "{} Gruppenadressen, {} Räume und {} Bausteine erfolgreich importiert!",
            ga_count, room_count, block_count
        ),
    }))
}

async fn handle_import_knxproj(
    State(state): State<AppState>,
    Json(req): Json<ImportKnxprojRequest>,
) -> Result<Json<ImportSummary>, (StatusCode, Json<serde_json::Value>)> {
    let file_path_owned = req.file_path.clone();
    let content_b64 = req.content_base64;
    let password = req.password;
    let p_name = req
        .project_name
        .unwrap_or_else(|| "ETS KNX-Projekt".to_string());

    let mut imported_project = tokio::task::spawn_blocking(move || -> Result<Project, String> {
        let bytes = if let Some(path_str) = file_path_owned.as_deref() {
            fs::read(path_str).map_err(|e| format!("Konnte Datei nicht lesen: {}", e))?
        } else if let Some(b64) = content_b64.as_deref() {
            BASE64_STANDARD
                .decode(b64.trim())
                .map_err(|e| format!("Ungültiges Base64: {}", e))?
        } else {
            return Err("Weder file_path noch content_base64 angegeben.".to_string());
        };
        parse_knxproj(&bytes, password.as_deref(), &p_name)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))))?
    .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": e}))))?;

    // Auto-enrich imported devices from catalog if matching products exist
    let enriched_count = state.catalog.enrich_all_devices(&mut imported_project).await;

    let ga_count = imported_project.group_addresses.len();
    let room_count = imported_project.rooms.len();
    let floor_count = imported_project.floors.len();
    let block_count = imported_project.blocks.len();
    let p_name_resp = imported_project.name.clone();
    let file_name = req
        .file_path
        .unwrap_or_else(|| "ETS .knxproj Upload".to_string());

    let msg = if enriched_count > 0 {
        format!(
            "{} Gruppenadressen, {} Räume und {} Bausteine importiert ({} Geräte automatisch mit der Produktdatenbank synchronisiert)!",
            ga_count, room_count, block_count, enriched_count
        )
    } else {
        format!(
            "{} Gruppenadressen, {} Räume und {} Bausteine erfolgreich importiert!",
            ga_count, room_count, block_count
        )
    };

    {
        let mut proj = state.project.write().await;
        *proj = imported_project;
    }

    Ok(Json(ImportSummary {
        success: true,
        file_name,
        project_name: p_name_resp,
        group_address_count: ga_count,
        room_count,
        floor_count,
        block_count,
        message: msg,
    }))
}

async fn handle_knx_send_telegram(
    State(state): State<AppState>,
    Json(req): Json<SendTelegramRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let target_dest = if req.destination.contains('/') {
        req.destination.clone()
    } else {
        let proj = state.project.read().await;
        let q = req.destination.trim().to_lowercase();
        proj.group_addresses.iter()
            .find(|g| g.name.to_lowercase().contains(&q))
            .map(|g| g.address.clone())
            .unwrap_or(req.destination.clone())
    };

    let tg_opt = state
        .knx_manager
        .send_telegram(&target_dest, &req.dpt, &req.value)
        .await
        .map_err(|e| {
            (
                StatusCode::INTERNAL_SERVER_ERROR,
                Json(serde_json::json!({"error": e})),
            )
        })?;

    if let Some(tg) = tg_opt {
        state.simulator.emit_telegram(tg.clone()).await;
        Ok(Json(serde_json::json!({
            "success": true,
            "destination": target_dest,
            "telegram": tg
        })))
    } else {
        // Even if not connected to physical gateway, emit to simulator
        let now = Utc::now().format("%H:%M:%S%.3f").to_string();
        let val_fmt = crate::dpt::format_dpt_json_value(&req.dpt, &req.value);
        let sim_tg = KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: now,
            source: "1.1.255".to_string(),
            destination: target_dest.clone(),
            dpt: req.dpt,
            value_raw: vec![],
            value_formatted: val_fmt,
            telegram_type: "Write (SIM)".to_string(),
            priority: Some("Normal".to_string()),
            is_repeat: Some(false),
        };
        state.simulator.emit_telegram(sim_tg.clone()).await;
        Ok(Json(serde_json::json!({
            "success": true,
            "destination": target_dest,
            "telegram": sim_tg
        })))
    }
}

#[derive(Debug, serde::Deserialize)]
pub struct ReadGroupAddressRequest {
    pub destination: String,
}

async fn handle_knx_read_group_address(
    State(state): State<AppState>,
    Json(req): Json<ReadGroupAddressRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let proj = state.project.read().await;
    let clean_dest = if req.destination.contains('/') {
        req.destination.clone()
    } else {
        let q = req.destination.trim().to_lowercase();
        proj.group_addresses.iter()
            .find(|g| g.name.to_lowercase().contains(&q))
            .map(|g| g.address.clone())
            .unwrap_or(req.destination.clone())
    };

    let ga_meta = proj.group_addresses.iter().find(|g| g.address == clean_dest);
    let knx_status = state.knx_manager.get_status().await;

    Ok(Json(serde_json::json!({
        "success": true,
        "destination": clean_dest,
        "name": ga_meta.map(|g| g.name.clone()),
        "dpt": ga_meta.map(|g| g.dpt.clone()),
        "gateway_connected": knx_status.connected,
    })))
}

#[derive(Debug, serde::Deserialize)]
pub struct StartScanRequest {
    pub line: String,
    pub start: Option<u8>,
    pub end: Option<u8>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ProgModeScanRequest {
    pub timeout_ms: Option<u64>,
}

#[derive(Debug, serde::Deserialize)]
pub struct DeviceInfoRequest {
    pub address: String,
}

async fn handle_diag_results(State(state): State<AppState>) -> Json<Vec<ScannedAddressInfo>> {
    Json(state.diagnostics.get_scan_results().await)
}

async fn handle_diag_progress(State(state): State<AppState>) -> Json<LineScanProgress> {
    Json(state.diagnostics.get_scan_progress().await)
}

async fn handle_diag_scan_start(
    State(state): State<AppState>,
    Json(req): Json<StartScanRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let start = req.start.unwrap_or(1);
    let end = req.end.unwrap_or(255);
    state
        .diagnostics
        .start_line_scan(&req.line, start, end)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))))?;
    Ok(Json(serde_json::json!({ "success": true, "message": "Scan gestartet" })))
}

async fn handle_diag_scan_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.diagnostics.stop_line_scan().await;
    Json(serde_json::json!({ "success": true, "message": "Scan gestoppt" }))
}

async fn handle_diag_prog_mode_scan(
    State(state): State<AppState>,
    Json(req): Json<ProgModeScanRequest>,
) -> Result<Json<Vec<DeviceProgModeInfo>>, (StatusCode, Json<serde_json::Value>)> {
    let timeout = req.timeout_ms.unwrap_or(1500);
    state
        .diagnostics
        .scan_programming_mode(timeout)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))))
}

async fn handle_diag_prog_mode_devices(State(state): State<AppState>) -> Json<Vec<DeviceProgModeInfo>> {
    Json(state.diagnostics.get_prog_mode_devices().await)
}

async fn handle_diag_device_info(
    State(state): State<AppState>,
    Json(req): Json<DeviceInfoRequest>,
) -> Result<Json<DeviceDetailedInfo>, (StatusCode, Json<serde_json::Value>)> {
    state
        .diagnostics
        .query_device_info(&req.address)
        .await
        .map(Json)
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))))
}

async fn handle_diag_program_address(
    State(state): State<AppState>,
    Json(req): Json<ProgramAddressRequest>,
) -> Result<Json<ProgramAddressResult>, (StatusCode, Json<serde_json::Value>)> {
    let res = state
        .diagnostics
        .program_individual_address(&req.target_address, req.device_id)
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))))?;

    let proj = state.project.read().await;
    auto_save_if_enabled(&state, &proj).await;

    Ok(Json(res))
}

#[derive(Debug, serde::Deserialize)]
pub struct ImportKnxprodRequest {
    pub file_path: Option<String>,
    pub data_base64: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ImportYamlRequest {
    pub file_path: Option<String>,
    pub data_base64: Option<String>,
    pub yaml_text: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct OnlineSearchQuery {
    pub q: Option<String>,
    pub page: Option<u32>,
    pub page_size: Option<u32>,
}

#[derive(Debug, serde::Deserialize)]
pub struct OnlineImportRequest {
    pub order_number: String,
}

#[derive(Debug, serde::Deserialize)]
pub struct CreateDeviceRequest {
    pub product_id: String,
    pub individual_address: String,
    pub custom_name: Option<String>,
    pub room_id: Option<Uuid>,
}

#[derive(Debug, serde::Deserialize)]
pub struct LinkGaRequest {
    pub group_address_id: Option<Uuid>,
    pub group_address: Option<String>,
    pub unlink: Option<bool>,
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateParametersRequest {
    pub parameters: Vec<ParamUpdate>,
}

#[derive(Debug, serde::Deserialize)]
pub struct ParamUpdate {
    pub id: String,
    pub value: String,
}

async fn handle_catalog_products(State(state): State<AppState>) -> Json<Vec<CatalogProductSummary>> {
    Json(state.catalog.get_all_summaries().await)
}

async fn handle_catalog_product_detail(
    State(state): State<AppState>,
    axum::extract::Path(id): axum::extract::Path<String>,
) -> Result<Json<CatalogProduct>, (StatusCode, Json<serde_json::Value>)> {
    match state.catalog.get_product(&id).await {
        Some(product) => Ok(Json(product)),
        None => Err((
            StatusCode::NOT_FOUND,
            Json(serde_json::json!({ "error": format!("Produkt '{}' nicht im Katalog gefunden", id) })),
        )),
    }
}

async fn handle_catalog_import_knxprod(
    State(state): State<AppState>,
    Json(req): Json<ImportKnxprodRequest>,
) -> Result<Json<Vec<CatalogProductSummary>>, (StatusCode, Json<serde_json::Value>)> {
    let bytes = if let Some(path_str) = req.file_path {
        fs::read(&path_str).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Datei konnte nicht gelesen werden: {}", e) })),
            )
        })?
    } else if let Some(b64) = req.data_base64 {
        BASE64_STANDARD.decode(&b64).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Ungültiges Base64: {}", e) })),
            )
        })?
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Weder file_path noch data_base64 angegeben" })),
        ));
    };

    match state.catalog.import_knxprod_bytes(&bytes).await {
        Ok(products) => Ok(Json(products)),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

async fn handle_catalog_import_yaml(
    State(state): State<AppState>,
    Json(req): Json<ImportYamlRequest>,
) -> Result<Json<CatalogProductSummary>, (StatusCode, Json<serde_json::Value>)> {
    let bytes = if let Some(text) = req.yaml_text {
        text.into_bytes()
    } else if let Some(path_str) = req.file_path {
        fs::read(&path_str).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Datei konnte nicht gelesen werden: {}", e) })),
            )
        })?
    } else if let Some(b64) = req.data_base64 {
        BASE64_STANDARD.decode(&b64).map_err(|e| {
            (
                StatusCode::BAD_REQUEST,
                Json(serde_json::json!({ "error": format!("Ungültiges Base64: {}", e) })),
            )
        })?
    } else {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Weder yaml_text, file_path noch data_base64 angegeben" })),
        ));
    };

    match state.catalog.import_yaml_bytes(&bytes).await {
        Ok(summary) => Ok(Json(summary)),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

async fn handle_catalog_online_search(
    State(state): State<AppState>,
    Query(query): Query<OnlineSearchQuery>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let settings = state.storage.get_settings().await;
    let base_url = settings.online_catalog_url.trim_end_matches('/');
    let page = query.page.unwrap_or(1);
    let page_size = query.page_size.unwrap_or(30);

    let mut req_builder = state
        .http_client
        .get(format!("{}/api/v1/devices", base_url))
        .query(&[("page", page.to_string()), ("page_size", page_size.to_string())]);

    if let Some(ref q) = query.q {
        let trimmed = q.trim();
        if !trimmed.is_empty() {
            req_builder = req_builder.query(&[("q", trimmed)]);
        }
    }

    let resp = req_builder.send().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "error": format!("Online-Katalog '{}' nicht erreichbar: {}", base_url, e)
            })),
        )
    })?;

    if !resp.status().is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "error": format!("Online-Katalog antwortete mit HTTP-Status: {}", resp.status())
            })),
        ));
    }

    let json_val: serde_json::Value = resp.json().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "error": format!("Antwort des Online-Katalogs konnte nicht gelesen werden: {}", e)
            })),
        )
    })?;

    Ok(Json(json_val))
}

async fn handle_catalog_online_import(
    State(state): State<AppState>,
    Json(req): Json<OnlineImportRequest>,
) -> Result<Json<CatalogProduct>, (StatusCode, Json<serde_json::Value>)> {
    let order_number = req.order_number.trim();
    if order_number.is_empty() {
        return Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": "Bestellnummer darf nicht leer sein" })),
        ));
    }

    let settings = state.storage.get_settings().await;
    let base_url = settings.online_catalog_url.trim_end_matches('/');
    let url = format!("{}/api/v1/devices/{}/yaml", base_url, order_number);

    let resp = state.http_client.get(&url).send().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "error": format!("Online-Katalog '{}' nicht erreichbar: {}", base_url, e)
            })),
        )
    })?;

    if !resp.status().is_success() {
        return Err((
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({
                "error": format!("Gerät '{}' nicht im Online-Katalog gefunden (HTTP {})", order_number, resp.status())
            })),
        ));
    }

    let bytes = resp.bytes().await.map_err(|e| {
        (
            StatusCode::BAD_GATEWAY,
            Json(serde_json::json!({ "error": format!("Download-Fehler: {}", e) })),
        )
    })?;

    let summary = state.catalog.import_yaml_bytes(&bytes).await.map_err(|e| {
        (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": format!("Fehler beim Importieren des Geräts: {}", e) })),
        )
    })?;

    let product = state.catalog.get_product(&summary.id).await.ok_or_else(|| {
        (
            StatusCode::INTERNAL_SERVER_ERROR,
            Json(serde_json::json!({ "error": "Importiertes Produkt konnte nicht aus der Datenbank geladen werden" })),
        )
    })?;

    Ok(Json(product))
}

async fn handle_catalog_create_device(
    State(state): State<AppState>,
    Json(req): Json<CreateDeviceRequest>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let mut dev = state
        .catalog
        .create_device_from_product(&req.product_id, &req.individual_address, req.custom_name.as_deref())
        .await
        .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))))?;

    if let Some(r_id) = req.room_id {
        for ch in &mut dev.channels {
            ch.room_id = Some(r_id);
        }
    }

    let mut proj = state.project.write().await;
    proj.devices.push(dev.clone());
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(dev))
}

async fn handle_catalog_download_default(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let count = state.catalog.scan_database_folder().await;
    let total = state.catalog.get_all_summaries().await.len();
    Ok(Json(serde_json::json!({
        "success": true,
        "loaded_count": count,
        "total_catalog_products": total,
        "message": format!("{} Produkte aus der Standard-Datenbank geladen (Gesamtkatalog: {} Produkte)", count, total)
    })))
}

async fn handle_catalog_sync_project(
    State(state): State<AppState>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let mut proj = state.project.write().await;
    let enriched_count = state.catalog.enrich_all_devices(&mut proj).await;
    let cloned = proj.clone();
    drop(proj);

    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(serde_json::json!({
        "success": true,
        "enriched_count": enriched_count,
        "message": format!("{} Geräte erfolgreich mit der Produktdatenbank synchronisiert", enriched_count),
        "project": cloned
    })))
}

async fn handle_device_ko_link_ga(
    State(state): State<AppState>,
    axum::extract::Path((device_id, ko_number)): axum::extract::Path<(Uuid, u32)>,
    Json(req): Json<LinkGaRequest>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let mut proj = state.project.write().await;

    let mut matched_ga_id = req.group_address_id;
    let mut matched_ga_addr = req.group_address.clone();

    if let Some(id) = matched_ga_id {
        if let Some(ga) = proj.group_addresses.iter().find(|g| g.id == id) {
            matched_ga_addr = Some(ga.address.clone());
        }
    } else if let Some(ref addr) = matched_ga_addr {
        if let Some(ga) = proj.group_addresses.iter().find(|g| &g.address == addr) {
            matched_ga_id = Some(ga.id);
        }
    }

    let device = proj
        .devices
        .iter_mut()
        .find(|d| d.id == device_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("Gerät '{}' nicht gefunden", device_id) })),
            )
        })?;

    let ko = device
        .communication_objects
        .iter_mut()
        .find(|k| k.number == ko_number)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("KO #{} nicht auf Gerät gefunden", ko_number) })),
            )
        })?;

    let unlink = req.unlink.unwrap_or(false);
    if unlink {
        if let Some(id) = matched_ga_id {
            ko.group_address_ids.retain(|x| *x != id);
        }
        if let Some(ref addr) = matched_ga_addr {
            ko.group_addresses.retain(|a| a != addr);
        }
    } else {
        if let Some(id) = matched_ga_id {
            if !ko.group_address_ids.contains(&id) {
                ko.group_address_ids.push(id);
            }
        }
        if let Some(ref addr) = matched_ga_addr {
            if !ko.group_addresses.contains(addr) {
                ko.group_addresses.push(addr.clone());
            }
        }
    }

    let res_dev = device.clone();

    if unlink {
        let pin_str = format!("ko-{}", ko_number);
        let remaining_addrs: std::collections::HashSet<String> = res_dev
            .communication_objects
            .iter()
            .find(|k| k.number == ko_number)
            .map(|k| k.group_addresses.iter().cloned().collect())
            .unwrap_or_default();

        let dev_ko_gas: std::collections::HashMap<(Uuid, String), std::collections::HashSet<String>> = proj
            .devices
            .iter()
            .flat_map(|d| {
                d.communication_objects.iter().map(move |k| {
                    (
                        (d.id, format!("ko-{}", k.number)),
                        k.group_addresses.iter().cloned().collect::<std::collections::HashSet<String>>(),
                    )
                })
            })
            .collect();

        proj.connections.retain(|c| {
            if c.from_node_id == device_id && c.from_pin == pin_str {
                if let Some(other_gas) = dev_ko_gas.get(&(c.to_node_id, c.to_pin.clone())) {
                    return remaining_addrs.intersection(other_gas).next().is_some();
                }
            } else if c.to_node_id == device_id && c.to_pin == pin_str {
                if let Some(other_gas) = dev_ko_gas.get(&(c.from_node_id, c.from_pin.clone())) {
                    return remaining_addrs.intersection(other_gas).next().is_some();
                }
            }
            true
        });
    }

    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(res_dev))
}

async fn handle_device_update_parameters(
    State(state): State<AppState>,
    axum::extract::Path(device_id): axum::extract::Path<Uuid>,
    Json(req): Json<UpdateParametersRequest>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let mut proj = state.project.write().await;
    let device = proj
        .devices
        .iter_mut()
        .find(|d| d.id == device_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("Gerät '{}' nicht gefunden", device_id) })),
            )
        })?;

    for update in req.parameters {
        if let Some(param) = device
            .parameters
            .iter_mut()
            .find(|p| p.id == update.id || p.name == update.id)
        {
            param.value = update.value;
        }
    }

    crate::programming::evaluate_assign_rules(&mut device.parameters, &device.assign_rules);
    crate::programming::synchronize_dependent_parameters(&mut device.parameters);
    crate::model::resolve_device_dynamic_kos(device);
    device.visible_ko_numbers = crate::model::calculate_active_ko_numbers(device);

    let res_dev = device.clone();
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(res_dev))
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateDeviceChannelRequest {
    pub name: Option<String>,
    pub room_id: Option<Option<Uuid>>,
    pub position: Option<Option<Position>>,
}

async fn handle_device_update_channel(
    State(state): State<AppState>,
    axum::extract::Path((device_id, channel_id)): axum::extract::Path<(Uuid, Uuid)>,
    Json(req): Json<UpdateDeviceChannelRequest>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let mut proj = state.project.write().await;
    let device = proj
        .devices
        .iter_mut()
        .find(|d| d.id == device_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("Gerät '{}' nicht gefunden", device_id) })),
            )
        })?;

    let ch = device
        .channels
        .iter_mut()
        .find(|c| c.id == channel_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("Kanal '{}' nicht gefunden", channel_id) })),
            )
        })?;

    if let Some(name) = req.name {
        ch.name = name;
    }
    if let Some(rid) = req.room_id {
        ch.room_id = rid;
    }
    if let Some(pos) = req.position {
        ch.position = pos;
    }

    crate::model::resolve_device_dynamic_kos(device);

    let res_dev = device.clone();
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(res_dev))
}

#[derive(Debug, serde::Deserialize)]
pub struct DevicePositionRequest {
    pub position: Option<Position>,
    pub room_id: Option<Uuid>,
    pub visible_ko_numbers: Option<Vec<u32>>,
}

async fn handle_device_position(
    State(state): State<AppState>,
    axum::extract::Path(device_id): axum::extract::Path<Uuid>,
    Json(req): Json<DevicePositionRequest>,
) -> Result<Json<KnxDevice>, (StatusCode, Json<serde_json::Value>)> {
    let mut proj = state.project.write().await;
    let device = proj
        .devices
        .iter_mut()
        .find(|d| d.id == device_id)
        .ok_or_else(|| {
            (
                StatusCode::NOT_FOUND,
                Json(serde_json::json!({ "error": format!("Gerät '{}' nicht gefunden", device_id) })),
            )
        })?;

    if req.position.is_some() || req.position.is_none() && req.visible_ko_numbers.is_none() && req.room_id.is_none() {
        device.position = req.position;
    }
    if let Some(rid) = req.room_id {
        device.room_id = Some(rid);
    }
    if let Some(kos) = req.visible_ko_numbers {
        device.visible_ko_numbers = kos;
    }

    let res_dev = device.clone();
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(res_dev))
}

#[derive(Debug, serde::Deserialize)]
pub struct ConnectPinsRequest {
    pub from_node_id: Uuid,
    pub from_pin: String,
    pub to_node_id: Uuid,
    pub to_pin: String,
    pub connection_id: Option<Uuid>,
}

#[derive(Debug, serde::Serialize)]
pub struct ConnectPinsResponse {
    pub success: bool,
    pub connection: WireConnection,
    pub group_address: Option<GroupAddress>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub project: Option<Project>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub blocks: Option<Vec<FunctionBlock>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub connections: Option<Vec<WireConnection>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub group_addresses: Option<Vec<GroupAddress>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub device_ko_links: Option<Vec<DeviceKoLinksDelta>>,
}

#[derive(Debug, serde::Deserialize)]
pub struct DisconnectPinsRequest {
    pub connection_id: Uuid,
}

async fn handle_wiring_connect(
    State(state): State<AppState>,
    Query(q): Query<SlimQuery>,
    Json(req): Json<ConnectPinsRequest>,
) -> Json<ConnectPinsResponse> {
    if q.slim == Some(1) {
        let resp = {
            let mut proj = state.project.write().await;
            let (conn, ga) = AutoGaRouter::connect_endpoints(
                &mut proj,
                req.from_node_id,
                &req.from_pin,
                req.to_node_id,
                &req.to_pin,
                req.connection_id,
            );
            ConnectPinsResponse {
                success: true,
                connection: conn,
                group_address: ga,
                project: None,
                blocks: Some(proj.blocks.clone()),
                connections: Some(proj.connections.clone()),
                group_addresses: Some(proj.group_addresses.clone()),
                device_ko_links: Some(collect_device_ko_links(&proj)),
            }
        };
        schedule_auto_save(&state);
        return Json(resp);
    }

    let mut proj = state.project.write().await;
    let (conn, ga) = AutoGaRouter::connect_endpoints(
        &mut proj,
        req.from_node_id,
        &req.from_pin,
        req.to_node_id,
        &req.to_pin,
        req.connection_id,
    );
    let cloned = proj.clone();
    drop(proj);
    schedule_auto_save(&state);

    Json(ConnectPinsResponse {
        success: true,
        connection: conn,
        group_address: ga,
        project: Some(cloned),
        blocks: None,
        connections: None,
        group_addresses: None,
        device_ko_links: None,
    })
}

#[derive(Debug, serde::Deserialize)]
pub struct DisconnectBatchRequest {
    pub connection_ids: Vec<Uuid>,
}

fn unlink_shared_gas_for_removed_connections(proj: &mut Project, removed: &[WireConnection]) {
    if removed.is_empty() {
        return;
    }

    for conn in removed {
        let from_ko_num = conn.from_pin.strip_prefix("ko-").and_then(|s| s.parse::<u32>().ok());
        let to_ko_num = conn.to_pin.strip_prefix("ko-").and_then(|s| s.parse::<u32>().ok());

        let (Some(fk_num), Some(tk_num)) = (from_ko_num, to_ko_num) else {
            continue;
        };

        let from_gas: Vec<String> = proj
            .devices
            .iter()
            .find(|d| d.id == conn.from_node_id)
            .and_then(|d| d.communication_objects.iter().find(|k| k.number == fk_num))
            .map(|k| k.group_addresses.clone())
            .unwrap_or_default();

        let to_gas: Vec<String> = proj
            .devices
            .iter()
            .find(|d| d.id == conn.to_node_id)
            .and_then(|d| d.communication_objects.iter().find(|k| k.number == tk_num))
            .map(|k| k.group_addresses.clone())
            .unwrap_or_default();

        let shared_gas: Vec<String> = from_gas
            .into_iter()
            .filter(|ga| to_gas.contains(ga))
            .collect();

        if shared_gas.is_empty() {
            continue;
        }

        for ga in shared_gas {
            let ga_id_opt = proj.group_addresses.iter().find(|g| g.address == ga).map(|g| g.id);

            // Check if from_node_id:from_pin still has any remaining connection whose other endpoint has `ga`
            let from_still_uses_ga = proj.connections.iter().any(|c| {
                let other = if c.from_node_id == conn.from_node_id && c.from_pin == conn.from_pin {
                    Some((c.to_node_id, &c.to_pin))
                } else if c.to_node_id == conn.from_node_id && c.to_pin == conn.from_pin {
                    Some((c.from_node_id, &c.from_pin))
                } else {
                    None
                };
                if let Some((other_dev_id, other_pin)) = other {
                    if let Some(ok_num) = other_pin.strip_prefix("ko-").and_then(|s| s.parse::<u32>().ok()) {
                        return proj
                            .devices
                            .iter()
                            .find(|d| d.id == other_dev_id)
                            .and_then(|d| d.communication_objects.iter().find(|k| k.number == ok_num))
                            .map(|k| k.group_addresses.contains(&ga))
                            .unwrap_or(false);
                    }
                }
                false
            });

            if !from_still_uses_ga {
                if let Some(dev) = proj.devices.iter_mut().find(|d| d.id == conn.from_node_id) {
                    if let Some(ko) = dev.communication_objects.iter_mut().find(|k| k.number == fk_num) {
                        ko.group_addresses.retain(|a| a != &ga);
                        if let Some(gid) = ga_id_opt {
                            ko.group_address_ids.retain(|id| *id != gid);
                        }
                    }
                }
            }

            // Check if to_node_id:to_pin still has any remaining connection whose other endpoint has `ga`
            let to_still_uses_ga = proj.connections.iter().any(|c| {
                let other = if c.from_node_id == conn.to_node_id && c.from_pin == conn.to_pin {
                    Some((c.to_node_id, &c.to_pin))
                } else if c.to_node_id == conn.to_node_id && c.to_pin == conn.to_pin {
                    Some((c.from_node_id, &c.from_pin))
                } else {
                    None
                };
                if let Some((other_dev_id, other_pin)) = other {
                    if let Some(ok_num) = other_pin.strip_prefix("ko-").and_then(|s| s.parse::<u32>().ok()) {
                        return proj
                            .devices
                            .iter()
                            .find(|d| d.id == other_dev_id)
                            .and_then(|d| d.communication_objects.iter().find(|k| k.number == ok_num))
                            .map(|k| k.group_addresses.contains(&ga))
                            .unwrap_or(false);
                    }
                }
                false
            });

            if !to_still_uses_ga {
                if let Some(dev) = proj.devices.iter_mut().find(|d| d.id == conn.to_node_id) {
                    if let Some(ko) = dev.communication_objects.iter_mut().find(|k| k.number == tk_num) {
                        ko.group_addresses.retain(|a| a != &ga);
                        if let Some(gid) = ga_id_opt {
                            ko.group_address_ids.retain(|id| *id != gid);
                        }
                    }
                }
            }
        }
    }
}

async fn handle_wiring_disconnect(
    State(state): State<AppState>,
    Json(req): Json<DisconnectPinsRequest>,
) -> Json<serde_json::Value> {
    let mut proj = state.project.write().await;
    let removed: Vec<WireConnection> = proj
        .connections
        .iter()
        .filter(|c| c.id == req.connection_id)
        .cloned()
        .collect();
    proj.connections.retain(|c| c.id != req.connection_id);
    unlink_shared_gas_for_removed_connections(&mut proj, &removed);
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Json(serde_json::json!({
        "success": true,
        "connection_id": req.connection_id
    }))
}

async fn handle_wiring_disconnect_batch(
    State(state): State<AppState>,
    Json(req): Json<DisconnectBatchRequest>,
) -> Json<serde_json::Value> {
    let mut proj = state.project.write().await;
    let initial_count = proj.connections.len();
    let to_remove: std::collections::HashSet<Uuid> = req.connection_ids.into_iter().collect();
    let removed: Vec<WireConnection> = proj
        .connections
        .iter()
        .filter(|c| to_remove.contains(&c.id))
        .cloned()
        .collect();
    proj.connections.retain(|c| !to_remove.contains(&c.id));
    unlink_shared_gas_for_removed_connections(&mut proj, &removed);
    let removed_count = initial_count - proj.connections.len();
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    Json(serde_json::json!({
        "success": true,
        "removed_count": removed_count
    }))
}

// ----------------------------------------------------------------------------
// Topology Management Handlers
// ----------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
pub struct AddAreaRequest {
    pub area_number: u8,
    pub name: String,
    pub medium: KnxMediumType,
}

#[derive(Debug, serde::Deserialize)]
pub struct AddLineRequest {
    pub area_id: Uuid,
    pub line_number: u8,
    pub name: String,
    pub medium: KnxMediumType,
    #[serde(default)]
    pub coupler_filter_mode: Option<LineCouplerFilterMode>,
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateLineRequest {
    pub name: Option<String>,
    pub medium: Option<KnxMediumType>,
    pub coupler_filter_mode: Option<LineCouplerFilterMode>,
    pub manual_forward_gas: Option<Vec<String>>,
    pub coupler_device_id: Option<Option<Uuid>>,
    pub description: Option<String>,
}

#[derive(Debug, serde::Deserialize)]
pub struct MoveDeviceRequest {
    pub device_id: Uuid,
    pub target_line_address: String,
}

async fn handle_get_topology(
    State(state): State<AppState>,
) -> Json<serde_json::Value> {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    let issues = TopologyManager::validate_topology(&proj);
    Json(serde_json::json!({
        "topology": proj.topology,
        "issues": issues,
        "devices": proj.devices,
        "group_addresses": proj.group_addresses,
    }))
}

async fn handle_add_area(
    State(state): State<AppState>,
    Json(req): Json<AddAreaRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    let topo = proj.topology.as_mut().unwrap();

    if topo.areas.iter().any(|a| a.area_number == req.area_number) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": format!("Bereich {} existiert bereits.", req.area_number) })),
        );
    }

    let area_id = Uuid::new_v4();
    let new_area = TopologyArea {
        id: area_id,
        area_number: req.area_number,
        address: req.area_number.to_string(),
        name: req.name,
        medium: req.medium,
        lines: Vec::new(),
    };
    topo.areas.push(new_area);
    topo.areas.sort_by_key(|a| a.area_number);
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    (StatusCode::CREATED, Json(serde_json::json!({ "topology": cloned.topology })))
}

async fn handle_add_line(
    State(state): State<AppState>,
    Json(req): Json<AddLineRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    let topo = proj.topology.as_mut().unwrap();

    let area = match topo.areas.iter_mut().find(|a| a.id == req.area_id) {
        Some(a) => a,
        None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Bereich nicht gefunden" }))),
    };

    if area.lines.iter().any(|l| l.line_number == req.line_number) {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": format!("Linie {}.{} existiert bereits.", area.area_number, req.line_number) })),
        );
    }

    let line_addr = format!("{}.{}", area.area_number, req.line_number);
    let line_id = Uuid::new_v4();
    let new_line = TopologyLine {
        id: line_id,
        area_id: area.id,
        line_number: req.line_number,
        address: line_addr.clone(),
        name: req.name,
        medium: req.medium,
        coupler_device_id: None,
        coupler_filter_mode: req.coupler_filter_mode.unwrap_or(LineCouplerFilterMode::Filter),
        manual_forward_gas: Vec::new(),
        description: format!("KNX Linie {}", line_addr),
    };
    area.lines.push(new_line);
    area.lines.sort_by_key(|l| l.line_number);
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    (StatusCode::CREATED, Json(serde_json::json!({ "topology": cloned.topology })))
}

async fn handle_update_line(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
    Json(req): Json<UpdateLineRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    let topo = proj.topology.as_mut().unwrap();

    let mut found = false;
    for area in &mut topo.areas {
        for line in &mut area.lines {
            if line.id == line_id {
                if let Some(ref name) = req.name { line.name = name.clone(); }
                if let Some(medium) = req.medium { line.medium = medium; }
                if let Some(mode) = req.coupler_filter_mode { line.coupler_filter_mode = mode; }
                if let Some(ref gas) = req.manual_forward_gas { line.manual_forward_gas = gas.clone(); }
                if let Some(coupler_opt) = req.coupler_device_id { line.coupler_device_id = coupler_opt; }
                if let Some(ref desc) = req.description { line.description = desc.clone(); }
                found = true;
                break;
            }
        }
        if found { break; }
    }

    if found {
        let cloned = proj.clone();
        drop(proj);
        auto_save_if_enabled(&state, &cloned).await;
        (StatusCode::OK, Json(serde_json::json!({ "topology": cloned.topology })))
    } else {
        (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Linie nicht gefunden" })))
    }
}

async fn handle_delete_line(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);

    let mut line_addr_opt = None;
    if let Some(topo) = &proj.topology {
        for area in &topo.areas {
            for line in &area.lines {
                if line.id == line_id {
                    line_addr_opt = Some(line.address.clone());
                    break;
                }
            }
        }
    }

    let line_addr = match line_addr_opt {
        Some(addr) => addr,
        None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Linie nicht gefunden" }))),
    };

    let prefix = format!("{}.", line_addr);
    let dev_count = proj.devices.iter().filter(|d| d.individual_address.starts_with(&prefix)).count();
    if dev_count > 0 {
        return (
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({
                "error": format!("Linie {} kann nicht gelöscht werden: Es sind noch {} Gerät(e) zugewiesen.", line_addr, dev_count)
            })),
        );
    }

    let topo = proj.topology.as_mut().unwrap();
    for area in &mut topo.areas {
        area.lines.retain(|l| l.id != line_id);
    }
    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    (StatusCode::OK, Json(serde_json::json!({ "topology": cloned.topology })))
}

async fn handle_get_filter_table(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    match TopologyManager::calculate_filter_table(&proj, line_id) {
        Ok(summary) => (StatusCode::OK, Json(serde_json::json!(summary))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

async fn handle_audit_line_coupler(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let (summary, expected_bitmap, line_opt, coupler_addr) = {
        let mut proj = state.project.write().await;
        TopologyManager::ensure_topology(&mut proj);

        let summary = match TopologyManager::calculate_filter_table(&proj, line_id) {
            Ok(s) => s,
            Err(err) => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
        };

        let expected_bitmap = match hex::decode(&summary.raw_bitmap_hex) {
            Ok(b) => b,
            Err(e) => return (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() }))),
        };

        let topo = proj.topology.as_ref().unwrap();
        let mut l_found = None;
        for area in &topo.areas {
            for line in &area.lines {
                if line.id == line_id {
                    l_found = Some(line.clone());
                    break;
                }
            }
            if l_found.is_some() { break; }
        }
        let line = match l_found {
            Some(l) => l,
            None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Linie nicht gefunden" }))),
        };
        let c_addr = format!("{}.0", line.address);
        (summary, expected_bitmap, line, c_addr)
    };
    let _ = summary;

    let is_real_bus = state.knx_manager.get_status().await.connected;
    if is_real_bus {
        // Read 8192-byte bitmap from coupler on bus in 32-byte chunks (<= 63 byte KNX APDU limit)
        let mut client = match crate::programming::DeviceBusClient::new(state.knx_manager.clone(), &coupler_addr) {
            Ok(c) => c,
            Err(e) => return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
        };

        if let Err(e) = client.connect().await {
            return (StatusCode::BAD_GATEWAY, Json(serde_json::json!({ "error": format!("Verbindung zum Koppler {} fehlgeschlagen: {}", coupler_addr, e) })));
        }

        let mut actual_bitmap = vec![0u8; 8192];
        let mut read_failed = false;
        let mut err_msg = String::new();

        for chunk_idx in 0..256 {
            let addr = 0x0100u16.saturating_add((chunk_idx * 32) as u16);
            match client.read_memory(addr, 32).await {
                Ok(data) => {
                    let d_len = data.len().min(32);
                    let start = chunk_idx * 32;
                    actual_bitmap[start..start + d_len].copy_from_slice(&data[..d_len]);
                }
                Err(e) => {
                    read_failed = true;
                    err_msg = format!("Fehler beim Lesen der Filtertabelle bei 0x{:04X}: {}", addr, e);
                    break;
                }
            }
        }

        let _ = client.disconnect().await;

        if read_failed {
            return (StatusCode::BAD_GATEWAY, Json(serde_json::json!({ "error": err_msg })));
        }

        let proj = state.project.read().await;
        let audit = TopologyManager::compare_filter_bitmaps(&proj, &line_opt, &actual_bitmap, &expected_bitmap);
        (StatusCode::OK, Json(serde_json::to_value(audit).unwrap()))
    } else {
        // Simulated audit: 100% synchronized with expected bitmap
        let proj = state.project.read().await;
        let audit = TopologyManager::compare_filter_bitmaps(&proj, &line_opt, &expected_bitmap, &expected_bitmap);
        (StatusCode::OK, Json(serde_json::to_value(audit).unwrap()))
    }
}

async fn handle_move_device(
    State(state): State<AppState>,
    Json(req): Json<MoveDeviceRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    match TopologyManager::move_device_to_line(&mut proj, req.device_id, &req.target_line_address) {
        Ok(new_address) => {
            let cloned = proj.clone();
            drop(proj);
            auto_save_if_enabled(&state, &cloned).await;
            (StatusCode::OK, Json(serde_json::json!({
                "success": true,
                "new_address": new_address,
                "project": cloned
            })))
        }
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

async fn handle_validate_topology(
    State(state): State<AppState>,
) -> Json<serde_json::Value> {
    let mut proj = state.project.write().await;
    TopologyManager::ensure_topology(&mut proj);
    let issues = TopologyManager::validate_topology(&proj);
    Json(serde_json::json!({ "issues": issues }))
}

// ----------------------------------------------------------------------------
// Programming Engine & KNX Data Secure Handlers
// ----------------------------------------------------------------------------

#[derive(Debug, serde::Deserialize)]
pub struct CreateJobRequest {
    pub device_id: Uuid,
    pub job_type: ProgrammingJobType,
}

#[derive(Debug, serde::Deserialize)]
pub struct UpdateDeviceSecurityRequest {
    pub is_secure_enabled: bool,
    #[serde(default)]
    pub serial_number: Option<String>,
    pub fdsk: Option<String>,
    #[serde(default)]
    pub generate_new_tool_key: bool,
}

async fn handle_get_programming_jobs(
    State(state): State<AppState>,
) -> Json<Vec<ProgrammingJob>> {
    Json(state.programming.get_jobs().await)
}

async fn handle_create_programming_job(
    State(state): State<AppState>,
    Json(req): Json<CreateJobRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.enqueue_job(req.device_id, req.job_type).await {
        Ok(job) => (StatusCode::CREATED, Json(serde_json::json!(job))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

async fn handle_flash_filter_table(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.enqueue_filter_table_job(line_id).await {
        Ok(job) => (StatusCode::CREATED, Json(serde_json::json!(job))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

async fn handle_cancel_programming_job(
    AxPath(job_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.cancel_job(job_id).await {
        Ok(_) => (StatusCode::OK, Json(serde_json::json!({ "success": true }))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

async fn handle_device_dirty_state(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let proj = state.project.read().await;
    let dev = match proj.devices.iter().find(|d| d.id == device_id) {
        Some(d) => d,
        None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Gerät nicht gefunden" }))),
    };

    let details = ProgrammingJobManager::get_device_dirty_details(dev);
    let last_flashed = dev.last_flashed_state.as_ref().map(|s| s.flashed_at);

    (StatusCode::OK, Json(serde_json::json!({
        "device_id": device_id,
        "is_dirty": details.is_dirty,
        "reasons": details.reasons,
        "parameter_diffs": details.parameter_diffs,
        "address_changed": details.address_changed,
        "added_gas": details.added_gas,
        "removed_gas": details.removed_gas,
        "added_associations": details.added_associations,
        "removed_associations": details.removed_associations,
        "is_initial": details.is_initial,
        "last_flashed": last_flashed,
        "is_secure": dev.security.as_ref().map(|s| s.is_secure_enabled).unwrap_or(false),
    })))
}

async fn handle_read_device_live_state(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.read_device_live_state(device_id).await {
        Ok(res) => (StatusCode::OK, Json(serde_json::to_value(res).unwrap())),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

async fn handle_device_compare_live(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.compare_device_live(device_id).await {
        Ok(res) => (StatusCode::OK, Json(serde_json::to_value(res).unwrap())),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

async fn handle_device_merge_live(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
    Json(req): Json<crate::programming::LiveDeviceMergeRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.merge_device_live(device_id, req).await {
        Ok(res) => {
            let p_lock = state.project.read().await;
            let cloned = p_lock.clone();
            drop(p_lock);
            auto_save_if_enabled(&state, &cloned).await;
            (StatusCode::OK, Json(serde_json::to_value(res).unwrap()))
        }
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

async fn handle_mark_device_synced(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    let dev = match proj.devices.iter_mut().find(|d| d.id == device_id) {
        Some(d) => d,
        None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Gerät nicht gefunden" }))),
    };

    let gas: Vec<String> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().cloned()).collect();
    let assocs: Vec<(u32, String)> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().map(move |ga| (k.number, ga.clone()))).collect();
    let params: HashMap<String, String> = dev.parameters.iter().map(|p| (p.id.clone(), p.value.clone())).collect();

    let snap = DeviceFlashedSnapshot {
        individual_address: dev.individual_address.clone(),
        group_addresses: gas,
        associations: assocs,
        parameters: params,
        flashed_at: Utc::now(),
    };
    dev.last_flashed_state = Some(snap);

    let details = ProgrammingJobManager::get_device_dirty_details(dev);
    let last_flashed = dev.last_flashed_state.as_ref().map(|s| s.flashed_at);

    (StatusCode::OK, Json(serde_json::json!({
        "device_id": device_id,
        "is_dirty": details.is_dirty,
        "reasons": details.reasons,
        "parameter_diffs": details.parameter_diffs,
        "address_changed": details.address_changed,
        "added_gas": details.added_gas,
        "removed_gas": details.removed_gas,
        "added_associations": details.added_associations,
        "removed_associations": details.removed_associations,
        "is_initial": details.is_initial,
        "last_flashed": last_flashed,
        "is_secure": dev.security.as_ref().map(|s| s.is_secure_enabled).unwrap_or(false),
    })))
}

async fn handle_device_security(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
    Json(req): Json<UpdateDeviceSecurityRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    let mut proj = state.project.write().await;
    let dev = match proj.devices.iter_mut().find(|d| d.id == device_id) {
        Some(d) => d,
        None => return (StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Gerät nicht gefunden" }))),
    };

    let mut current_sec = dev.security.clone().unwrap_or(KnxDataSecureConfig {
        is_secure_enabled: false,
        serial_number: None,
        fdsk: None,
        tool_key: None,
        sequence_number: 1,
    });

    current_sec.is_secure_enabled = req.is_secure_enabled;
    if req.serial_number.is_some() {
        current_sec.serial_number = req.serial_number;
    }

    if let Some(fdsk_str) = req.fdsk {
        if !fdsk_str.trim().is_empty() {
            match crate::data_secure::parse_fdsk(&fdsk_str) {
                Ok(_) => {
                    current_sec.fdsk = Some(fdsk_str);
                }
                Err(e) => {
                    return (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": format!("Ungültiger FDSK: {}", e) })));
                }
            }
        }
    }

    if req.generate_new_tool_key || current_sec.tool_key.is_none() {
        current_sec.tool_key = Some(crate::data_secure::generate_tool_key());
    }

    dev.security = Some(current_sec.clone());

    let cloned = proj.clone();
    drop(proj);
    auto_save_if_enabled(&state, &cloned).await;

    (StatusCode::OK, Json(serde_json::json!({
        "success": true,
        "security": current_sec,
    })))
}

// =========================================================================
// Bus Monitor & Telegram Recorder Handlers
// =========================================================================

async fn handle_recorder_start(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.start();
    Json(serde_json::json!({ "status": "recording" }))
}

async fn handle_recorder_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.stop();
    Json(serde_json::json!({ "status": "idle" }))
}

async fn handle_recorder_pause(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.pause();
    Json(serde_json::json!({ "status": "paused" }))
}

async fn handle_recorder_clear(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.clear();
    Json(serde_json::json!({ "status": "cleared" }))
}

async fn handle_recorder_stats(State(state): State<AppState>) -> Json<BusStatistics> {
    let mut rec = state.recorder.write().await;
    Json(rec.get_statistics())
}

async fn handle_recorder_telegrams(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Json<Vec<KnxTelegram>> {
    let filter = if params.is_empty() {
        None
    } else {
        Some(TelegramFilter {
            source: params.get("source").cloned(),
            destination: params.get("destination").cloned(),
            telegram_type: params.get("type").cloned(),
            dpt: params.get("dpt").cloned(),
            search_text: params.get("search").cloned(),
        })
    };
    let limit = params
        .get("limit")
        .and_then(|l| l.parse::<usize>().ok())
        .unwrap_or(500);

    let rec = state.recorder.read().await;
    Json(rec.get_telegrams(filter.as_ref(), limit))
}

async fn handle_recorder_export(
    State(state): State<AppState>,
    Query(params): Query<HashMap<String, String>>,
) -> Response {
    let format = params.get("format").map(|f| f.to_lowercase()).unwrap_or_else(|| "csv".to_string());
    let rec = state.recorder.read().await;

    if format == "xml" {
        let content = rec.export_xml();
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "application/xml; charset=utf-8")
            .header(header::CONTENT_DISPOSITION, "attachment; filename=\"busmonitor_export.xml\"")
            .body(content.into())
            .unwrap()
    } else {
        let content = rec.export_csv();
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
            .header(header::CONTENT_DISPOSITION, "attachment; filename=\"busmonitor_export.csv\"")
            .body(content.into())
            .unwrap()
    }
}

async fn handle_recorder_import(
    State(state): State<AppState>,
    body: String,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match TelegramRecorder::import_csv(&body) {
        Ok(telegrams) => {
            let count = telegrams.len();
            let mut rec = state.recorder.write().await;
            for tlg in telegrams {
                rec.record(tlg);
            }
            Ok(Json(serde_json::json!({
                "success": true,
                "imported_count": count,
                "message": format!("{} Telegramme erfolgreich importiert.", count)
            })))
        }
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

// =========================================================================
// Hardware Diagnostics Wizard Handlers
// =========================================================================

async fn handle_diag_collisions(State(state): State<AppState>) -> Json<Vec<AddressCollisionInfo>> {
    Json(state.diagnostics.check_address_collisions().await)
}

async fn handle_diag_locate(
    State(state): State<AppState>,
    Json(req): Json<LocateDeviceRequest>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    match state
        .diagnostics
        .locate_device(&req.address, req.duration_secs.unwrap_or(5))
        .await
    {
        Ok(msg) => Ok(Json(serde_json::json!({ "success": true, "message": msg }))),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

async fn handle_diag_program_serial(
    State(state): State<AppState>,
    Json(req): Json<ProgramBySerialRequest>,
) -> Result<Json<ProgramAddressResult>, (StatusCode, Json<serde_json::Value>)> {
    match state
        .diagnostics
        .program_individual_address_by_serial(&req.serial_number, &req.target_address)
        .await
    {
        Ok(res) => Ok(Json(res)),
        Err(err) => Err((
            StatusCode::BAD_REQUEST,
            Json(serde_json::json!({ "error": err })),
        )),
    }
}

// =========================================================================
// Project Compare & Merge Handlers
// =========================================================================

async fn handle_project_compare(
    State(state): State<AppState>,
    Json(compare_proj): Json<Project>,
) -> Json<ProjectDiff> {
    let base = state.project.read().await;
    Json(ProjectComparer::compare(&base, &compare_proj))
}

async fn handle_project_merge(
    State(state): State<AppState>,
    Json(req): Json<SelectiveMergeRequest>,
) -> Result<Json<MergeSummary>, (StatusCode, Json<serde_json::Value>)> {
    let compare_proj = match req.compare_project.as_ref() {
        Some(p) => p.clone(),
        None => {
            if let Some(ref fname) = req.compare_project_filename {
                let projects = state.storage.list_projects().await.map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e }))))?;
                let meta = projects.into_iter().find(|p| &p.filename == fname);
                if let Some(m) = meta {
                    match state.storage.load_project(&m.filename).await {
                        Ok(p) => p,
                        Err(e) => return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": format!("Projekt konnte nicht geladen werden: {}", e) })))),
                    }
                } else {
                    return Err((StatusCode::NOT_FOUND, Json(serde_json::json!({ "error": "Vergleichsprojekt nicht gefunden" }))));
                }
            } else {
                return Err((StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": "Kein Vergleichsprojekt übergeben" }))));
            }
        }
    };

    let mut base = state.project.write().await;
    let summary = ProjectComparer::apply_merge(&mut base, &compare_proj, &req);
    let cloned = base.clone();
    drop(base);
    auto_save_if_enabled(&state, &cloned).await;

    Ok(Json(summary))
}

// =========================================================================
// Topology Diagnostics Handler
// =========================================================================

async fn handle_topology_diagnostics(State(state): State<AppState>) -> Json<TopologyHealthReport> {
    let proj = state.project.read().await;
    Json(TopologyManager::diagnose_topology(&proj))
}

// =========================================================================
// Server Initialization & Lifecycle
// =========================================================================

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
                        match crate::ets_import::parse_knxproj(&bytes, password.as_deref(), "Initiales Projekt") {
                            Ok(proj) => {
                                tracing::info!("Imported initial project from {} and saving...", initial_path);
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
                        let val = if t.value_formatted.starts_with("EIN") {
                            serde_json::json!(true)
                        } else if t.value_formatted.starts_with("AUS") {
                            serde_json::json!(false)
                        } else {
                            serde_json::json!(t.value_formatted)
                        };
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

pub async fn start_server(port: u16) -> Result<(), Box<dyn std::error::Error>> {
    let (_app_state, router) = build_app_state().await;
    let addr = std::net::SocketAddr::from(([0, 0, 0, 0], port));
    tracing::info!("KNX Config Server listening on http://{}", addr);

    let listener = tokio::net::TcpListener::bind(addr).await?;
    axum::serve(listener, router).await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_version_endpoint() {
        let res = handle_get_version().await;
        assert_eq!(res.0.version, "2026.12.0");
        assert_eq!(res.0.name, "knx-core");
    }

    fn create_test_app_state() -> AppState {
        let project = Arc::new(RwLock::new(Project::default()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator.clone()));
        let diagnostics = Arc::new(DiagnosticsManager::new(
            knx_manager.clone(),
            project.clone(),
            simulator.clone(),
        ));
        let storage = Arc::new(StorageManager::new());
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

        let res_malicious = app.oneshot(req_malicious).await.unwrap();
        assert!(res_malicious.headers().get("access-control-allow-origin").is_none());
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
}
