use super::{
    auto_save_if_enabled, validate_allowed_local_file_path, AppState, ConnectKeyringReq,
    KeyringDecryptReq,
};
use crate::diagnostics::{
    AddressCollisionInfo, DeviceDetailedInfo, DeviceProgModeInfo, LineScanProgress,
    LocateDeviceRequest, ProgramAddressRequest, ProgramAddressResult, ProgramBySerialRequest,
    ScannedAddressInfo,
};
use crate::knxnet_ip::KNX_PORT;
use crate::model::*;
use crate::simulator::SimulateAction;
use axum::{extract::State, http::StatusCode, Json};
use chrono::Utc;
use uuid::Uuid;

#[derive(Debug, serde::Deserialize)]
pub struct SendTelegramRequest {
    pub destination: String,
    pub dpt: String,
    pub value: serde_json::Value,
}

pub(super) async fn handle_simulate_action(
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

pub(super) async fn handle_knx_discover(State(state): State<AppState>) -> Json<Vec<DiscoveredGateway>> {
    let gateways = state.knx_manager.discover(1800).await;
    Json(gateways)
}

pub(super) async fn handle_knx_connect(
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

pub(super) async fn handle_knx_disconnect(State(state): State<AppState>) -> Json<serde_json::Value> {
    let _ = state.knx_manager.disconnect().await;
    Json(serde_json::json!({ "success": true }))
}

pub(super) async fn handle_knx_status(State(state): State<AppState>) -> Json<GatewayConnectionStatus> {
    let status = state.knx_manager.get_status().await;
    Json(status)
}


pub(super) async fn handle_keyring_local_files() -> Json<Vec<String>> {
    Json(crate::keyring::find_local_knxkeys_files())
}

pub(super) async fn handle_keyring_decrypt(
    State(state): State<AppState>,
    Json(req): Json<KeyringDecryptReq>,
) -> Result<Json<crate::keyring::DecryptedKeyring>, (StatusCode, Json<serde_json::Value>)> {
    let xml_text = if let Some(path) = req.file_path {
        let safe_path = validate_allowed_local_file_path(&path, &state.storage).await?;
        std::fs::read_to_string(&safe_path)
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

pub(super) async fn handle_knx_connect_keyring(
    State(state): State<AppState>,
    Json(req): Json<ConnectKeyringReq>,
) -> Result<Json<serde_json::Value>, (StatusCode, Json<serde_json::Value>)> {
    let xml_text = if let Some(path) = req.file_path {
        let safe_path = validate_allowed_local_file_path(&path, &state.storage).await?;
        std::fs::read_to_string(&safe_path)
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


pub(super) async fn handle_knx_send_telegram(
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

pub(super) async fn handle_knx_read_group_address(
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

pub(super) async fn handle_diag_results(State(state): State<AppState>) -> Json<Vec<ScannedAddressInfo>> {
    Json(state.diagnostics.get_scan_results().await)
}

pub(super) async fn handle_diag_progress(State(state): State<AppState>) -> Json<LineScanProgress> {
    Json(state.diagnostics.get_scan_progress().await)
}

pub(super) async fn handle_diag_scan_start(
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

pub(super) async fn handle_diag_scan_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.diagnostics.stop_line_scan().await;
    Json(serde_json::json!({ "success": true, "message": "Scan gestoppt" }))
}

pub(super) async fn handle_diag_prog_mode_scan(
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

pub(super) async fn handle_diag_prog_mode_devices(State(state): State<AppState>) -> Json<Vec<DeviceProgModeInfo>> {
    Json(state.diagnostics.get_prog_mode_devices().await)
}

pub(super) async fn handle_diag_device_info(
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

pub(super) async fn handle_diag_program_address(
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

pub(super) async fn handle_diag_collisions(State(state): State<AppState>) -> Json<Vec<AddressCollisionInfo>> {
    Json(state.diagnostics.check_address_collisions().await)
}

pub(super) async fn handle_diag_locate(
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

pub(super) async fn handle_diag_program_serial(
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

