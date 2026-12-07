use crate::model::*;
use std::collections::{HashMap, HashSet};
use std::fs;
use std::path::PathBuf;
use tracing::info;
use uuid::Uuid;

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct ImportSummary {
    pub success: bool,
    pub file_name: String,
    pub project_name: String,
    pub group_address_count: usize,
    pub room_count: usize,
    pub floor_count: usize,
    pub block_count: usize,
    pub message: String,
}

#[derive(Debug, Clone, serde::Serialize, serde::Deserialize)]
pub struct DetectedImportFile {
    pub path: String,
    pub name: String,
    pub file_type: String, // "knxproj" | "csv"
    pub size_bytes: u64,
}

/// Discovers local .knxproj and .csv files in common user directories
pub fn find_local_import_files() -> Vec<DetectedImportFile> {
    let mut files = Vec::new();
    let mut search_dirs = Vec::new();

    if let Ok(home) = std::env::var("HOME") {
        search_dirs.push(PathBuf::from(format!("{}/.konfix", home)));
        search_dirs.push(PathBuf::from(format!("{}/Downloads", home)));
        search_dirs.push(PathBuf::from(format!("{}/Documents", home)));
        search_dirs.push(PathBuf::from(format!("{}/Desktop", home)));
    }
    search_dirs.push(PathBuf::from("."));

    let mut seen = HashSet::new();

    for dir in search_dirs {
        if !dir.exists() {
            continue;
        }
        if let Ok(entries) = fs::read_dir(&dir) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() {
                    let ext = p.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                    if ext == "knxproj" || ext == "csv" {
                        let path_str = p.to_string_lossy().to_string();
                        if seen.insert(path_str.clone()) {
                            let meta = entry.metadata().ok();
                            let size = meta.map(|m| m.len()).unwrap_or(0);
                            let file_name = p.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default();
                            files.push(DetectedImportFile {
                                path: path_str,
                                name: file_name,
                                file_type: ext,
                                size_bytes: size,
                            });
                        }
                    }
                }
            }
        }
    }

    files
}

/// Infers KNX Datapoint Type from German function name
pub fn infer_dpt_from_name(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("auf/ab") || lower.contains("auf-ab") || lower.contains("auf / ab") || lower.contains("fahren") {
        "1.008"
    } else if lower.contains("stopp") || lower.contains("stop") {
        "1.010"
    } else if lower.contains("schalten")
        || lower.contains("ein/aus")
        || (lower.contains("status") && !lower.contains("wert") && !lower.contains("position"))
        || lower.contains("präsenz")
        || lower.contains("bewegung")
        || lower.contains("kontakt")
        || lower.contains("fenster")
        || lower.contains("tag / nacht")
        || lower.contains("tag/nacht")
        || lower.contains("frost")
        || lower.contains("komfort")
    {
        "1.001"
    } else if lower.contains("dimmen") && !lower.contains("wert") {
        "3.007"
    } else if lower.contains("lamelle") && !lower.contains("position") {
        "3.008"
    } else if lower.contains("position") || lower.contains("stellwert") || lower.contains("stellgröße") || lower.contains("prozent") || lower.contains("dimmwert") || lower.contains("luftfeuchtigkeit") || lower.contains("uv") {
        "5.001"
    } else if lower.contains("temperatur") || lower.contains("sollwert") || lower.contains("istwert") || lower.contains("regen") || lower.contains("wind") || lower.contains("luftdruck") {
        "9.001"
    } else if lower.contains("hvac") || lower.contains("betriebsart") || lower.contains("betriebsvorwahl") {
        "20.102"
    } else if lower.contains("szene") {
        "18.001"
    } else {
        "1.001"
    }
}

/// Maps room name to suitable Lucide icon name
pub(super) fn get_room_icon(name: &str) -> &'static str {
    let lower = name.to_lowercase();
    if lower.contains("wohn") || lower.contains("couch") {
        "sofa"
    } else if lower.contains("küche") || lower.contains("kueche") || lower.contains("essen") || lower.contains("esstisch") {
        "utensils"
    } else if lower.contains("schlaf") || lower.contains("bett") {
        "bed"
    } else if lower.contains("bad") || lower.contains("wc") || lower.contains("dusche") {
        "bath"
    } else if lower.contains("flur") || lower.contains("diele") || lower.contains("gang") || lower.contains("treppe") {
        "door-open"
    } else if lower.contains("büro") || lower.contains("arbeit") || lower.contains("server") {
        "briefcase"
    } else if lower.contains("keller") || lower.contains("lager") || lower.contains("technik") || lower.contains("heizung") {
        "wrench"
    } else if lower.contains("wasch") || lower.contains("hwr") {
        "shirt"
    } else if lower.contains("aussen") || lower.contains("außen") || lower.contains("garten") || lower.contains("terrasse") || lower.contains("balkon") || lower.contains("wetter") {
        "sun"
    } else {
        "home"
    }
}

/// Canonical room grouping: groups sub-zones like "Küche Arbeitsbereich" or "Wohnzimmer Couch"
/// into main room "Küche", "Wohnzimmer" for cleaner room tabs
pub(super) fn canonicalize_room_name(raw: &str) -> (String, Option<String>) {
    let raw = raw.trim();
    if let Some(pos) = raw.find(" - ") {
        let parent = raw[..pos].trim().to_string();
        let sub = raw[pos + 3..].trim().to_string();
        return (parent, Some(sub));
    }

    let main_rooms = [
        "Wohnzimmer",
        "Küche",
        "Schlafzimmer",
        "Bad",
        "Flur",
        "Server",
        "Heizungraum",
        "Heizungsraum",
        "Kriechkeller",
        "Lager",
        "Waschraum",
        "Eingang",
        "Bresser",
    ];

    for main in main_rooms {
        if let Some(sub_slice) = raw.strip_prefix(main) {
            let sub = sub_slice.trim();
            let sub_opt = if sub.is_empty() { None } else { Some(sub.to_string()) };
            let display_main = if main == "Heizungraum" { "Heizungsraum" } else { main };
            return (display_main.to_string(), sub_opt);
        }
    }

    (raw.to_string(), None)
}

/// Parses ETS Group Address CSV (UTF-8 or Latin-1)
pub fn parse_ets_csv(content: &str, project_name: &str) -> Result<Project, String> {
    let mut group_addresses = Vec::new();
    let mut current_main_name = String::new();
    let mut current_mid_name = String::new();

    // Floor & Room tracking
    let building_id = Uuid::new_v4();
    let mut floor_map: HashMap<String, (Uuid, i32)> = HashMap::new(); // floor_name -> (id, level)
    let mut room_map: HashMap<String, (Uuid, Uuid)> = HashMap::new();  // room_name -> (id, floor_id)
    let mut rooms_list = Vec::new();

    // Map common floor codes
    let get_or_create_floor = |floor_name: &str, floor_map: &mut HashMap<String, (Uuid, i32)>| -> Uuid {
        let (canonical_floor, level) = match floor_name.to_uppercase().as_str() {
            "EG" | "ERDGESCHOSS" => ("Erdgeschoss", 0),
            "OG" | "OBERGESCHOSS" | "1.OG" => ("Obergeschoss", 1),
            "KG" | "KELLER" | "KELLERGESCHOSS" | "UG" => ("Kellergeschoss", -1),
            "DG" | "DACHGESCHOSS" | "2.OG" => ("Dachgeschoss", 2),
            "AUSSEN" | "AUßEN" | "AUSSENBEREICH" => ("Außenbereich", 0),
            "ZENTRAL" | "ZENTRALFUNKTION" => ("Zentral / Allgemein", 0),
            _ => (floor_name, 0),
        };

        if let Some((id, _)) = floor_map.get(canonical_floor) {
            *id
        } else {
            let id = Uuid::new_v4();
            floor_map.insert(canonical_floor.to_string(), (id, level));
            id
        }
    };

    // Parse lines
    for line in content.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }

        // Split by semicolon (ETS CSV standard)
        let cols: Vec<&str> = line
            .split(';')
            .map(|s| s.trim().trim_matches('"').trim())
            .collect();

        if cols.len() < 4 {
            continue;
        }

        let c0 = cols[0];
        let c1 = cols[1];
        let c2 = cols[2];
        let c3 = cols[3];

        // Main group: "Rollos";;;"1/-/-"
        if !c0.is_empty() && c3.ends_with("/-/-") {
            current_main_name = c0.to_string();
            continue;
        }

        // Middle group: ;"EG";;"1/0/-"
        if !c1.is_empty() && c3.ends_with("/-") {
            current_mid_name = c1.to_string();
            continue;
        }

        // Concrete Group Address: ;;"|Wohnzimmer Süd Links| Auf/Ab";"1/0/0"
        if !c2.is_empty() && c3.contains('/') && !c3.ends_with('-') {
            let ga_parts: Vec<&str> = c3.split('/').collect();
            if ga_parts.len() != 3 {
                continue;
            }

            let main_num = ga_parts[0].parse::<u8>().unwrap_or(0);
            let mid_num = ga_parts[1].parse::<u8>().unwrap_or(0);
            let sub_num = ga_parts[2].parse::<u8>().unwrap_or(0);

            let dpt = infer_dpt_from_name(c2);

            // Extract room: |RoomName| FunctionName
            let (room_name_opt, _func_name) = if let Some(stripped) = c2.strip_prefix('|') {
                if let Some(end_idx) = stripped.find('|') {
                    let r_raw = &stripped[..end_idx];
                    let f_raw = stripped[end_idx + 1..].trim();
                    (Some(r_raw.trim().to_string()), f_raw.to_string())
                } else {
                    (None, c2.to_string())
                }
            } else {
                (None, c2.to_string())
            };

            // Associate room with floor
            if let Some(r_name) = room_name_opt {
                let (canonical_room, _) = canonicalize_room_name(&r_name);
                let floor_name = if !current_mid_name.is_empty() {
                    current_mid_name.as_str()
                } else if !current_main_name.is_empty() {
                    current_main_name.as_str()
                } else {
                    "Erdgeschoss"
                };

                let floor_id = get_or_create_floor(floor_name, &mut floor_map);

                if !room_map.contains_key(&canonical_room) {
                    let r_id = Uuid::new_v4();
                    room_map.insert(canonical_room.clone(), (r_id, floor_id));
                    rooms_list.push(Room {
                        id: r_id,
                        floor_id,
                        name: canonical_room.clone(),
                        icon: get_room_icon(&canonical_room).to_string(),
                    });
                }
            }

            let description = if !current_main_name.is_empty() && !current_mid_name.is_empty() {
                format!("{} / {}", current_main_name, current_mid_name)
            } else if !current_main_name.is_empty() {
                current_main_name.clone()
            } else {
                "Importiert aus ETS".to_string()
            };

            group_addresses.push(GroupAddress {
                id: Uuid::new_v4(),
                address: c3.to_string(),
                main: main_num,
                middle: mid_num,
                sub: sub_num,
                name: c2.to_string(),
                dpt: dpt.to_string(),
                description,
                origin_block_id: None,
                origin_pin_name: None,
                is_custom: true, // Preserve real ETS addresses
                ..Default::default()
            });
        }
    }

    if group_addresses.is_empty() {
        return Err("Keine gültigen KNX-Gruppenadressen in der CSV-Datei gefunden. Bitte ETS-Format prüfen.".to_string());
    }

    // Build Floors
    let mut floors = Vec::new();
    for (name, (id, level)) in floor_map {
        floors.push(Floor {
            id,
            building_id,
            name,
            level,
        });
    }
    floors.sort_by_key(|f| f.level);

    // If no rooms extracted, create default EG room
    if rooms_list.is_empty() {
        let default_floor_id = floors.first().map(|f| f.id).unwrap_or_else(Uuid::new_v4);
        rooms_list.push(Room {
            id: Uuid::new_v4(),
            floor_id: default_floor_id,
            name: "Erdgeschoss".to_string(),
            icon: "home".to_string(),
        });
    }

    // Auto-generate sample function blocks for discovered roller/blind and climate rooms
    let mut blocks = Vec::new();
    let mut room_blocks_count: HashMap<Uuid, usize> = HashMap::new();

    // Group rollos by room
    let mut rollos_by_room: HashMap<String, Vec<&GroupAddress>> = HashMap::new();
    for ga in &group_addresses {
        if (ga.main == 1 || ga.description.to_lowercase().contains("rollo") || ga.name.to_lowercase().contains("auf/ab"))
            && ga.name.starts_with('|')
        {
            if let Some(end) = ga.name[1..].find('|') {
                let r_raw = &ga.name[1..1 + end];
                rollos_by_room.entry(r_raw.trim().to_string()).or_default().push(ga);
            }
        }
    }

    for (r_raw, ga_list) in rollos_by_room {
        let (canonical_r, sub) = canonicalize_room_name(&r_raw);
        if let Some((room_id, _)) = room_map.get(&canonical_r) {
            let block_name = if let Some(s) = sub {
                format!("Jalousie {}", s)
            } else {
                format!("Jalousie {}", canonical_r)
            };

            let block_id = Uuid::new_v4();
            let count = room_blocks_count.entry(*room_id).or_insert(0);
            let pos_y = 120.0 + (*count as f64 * 160.0);
            *count += 1;

            let move_ga = ga_list.iter().find(|g| g.name.contains("Auf/Ab")).map(|g| g.id);
            let stop_ga = ga_list.iter().find(|g| g.name.contains("Stopp") || g.name.contains("Stop")).map(|g| g.id);
            let pos_ga = ga_list.iter().find(|g| g.name.contains("Position") && !g.name.contains("Status")).map(|g| g.id);

            blocks.push(FunctionBlock {
                id: block_id,
                name: block_name,
                block_type: FunctionBlockType::BlindController,
                room_id: Some(*room_id),
                position: Position { x: 320.0, y: pos_y },
                inputs: vec![
                    BlockPin {
                        id: format!("{}-in-up", block_id),
                        name: "up".to_string(),
                        description: "Aufwärts / Öffnen".to_string(),
                        dpt: DptType::Dpt1_008,
                        direction: PinDirection::Input,
                        group_address_id: move_ga,
                    },
                    BlockPin {
                        id: format!("{}-in-down", block_id),
                        name: "down".to_string(),
                        description: "Abwärts / Schließen".to_string(),
                        dpt: DptType::Dpt1_008,
                        direction: PinDirection::Input,
                        group_address_id: move_ga,
                    },
                    BlockPin {
                        id: format!("{}-in-stop", block_id),
                        name: "stop".to_string(),
                        description: "Fahrt anhalten".to_string(),
                        dpt: DptType::Dpt1_010,
                        direction: PinDirection::Input,
                        group_address_id: stop_ga,
                    },
                ],
                outputs: vec![
                    BlockPin {
                        id: format!("{}-out-pos", block_id),
                        name: "pos".to_string(),
                        description: "Jalousie-Position (0-100%)".to_string(),
                        dpt: DptType::Dpt5_001,
                        direction: PinDirection::Output,
                        group_address_id: pos_ga,
                    },
                ],
                parameters: serde_json::json!({
                    "full_drive_time_ms": 25000,
                    "blade_turn_time_ms": 1200
                }),
                state: serde_json::json!({
                    "current_position": 0,
                    "blade_position": 0,
                    "is_moving": false
                }),
            });
        }
    }

    info!(
        "ETS CSV Import erfolgreich: {} Gruppenadressen, {} Räume, {} Etagen, {} generierte Bausteine",
        group_addresses.len(),
        rooms_list.len(),
        floors.len(),
        blocks.len()
    );

    let mut project = Project {
        id: Uuid::new_v4(),
        name: if project_name.is_empty() { "KNX Importiertes Projekt".to_string() } else { project_name.to_string() },
        ga_scheme: GaScheme::TradeRoomFunction,
        buildings: vec![Building {
            id: building_id,
            name: "Hauptgebäude".to_string(),
        }],
        floors,
        rooms: rooms_list,
        devices: Vec::new(),
        blocks,
        connections: Vec::new(),
        group_addresses,
        topology: None,
        ..Default::default()
    };
    crate::topology::TopologyManager::ensure_topology(&mut project);
    Ok(project)
}

