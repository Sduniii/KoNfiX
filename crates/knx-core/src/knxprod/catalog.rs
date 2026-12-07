use super::parser::{parse_knxprod};
use crate::model::*;
use rusqlite::{params, Connection};
use std::collections::HashMap;
use std::io::Cursor;
use std::path::Path;
use std::sync::{Arc, Mutex};
use tracing::info;
use uuid::Uuid;

// ==========================================
// Catalog Manager (SQLite-backed Repository)
// ==========================================

#[derive(Clone)]
pub struct CatalogManager {
    pub(super) conn: Arc<Mutex<Connection>>,
}

impl Default for CatalogManager {
    fn default() -> Self {
        Self::new()
    }
}

impl CatalogManager {
    fn lock_conn_arc(conn: &Arc<Mutex<Connection>>) -> std::sync::MutexGuard<'_, Connection> {
        conn.lock().unwrap_or_else(|e| e.into_inner())
    }

    fn lock_conn(&self) -> std::sync::MutexGuard<'_, Connection> {
        Self::lock_conn_arc(&self.conn)
    }

    /// Opens the persistent ~/.konfix/catalog.db SQLite database (with auto-migration from legacy JSONs)
    pub fn new() -> Self {
        let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
        let konfix_dir = Path::new(&home).join(".konfix");
        let _ = std::fs::create_dir_all(&konfix_dir);
        let db_path = konfix_dir.join("catalog.db");

        let conn = Connection::open(&db_path).unwrap_or_else(|e| {
            tracing::warn!("Could not open catalog.db at {:?}: {}. Falling back to in-memory DB.", db_path, e);
            Connection::open_in_memory().expect("in-memory SQLite connection must open")
        });

        let mgr = Self::init_with_connection(conn);

        // One-time migration: check if ~/.konfix/catalog has legacy JSON files
        let legacy_catalog_dir = konfix_dir.join("catalog");
        if legacy_catalog_dir.is_dir() {
            info!("Found legacy catalog directory {:?}, migrating into SQLite catalog.db...", legacy_catalog_dir);
            if let Ok(entries) = std::fs::read_dir(&legacy_catalog_dir) {
                let mut migrated = 0;
                let conn_guard = mgr.lock_conn();
                if let Ok(tx) = conn_guard.unchecked_transaction() {
                    for entry in entries.flatten() {
                        let ep = entry.path();
                        if ep.extension().and_then(|e| e.to_str()).map(|e| e.eq_ignore_ascii_case("json")).unwrap_or(false) {
                            if let Ok(content) = std::fs::read_to_string(&ep) {
                                if let Ok(prod) = serde_json::from_str::<CatalogProduct>(&content) {
                                    let _ = Self::upsert_product_conn(&tx, &prod);
                                    migrated += 1;
                                }
                            }
                        }
                    }
                    let _ = tx.commit();
                }
                info!("Successfully migrated {} legacy product JSONs into SQLite catalog.db", migrated);
            }
            let backup_dir = konfix_dir.join("catalog_migrated_backup");
            let _ = std::fs::rename(&legacy_catalog_dir, &backup_dir);
        }

        // If database is empty, seed with built-in reference catalog and database/ folder
        let count: i64 = {
            let conn_guard = mgr.lock_conn();
            conn_guard.query_row("SELECT COUNT(*) FROM products", [], |r| r.get(0)).unwrap_or(0)
        };

        if count == 0 {
            // First check if database/catalog.sql exists to seed full catalog
            let mut seeded_from_sql = false;
            let sql_candidates = [
                "database/catalog.sql",
                "../database/catalog.sql",
                "../../database/catalog.sql",
            ];
            for candidate in sql_candidates {
                if let Ok(sql_content) = std::fs::read_to_string(candidate) {
                    info!("Seeding catalog.db from {:?}...", candidate);
                    let conn_guard = mgr.lock_conn();
                    if let Err(e) = conn_guard.execute_batch(&sql_content) {
                        tracing::warn!("Fehler beim Importieren von {:?}: {}", candidate, e);
                    } else {
                        seeded_from_sql = true;
                        info!("Katalog erfolgreich aus {:?} initialisiert.", candidate);
                    }
                    drop(conn_guard);
                    break;
                }
            }

            if !seeded_from_sql {
                info!("Seeding empty catalog.db with built-in standard KNX devices...");
                let conn_guard = mgr.lock_conn();
                if let Ok(tx) = conn_guard.unchecked_transaction() {
                    for prod in Self::get_built_in_catalog() {
                        let _ = Self::upsert_product_conn(&tx, &prod);
                    }
                    let _ = tx.commit();
                }
                drop(conn_guard);
            }

            // Also scan database folders if any knxprod files exist
            if let Ok(handle) = tokio::runtime::Handle::try_current() {
                if handle.runtime_flavor() == tokio::runtime::RuntimeFlavor::MultiThread {
                    tokio::task::block_in_place(|| {
                        handle.block_on(async {
                            mgr.scan_database_folder().await;
                        });
                    });
                } else {
                    let mgr_clone = mgr.clone();
                    handle.spawn(async move {
                        mgr_clone.scan_database_folder().await;
                    });
                }
            }
        }

        mgr
    }

    /// Creates an isolated in-memory CatalogManager for unit tests
    pub fn new_in_memory() -> Self {
        let conn = Connection::open_in_memory().expect("in-memory SQLite connection must open");
        let mgr = Self::init_with_connection(conn);
        let conn_guard = mgr.lock_conn();
        if let Ok(tx) = conn_guard.unchecked_transaction() {
            for prod in Self::get_built_in_catalog() {
                let _ = Self::upsert_product_conn(&tx, &prod);
            }
            let _ = tx.commit();
        }
        drop(conn_guard);
        mgr
    }

    fn init_with_connection(conn: Connection) -> Self {
        let _ = conn.execute_batch("
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;
            CREATE TABLE IF NOT EXISTS products (
                id TEXT PRIMARY KEY,
                order_number TEXT NOT NULL,
                manufacturer TEXT NOT NULL,
                name TEXT NOT NULL,
                hardware_name TEXT NOT NULL,
                application_program TEXT NOT NULL,
                mask_version TEXT NOT NULL,
                bus_current_ma INTEGER NOT NULL,
                channel_count INTEGER NOT NULL,
                ko_count INTEGER NOT NULL,
                param_count INTEGER NOT NULL,
                data_json TEXT NOT NULL
            );
            CREATE INDEX IF NOT EXISTS idx_products_order ON products(order_number);
            CREATE INDEX IF NOT EXISTS idx_products_mfr ON products(manufacturer);
            CREATE INDEX IF NOT EXISTS idx_products_name ON products(name);
        ");

        Self {
            conn: Arc::new(Mutex::new(conn)),
        }
    }

    /// Helper to insert or replace a product in an active SQLite connection
    pub fn upsert_product_conn(conn: &Connection, prod: &CatalogProduct) -> Result<(), String> {
        let json = serde_json::to_string(prod).map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO products (
                id, order_number, manufacturer, name, hardware_name,
                application_program, mask_version, bus_current_ma,
                channel_count, ko_count, param_count, data_json
            ) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)
            ON CONFLICT(id) DO UPDATE SET
                order_number=excluded.order_number,
                manufacturer=excluded.manufacturer,
                name=excluded.name,
                hardware_name=excluded.hardware_name,
                application_program=excluded.application_program,
                mask_version=excluded.mask_version,
                bus_current_ma=excluded.bus_current_ma,
                channel_count=excluded.channel_count,
                ko_count=excluded.ko_count,
                param_count=excluded.param_count,
                data_json=excluded.data_json",
            params![
                prod.id,
                prod.order_number,
                prod.manufacturer,
                prod.name,
                prod.hardware_name,
                prod.application_program,
                prod.mask_version,
                prod.bus_current_ma as i64,
                prod.default_channels.len() as i64,
                prod.communication_objects.len() as i64,
                prod.parameters.len() as i64,
                json,
            ],
        ).map_err(|e| format!("Fehler beim Speichern in catalog.db: {}", e))?;
        Ok(())
    }

    /// Loads built-in standard KNX devices with full KOs and parameters
    fn get_built_in_catalog() -> Vec<CatalogProduct> {
        let mut prods = Vec::new();

        // 1. MDT AKD-0424R.02 (Dimmaktor)
        prods.push(CatalogProduct {
            id: "MDT_AKD-0424R.02".to_string(),
            order_number: "AKD-0424R.02".to_string(),
            manufacturer: "MDT Technologies".to_string(),
            name: "MDT AKD-0424R.02 4-fach Dimmaktor 24V CV".to_string(),
            hardware_name: "AKD-0424R.02 LED Dimmaktor 4-Kanal".to_string(),
            application_program: "Dimmaktor 4-fach 24V V2.1".to_string(),
            mask_version: "07B0h (System B)".to_string(),
            bus_current_ma: 10,
            default_channels: vec![
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: Uuid::nil(),
                    channel_code: "Kanal A".to_string(),
                    name: "Dimmer LED A".to_string(),
                    channel_type: ChannelType::DimmerOutput,
                    room_id: None,
                    position: None,
                },
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: Uuid::nil(),
                    channel_code: "Kanal B".to_string(),
                    name: "Dimmer LED B".to_string(),
                    channel_type: ChannelType::DimmerOutput,
                    room_id: None,
                    position: None,
                },
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: Uuid::nil(),
                    channel_code: "Kanal C".to_string(),
                    name: "Dimmer LED C".to_string(),
                    channel_type: ChannelType::DimmerOutput,
                    room_id: None,
                    position: None,
                },
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: Uuid::nil(),
                    channel_code: "Kanal D".to_string(),
                    name: "Dimmer LED D".to_string(),
                    channel_type: ChannelType::DimmerOutput,
                    room_id: None,
                    position: None,
                },
            ],
            communication_objects: vec![
                CommunicationObject {
                    id: "AKD_0".to_string(),
                    number: 0,
                    name: "ChA_Switch".to_string(),
                    object_text: "Kanal A".to_string(),
                    object_text_en: Some("Channel A".to_string()),
                    function_text: "Schalten Ein/Aus".to_string(),
                    function_text_en: Some("Switch On/Off".to_string()),
                    dpt: "1.001".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags::default(),
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
                CommunicationObject {
                    id: "AKD_1".to_string(),
                    number: 1,
                    name: "ChA_DimRel".to_string(),
                    object_text: "Kanal A".to_string(),
                    object_text_en: Some("Channel A".to_string()),
                    function_text: "Dimmen relativ".to_string(),
                    function_text_en: Some("Dimming relative".to_string()),
                    dpt: "3.007".to_string(),
                    object_size: "4 Bit".to_string(),
                    flags: ComObjectFlags::default(),
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
                CommunicationObject {
                    id: "AKD_2".to_string(),
                    number: 2,
                    name: "ChA_DimAbs".to_string(),
                    object_text: "Kanal A".to_string(),
                    object_text_en: Some("Channel A".to_string()),
                    function_text: "Dimmwert absolut".to_string(),
                    function_text_en: Some("Dimming value absolute".to_string()),
                    dpt: "5.001".to_string(),
                    object_size: "1 Byte".to_string(),
                    flags: ComObjectFlags::default(),
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
                CommunicationObject {
                    id: "AKD_3".to_string(),
                    number: 3,
                    name: "ChA_StateSwitch".to_string(),
                    object_text: "Kanal A".to_string(),
                    object_text_en: Some("Channel A".to_string()),
                    function_text: "Status Schalten".to_string(),
                    function_text_en: Some("Status Switch".to_string()),
                    dpt: "1.001".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags {
                        communication: true,
                        read: true,
                        write: false,
                        transmit: true,
                        update: false,
                    },
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
            ],
            parameters: vec![
                DeviceParameter {
                    id: "AKD_P1".to_string(),
                    name: "fade_time_sec".to_string(),
                    text: "Dimmgeschwindigkeit (Überblendzeit)".to_string(),
                    text_en: Some("Dimming speed (fade time)".to_string()),
                    param_type: "number".to_string(),
                    value: "1.5".to_string(),
                    default_value: "2.0".to_string(),
                    suffix: Some("s".to_string()),
                    options: vec![],
                    enum_options: vec![],
                    page: Some("Allgemeine Einstellung".to_string()),
                    pages: vec![],
                    section: Some("Dimmkurve".to_string()),
                    depends_on: None,
                    access: None,
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    min: Some(0.0),
                    max: Some(60.0),
                    step: Some(0.5),
                    is_float: Some(true),
                },
                DeviceParameter {
                    id: "AKD_P2".to_string(),
                    name: "default_brightness".to_string(),
                    text: "Einschalt-Helligkeit (%)".to_string(),
                    text_en: Some("Switch-on brightness (%)".to_string()),
                    param_type: "number".to_string(),
                    value: "80".to_string(),
                    default_value: "100".to_string(),
                    suffix: Some("%".to_string()),
                    options: vec![],
                    enum_options: vec![],
                    page: Some("Allgemeine Einstellung".to_string()),
                    pages: vec![],
                    section: Some("Einschaltverhalten".to_string()),
                    depends_on: None,
                    access: None,
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    min: Some(0.0),
                    max: Some(100.0),
                    step: Some(1.0),
                    is_float: Some(false),
                },
            ],
            assign_rules: vec![],
        });

        // 2. MDT BE-GT20W.02 (Glastaster II Smart)
        prods.push(CatalogProduct {
            id: "MDT_BE-GT20W.02".to_string(),
            order_number: "BE-GT20W.02".to_string(),
            manufacturer: "MDT Technologies".to_string(),
            name: "MDT Glastaster II Smart mit Farbdisplay".to_string(),
            hardware_name: "Glastaster II Smart".to_string(),
            application_program: "Glastaster II Smart V2.4".to_string(),
            mask_version: "07B0h (System B)".to_string(),
            bus_current_ma: 15,
            default_channels: (1..=4)
                .map(|i| DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: Uuid::nil(),
                    channel_code: format!("Taste {}", i),
                    name: format!("Tastenfunktion {}", i),
                    channel_type: ChannelType::PushButtonInput,
                    room_id: None,
                    position: None,
                })
                .collect(),
            communication_objects: vec![
                CommunicationObject {
                    id: "GT_0".to_string(),
                    number: 0,
                    name: "T1_Switch".to_string(),
                    object_text: "Taste 1".to_string(),
                    object_text_en: Some("Button 1".to_string()),
                    function_text: "Schalten Ein/Aus".to_string(),
                    function_text_en: Some("Switch On/Off".to_string()),
                    dpt: "1.001".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags {
                        communication: true,
                        read: false,
                        write: false,
                        transmit: true,
                        update: true,
                    },
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
                CommunicationObject {
                    id: "GT_1".to_string(),
                    number: 1,
                    name: "T2_Move".to_string(),
                    object_text: "Taste 2".to_string(),
                    object_text_en: Some("Button 2".to_string()),
                    function_text: "Jalousie Auf/Ab".to_string(),
                    function_text_en: Some("Blind Up/Down".to_string()),
                    dpt: "1.008".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags {
                        communication: true,
                        read: false,
                        write: false,
                        transmit: true,
                        update: true,
                    },
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
            ],
            parameters: vec![
                DeviceParameter {
                    id: "GT_P1".to_string(),
                    name: "display_brightness".to_string(),
                    text: "Display-Helligkeit aktiv".to_string(),
                    text_en: Some("Display brightness active".to_string()),
                    param_type: "number".to_string(),
                    value: "80".to_string(),
                    default_value: "70".to_string(),
                    suffix: Some("%".to_string()),
                    options: vec![],
                    enum_options: vec![],
                    page: Some("Display & Tasten".to_string()),
                    pages: vec![],
                    section: Some("Helligkeit".to_string()),
                    depends_on: None,
                    access: None,
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    min: Some(0.0),
                    max: Some(100.0),
                    step: Some(1.0),
                    is_float: Some(false),
                },
            ],
            assign_rules: vec![],
        });

        prods
    }

    /// Returns lightweight product summaries (instant UI queries, < 1ms)
    pub async fn get_all_summaries(&self) -> Vec<CatalogProductSummary> {
        let conn_arc = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::lock_conn_arc(&conn_arc);
            let mut stmt = match conn.prepare(
                "SELECT id, order_number, manufacturer, name, hardware_name,
                        application_program, mask_version, bus_current_ma,
                        channel_count, ko_count, param_count
                 FROM products
                 ORDER BY manufacturer ASC, name ASC",
            ) {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };

            let rows = match stmt.query_map([], |row| {
                Ok(CatalogProductSummary {
                    id: row.get(0)?,
                    order_number: row.get(1)?,
                    manufacturer: row.get(2)?,
                    name: row.get(3)?,
                    hardware_name: row.get(4)?,
                    application_program: row.get(5)?,
                    mask_version: row.get(6)?,
                    bus_current_ma: row.get::<_, i64>(7)? as u16,
                    channel_count: row.get::<_, i64>(8)? as usize,
                    ko_count: row.get::<_, i64>(9)? as usize,
                    param_count: row.get::<_, i64>(10)? as usize,
                })
            }) {
                Ok(r) => r,
                Err(_) => return Vec::new(),
            };

            rows.filter_map(|r| r.ok()).collect()
        })
        .await
        .unwrap_or_default()
    }

    /// Recursively scans database folders and imports all knxprod and yaml products into catalog.db (ignoring legacy .vd4)
    pub async fn scan_database_folder(&self) -> usize {
        let conn_arc = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let candidates = [
                "database/mdt",
                "database",
                "catalog_files",
                "../KoNfiX-Catalog/catalog_files",
            ];

            let mut loaded_count = 0;
            let mut all_new_products = Vec::new();

            for path_str in candidates {
                let p = Path::new(path_str);
                if p.is_dir() {
                    if let Ok(entries) = std::fs::read_dir(p) {
                        for entry in entries.flatten() {
                            let ep = entry.path();
                            if let Some(ext) = ep.extension().and_then(|e| e.to_str()) {
                                if ext.eq_ignore_ascii_case("knxprod") {
                                    if let Ok(bytes) = std::fs::read(&ep) {
                                        if let Ok(parsed) = parse_knxprod(&bytes) {
                                            loaded_count += parsed.len();
                                            all_new_products.extend(parsed);
                                        }
                                    }
                                } else if ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml") {
                                    if let Ok(content) = std::fs::read_to_string(&ep) {
                                        if let Ok(parsed) = crate::catalog_yaml::parse_konfix_device_yaml(&content) {
                                            loaded_count += 1;
                                            all_new_products.push(parsed);
                                        }
                                    }
                                }
                            }
                        }
                    }
                } else if p.exists() {
                    if let Some(ext) = p.extension().and_then(|e| e.to_str()) {
                        if ext.eq_ignore_ascii_case("knxprod") {
                            if let Ok(bytes) = std::fs::read(p) {
                                if let Ok(parsed) = parse_knxprod(&bytes) {
                                    loaded_count += parsed.len();
                                    all_new_products.extend(parsed);
                                }
                            }
                        } else if ext.eq_ignore_ascii_case("yaml") || ext.eq_ignore_ascii_case("yml") {
                            if let Ok(content) = std::fs::read_to_string(p) {
                                if let Ok(parsed) = crate::catalog_yaml::parse_konfix_device_yaml(&content) {
                                    loaded_count += 1;
                                    all_new_products.push(parsed);
                                }
                            }
                        }
                    }
                }
            }

            if !all_new_products.is_empty() {
                let conn = Self::lock_conn_arc(&conn_arc);
                if let Ok(tx) = conn.unchecked_transaction() {
                    for prod in &all_new_products {
                        let _ = Self::upsert_product_conn(&tx, prod);
                    }
                    let _ = tx.commit();
                }
                info!("Upserted {} products into SQLite catalog.db", all_new_products.len());
            }

            loaded_count
        })
        .await
        .unwrap_or(0)
    }

    /// Normalizes a product order number or model code for robust matching
    pub fn normalize_code(code: &str) -> String {
        code.trim()
            .to_uppercase()
            .chars()
            .filter(|c| c.is_alphanumeric())
            .collect()
    }

    /// Finds a catalog product matching a project device by order_number or model
    pub async fn find_matching_product(&self, device: &KnxDevice) -> Option<CatalogProduct> {
        let conn_arc = self.conn.clone();
        let order_number = device.order_number.clone();
        let model = device.model.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::lock_conn_arc(&conn_arc);

            // 1. Direct indexed match on order_number
            if let Some(ref order) = order_number {
                let clean_order = order.trim();
                if !clean_order.is_empty() {
                    if let Ok(mut stmt) = conn.prepare("SELECT data_json FROM products WHERE order_number = ?1 LIMIT 1") {
                        if let Ok(json) = stmt.query_row(params![clean_order], |r| r.get::<_, String>(0)) {
                            if let Ok(prod) = serde_json::from_str::<CatalogProduct>(&json) {
                                return Some(prod);
                            }
                        }
                    }
                }
            }

            // 2. Scan (id, order_number) using normalized code without parsing JSON blobs
            let mut stmt = match conn.prepare("SELECT id, order_number FROM products") {
                Ok(s) => s,
                Err(_) => return None,
            };
            let rows = match stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                Ok(r) => r,
                Err(_) => return None,
            };

            let norm_order = order_number.as_ref().map(|o| Self::normalize_code(o)).unwrap_or_default();
            let norm_model = Self::normalize_code(&model);
            let mut matched_id = None;

            for row in rows.flatten() {
                let (p_id, p_order) = row;
                let norm_p_order = Self::normalize_code(&p_order);
                let norm_p_id = Self::normalize_code(&p_id);

                if !norm_order.is_empty() && norm_p_order == norm_order {
                    matched_id = Some(p_id);
                    break;
                }
                if !norm_model.is_empty() && (norm_p_order == norm_model || norm_p_id == norm_model) {
                    matched_id = Some(p_id);
                    break;
                }
                if norm_p_order.len() >= 6 && (norm_model.contains(&norm_p_order) || norm_p_order.contains(&norm_model)) {
                    matched_id = Some(p_id);
                    break;
                }
            }

            if let Some(id) = matched_id {
                if let Ok(mut stmt) = conn.prepare("SELECT data_json FROM products WHERE id = ?1 LIMIT 1") {
                    if let Ok(json) = stmt.query_row(params![id], |r| r.get::<_, String>(0)) {
                        return serde_json::from_str(&json).ok();
                    }
                }
            }

            None
        })
        .await
        .unwrap_or(None)
    }

    /// Enriches a project device with full catalog descriptions, KOs, and parameter definitions
    /// WITHOUT overwriting existing configured parameter values or group address links!
    pub fn enrich_device_with_catalog(device: &mut KnxDevice, catalog_prod: &CatalogProduct) {
        if device.order_number.is_none() || device.order_number.as_deref() == Some("") {
            device.order_number = Some(catalog_prod.order_number.clone());
        }
        if device.model.is_empty() {
            device.model = catalog_prod.order_number.clone();
        }
        if device.name.is_empty() || device.name.starts_with("KNX Gerät ") {
            device.name = catalog_prod.name.clone();
        }
        device.manufacturer = catalog_prod.manufacturer.clone();
        if device.application_program.is_none() {
            device.application_program = Some(catalog_prod.application_program.clone());
        }
        if device.mask_version.is_none() {
            device.mask_version = Some(catalog_prod.mask_version.clone());
        }
        if device.bus_current_ma.is_none() {
            device.bus_current_ma = Some(catalog_prod.bus_current_ma);
        }

        // Channels: If device channels are empty, copy default channels
        if device.channels.is_empty() {
            device.channels = catalog_prod
                .default_channels
                .iter()
                .map(|ch| DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: device.id,
                    channel_code: ch.channel_code.clone(),
                    name: ch.name.clone(),
                    channel_type: ch.channel_type.clone(),
                    room_id: device.room_id,
                    position: None,
                })
                .collect();
        }

        // Enrich Communication Objects while strictly preserving group address links
        for cat_ko in &catalog_prod.communication_objects {
            if let Some(existing_ko) = device.communication_objects.iter_mut().find(|k| k.number == cat_ko.number) {
                if !cat_ko.object_text.is_empty() && existing_ko.object_text.is_empty() {
                    existing_ko.object_text = cat_ko.object_text.clone();
                }
                if !cat_ko.function_text.is_empty() && existing_ko.function_text.is_empty() {
                    existing_ko.function_text = cat_ko.function_text.clone();
                }
                if existing_ko.dpt.is_empty() {
                    existing_ko.dpt = cat_ko.dpt.clone();
                }
                if existing_ko.object_size.is_empty() {
                    existing_ko.object_size = cat_ko.object_size.clone();
                }
                if existing_ko.depends_on.is_none() {
                    existing_ko.depends_on = cat_ko.depends_on.clone();
                }
                if existing_ko.dynamic_variants.is_empty() && !cat_ko.dynamic_variants.is_empty() {
                    existing_ko.dynamic_variants = cat_ko.dynamic_variants.clone();
                }
            } else {
                device.communication_objects.push(cat_ko.clone());
            }
        }
        device.communication_objects.sort_by_key(|c| c.number);

        // Enrich Parameters while strictly preserving user-configured values
        let mut existing_val_map: HashMap<String, String> = HashMap::new();
        for p in &device.parameters {
            existing_val_map.insert(p.id.clone(), p.value.clone());
            existing_val_map.insert(p.name.clone(), p.value.clone());
        }

        let mut enriched_params = catalog_prod.parameters.clone();
        for p in &mut enriched_params {
            if let Some(v) = existing_val_map.get(&p.id).or_else(|| existing_val_map.get(&p.name)) {
                p.value = v.clone();
            }
        }
        // Also keep any custom parameters that might have been in the device but not in catalog
        let cat_param_ids: std::collections::HashSet<String> = enriched_params.iter().map(|p| p.id.clone()).collect();
        for p in &device.parameters {
            if !cat_param_ids.contains(&p.id) {
                enriched_params.push(p.clone());
            }
        }
        device.parameters = enriched_params;
        if !catalog_prod.assign_rules.is_empty() {
            device.assign_rules = catalog_prod.assign_rules.clone();
        }

        crate::model::resolve_device_dynamic_kos(device);

        if device.visible_ko_numbers.is_empty() {
            device.visible_ko_numbers = crate::model::calculate_active_ko_numbers(device);
        }
    }

    /// Enriches all devices in a project against the catalog using a single SQLite index scan
    pub async fn enrich_all_devices(&self, project: &mut Project) -> usize {
        // Load all (id, order_number) pairs once off-thread
        let conn_arc = self.conn.clone();
        let index_rows: Vec<(String, String, String, String)> = tokio::task::spawn_blocking(move || {
            let conn = Self::lock_conn_arc(&conn_arc);
            let mut stmt = match conn.prepare("SELECT id, order_number FROM products") {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };
            let rows = match stmt.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))) {
                Ok(r) => r,
                Err(_) => return Vec::new(),
            };
            rows.flatten()
                .map(|(p_id, p_order)| {
                    let norm_order = Self::normalize_code(&p_order);
                    let norm_id = Self::normalize_code(&p_id);
                    (p_id, p_order, norm_order, norm_id)
                })
                .collect()
        })
        .await
        .unwrap_or_default();

        if index_rows.is_empty() {
            return 0;
        }

        let mut matched_ids: Vec<Option<String>> = Vec::with_capacity(project.devices.len());
        for dev in &project.devices {
            let clean_order = dev.order_number.as_deref().map(str::trim).unwrap_or("");
            let norm_order = if clean_order.is_empty() {
                String::new()
            } else {
                Self::normalize_code(clean_order)
            };
            let norm_model = Self::normalize_code(&dev.model);

            let mut found = if !clean_order.is_empty() {
                index_rows
                    .iter()
                    .find(|(_, p_order, _, _)| p_order == clean_order)
                    .map(|(id, _, _, _)| id.clone())
            } else {
                None
            };

            if found.is_none() {
                for (p_id, _, norm_p_order, norm_p_id) in &index_rows {
                    if !norm_order.is_empty() && norm_p_order == &norm_order {
                        found = Some(p_id.clone());
                        break;
                    }
                    if !norm_model.is_empty() && (norm_p_order == &norm_model || norm_p_id == &norm_model) {
                        found = Some(p_id.clone());
                        break;
                    }
                    if norm_p_order.len() >= 6 && (norm_model.contains(norm_p_order.as_str()) || norm_p_order.contains(norm_model.as_str())) {
                        found = Some(p_id.clone());
                        break;
                    }
                }
            }
            matched_ids.push(found);
        }

        // Fetch unique matched products once from SQLite off-thread
        let unique_ids: Vec<String> = {
            let mut set = std::collections::HashSet::new();
            matched_ids.iter().flatten().filter(|id| set.insert((*id).clone())).cloned().collect()
        };
        let conn_arc2 = self.conn.clone();
        let prod_cache: HashMap<String, CatalogProduct> = tokio::task::spawn_blocking(move || {
            let mut cache = HashMap::new();
            let conn = Self::lock_conn_arc(&conn_arc2);
            if let Ok(mut stmt) = conn.prepare("SELECT data_json FROM products WHERE id = ?1 LIMIT 1") {
                for pid in &unique_ids {
                    if let Ok(json) = stmt.query_row(params![pid], |r| r.get::<_, String>(0)) {
                        if let Ok(prod) = serde_json::from_str::<CatalogProduct>(&json) {
                            cache.insert(pid.clone(), prod);
                        }
                    }
                }
            }
            cache
        })
        .await
        .unwrap_or_default();

        let mut count = 0;
        for (dev, pid_opt) in project.devices.iter_mut().zip(matched_ids) {
            if let Some(pid) = pid_opt {
                if let Some(matching_prod) = prod_cache.get(&pid) {
                    Self::enrich_device_with_catalog(dev, matching_prod);
                    count += 1;
                }
            }
        }
        count
    }

    /// Returns all catalog products with full details
    pub async fn get_all_products(&self) -> Vec<CatalogProduct> {
        let conn_arc = self.conn.clone();
        tokio::task::spawn_blocking(move || {
            let conn = Self::lock_conn_arc(&conn_arc);
            let mut stmt = match conn.prepare("SELECT data_json FROM products ORDER BY manufacturer ASC, name ASC") {
                Ok(s) => s,
                Err(_) => return Vec::new(),
            };

            let rows = match stmt.query_map([], |r| r.get::<_, String>(0)) {
                Ok(r) => r,
                Err(_) => return Vec::new(),
            };

            rows.filter_map(|r| r.ok())
                .filter_map(|json| serde_json::from_str::<CatalogProduct>(&json).ok())
                .collect()
        })
        .await
        .unwrap_or_default()
    }

    /// Returns a specific catalog product on demand by ID
    pub async fn get_product(&self, id: &str) -> Option<CatalogProduct> {
        let conn_arc = self.conn.clone();
        let id = id.to_string();
        tokio::task::spawn_blocking(move || {
            let conn = Self::lock_conn_arc(&conn_arc);
            let mut stmt = conn.prepare("SELECT data_json FROM products WHERE id = ?1 LIMIT 1").ok()?;
            let json: String = stmt.query_row(params![id], |row| row.get(0)).ok()?;
            serde_json::from_str(&json).ok()
        })
        .await
        .unwrap_or(None)
    }

    /// Imports products from .knxprod bytes (e.g. from file upload) directly into SQLite
    pub async fn import_knxprod_bytes(&self, bytes: &[u8]) -> Result<Vec<CatalogProductSummary>, String> {
        let conn_arc = self.conn.clone();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || {
            // Check if user uploaded a legacy .vd4 archive
            if let Ok(mut zip) = zip::ZipArchive::new(Cursor::new(&bytes)) {
                for i in 0..zip.len() {
                    if let Ok(f) = zip.by_index(i) {
                        let fn_lower = f.name().to_lowercase();
                        if fn_lower.ends_with(".vd_") || fn_lower.ends_with(".dll") {
                            return Err(
                                "Das Format .vd4 ist ein veraltetes ETS3-Format (2007) mit 32-Bit-Windows-DLLs. Bitte verwenden Sie die moderne .knxprod-Datei des Herstellers oder konvertieren Sie die Datei einmalig über die ETS.".to_string()
                            );
                        }
                    }
                }
            }

            let parsed = parse_knxprod(&bytes)?;
            if parsed.is_empty() {
                return Err("Keine gültigen KNX-Produkte im Archiv gefunden.".to_string());
            }

            let mut summaries = Vec::with_capacity(parsed.len());
            {
                let conn = Self::lock_conn_arc(&conn_arc);
                let tx = conn.unchecked_transaction().map_err(|e| e.to_string())?;
                for prod in &parsed {
                    let _ = Self::upsert_product_conn(&tx, prod);
                    summaries.push(CatalogProductSummary {
                        id: prod.id.clone(),
                        order_number: prod.order_number.clone(),
                        manufacturer: prod.manufacturer.clone(),
                        name: prod.name.clone(),
                        hardware_name: prod.hardware_name.clone(),
                        application_program: prod.application_program.clone(),
                        mask_version: prod.mask_version.clone(),
                        bus_current_ma: prod.bus_current_ma,
                        channel_count: prod.default_channels.len(),
                        ko_count: prod.communication_objects.len(),
                        param_count: prod.parameters.len(),
                    });
                }
                tx.commit().map_err(|e| e.to_string())?;
            }

            info!("Imported and stored {} products in SQLite catalog.db", parsed.len());
            Ok(summaries)
        })
        .await
        .map_err(|e| format!("Interner Katalog-Worker-Fehler: {}", e))?
    }

    /// Imports a single product from KoNfiX-YAML bytes directly into SQLite
    pub async fn import_yaml_bytes(&self, bytes: &[u8]) -> Result<CatalogProductSummary, String> {
        let conn_arc = self.conn.clone();
        let bytes = bytes.to_vec();
        tokio::task::spawn_blocking(move || {
            let yaml_str = std::str::from_utf8(&bytes)
                .map_err(|e| format!("Ungültige UTF-8 Kodierung in YAML-Datei: {}", e))?;
            let prod = crate::catalog_yaml::parse_konfix_device_yaml(yaml_str)?;

            let summary = CatalogProductSummary {
                id: prod.id.clone(),
                order_number: prod.order_number.clone(),
                manufacturer: prod.manufacturer.clone(),
                name: prod.name.clone(),
                hardware_name: prod.hardware_name.clone(),
                application_program: prod.application_program.clone(),
                mask_version: prod.mask_version.clone(),
                bus_current_ma: prod.bus_current_ma,
                channel_count: prod.default_channels.len(),
                ko_count: prod.communication_objects.len(),
                param_count: prod.parameters.len(),
            };

            {
                let conn = Self::lock_conn_arc(&conn_arc);
                Self::upsert_product_conn(&conn, &prod)?;
            }

            info!("Imported YAML device '{}' ({}) into SQLite catalog.db", prod.name, prod.order_number);
            Ok(summary)
        })
        .await
        .map_err(|e| format!("Interner Katalog-Worker-Fehler: {}", e))?
    }

    /// Creates a full KnxDevice instance with all KOs and parameters ready to be added to Project
    pub async fn create_device_from_product(
        &self,
        product_id: &str,
        individual_address: &str,
        custom_name: Option<&str>,
    ) -> Result<KnxDevice, String> {
        let product = self
            .get_product(product_id)
            .await
            .ok_or_else(|| format!("Produkt '{}' nicht im Katalog gefunden.", product_id))?;

        let dev_id = Uuid::new_v4();

        // Instantiate channels with new device_id
        let channels: Vec<DeviceChannel> = product
            .default_channels
            .iter()
            .map(|ch| DeviceChannel {
                id: Uuid::new_v4(),
                device_id: dev_id,
                channel_code: ch.channel_code.clone(),
                name: ch.name.clone(),
                channel_type: ch.channel_type.clone(),
                room_id: None,
                position: None,
            })
            .collect();

        let dev_name = custom_name
            .map(|s| s.to_string())
            .unwrap_or_else(|| product.name.clone());

        let mut dev = KnxDevice {
            id: dev_id,
            individual_address: individual_address.to_string(),
            manufacturer: product.manufacturer.clone(),
            model: product.order_number.clone(),
            name: dev_name,
            room_id: None,
            channels,
            position: None,
            order_number: Some(product.order_number.clone()),
            application_program: Some(product.application_program.clone()),
            mask_version: Some(product.mask_version.clone()),
            bus_current_ma: Some(product.bus_current_ma),
            communication_objects: product.communication_objects.clone(),
            parameters: product.parameters.clone(),
            assign_rules: product.assign_rules.clone(),
            visible_ko_numbers: Vec::new(),
            last_flashed_state: None,
            security: None,
            loaded_image: None,
            checksums: None,
            ..Default::default()
        };
        dev.visible_ko_numbers = crate::model::calculate_active_ko_numbers(&dev);
        Ok(dev)
    }
}

