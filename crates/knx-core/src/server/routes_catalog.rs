use super::{
    auto_save_if_enabled, collect_device_ko_links, schedule_auto_save,
    validate_allowed_local_file_path, AppState, DeviceKoLinksDelta, SlimQuery,
};
use crate::auto_ga::AutoGaRouter;
use crate::model::*;
use axum::{
    extract::{Query, State},
    http::StatusCode,
    Json,
};
use base64::prelude::*;
use std::fs;
use uuid::Uuid;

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

pub(super) async fn handle_catalog_products(State(state): State<AppState>) -> Json<Vec<CatalogProductSummary>> {
    Json(state.catalog.get_all_summaries().await)
}

pub(super) async fn handle_catalog_product_detail(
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

pub(super) async fn handle_catalog_import_knxprod(
    State(state): State<AppState>,
    Json(req): Json<ImportKnxprodRequest>,
) -> Result<Json<Vec<CatalogProductSummary>>, (StatusCode, Json<serde_json::Value>)> {
    let bytes = if let Some(path_str) = req.file_path {
        let safe_path = validate_allowed_local_file_path(&path_str, &state.storage).await?;
        fs::read(&safe_path).map_err(|e| {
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

pub(super) async fn handle_catalog_import_yaml(
    State(state): State<AppState>,
    Json(req): Json<ImportYamlRequest>,
) -> Result<Json<CatalogProductSummary>, (StatusCode, Json<serde_json::Value>)> {
    let bytes = if let Some(text) = req.yaml_text {
        text.into_bytes()
    } else if let Some(path_str) = req.file_path {
        let safe_path = validate_allowed_local_file_path(&path_str, &state.storage).await?;
        fs::read(&safe_path).map_err(|e| {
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

pub(super) async fn handle_catalog_online_search(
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

pub(super) async fn handle_catalog_online_import(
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

pub(super) async fn handle_catalog_create_device(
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

pub(super) async fn handle_catalog_download_default(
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

pub(super) async fn handle_catalog_sync_project(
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

pub(super) async fn handle_device_ko_link_ga(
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

pub(super) async fn handle_device_update_parameters(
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

pub(super) async fn handle_device_update_channel(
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

pub(super) async fn handle_device_position(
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

pub(super) async fn handle_wiring_connect(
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

pub(super) fn unlink_shared_gas_for_removed_connections(proj: &mut Project, removed: &[WireConnection]) {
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

pub(super) async fn handle_wiring_disconnect(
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

pub(super) async fn handle_wiring_disconnect_batch(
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

