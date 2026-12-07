use super::{auto_save_if_enabled, AppState};
use crate::model::*;
use crate::programming::ProgrammingJobManager;
use crate::topology::{TopologyHealthReport, TopologyManager};
use axum::{
    extract::{Path as AxPath, State},
    http::StatusCode,
    Json,
};
use chrono::Utc;
use std::collections::HashMap;
use uuid::Uuid;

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

pub(super) async fn handle_get_topology(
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

pub(super) async fn handle_add_area(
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

pub(super) async fn handle_add_line(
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

pub(super) async fn handle_update_line(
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

pub(super) async fn handle_delete_line(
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

pub(super) async fn handle_get_filter_table(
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

pub(super) async fn handle_audit_line_coupler(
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

pub(super) async fn handle_move_device(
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

pub(super) async fn handle_validate_topology(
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

pub(super) async fn handle_get_programming_jobs(
    State(state): State<AppState>,
) -> Json<Vec<ProgrammingJob>> {
    Json(state.programming.get_jobs().await)
}

pub(super) async fn handle_create_programming_job(
    State(state): State<AppState>,
    Json(req): Json<CreateJobRequest>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.enqueue_job(req.device_id, req.job_type).await {
        Ok(job) => (StatusCode::CREATED, Json(serde_json::json!(job))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

pub(super) async fn handle_flash_filter_table(
    AxPath(line_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.enqueue_filter_table_job(line_id).await {
        Ok(job) => (StatusCode::CREATED, Json(serde_json::json!(job))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

pub(super) async fn handle_cancel_programming_job(
    AxPath(job_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.cancel_job(job_id).await {
        Ok(_) => (StatusCode::OK, Json(serde_json::json!({ "success": true }))),
        Err(err) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": err }))),
    }
}

pub(super) async fn handle_device_dirty_state(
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

pub(super) async fn handle_read_device_live_state(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.read_device_live_state(device_id).await {
        Ok(res) => (StatusCode::OK, Json(serde_json::to_value(res).unwrap())),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

pub(super) async fn handle_device_compare_live(
    AxPath(device_id): AxPath<Uuid>,
    State(state): State<AppState>,
) -> (StatusCode, Json<serde_json::Value>) {
    match state.programming.compare_device_live(device_id).await {
        Ok(res) => (StatusCode::OK, Json(serde_json::to_value(res).unwrap())),
        Err(e) => (StatusCode::BAD_REQUEST, Json(serde_json::json!({ "error": e }))),
    }
}

pub(super) async fn handle_device_merge_live(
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

pub(super) async fn handle_mark_device_synced(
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

pub(super) async fn handle_device_security(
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


pub(super) async fn handle_topology_diagnostics(State(state): State<AppState>) -> Json<TopologyHealthReport> {
    let proj = state.project.read().await;
    Json(TopologyManager::diagnose_topology(&proj))
}

// =========================================================================
// Server Initialization & Lifecycle
// =========================================================================

