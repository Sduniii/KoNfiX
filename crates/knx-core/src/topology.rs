use std::collections::{HashMap, HashSet};
use uuid::Uuid;
use tracing::info;
use serde::{Deserialize, Serialize};
use crate::model::{
    FilterAction, FilterTableEntry, FilterTableSummary, KnxMediumType, LineCouplerFilterMode,
    Project, ProjectTopology, TopologyArea, TopologyLine,
};

#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TopologyValidationIssue {
    pub severity: String, // "error", "warning", "info"
    pub message: String,
    pub device_id: Option<Uuid>,
    pub device_address: Option<String>,
    pub line_address: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CouplerDiagnosticInfo {
    pub coupler_address: String,
    pub line_address: String,
    pub is_configured: bool,
    pub filter_mode: LineCouplerFilterMode,
    pub forwarded_gas_count: usize,
    pub blocked_gas_count: usize,
    pub blocked_cross_line_gas: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LineBandwidthInfo {
    pub line_address: String,
    pub medium: KnxMediumType,
    pub device_count: usize,
    pub total_kos: usize,
    pub estimated_load_percent: f32,
    pub status: String, // "Optimal", "Normal", "Hoch"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterDiscrepancy {
    pub ga_address: String,
    pub ga_name: Option<String>,
    pub expected_forward: bool,
    pub actual_forward: bool,
    pub severity: String, // "critical_blocked" (should pass but blocked) or "warning_open" (should block but open)
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CouplerFilterAuditResult {
    pub line_address: String,
    pub line_name: String,
    pub coupler_address: String,
    pub is_connected: bool,
    pub total_bits_checked: usize,
    pub matching_bits_count: usize,
    pub discrepancy_count: usize,
    pub unexpectedly_blocked_gas: Vec<FilterDiscrepancy>,
    pub unexpectedly_forwarded_gas: Vec<FilterDiscrepancy>,
    pub is_synchronized: bool,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TopologyHealthReport {
    pub health_score: u8, // 0 - 100
    pub total_areas: usize,
    pub total_lines: usize,
    pub total_couplers: usize,
    pub couplers: Vec<CouplerDiagnosticInfo>,
    pub lines: Vec<LineBandwidthInfo>,
    pub isolated_devices: Vec<String>,
    pub issues: Vec<TopologyValidationIssue>,
}

pub struct TopologyManager;

impl TopologyManager {
    /// Ensures that a Project has a valid ProjectTopology.
    /// If none exists, it auto-discovers areas and lines from all KnxDevices in the project.
    pub fn ensure_topology(project: &mut Project) {
        if project.topology.as_ref().map(|t| !t.areas.is_empty()).unwrap_or(false) {
            // Already initialized, ensure devices are mapped and couplers are detected
            Self::sync_couplers(project);
            return;
        }

        info!("Auto-discovering KNX topology from devices for project '{}'...", project.name);

        // Map: area_num -> (Map: line_num -> Vec<device_address>)
        let mut area_map: HashMap<u8, HashMap<u8, Vec<Uuid>>> = HashMap::new();

        for dev in &project.devices {
            let parts: Vec<&str> = dev.individual_address.split('.').collect();
            if parts.len() == 3 {
                let area: u8 = parts[0].parse().unwrap_or(1);
                let line: u8 = parts[1].parse().unwrap_or(1);
                area_map
                    .entry(area)
                    .or_default()
                    .entry(line)
                    .or_default()
                    .push(dev.id);
            }
        }

        if area_map.is_empty() {
            // Default: Area 1, Line 1.1
            area_map.entry(1).or_default().entry(1).or_default();
        }

        let mut areas: Vec<TopologyArea> = Vec::new();
        let mut sorted_areas: Vec<u8> = area_map.keys().copied().collect();
        sorted_areas.sort();

        for area_num in sorted_areas {
            let line_map = &area_map[&area_num];
            let mut sorted_lines: Vec<u8> = line_map.keys().copied().collect();
            sorted_lines.sort();

            let area_id = Uuid::new_v4();
            let mut lines: Vec<TopologyLine> = Vec::new();

            for line_num in sorted_lines {
                let line_addr = format!("{}.{}", area_num, line_num);
                let line_id = Uuid::new_v4();

                // Detect line coupler (device with address x.y.0 or named Koppler/Router)
                let coupler_dev = project.devices.iter().find(|d| {
                    let parts: Vec<&str> = d.individual_address.split('.').collect();
                    if parts.len() == 3 && parts[0] == area_num.to_string() && parts[1] == line_num.to_string() {
                        parts[2] == "0"
                            || d.name.to_lowercase().contains("koppler")
                            || d.model.to_lowercase().contains("koppler")
                            || d.name.to_lowercase().contains("coupler")
                    } else {
                        false
                    }
                });

                let line_name = if line_num == 0 {
                    format!("Bereich {}.0 Hauptlinie", area_num)
                } else {
                    format!("Linie {}.{} TP", area_num, line_num)
                };

                let medium = if line_num == 0 {
                    KnxMediumType::Ip
                } else {
                    KnxMediumType::Tp
                };

                lines.push(TopologyLine {
                    id: line_id,
                    area_id,
                    line_number: line_num,
                    address: line_addr,
                    name: line_name,
                    medium,
                    coupler_device_id: coupler_dev.map(|d| d.id),
                    coupler_filter_mode: LineCouplerFilterMode::Filter,
                    manual_forward_gas: Vec::new(),
                    description: format!("Automatisch generierte KNX Linie {}.{}", area_num, line_num),
                });
            }

            areas.push(TopologyArea {
                id: area_id,
                area_number: area_num,
                address: area_num.to_string(),
                name: if area_num == 0 {
                    "Backbone Bereich 0 (IP)".to_string()
                } else {
                    format!("Bereich {}", area_num)
                },
                medium: if area_num == 0 { KnxMediumType::Ip } else { KnxMediumType::Tp },
                lines,
            });
        }

        project.topology = Some(ProjectTopology { areas });
    }

    /// Detects and links coupler devices to lines if not set
    fn sync_couplers(project: &mut Project) {
        if let Some(topo) = &mut project.topology {
            for area in &mut topo.areas {
                for line in &mut area.lines {
                    if line.coupler_device_id.is_none() {
                        let coupler_dev = project.devices.iter().find(|d| {
                            let parts: Vec<&str> = d.individual_address.split('.').collect();
                            if parts.len() == 3 && parts[0] == area.area_number.to_string() && parts[1] == line.line_number.to_string() {
                                parts[2] == "0"
                                    || d.name.to_lowercase().contains("koppler")
                                    || d.model.to_lowercase().contains("koppler")
                                    || d.name.to_lowercase().contains("coupler")
                            } else {
                                false
                            }
                        });
                        if let Some(c) = coupler_dev {
                            line.coupler_device_id = Some(c.id);
                        }
                    }
                }
            }
        }
    }

    /// Calculates the 100% accurate KNX filter table (Forward / Block) for a specific line.
    /// Returns detailed explanation per GA plus the exact 8192-byte binary bitmask for hardware flashing.
    pub fn calculate_filter_table(project: &Project, line_id: Uuid) -> Result<FilterTableSummary, String> {
        let topo = project
            .topology
            .as_ref()
            .ok_or_else(|| "Projekt besitzt keine Topologie".to_string())?;

        // Locate line in areas
        let mut target_line: Option<&TopologyLine> = None;
        let mut target_area: Option<&TopologyArea> = None;

        for a in &topo.areas {
            for l in &a.lines {
                if l.id == line_id {
                    target_line = Some(l);
                    target_area = Some(a);
                    break;
                }
            }
            if target_line.is_some() {
                break;
            }
        }

        let line = target_line.ok_or_else(|| "Linie nicht gefunden".to_string())?;
        let _area = target_area.ok_or_else(|| "Bereich nicht gefunden".to_string())?;

        let line_prefix = format!("{}.", line.address); // e.g. "1.1."
        let coupler_addr_str = format!("{}.0", line.address);

        // Subline & External devices
        let mut sub_ga_devices: HashMap<String, Vec<String>> = HashMap::new();
        let mut sub_ga_id_devices: HashMap<Uuid, Vec<String>> = HashMap::new();
        let mut ext_ga_devices: HashMap<String, Vec<String>> = HashMap::new();
        let mut ext_ga_id_devices: HashMap<Uuid, Vec<String>> = HashMap::new();

        for d in &project.devices {
            let is_sub = d.individual_address.starts_with(&line_prefix) && d.individual_address != coupler_addr_str;
            let label = format!("{} ({})", d.name, d.individual_address);
            let mut seen_addrs: std::collections::HashSet<&str> = std::collections::HashSet::new();
            let mut seen_ids: std::collections::HashSet<Uuid> = std::collections::HashSet::new();

            for ko in &d.communication_objects {
                for ga_addr in &ko.group_addresses {
                    if seen_addrs.insert(ga_addr.as_str()) {
                        let map = if is_sub { &mut sub_ga_devices } else { &mut ext_ga_devices };
                        map.entry(ga_addr.clone()).or_default().push(label.clone());
                    }
                }
                for ga_id in &ko.group_address_ids {
                    if seen_ids.insert(*ga_id) {
                        let map = if is_sub { &mut sub_ga_id_devices } else { &mut ext_ga_id_devices };
                        map.entry(*ga_id).or_default().push(label.clone());
                    }
                }
            }
        }

        // Precompute GA IDs used by Canvas Function Blocks
        let mut block_ga_ids: std::collections::HashSet<Uuid> = std::collections::HashSet::new();
        for b in &project.blocks {
            for p in &b.inputs {
                if let Some(gid) = p.group_address_id {
                    block_ga_ids.insert(gid);
                }
            }
            for p in &b.outputs {
                if let Some(gid) = p.group_address_id {
                    block_ga_ids.insert(gid);
                }
            }
        }
        let manual_forward_set: std::collections::HashSet<&str> = line.manual_forward_gas.iter().map(|s| s.as_str()).collect();

        let mut entries: Vec<FilterTableEntry> = Vec::with_capacity(project.group_addresses.len());
        let mut forwarded_count = 0usize;
        let mut filtered_count = 0usize;

        // 8192 bytes bitmap (65,536 bits) for full KNX Group Address range 0/0/0 to 31/7/255
        let mut bitmap = vec![0u8; 8192];

        // Process all configured Group Addresses
        for ga in &project.group_addresses {
            let mut sub_devs: Vec<String> = Vec::new();
            if let Some(v) = sub_ga_devices.get(&ga.address) {
                sub_devs.extend(v.iter().cloned());
            }
            if let Some(v) = sub_ga_id_devices.get(&ga.id) {
                for label in v {
                    if !sub_devs.contains(label) {
                        sub_devs.push(label.clone());
                    }
                }
            }

            let mut ext_devs: Vec<String> = Vec::new();
            if let Some(v) = ext_ga_devices.get(&ga.address) {
                ext_devs.extend(v.iter().cloned());
            }
            if let Some(v) = ext_ga_id_devices.get(&ga.id) {
                for label in v {
                    if !ext_devs.contains(label) {
                        ext_devs.push(label.clone());
                    }
                }
            }

            let used_by_block = block_ga_ids.contains(&ga.id);

            let sub_uses = !sub_devs.is_empty();
            let ext_uses = !ext_devs.is_empty() || used_by_block;

            // Decision: Forward if subline communicates with outside world, or if manually forced
            let is_manual = manual_forward_set.contains(ga.address.as_str());
            let action: FilterAction;
            let reason: String;

            if line.coupler_filter_mode == LineCouplerFilterMode::RouteAll {
                action = FilterAction::Forward;
                reason = "Weitergeleitet: Koppler-Modus 'Durchzug / Diagnose'".to_string();
            } else if line.coupler_filter_mode == LineCouplerFilterMode::BlockAll {
                action = FilterAction::Block;
                reason = "Blockiert: Koppler-Modus 'Sperren'".to_string();
            } else if ga.unfiltered {
                action = FilterAction::Forward;
                reason = "Weitergeleitet: Gruppenadresse als 'Unfiltered' markiert".to_string();
            } else if is_manual {
                action = FilterAction::Forward;
                reason = "Weitergeleitet: Manuelle Freigabe in Koppler-Konfiguration".to_string();
            } else if sub_uses && ext_uses {
                action = FilterAction::Forward;
                let ext_desc = if !ext_devs.is_empty() {
                    ext_devs.join(", ")
                } else {
                    "Canvas Server-Funktionsblock".to_string()
                };
                reason = format!(
                    "Weitergeleitet: Sublinie [{}] kommuniziert mit extern [{}]",
                    sub_devs.join(", "),
                    ext_desc
                );
            } else if sub_uses && !ext_uses {
                action = FilterAction::Block;
                reason = format!(
                    "Gefiltert: Rein interne Linien-Kommunikation auf [{}] (schont Hauptlinie)",
                    sub_devs.join(", ")
                );
            } else if !sub_uses && ext_uses {
                action = FilterAction::Block;
                reason = "Gefiltert: Kein Gerät auf dieser Sublinie benötigt diese Gruppenadresse".to_string();
            } else {
                action = FilterAction::Block;
                reason = "Gefiltert: Gruppenadresse im Projekt ungenutzt".to_string();
            }

            if action == FilterAction::Forward {
                forwarded_count += 1;
                // Set bit in 8192-byte bitmap
                // 16-bit GA = (main << 11) | (middle << 8) | sub
                let ga_num = ((ga.main as u16) << 11) | ((ga.middle as u16) << 8) | (ga.sub as u16);
                let byte_idx = (ga_num / 8) as usize;
                let bit_idx = (ga_num % 8) as usize;
                if byte_idx < 8192 {
                    bitmap[byte_idx] |= 1 << bit_idx;
                }
            } else {
                filtered_count += 1;
            }

            entries.push(FilterTableEntry {
                ga_address: ga.address.clone(),
                ga_name: ga.name.clone(),
                dpt: ga.dpt.clone(),
                action,
                reason,
                subline_devices: sub_devs,
                extline_devices: ext_devs,
            });
        }

        // Sort entries: Forwarded first, then by natural numeric GA address without allocating Vec per comparison
        entries.sort_by_key(|e| {
            let action_rank = match e.action {
                FilterAction::Forward => 0u8,
                FilterAction::Block => 1u8,
            };
            let mut parts = e.ga_address.split('/');
            let main = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            let middle = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            let sub = parts.next().and_then(|s| s.parse::<u16>().ok()).unwrap_or(0);
            (action_rank, main, middle, sub)
        });

        // Hex string of bitmap
        let raw_bitmap_hex = hex::encode(&bitmap);

        let coupler_device_addr = line.coupler_device_id.and_then(|cid| {
            project.devices.iter().find(|d| d.id == cid).map(|d| d.individual_address.clone())
        }).or(Some(coupler_addr_str));

        Ok(FilterTableSummary {
            line_address: line.address.clone(),
            line_name: line.name.clone(),
            coupler_address: coupler_device_addr,
            filter_mode: line.coupler_filter_mode,
            total_gas: project.group_addresses.len(),
            forwarded_count,
            filtered_count,
            entries,
            raw_bitmap_hex,
        })
    }

    /// Validates the topology and flags address collisions, wrong line placement, etc.
    pub fn validate_topology(project: &Project) -> Vec<TopologyValidationIssue> {
        let mut issues = Vec::new();
        let mut seen_addresses: HashMap<String, Uuid> = HashMap::new();

        let topo = match &project.topology {
            Some(t) => t,
            None => return issues,
        };

        let valid_line_addresses: HashSet<String> = topo
            .areas
            .iter()
            .flat_map(|a| a.lines.iter().map(|l| l.address.clone()))
            .collect();

        for dev in &project.devices {
            // 1. Collision check
            if let Some(other_id) = seen_addresses.get(&dev.individual_address) {
                issues.push(TopologyValidationIssue {
                    severity: "error".to_string(),
                    message: format!(
                        "Adress-Kollision: Die physikalische Adresse '{}' ist doppelt vergeben (Geräte {} und {}).",
                        dev.individual_address, dev.name, other_id
                    ),
                    device_id: Some(dev.id),
                    device_address: Some(dev.individual_address.clone()),
                    line_address: None,
                });
            } else {
                seen_addresses.insert(dev.individual_address.clone(), dev.id);
            }

            // 2. Line check
            let parts: Vec<&str> = dev.individual_address.split('.').collect();
            if parts.len() == 3 {
                let dev_line = format!("{}.{}", parts[0], parts[1]);
                if !valid_line_addresses.contains(&dev_line) {
                    issues.push(TopologyValidationIssue {
                        severity: "warning".to_string(),
                        message: format!(
                            "Gerät '{}' ({}) liegt auf einer Linie ({}), die in der Topologie nicht existiert.",
                            dev.name, dev.individual_address, dev_line
                        ),
                        device_id: Some(dev.id),
                        device_address: Some(dev.individual_address.clone()),
                        line_address: Some(dev_line),
                    });
                }
            } else {
                issues.push(TopologyValidationIssue {
                    severity: "error".to_string(),
                    message: format!(
                        "Ungültiges Adressformat: '{}' bei Gerät '{}' (erwartet: Bereich.Linie.Teilnehmer, z.B. 1.1.5).",
                        dev.individual_address, dev.name
                    ),
                    device_id: Some(dev.id),
                    device_address: Some(dev.individual_address.clone()),
                    line_address: None,
                });
            }
        }

        issues
    }

    /// Comprehensive topology diagnostics & line coupler health check
    pub fn diagnose_topology(project: &Project) -> TopologyHealthReport {
        let issues = Self::validate_topology(project);
        let mut couplers_diag = Vec::new();
        let mut lines_bandwidth = Vec::new();
        let mut isolated_devices = Vec::new();

        let topo = match &project.topology {
            Some(t) => t,
            None => {
                return TopologyHealthReport {
                    health_score: 50,
                    total_areas: 0,
                    total_lines: 0,
                    total_couplers: 0,
                    couplers: vec![],
                    lines: vec![],
                    isolated_devices: vec![],
                    issues,
                };
            }
        };

        let mut total_lines = 0;
        let mut total_couplers = 0;

        for area in &topo.areas {
            for line in &area.lines {
                total_lines += 1;
                let line_prefix = format!("{}.", line.address);

                // Devices in this line
                let line_devices: Vec<&crate::model::KnxDevice> = project
                    .devices
                    .iter()
                    .filter(|d| d.individual_address.starts_with(&line_prefix))
                    .collect();

                let dev_count = line_devices.len();
                let total_kos: usize = line_devices
                    .iter()
                    .map(|d| d.communication_objects.len())
                    .sum();

                // Estimate bus load: each active device contributes ~0.2%, each KO ~0.02%
                let est_load = ((dev_count as f32) * 0.25 + (total_kos as f32) * 0.03).clamp(0.5, 95.0);
                let est_load_rounded = (est_load * 10.0).round() / 10.0;
                let status = if est_load_rounded < 20.0 {
                    "Optimal".to_string()
                } else if est_load_rounded < 50.0 {
                    "Normal".to_string()
                } else {
                    "Hoch".to_string()
                };

                lines_bandwidth.push(LineBandwidthInfo {
                    line_address: line.address.clone(),
                    medium: line.medium,
                    device_count: dev_count,
                    total_kos,
                    estimated_load_percent: est_load_rounded,
                    status,
                });

                // Coupler check
                let coupler_addr = format!("{}.0", line.address);
                let has_coupler = line.coupler_device_id.is_some()
                    || project.devices.iter().any(|d| d.individual_address == coupler_addr);

                if line.line_number != 0 {
                    if has_coupler {
                        total_couplers += 1;
                        let filter_summary = Self::calculate_filter_table(project, line.id).ok();

                        let mut blocked_cross_gas = Vec::new();
                        let fwd_count = filter_summary.as_ref().map(|s| s.forwarded_count).unwrap_or(0);
                        let blk_count = filter_summary.as_ref().map(|s| s.filtered_count).unwrap_or(0);

                        // If coupler is set to BlockAll, find which cross-line GAs are blocked
                        if line.coupler_filter_mode == LineCouplerFilterMode::BlockAll {
                            if let Some(ref sum) = filter_summary {
                                for entry in &sum.entries {
                                    if entry.action == FilterAction::Block && entry.reason.contains("Blockiert: Koppler-Modus 'Sperren'") {
                                        blocked_cross_gas.push(entry.ga_address.clone());
                                    }
                                }
                            }
                        }

                        couplers_diag.push(CouplerDiagnosticInfo {
                            coupler_address: coupler_addr,
                            line_address: line.address.clone(),
                            is_configured: true,
                            filter_mode: line.coupler_filter_mode,
                            forwarded_gas_count: fwd_count,
                            blocked_gas_count: blk_count,
                            blocked_cross_line_gas: blocked_cross_gas,
                        });
                    } else if dev_count > 0 {
                        // Subline has devices, but no coupler to route to main line!
                        for d in line_devices {
                            isolated_devices.push(format!("{} ({})", d.name, d.individual_address));
                        }
                    }
                }
            }
        }

        // Calculate Health Score (0 - 100)
        let mut score: i32 = 100;
        for issue in &issues {
            match issue.severity.as_str() {
                "error" => score -= 20,
                "warning" => score -= 5,
                _ => score -= 2,
            }
        }

        if !isolated_devices.is_empty() {
            score -= 15;
        }

        for c in &couplers_diag {
            if !c.blocked_cross_line_gas.is_empty() {
                score -= 10;
            }
        }

        let final_score = score.clamp(0, 100) as u8;

        TopologyHealthReport {
            health_score: final_score,
            total_areas: topo.areas.len(),
            total_lines,
            total_couplers,
            couplers: couplers_diag,
            lines: lines_bandwidth,
            isolated_devices,
            issues,
        }
    }

    /// Suggests the next available individual address on a given line (e.g. "1.1.17")
    pub fn suggest_next_address(project: &Project, line_address: &str) -> String {
        let prefix = format!("{}.", line_address);
        let used_device_nums: HashSet<u16> = project
            .devices
            .iter()
            .filter(|d| d.individual_address.starts_with(&prefix))
            .filter_map(|d| {
                let parts: Vec<&str> = d.individual_address.split('.').collect();
                if parts.len() == 3 {
                    parts[2].parse::<u16>().ok()
                } else {
                    None
                }
            })
            .collect();

        // 1 to 255
        for dev_num in 1..=255 {
            if !used_device_nums.contains(&dev_num) {
                return format!("{}.{}", line_address, dev_num);
            }
        }

        format!("{}.255", line_address)
    }

    /// Moves a device to a new line and reassigns its individual address automatically
    pub fn move_device_to_line(
        project: &mut Project,
        device_id: Uuid,
        target_line_address: &str,
    ) -> Result<String, String> {
        let new_addr = Self::suggest_next_address(project, target_line_address);

        let dev = project
            .devices
            .iter_mut()
            .find(|d| d.id == device_id)
            .ok_or_else(|| "Gerät nicht gefunden".to_string())?;

        let old_addr = dev.individual_address.clone();
        dev.individual_address = new_addr.clone();

        info!(
            "Gerät '{}' ({}) auf Linie '{}' verschoben -> Neue Adresse: {}",
            dev.name, old_addr, target_line_address, new_addr
        );

        Ok(new_addr)
    }

    /// Bitwise comparison between the target project filter table and an actual bitmap read from a coupler.
    /// Analyzes all 65,536 group addresses and produces structured discrepancies.
    pub fn compare_filter_bitmaps(
        project: &Project,
        line: &TopologyLine,
        actual_bitmap: &[u8],
        expected_bitmap: &[u8],
    ) -> CouplerFilterAuditResult {
        let coupler_addr = format!("{}.0", line.address);

        let mut matching_bits_count = 0usize;
        let mut unexpectedly_blocked_gas = Vec::new();
        let mut unexpectedly_forwarded_gas = Vec::new();

        // Build quick lookup for GA names in project
        let mut ga_names: HashMap<String, String> = HashMap::new();
        for ga in &project.group_addresses {
            ga_names.insert(ga.address.clone(), ga.name.clone());
        }

        // Iterate through all 8192 bytes (65,536 potential GAs)
        for byte_idx in 0..8192 {
            let actual_byte = if byte_idx < actual_bitmap.len() { actual_bitmap[byte_idx] } else { 0 };
            let expected_byte = if byte_idx < expected_bitmap.len() { expected_bitmap[byte_idx] } else { 0 };

            // Fast-path: identical byte means all 8 GAs match without allocating any Strings
            if actual_byte == expected_byte {
                matching_bits_count += 8;
                continue;
            }

            for bit_idx in 0..8 {
                let actual_bit = ((actual_byte >> bit_idx) & 1) == 1;
                let expected_bit = ((expected_byte >> bit_idx) & 1) == 1;

                if actual_bit == expected_bit {
                    matching_bits_count += 1;
                    continue;
                }

                let ga_num = (byte_idx as u16) * 8 + (bit_idx as u16);
                let main = (ga_num >> 11) & 0x1F;
                let middle = (ga_num >> 8) & 0x07;
                let sub = ga_num & 0xFF;
                let ga_str = format!("{}/{}/{}", main, middle, sub);

                if expected_bit && !actual_bit {
                    // Expected to forward, but coupler blocks!
                    let name = ga_names.get(&ga_str).cloned();
                    unexpectedly_blocked_gas.push(FilterDiscrepancy {
                        ga_address: ga_str.clone(),
                        ga_name: name.clone(),
                        expected_forward: true,
                        actual_forward: false,
                        severity: "critical_blocked".to_string(),
                        message: format!(
                            "Gruppenadresse {} ({}) wird vom Koppler blockiert, muss aber für Sublinie {} passieren!",
                            ga_str, name.unwrap_or_else(|| "Unbenannt".to_string()), line.address
                        ),
                    });
                } else {
                    // Coupler forwards, but should be blocked
                    let name = ga_names.get(&ga_str).cloned();
                    unexpectedly_forwarded_gas.push(FilterDiscrepancy {
                        ga_address: ga_str.clone(),
                        ga_name: name.clone(),
                        expected_forward: false,
                        actual_forward: true,
                        severity: "warning_open".to_string(),
                        message: format!(
                            "Gruppenadresse {} ({}) wird ungefiltert durchgelassen, sollte aber geblockt werden.",
                            ga_str, name.unwrap_or_else(|| "Frei/Ungenutzt".to_string())
                        ),
                    });
                }
            }
        }

        let discrepancy_count = unexpectedly_blocked_gas.len() + unexpectedly_forwarded_gas.len();
        let is_synced = discrepancy_count == 0;

        let message = if is_synced {
            format!("Filtertabelle für Koppler {} ({}) ist 100% synchron mit dem Projekt (8.192 Bytes geprüft).", coupler_addr, line.name)
        } else {
            format!(
                "Koppler {}: {} Diskrepanzen gefunden ({} fälschlicherweise blockiert, {} unerwartet durchgelassen).",
                coupler_addr, discrepancy_count, unexpectedly_blocked_gas.len(), unexpectedly_forwarded_gas.len()
            )
        };

        CouplerFilterAuditResult {
            line_address: line.address.clone(),
            line_name: line.name.clone(),
            coupler_address: coupler_addr,
            is_connected: true,
            total_bits_checked: 65536,
            matching_bits_count,
            discrepancy_count,
            unexpectedly_blocked_gas,
            unexpectedly_forwarded_gas,
            is_synchronized: is_synced,
            message,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;

    #[test]
    fn test_topology_auto_discovery() {
        let mut project = Project {
            id: Uuid::new_v4(),
            name: "Test Projekt".to_string(),
            ga_scheme: GaScheme::TradeRoomFunction,
            buildings: vec![],
            floors: vec![],
            rooms: vec![],
            devices: vec![
                KnxDevice {
                    id: Uuid::new_v4(),
                    individual_address: "1.1.1".to_string(),
                    manufacturer: "MDT".to_string(),
                    model: "AKD".to_string(),
                    name: "Dimmaktor".to_string(),
                    room_id: None,
                    channels: vec![],
                    position: None,
                    order_number: None,
                    application_program: None,
                    mask_version: None,
                    bus_current_ma: None,
                    communication_objects: vec![],
                    parameters: vec![],
                    assign_rules: vec![],
                    visible_ko_numbers: vec![],
                    last_flashed_state: None,
                    security: None,
                    loaded_image: None,
                    checksums: None,
                    ..Default::default()
                },
                KnxDevice {
                    id: Uuid::new_v4(),
                    individual_address: "1.2.1".to_string(),
                    manufacturer: "MDT".to_string(),
                    model: "JAL".to_string(),
                    name: "Jalousieaktor".to_string(),
                    room_id: None,
                    channels: vec![],
                    position: None,
                    order_number: None,
                    application_program: None,
                    mask_version: None,
                    bus_current_ma: None,
                    communication_objects: vec![],
                    parameters: vec![],
                    assign_rules: vec![],
                    visible_ko_numbers: vec![],
                    last_flashed_state: None,
                    security: None,
                    loaded_image: None,
                    checksums: None,
                    ..Default::default()
                },
            ],
            blocks: vec![],
            connections: vec![],
            group_addresses: vec![],
            topology: None,
            ..Default::default()
        };

        TopologyManager::ensure_topology(&mut project);

        let topo = project.topology.as_ref().unwrap();
        assert_eq!(topo.areas.len(), 1);
        let area1 = &topo.areas[0];
        assert_eq!(area1.area_number, 1);
        assert_eq!(area1.lines.len(), 2);
        assert_eq!(area1.lines[0].address, "1.1");
        assert_eq!(area1.lines[1].address, "1.2");
    }

    #[test]
    fn test_calculate_filter_table_routing() {
        let ga_id_shared = Uuid::new_v4();
        let ga_id_local = Uuid::new_v4();

        let mut project = Project {
            id: Uuid::new_v4(),
            name: "Test Projekt".to_string(),
            ga_scheme: GaScheme::TradeRoomFunction,
            buildings: vec![],
            floors: vec![],
            rooms: vec![],
            devices: vec![
                // Device on Line 1.1 with shared GA and local GA
                KnxDevice {
                    id: Uuid::new_v4(),
                    individual_address: "1.1.5".to_string(),
                    manufacturer: "MDT".to_string(),
                    model: "Taster".to_string(),
                    name: "Taster WZ".to_string(),
                    room_id: None,
                    channels: vec![],
                    position: None,
                    order_number: None,
                    application_program: None,
                    mask_version: None,
                    bus_current_ma: None,
                    communication_objects: vec![
                        CommunicationObject {
                            id: "ko-1".to_string(),
                            number: 1,
                            name: "Taste 1".to_string(),
                            object_text: "".to_string(),
                            object_text_en: None,
                            function_text: "Schalten".to_string(),
                            function_text_en: None,
                            dpt: "1.001".to_string(),
                            object_size: "1 Bit".to_string(),
                            flags: ComObjectFlags { communication: true, read: false, write: false, transmit: true, update: false },
                            group_address_ids: vec![ga_id_shared],
                            group_addresses: vec!["1/1/10".to_string()],
                            depends_on: None,
                            dynamic_variants: vec![],
                        },
                        CommunicationObject {
                            id: "ko-2".to_string(),
                            number: 2,
                            name: "Taste 2".to_string(),
                            object_text: "".to_string(),
                            object_text_en: None,
                            function_text: "Schalten".to_string(),
                            function_text_en: None,
                            dpt: "1.001".to_string(),
                            object_size: "1 Bit".to_string(),
                            flags: ComObjectFlags { communication: true, read: false, write: false, transmit: true, update: false },
                            group_address_ids: vec![ga_id_local],
                            group_addresses: vec!["1/1/20".to_string()],
                            depends_on: None,
                            dynamic_variants: vec![],
                        },
                    ],
                    parameters: vec![],
                    assign_rules: vec![],
                    visible_ko_numbers: vec![],
                    last_flashed_state: None,
                    security: None,
                    loaded_image: None,
                    checksums: None,
                    ..Default::default()
                },
                // Local Aktor on Line 1.1 listening to local GA
                KnxDevice {
                    id: Uuid::new_v4(),
                    individual_address: "1.1.10".to_string(),
                    manufacturer: "MDT".to_string(),
                    model: "Aktor".to_string(),
                    name: "Schaltaktor WZ".to_string(),
                    room_id: None,
                    channels: vec![],
                    position: None,
                    order_number: None,
                    application_program: None,
                    mask_version: None,
                    bus_current_ma: None,
                    communication_objects: vec![
                        CommunicationObject {
                            id: "ko-1".to_string(),
                            number: 1,
                            name: "Kanal A".to_string(),
                            object_text: "".to_string(),
                            object_text_en: None,
                            function_text: "Schalten".to_string(),
                            function_text_en: None,
                            dpt: "1.001".to_string(),
                            object_size: "1 Bit".to_string(),
                            flags: ComObjectFlags { communication: true, read: false, write: true, transmit: false, update: false },
                            group_address_ids: vec![ga_id_local],
                            group_addresses: vec!["1/1/20".to_string()],
                            depends_on: None,
                            dynamic_variants: vec![],
                        },
                    ],
                    parameters: vec![],
                    assign_rules: vec![],
                    visible_ko_numbers: vec![],
                    last_flashed_state: None,
                    security: None,
                    loaded_image: None,
                    checksums: None,
                    ..Default::default()
                },
                // External Aktor on Line 1.2 listening to shared GA
                KnxDevice {
                    id: Uuid::new_v4(),
                    individual_address: "1.2.1".to_string(),
                    manufacturer: "MDT".to_string(),
                    model: "Aktor".to_string(),
                    name: "Schaltaktor Flur".to_string(),
                    room_id: None,
                    channels: vec![],
                    position: None,
                    order_number: None,
                    application_program: None,
                    mask_version: None,
                    bus_current_ma: None,
                    communication_objects: vec![
                        CommunicationObject {
                            id: "ko-1".to_string(),
                            number: 1,
                            name: "Kanal A".to_string(),
                            object_text: "".to_string(),
                            object_text_en: None,
                            function_text: "Schalten".to_string(),
                            function_text_en: None,
                            dpt: "1.001".to_string(),
                            object_size: "1 Bit".to_string(),
                            flags: ComObjectFlags { communication: true, read: false, write: true, transmit: false, update: false },
                            group_address_ids: vec![ga_id_shared],
                            group_addresses: vec!["1/1/10".to_string()],
                            depends_on: None,
                            dynamic_variants: vec![],
                        },
                    ],
                    parameters: vec![],
                    assign_rules: vec![],
                    visible_ko_numbers: vec![],
                    last_flashed_state: None,
                    security: None,
                    loaded_image: None,
                    checksums: None,
                    ..Default::default()
                },
            ],
            blocks: vec![],
            connections: vec![],
            group_addresses: vec![
                GroupAddress {
                    id: ga_id_shared,
                    address: "1/1/10".to_string(),
                    main: 1,
                    middle: 1,
                    sub: 10,
                    name: "Licht Zentral Flur".to_string(),
                    dpt: "1.001".to_string(),
                    description: "".to_string(),
                    origin_block_id: None,
                    origin_pin_name: None,
                    is_custom: false,
                    ..Default::default()
                },
                GroupAddress {
                    id: ga_id_local,
                    address: "1/1/20".to_string(),
                    main: 1,
                    middle: 1,
                    sub: 20,
                    name: "Licht WZ Lokal".to_string(),
                    dpt: "1.001".to_string(),
                    description: "".to_string(),
                    origin_block_id: None,
                    origin_pin_name: None,
                    is_custom: false,
                    ..Default::default()
                },
            ],
            topology: None,
            ..Default::default()
        };

        TopologyManager::ensure_topology(&mut project);
        let line_1_1_id = project.topology.as_ref().unwrap().areas[0].lines[0].id;

        let summary = TopologyManager::calculate_filter_table(&project, line_1_1_id).unwrap();
        assert_eq!(summary.forwarded_count, 1);
        assert_eq!(summary.filtered_count, 1);

        let shared_entry = summary.entries.iter().find(|e| e.ga_address == "1/1/10").unwrap();
        assert_eq!(shared_entry.action, FilterAction::Forward);

        let local_entry = summary.entries.iter().find(|e| e.ga_address == "1/1/20").unwrap();
        assert_eq!(local_entry.action, FilterAction::Block);

        // Verify hex bitmap is 8192 bytes = 16384 hex chars
        assert_eq!(summary.raw_bitmap_hex.len(), 16384);
    }

    #[test]
    fn test_diagnose_topology_health_and_bandwidth() {
        let mut project = Project::default();
        project.devices.push(KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.1".to_string(),
            name: "Schaltaktor".to_string(),
            ..Default::default()
        });
        project.devices.push(KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.0".to_string(),
            name: "Linienkoppler".to_string(),
            ..Default::default()
        });

        TopologyManager::ensure_topology(&mut project);
        let report = TopologyManager::diagnose_topology(&project);

        assert!(report.health_score > 70);
        assert_eq!(report.total_couplers, 1);
        assert_eq!(report.lines.len(), 1);
        assert_eq!(report.lines[0].line_address, "1.1");
        assert_eq!(report.lines[0].device_count, 2);
    }

    #[test]
    fn test_compare_filter_bitmaps() {
        let project = Project::default();
        let line = TopologyLine {
            id: Uuid::new_v4(),
            area_id: Uuid::new_v4(),
            line_number: 1,
            address: "1.1".to_string(),
            name: "Linie 1.1".to_string(),
            medium: KnxMediumType::Tp,
            coupler_device_id: None,
            coupler_filter_mode: LineCouplerFilterMode::Filter,
            manual_forward_gas: vec![],
            description: "".to_string(),
        };

        // 8192-byte bitmap with 1 bit set at GA 0/1/1 (raw GA = (0<<11) | (1<<8) | 1 = 257)
        // byte 257/8 = 32, bit 257%8 = 1
        let mut expected = vec![0u8; 8192];
        expected[32] |= 1 << 1;

        // Actual has bit at byte 32 cleared (unexpectedly blocked)
        let actual = vec![0u8; 8192];

        let audit = TopologyManager::compare_filter_bitmaps(&project, &line, &actual, &expected);
        assert!(!audit.is_synchronized);
        assert_eq!(audit.unexpectedly_blocked_gas.len(), 1);
        assert_eq!(audit.unexpectedly_blocked_gas[0].ga_address, "0/1/1");
        assert_eq!(audit.discrepancy_count, 1);
    }

    #[test]
    fn test_calculate_filter_table_forwards_unfiltered_ga() {
        let line_id = Uuid::new_v4();
        let area_id = Uuid::new_v4();
        let ga_unfiltered_id = Uuid::new_v4();

        let project = Project {
            topology: Some(ProjectTopology {
                areas: vec![TopologyArea {
                    id: area_id,
                    area_number: 1,
                    address: "1".to_string(),
                    name: "Bereich 1".to_string(),
                    medium: KnxMediumType::Tp,
                    lines: vec![TopologyLine {
                        id: line_id,
                        area_id,
                        line_number: 1,
                        address: "1.1".to_string(),
                        name: "Linie 1.1".to_string(),
                        medium: KnxMediumType::Tp,
                        coupler_device_id: None,
                        coupler_filter_mode: LineCouplerFilterMode::Filter,
                        manual_forward_gas: vec![],
                        description: "".to_string(),
                    }],
                }],
            }),
            group_addresses: vec![GroupAddress {
                id: ga_unfiltered_id,
                address: "1/2/3".to_string(),
                main: 1,
                middle: 2,
                sub: 3,
                name: "Ungefilterte GA".to_string(),
                dpt: "1.001".to_string(),
                unfiltered: true,
                ..Default::default()
            }],
            ..Default::default()
        };

        let summary = TopologyManager::calculate_filter_table(&project, line_id).unwrap();
        assert_eq!(summary.forwarded_count, 1);
        assert_eq!(summary.entries[0].action, FilterAction::Forward);
        // 1/2/3 => (1 << 11) | (2 << 8) | 3 = 2048 + 512 + 3 = 2563
        let raw_ga = (1u16 << 11) | (2u16 << 8) | 3u16;
        let byte_idx = (raw_ga / 8) as usize;
        let bit_idx = (raw_ga % 8) as usize;
        let hex_bytes = hex::decode(&summary.raw_bitmap_hex).unwrap();
        assert_ne!(hex_bytes[byte_idx] & (1 << bit_idx), 0);
    }
}
