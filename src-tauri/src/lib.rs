pub struct BackendPort(pub u16);

pub fn resolve_tauri_port_from(raw: Option<&str>) -> u16 {
    raw.and_then(|p| p.trim().parse::<u16>().ok())
        .filter(|&p| p > 0)
        .unwrap_or(8080)
}

#[tauri::command]
fn get_backend_port(state: tauri::State<'_, BackendPort>) -> u16 {
    state.0
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .setup(|app| {
            use tauri::Manager;

            if cfg!(debug_assertions) {
                app.handle().plugin(
                    tauri_plugin_log::Builder::default()
                        .level(log::LevelFilter::Info)
                        .build(),
                )?;
            }

            let env_port = std::env::var("PORT").ok();
            let requested_port = resolve_tauri_port_from(env_port.as_deref());

            let bound_listener = tauri::async_runtime::block_on(async {
                match knx_core::server::bind_server(requested_port).await {
                    Ok(l) => Ok(l),
                    Err(err) => {
                        log::warn!(
                            "Port {} belegt ({}), weiche auf dynamischen lokalen Port aus",
                            requested_port,
                            err
                        );
                        knx_core::server::bind_server(0).await
                    }
                }
            });

            match bound_listener {
                Ok(listener) => {
                    let actual_port = listener
                        .local_addr()
                        .map(|a| a.port())
                        .unwrap_or(requested_port);
                    app.manage(BackendPort(actual_port));
                    tauri::async_runtime::spawn(async move {
                        if let Err(e) = knx_core::server::serve_with_listener(listener).await {
                            eprintln!("Fehler beim Starten des internen KoNfiX-Servers: {}", e);
                        }
                    });
                }
                Err(e) => {
                    eprintln!("Fehler beim Binden des internen KoNfiX-Servers: {}", e);
                    app.manage(BackendPort(requested_port));
                }
            }

            Ok(())
        })
        .invoke_handler(tauri::generate_handler![get_backend_port])
        .run(tauri::generate_context!())
        .expect("error while building tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_resolve_tauri_port_from_env_values() {
        assert_eq!(resolve_tauri_port_from(None), 8080);
        assert_eq!(resolve_tauri_port_from(Some("")), 8080);
        assert_eq!(resolve_tauri_port_from(Some("0")), 8080);
        assert_eq!(resolve_tauri_port_from(Some("invalid")), 8080);
        assert_eq!(resolve_tauri_port_from(Some(" 9091 ")), 9091);
    }

    #[test]
    fn test_tauri_conf_csp_and_localhost_invariants() {
        let conf_raw = include_str!("../tauri.conf.json");
        let conf: serde_json::Value =
            serde_json::from_str(conf_raw).expect("tauri.conf.json must be valid JSON");

        let csp = conf
            .pointer("/app/security/csp")
            .and_then(|v| v.as_str())
            .expect("app.security.csp must be a non-null string");
        assert!(csp.contains("default-src 'self'"));
        assert!(csp.contains("http://127.0.0.1:*"));
        assert!(csp.contains("ws://127.0.0.1:*"));
        assert!(csp.contains("ipc:"));
        assert!(csp.contains("tauri:"));

        assert_eq!(
            conf.pointer("/identifier").and_then(|v| v.as_str()),
            Some("org.knx.konfix")
        );
    }
}
