use crate::ets_import::find_local_import_files;
use crate::storage::StorageManager;
use axum::{
    http::{header, Method, StatusCode},
    Json,
};
use std::fs;
use std::path::Path;

pub(super) async fn security_headers_middleware(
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

use subtle::ConstantTimeEq;

pub(super) fn extract_bearer_or_query_token<'a>(auth_header: Option<&'a str>, query: Option<&'a str>) -> Option<&'a str> {
    if let Some(auth) = auth_header {
        let trimmed = auth.trim();
        if let Some(rest) = trimmed
            .strip_prefix("Bearer ")
            .or_else(|| trimmed.strip_prefix("bearer "))
        {
            let tok = rest.trim();
            if !tok.is_empty() {
                return Some(tok);
            }
        }
    }
    if let Some(q) = query {
        for pair in q.split('&') {
            if let Some(val) = pair.strip_prefix("token=") {
                if !val.is_empty() {
                    return Some(val);
                }
            }
        }
    }
    None
}

pub fn check_api_token_authorized(
    path: &str,
    method: &Method,
    auth_header: Option<&str>,
    query: Option<&str>,
    expected_token: &str,
) -> bool {
    if *method == Method::OPTIONS {
        return true;
    }
    if path == "/api/version" {
        return true;
    }
    if !path.starts_with("/api/") && !path.starts_with("/ws/") {
        return true;
    }
    match extract_bearer_or_query_token(auth_header, query) {
        Some(provided) => provided.as_bytes().ct_eq(expected_token.as_bytes()).into(),
        None => false,
    }
}

pub fn resolve_bind_addr_from_env(
    port: u16,
    bind_addr_env: Option<&str>,
    allow_lan_env: Option<&str>,
) -> std::net::SocketAddr {
    if let Some(raw) = bind_addr_env.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(ip) = raw.parse::<std::net::IpAddr>() {
            return std::net::SocketAddr::new(ip, port);
        }
        tracing::warn!("Ungültige KONFIX_BIND_ADDR '{}', falle auf Standard-Bind zurück", raw);
    }
    let allow_lan = allow_lan_env
        .map(|v| {
            let t = v.trim();
            t == "1" || t.eq_ignore_ascii_case("true") || t.eq_ignore_ascii_case("yes")
        })
        .unwrap_or(false);
    if allow_lan {
        std::net::SocketAddr::from(([0, 0, 0, 0], port))
    } else {
        std::net::SocketAddr::from(([127, 0, 0, 1], port))
    }
}

pub fn resolve_bind_addr(port: u16) -> std::net::SocketAddr {
    let bind_env = std::env::var("KONFIX_BIND_ADDR").ok();
    let lan_env = std::env::var("KONFIX_ALLOW_LAN").ok();
    resolve_bind_addr_from_env(port, bind_env.as_deref(), lan_env.as_deref())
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

pub(super) fn forbidden_file_path_err(msg: &str) -> (StatusCode, Json<serde_json::Value>) {
    (
        StatusCode::FORBIDDEN,
        Json(serde_json::json!({ "error": msg })),
    )
}

pub(super) async fn validate_allowed_local_file_path(
    raw_path: &str,
    storage: &StorageManager,
) -> Result<std::path::PathBuf, (StatusCode, Json<serde_json::Value>)> {
    let trimmed = raw_path.trim();
    if trimmed.is_empty() || trimmed.contains('\0') {
        return Err(forbidden_file_path_err(
            "Zugriff auf Dateipfad verweigert: Ungültiger Dateipfad.",
        ));
    }

    let path = Path::new(trimmed);
    if path
        .components()
        .any(|c| matches!(c, std::path::Component::ParentDir))
    {
        return Err(forbidden_file_path_err(
            "Zugriff auf Dateipfad verweigert: Pfadtraversierung ('..') ist nicht erlaubt.",
        ));
    }

    let canon_req = fs::canonicalize(path).map_err(|_| {
        forbidden_file_path_err(
            "Zugriff auf Dateipfad verweigert: Pfad existiert nicht oder ist nicht freigegeben.",
        )
    })?;

    if !canon_req.is_file() {
        return Err(forbidden_file_path_err(
            "Zugriff auf Dateipfad verweigert: Pfad ist keine reguläre Datei.",
        ));
    }

    // 1. Allow files explicitly discovered by find_local_knxkeys_files() or find_local_import_files()
    for allowed_key in crate::keyring::find_local_knxkeys_files() {
        if let Ok(canon_allowed) = fs::canonicalize(&allowed_key) {
            if canon_req == canon_allowed {
                return Ok(canon_req);
            }
        }
    }

    for detected in find_local_import_files() {
        if let Ok(canon_allowed) = fs::canonicalize(&detected.path) {
            if canon_req == canon_allowed {
                return Ok(canon_req);
            }
        }
    }

    // 2. Allow files residing inside canonicalized state.storage data_dir
    let data_dir = storage.get_settings().await.data_dir;
    if let Ok(canon_data_dir) = fs::canonicalize(&data_dir) {
        if canon_req.starts_with(&canon_data_dir) {
            return Ok(canon_req);
        }
    }

    // 3. Allow files residing inside canonicalized KONFIX_IMPORT_DIR
    if let Ok(import_dir_env) = std::env::var("KONFIX_IMPORT_DIR") {
        let import_dir_trimmed = import_dir_env.trim();
        if !import_dir_trimmed.is_empty() {
            if let Ok(canon_import_dir) = fs::canonicalize(import_dir_trimmed) {
                if canon_req.starts_with(&canon_import_dir) {
                    return Ok(canon_req);
                }
            }
        }
    }

    Err(forbidden_file_path_err(
        "Zugriff auf Dateipfad verweigert: Datei liegt außerhalb der freigegebenen KoNfiX-Verzeichnisse.",
    ))
}

