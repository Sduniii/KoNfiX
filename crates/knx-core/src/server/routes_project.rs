use super::{
    auto_save_if_enabled, sanitize_ascii_filename, schedule_auto_save,
    validate_allowed_local_file_path, AppState,
};
use crate::auto_ga::AutoGaRouter;
use crate::ets_export::EtsExporter;
use crate::ets_import::{
    find_local_import_files, parse_ets_csv, parse_knxproj, parse_knxproj_with_assets,
    DetectedImportFile, ImportSummary,
};
use crate::model::*;
use crate::project_compare::{MergeSummary, ProjectComparer, ProjectDiff, SelectiveMergeRequest};
use crate::storage::{ProjectMetadata, StorageSettings};
use axum::{
    extract::{Query, State},
    http::{header, HeaderMap, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use base64::prelude::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize)]
pub struct AppVersionInfo {
    pub version: &'static str,
    pub name: &'static str,
}

pub(super) async fn handle_get_version() -> Json<AppVersionInfo> {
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

pub(super) async fn handle_project_summary(State(state): State<AppState>) -> Json<ProjectSummaryResponse> {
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

pub(super) async fn handle_get_device_by_address(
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

pub(super) async fn get_project(State(state): State<AppState>) -> Json<Project> {
    let proj = state.project.read().await;
    Json(proj.clone())
}

pub(super) async fn update_project(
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
pub(super) struct SlimQuery {
    #[serde(default)]
    pub(super) slim: Option<u8>,
}

#[derive(Debug, serde::Serialize)]
pub struct DeviceKoLinksDelta {
    pub device_id: Uuid,
    pub ko_number: u32,
    pub group_addresses: Vec<String>,
    pub group_address_ids: Vec<Uuid>,
}

pub(super) fn collect_device_ko_links(proj: &Project) -> Vec<DeviceKoLinksDelta> {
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
pub(super) struct NodePositionPatch {
    id: Uuid,
    x: f64,
    y: f64,
}

#[derive(Debug, serde::Deserialize)]
pub(super) struct PatchPositionsRequest {
    positions: Vec<NodePositionPatch>,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct PatchPositionsResponse {
    ok: bool,
    updated: usize,
}

pub(super) async fn handle_patch_positions(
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
pub(super) struct AddBlockResponse {
    block: FunctionBlock,
    group_addresses: Vec<GroupAddress>,
}

pub(super) async fn handle_add_block(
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

#[derive(Debug, serde::Deserialize)]
pub(super) struct DeleteBlocksRequest {
    block_ids: Vec<Uuid>,
}

#[derive(Debug, serde::Serialize)]
pub(super) struct DeleteBlocksResponse {
    removed_block_ids: Vec<Uuid>,
    removed_connection_ids: Vec<Uuid>,
    removed_ga_ids: Vec<Uuid>,
}

pub(super) async fn handle_delete_blocks(
    State(state): State<AppState>,
    Json(req): Json<DeleteBlocksRequest>,
) -> Json<DeleteBlocksResponse> {
    if req.block_ids.is_empty() {
        return Json(DeleteBlocksResponse {
            removed_block_ids: Vec::new(),
            removed_connection_ids: Vec::new(),
            removed_ga_ids: Vec::new(),
        });
    }

    let id_set: HashSet<Uuid> = req.block_ids.into_iter().collect();
    let mut removed_block_ids = Vec::new();
    let mut removed_connection_ids = Vec::new();
    let mut removed_ga_ids = Vec::new();

    {
        let mut proj = state.project.write().await;
        proj.blocks.retain(|b| {
            if id_set.contains(&b.id) {
                removed_block_ids.push(b.id);
                false
            } else {
                true
            }
        });
        proj.connections.retain(|c| {
            if id_set.contains(&c.from_node_id) || id_set.contains(&c.to_node_id) {
                removed_connection_ids.push(c.id);
                false
            } else {
                true
            }
        });
        proj.group_addresses.retain(|ga| {
            if !ga.is_custom && ga.origin_block_id.is_some_and(|bid| id_set.contains(&bid)) {
                removed_ga_ids.push(ga.id);
                false
            } else {
                true
            }
        });
    }

    if !removed_block_ids.is_empty()
        || !removed_connection_ids.is_empty()
        || !removed_ga_ids.is_empty()
    {
        schedule_auto_save(&state);
    }

    Json(DeleteBlocksResponse {
        removed_block_ids,
        removed_connection_ids,
        removed_ga_ids,
    })
}

#[derive(Debug, serde::Serialize)]
pub(super) struct AutoRouteSlimResponse {
    blocks: Vec<FunctionBlock>,
    connections: Vec<WireConnection>,
    group_addresses: Vec<GroupAddress>,
    device_ko_links: Vec<DeviceKoLinksDelta>,
}

pub(super) async fn trigger_auto_route(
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

pub(super) async fn export_ets_csv(State(state): State<AppState>) -> impl IntoResponse {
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

pub(super) async fn export_ets_xml(State(state): State<AppState>) -> impl IntoResponse {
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
pub(super) struct ExportKnxprojParams {
    password: Option<String>,
    signing_key: Option<String>,
}

pub(super) async fn export_knxproj_get(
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

pub(super) async fn export_knxproj_post(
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
pub(super) struct UpdateStorageSettingsReq {
    data_dir: Option<String>,
    migrate: Option<bool>,
    #[serde(default)]
    signing_key: Option<Option<String>>,
    online_catalog_url: Option<String>,
}

#[derive(serde::Deserialize)]
pub(super) struct SaveProjectReq {
    name: Option<String>,
    project: Option<Project>,
}

#[derive(serde::Deserialize)]
pub(super) struct LoadProjectReq {
    name: String,
}

#[derive(serde::Deserialize)]
pub(super) struct NewProjectReq {
    name: String,
}

pub(super) async fn handle_storage_get_settings(State(state): State<AppState>) -> Json<StorageSettings> {
    let mut settings = state.storage.get_settings().await;
    // Redact raw private key for API security
    if settings.signing_key.is_some() {
        settings.signing_key = Some("configured".to_string());
    }
    Json(settings)
}

pub(super) async fn handle_storage_update_settings(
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

pub(super) async fn handle_storage_list_projects(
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

pub(super) async fn handle_storage_save_project(
    State(state): State<AppState>,
    Json(req): Json<SaveProjectReq>,
) -> Result<Json<ProjectMetadata>, (StatusCode, String)> {
    let snapshot = if let Some(new_proj) = req.project {
        let mut proj_lock = state.project.write().await;
        *proj_lock = new_proj.clone();
        new_proj
    } else {
        let proj = state.project.read().await;
        proj.clone()
    };
    let _save_guard = state.save_lock.lock().await;
    let meta = state
        .storage
        .save_project(&snapshot, req.name.as_deref())
        .await
        .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, e))?;
    Ok(Json(meta))
}

pub(super) async fn handle_storage_load_project(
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

pub(super) async fn handle_storage_new_project(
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

pub(super) async fn handle_storage_get_view(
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

pub(super) async fn handle_storage_save_view(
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

pub(super) async fn handle_import_local_files() -> Json<Vec<DetectedImportFile>> {
    Json(find_local_import_files())
}

pub(super) async fn handle_import_csv(
    State(state): State<AppState>,
    Json(req): Json<ImportCsvRequest>,
) -> Result<Json<ImportSummary>, (StatusCode, Json<serde_json::Value>)> {
    let content = if let Some(path_str) = req.file_path.as_deref() {
        let safe_path = validate_allowed_local_file_path(path_str, &state.storage).await?;
        let bytes = fs::read(&safe_path).map_err(|e| {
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

pub(super) async fn handle_import_knxproj(
    State(state): State<AppState>,
    Json(req): Json<ImportKnxprojRequest>,
) -> Result<Json<ImportSummary>, (StatusCode, Json<serde_json::Value>)> {
    let safe_file_path = if let Some(path_str) = req.file_path.as_deref() {
        Some(validate_allowed_local_file_path(path_str, &state.storage).await?)
    } else {
        None
    };
    let content_b64 = req.content_base64;
    let password = req.password;
    let p_name = req
        .project_name
        .clone()
        .unwrap_or_else(|| "ETS KNX-Projekt".to_string());
    let p_name_for_spawn = p_name.clone();

    let (mut imported_project, assets_bytes) = tokio::task::spawn_blocking(move || -> Result<(Project, Vec<u8>), String> {
        let bytes = if let Some(safe_path) = safe_file_path {
            fs::read(&safe_path).map_err(|e| format!("Konnte Datei nicht lesen: {}", e))?
        } else if let Some(b64) = content_b64.as_deref() {
            BASE64_STANDARD
                .decode(b64.trim())
                .map_err(|e| format!("Ungültiges Base64: {}", e))?
        } else {
            return Err("Weder file_path noch content_base64 angegeben.".to_string());
        };
        parse_knxproj_with_assets(&bytes, password.as_deref(), &p_name_for_spawn)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({"error": e.to_string()}))))?
    .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({"error": e}))))?;

    // Explicitly persist project assets using the configured StorageManager
    if !assets_bytes.is_empty() {
        let storage_clone = state.storage.clone();
        let proj_name_for_assets = imported_project.name.clone();
        let fallback_name = p_name;
        let _ = tokio::task::spawn_blocking(move || {
            let _ = storage_clone.save_project_assets_sync(&proj_name_for_assets, &assets_bytes);
            if proj_name_for_assets != fallback_name {
                let _ = storage_clone.save_project_assets_sync(&fallback_name, &assets_bytes);
            }
        })
        .await;
    }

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


#[derive(serde::Deserialize)]
pub(super) struct ParsePreviewRequest {
    content_base64: String,
    password: Option<String>,
    project_name: Option<String>,
}

pub(super) async fn handle_project_parse_preview(
    State(state): State<AppState>,
    Json(req): Json<ParsePreviewRequest>,
) -> Result<Json<Project>, (StatusCode, Json<serde_json::Value>)> {
    let p_name = req
        .project_name
        .unwrap_or_else(|| "ETS Vergleichsprojekt".to_string());
    let b64 = req.content_base64;
    let password = req.password;

    let mut preview_proj = tokio::task::spawn_blocking(move || -> Result<Project, String> {
        let bytes = BASE64_STANDARD
            .decode(b64.trim())
            .map_err(|e| format!("Ungültiges Base64: {}", e))?;
        parse_knxproj(&bytes, password.as_deref(), &p_name)
    })
    .await
    .map_err(|e| (StatusCode::INTERNAL_SERVER_ERROR, Json(serde_json::json!({ "error": e.to_string() }))))?
    .map_err(|e| (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))))?;

    let _ = state.catalog.enrich_all_devices(&mut preview_proj).await;
    Ok(Json(preview_proj))
}

pub(super) async fn handle_project_compare(
    State(state): State<AppState>,
    Json(compare_proj): Json<Project>,
) -> Json<ProjectDiff> {
    let base = state.project.read().await;
    Json(ProjectComparer::compare(&base, &compare_proj))
}

pub(super) async fn handle_project_merge(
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

