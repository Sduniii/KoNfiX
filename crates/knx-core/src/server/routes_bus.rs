use super::AppState;
use crate::model::*;
use crate::recorder::{BusStatistics, TelegramFilter, TelegramRecorder};
use crate::simulator::SimulateAction;
use axum::{
    extract::{
        ws::{Message, WebSocket, WebSocketUpgrade},
        Query, State,
    },
    http::{header, StatusCode},
    response::{IntoResponse, Response},
    Json,
};
use futures_util::{SinkExt, StreamExt};
use std::collections::HashMap;

pub(super) async fn ws_bus_handler(
    ws: WebSocketUpgrade,
    State(state): State<AppState>,
) -> Response {
    ws.on_upgrade(move |socket| handle_socket(socket, state))
}

pub(super) async fn handle_socket(mut socket: WebSocket, state: AppState) {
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


pub(super) async fn handle_recorder_start(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.start();
    Json(serde_json::json!({ "status": "recording" }))
}

pub(super) async fn handle_recorder_stop(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.stop();
    Json(serde_json::json!({ "status": "idle" }))
}

pub(super) async fn handle_recorder_pause(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.pause();
    Json(serde_json::json!({ "status": "paused" }))
}

pub(super) async fn handle_recorder_clear(State(state): State<AppState>) -> Json<serde_json::Value> {
    state.recorder.write().await.clear();
    Json(serde_json::json!({ "status": "cleared" }))
}

pub(super) async fn handle_recorder_stats(State(state): State<AppState>) -> Json<BusStatistics> {
    let mut rec = state.recorder.write().await;
    Json(rec.get_statistics())
}

pub(super) async fn handle_recorder_telegrams(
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

pub(super) async fn handle_recorder_export(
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
            .unwrap_or_else(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "XML-Exportantwort konnte nicht erstellt werden",
                )
                    .into_response()
            })
    } else {
        let content = rec.export_csv();
        Response::builder()
            .status(StatusCode::OK)
            .header(header::CONTENT_TYPE, "text/csv; charset=utf-8")
            .header(header::CONTENT_DISPOSITION, "attachment; filename=\"busmonitor_export.csv\"")
            .body(content.into())
            .unwrap_or_else(|_| {
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    "CSV-Exportantwort konnte nicht erstellt werden",
                )
                    .into_response()
            })
    }
}

pub(super) async fn handle_recorder_import(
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


pub(super) fn extract_first_f64(s: &str) -> Option<f64> {
    let bytes = s.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let b = bytes[i];
        let is_signed_start = (b == b'-' || b == b'+')
            && i + 1 < bytes.len()
            && bytes[i + 1].is_ascii_digit();
        if b.is_ascii_digit() || is_signed_start {
            let start = i;
            i += 1;
            let mut seen_sep = false;
            while i < bytes.len() {
                let c = bytes[i];
                if c.is_ascii_digit() {
                    i += 1;
                } else if (c == b'.' || c == b',')
                    && !seen_sep
                    && i + 1 < bytes.len()
                    && bytes[i + 1].is_ascii_digit()
                {
                    seen_sep = true;
                    i += 1;
                } else {
                    break;
                }
            }
            let raw_num = s[start..i].replace(',', ".");
            if let Ok(val) = raw_num.parse::<f64>() {
                if val.is_finite() {
                    return Some(val);
                }
            }
        }
        i += 1;
    }
    None
}

/// Converts formatted automation telegram values (e.g. `"50 %"`, `"EIN (1)"`, `"21.5 °C"`, `"Szene 2 (DPT 18.001)"`)
/// into typed `serde_json::Value` (`Bool` / `Number`) matching `dpt` for `KnxNetManager::send_telegram`.
pub fn automation_telegram_to_json_value(dpt: &str, value_formatted: &str) -> serde_json::Value {
    let norm = crate::dpt::normalize_dpt(dpt);
    let trimmed = value_formatted.trim();
    let upper = trimmed.to_uppercase();

    if norm.starts_with("1.") {
        if upper.starts_with("EIN")
            || upper == "TRUE"
            || upper == "1"
            || upper == "ON"
            || upper.starts_with("AB ")
            || upper.starts_with("START")
            || upper.starts_with("SCHLIESSEN")
            || upper.starts_with("SCHLIEßEN")
            || upper.ends_with("(1)")
        {
            return serde_json::json!(true);
        }
        if upper.starts_with("AUS")
            || upper == "FALSE"
            || upper == "0"
            || upper == "OFF"
            || upper.starts_with("AUF ")
            || upper.starts_with("STOP")
            || upper.starts_with("ÖFFNEN")
            || upper.starts_with("OEFFNEN")
            || upper.ends_with("(0)")
        {
            return serde_json::json!(false);
        }
        if let Some(n) = extract_first_f64(trimmed) {
            return serde_json::json!(n != 0.0);
        }
        return serde_json::json!(false);
    }

    if norm.starts_with("17.") {
        if let Some(n) = extract_first_f64(trimmed) {
            // DPT 17.001 wire values are 0-based (0..=63), while formatted display strings use 1-based "Szene 1..64"
            let wire_val = if upper.starts_with("SZENE") || upper.starts_with("SCENE") {
                (n.round().clamp(1.0, 64.0) as u64).saturating_sub(1)
            } else {
                n.round().clamp(0.0, 63.0) as u64
            };
            return serde_json::json!(wire_val);
        }
    }

    if norm.starts_with("18.") {
        if let Some(n) = extract_first_f64(trimmed) {
            let scene_no = n.round().clamp(1.0, 64.0) as u64;
            return serde_json::json!(scene_no);
        }
    }

    if norm.starts_with("5.")
        || norm.starts_with("6.")
        || norm.starts_with("7.")
        || norm.starts_with("8.")
        || norm.starts_with("9.")
        || norm.starts_with("12.")
        || norm.starts_with("13.")
        || norm.starts_with("14.")
    {
        if let Some(n) = extract_first_f64(trimmed) {
            if (norm.starts_with("5.") || norm.starts_with("7.") || norm.starts_with("12."))
                && n >= 0.0
                && n.fract() == 0.0
                && n <= u64::MAX as f64
            {
                return serde_json::json!(n as u64);
            }
            if (norm.starts_with("6.") || norm.starts_with("8.") || norm.starts_with("13."))
                && n.fract() == 0.0
                && n >= i64::MIN as f64
                && n <= i64::MAX as f64
            {
                return serde_json::json!(n as i64);
            }
            return serde_json::json!(n);
        }
    }

    if upper.starts_with("EIN") || upper == "TRUE" {
        serde_json::json!(true)
    } else if upper.starts_with("AUS") || upper == "FALSE" {
        serde_json::json!(false)
    } else {
        serde_json::json!(value_formatted)
    }
}

