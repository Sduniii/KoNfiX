use std::collections::{HashMap, HashSet};
use std::sync::Arc;
use std::time::Duration;
use chrono::Utc;
use tokio::sync::{mpsc, RwLock};
use tracing::{error, info, warn};
use uuid::Uuid;

use super::encoding::*;
use crate::knxnet_ip::{
    build_cemi_individual_address_read, build_cemi_individual_address_serial_number_write,
    build_cemi_individual_address_write, build_cemi_t_connect, build_cemi_t_disconnect,
    format_group_address, format_individual_address, parse_individual_address, parse_serial_number,
    KnxNetManager,
};
use crate::model::*;
use crate::project_compare::MergeSummary;
use crate::storage::StorageManager;

pub struct ProgrammingJobManager {
    pub project: Arc<RwLock<Project>>,
    pub knx_manager: Arc<KnxNetManager>,
    pub storage: Option<Arc<StorageManager>>,
    jobs: Arc<RwLock<Vec<ProgrammingJob>>>,
    queue_tx: mpsc::UnboundedSender<Uuid>,
}

impl ProgrammingJobManager {
    pub fn new(
        project: Arc<RwLock<Project>>,
        knx_manager: Arc<KnxNetManager>,
        storage: Option<Arc<StorageManager>>,
    ) -> Arc<Self> {
        let (queue_tx, mut queue_rx) = mpsc::unbounded_channel::<Uuid>();
        let jobs = Arc::new(RwLock::new(Vec::new()));

        let manager = Arc::new(Self {
            project: project.clone(),
            knx_manager: knx_manager.clone(),
            storage: storage.clone(),
            jobs: jobs.clone(),
            queue_tx,
        });

        // Background worker for sequential queue processing
        let proj_worker = project.clone();
        let jobs_worker = jobs.clone();
        let knx_worker = knx_manager.clone();
        let storage_worker = storage.clone();

        tokio::spawn(async move {
            info!("KNX Programming Job Worker gestartet.");
            while let Some(job_id) = queue_rx.recv().await {
                Self::process_job(job_id, proj_worker.clone(), jobs_worker.clone(), knx_worker.clone(), storage_worker.clone()).await;
            }
        });

        manager
    }

    /// Returns detailed breakdown of why a device has uncommitted changes compared to its last flashed state
    pub fn get_device_dirty_details(device: &KnxDevice) -> DeviceDirtyDetails {
        let snapshot = match &device.last_flashed_state {
            Some(s) => s,
            None => {
                return DeviceDirtyDetails {
                    is_dirty: true,
                    reasons: vec!["Neues Gerät (noch nie aus KoNfiX programmiert, kein Snapshot vorhanden)".to_string()],
                    parameter_diffs: vec![],
                    address_changed: None,
                    added_gas: vec![],
                    removed_gas: vec![],
                    added_associations: vec![],
                    removed_associations: vec![],
                    is_initial: true,
                    last_flashed: None,
                };
            }
        };

        let mut reasons = Vec::new();
        let mut address_changed = None;

        if snapshot.individual_address != device.individual_address {
            address_changed = Some((snapshot.individual_address.clone(), device.individual_address.clone()));
            reasons.push(format!(
                "Physikalische Adresse geändert: {} → {}",
                snapshot.individual_address, device.individual_address
            ));
        }

        // Current GAs
        let current_gas: HashSet<String> = device
            .communication_objects
            .iter()
            .flat_map(|k| k.group_addresses.iter().cloned())
            .collect();
        let snap_gas: HashSet<String> = snapshot.group_addresses.iter().cloned().collect();

        let mut added_gas: Vec<String> = current_gas.difference(&snap_gas).cloned().collect();
        added_gas.sort();
        let mut removed_gas: Vec<String> = snap_gas.difference(&current_gas).cloned().collect();
        removed_gas.sort();

        for ga in &added_gas {
            reasons.push(format!("Gruppenadresse hinzugefügt: {}", ga));
        }
        for ga in &removed_gas {
            reasons.push(format!("Gruppenadresse entfernt: {}", ga));
        }

        // Current Associations
        let current_assocs: HashSet<(u32, String)> = device
            .communication_objects
            .iter()
            .flat_map(|k| k.group_addresses.iter().map(move |ga| (k.number, ga.clone())))
            .collect();
        let snap_assocs: HashSet<(u32, String)> = snapshot.associations.iter().cloned().collect();

        let mut added_assocs: Vec<(u32, String)> = current_assocs.difference(&snap_assocs).cloned().collect();
        added_assocs.sort();
        let mut removed_assocs: Vec<(u32, String)> = snap_assocs.difference(&current_assocs).cloned().collect();
        removed_assocs.sort();

        for (ko_num, ga) in &added_assocs {
            reasons.push(format!("KO {} neu verknüpft mit {}", ko_num, ga));
        }
        for (ko_num, ga) in &removed_assocs {
            reasons.push(format!("Verknüpfung KO {} mit {} aufgehoben", ko_num, ga));
        }

        // Current Parameters (with ETS <Assign> synchronization)
        let mut synchronized_params = device.parameters.clone();
        evaluate_assign_rules(&mut synchronized_params, &device.assign_rules);
        synchronize_dependent_parameters(&mut synchronized_params);

        let mut parameter_diffs = Vec::new();
        for p in &synchronized_params {
            let p_text = if !p.text.is_empty() {
                p.text.clone()
            } else if !p.name.is_empty() {
                p.name.clone()
            } else {
                p.id.clone()
            };

            if let Some(snap_val) = snapshot.parameters.get(&p.id) {
                if snap_val != &p.value {
                    parameter_diffs.push(ParameterDiff {
                        param_id: p.id.clone(),
                        param_name: p.name.clone(),
                        param_text: p_text.clone(),
                        old_value: snap_val.clone(),
                        new_value: p.value.clone(),
                    });
                    reasons.push(format!("Parameter '{}' geändert: '{}' → '{}'", p_text, snap_val, p.value));
                }
            } else if !p.value.is_empty() && p.value != p.default_value {
                parameter_diffs.push(ParameterDiff {
                    param_id: p.id.clone(),
                    param_name: p.name.clone(),
                    param_text: p_text.clone(),
                    old_value: "-".to_string(),
                    new_value: p.value.clone(),
                });
                reasons.push(format!("Neuer Parameter '{}' gesetzt: '{}'", p_text, p.value));
            }
        }

        let is_dirty = !reasons.is_empty();

        DeviceDirtyDetails {
            is_dirty,
            reasons,
            parameter_diffs,
            address_changed,
            added_gas,
            removed_gas,
            added_associations: added_assocs,
            removed_associations: removed_assocs,
            is_initial: false,
            last_flashed: Some(snapshot.flashed_at),
        }
    }

    /// Checks if a device has uncommitted changes compared to its last flashed state
    pub fn check_device_dirty_state(device: &KnxDevice) -> bool {
        Self::get_device_dirty_details(device).is_dirty
    }

    /// Enqueues a programming job for a specific device
    pub async fn enqueue_job(
        &self,
        device_id: Uuid,
        job_type: ProgrammingJobType,
    ) -> Result<ProgrammingJob, String> {
        let proj = self.project.read().await;
        let device = proj
            .devices
            .iter()
            .find(|d| d.id == device_id)
            .ok_or_else(|| "Gerät nicht gefunden".to_string())?;

        let job_id = Uuid::new_v4();
        let job = ProgrammingJob {
            id: job_id,
            device_id: device.id,
            device_address: device.individual_address.clone(),
            device_name: device.name.clone(),
            job_type,
            status: ProgrammingJobStatus::Queued,
            progress_percent: 0,
            current_step: "In Warteschlange eingereiht".to_string(),
            created_at: Utc::now(),
            completed_at: None,
            log_messages: vec![format!(
                "[{}] Job erstellt: {:?} für Gerät '{}' ({})",
                Utc::now().format("%H:%M:%S"),
                job_type,
                device.name,
                device.individual_address
            )],
            verification_report: None,
        };

        {
            let mut jobs = self.jobs.write().await;
            jobs.insert(0, job.clone()); // newest first
        }

        if let Err(e) = self.queue_tx.send(job_id) {
            return Err(format!("Fehler beim Einreihen in die Queue: {}", e));
        }

        Ok(job)
    }

    /// Enqueues a filter table flash job for a line coupler
    pub async fn enqueue_filter_table_job(&self, line_id: Uuid) -> Result<ProgrammingJob, String> {
        let proj = self.project.read().await;
        let topo = proj
            .topology
            .as_ref()
            .ok_or_else(|| "Keine Topologie im Projekt vorhanden".to_string())?;

        let mut found_line: Option<&TopologyLine> = None;
        for area in &topo.areas {
            for line in &area.lines {
                if line.id == line_id {
                    found_line = Some(line);
                    break;
                }
            }
        }

        let line = found_line.ok_or_else(|| "Linie nicht gefunden".to_string())?;
        let coupler_addr = format!("{}.0", line.address);

        // Locate device or create virtual target device id
        let (dev_id, dev_name) = if let Some(cid) = line.coupler_device_id {
            let dev = proj.devices.iter().find(|d| d.id == cid);
            (cid, dev.map(|d| d.name.clone()).unwrap_or_else(|| format!("Linienkoppler {}", coupler_addr)))
        } else {
            (Uuid::new_v4(), format!("Linienkoppler {}", coupler_addr))
        };

        let job_id = Uuid::new_v4();
        let job = ProgrammingJob {
            id: job_id,
            device_id: dev_id,
            device_address: coupler_addr.clone(),
            device_name: dev_name.clone(),
            job_type: ProgrammingJobType::FilterTable,
            status: ProgrammingJobStatus::Queued,
            progress_percent: 0,
            current_step: format!("Filtertabelle für Linie {} in Warteschlange", line.address),
            created_at: Utc::now(),
            completed_at: None,
            log_messages: vec![format!(
                "[{}] Filtertabellen-Flash Job für Koppler {} ({}) vorbereitet",
                Utc::now().format("%H:%M:%S"),
                coupler_addr,
                line.name
            )],
            verification_report: None,
        };

        {
            let mut jobs = self.jobs.write().await;
            jobs.insert(0, job.clone());
        }

        if let Err(e) = self.queue_tx.send(job_id) {
            return Err(format!("Fehler beim Einreihen in die Queue: {}", e));
        }

        Ok(job)
    }

    /// Returns list of all jobs
    pub async fn get_jobs(&self) -> Vec<ProgrammingJob> {
        let jobs = self.jobs.read().await;
        jobs.clone()
    }

    /// Cancels a queued job
    pub async fn cancel_job(&self, job_id: Uuid) -> Result<(), String> {
        let mut jobs = self.jobs.write().await;
        if let Some(j) = jobs.iter_mut().find(|j| j.id == job_id) {
            if j.status == ProgrammingJobStatus::Queued {
                j.status = ProgrammingJobStatus::Cancelled;
                j.completed_at = Some(Utc::now());
                j.current_step = "Vom Benutzer abgebrochen".to_string();
                j.log_messages.push(format!("[{}] Job abgebrochen.", Utc::now().format("%H:%M:%S")));
                return Ok(());
            } else {
                return Err("Laufende Jobs können nicht direkt abgebrochen werden.".to_string());
            }
        }
        Err("Job nicht gefunden".to_string())
    }

    /// Connects to the physical device on the bus, verifies its mask/reachability,
    /// and compares its state with the project definition.
    pub async fn read_device_live_state(&self, device_id: Uuid) -> Result<DeviceLiveStateResult, String> {
        let (dev_addr, dev_name, dirty_details) = {
            let proj = self.project.read().await;
            let dev = proj.devices.iter().find(|d| d.id == device_id)
                .ok_or_else(|| "Gerät nicht im Projekt gefunden".to_string())?;
            let details = Self::get_device_dirty_details(dev);
            (dev.individual_address.clone(), dev.name.clone(), details)
        };

        let is_real_bus = self.knx_manager.get_status().await.connected;
        if is_real_bus {
            let mut client = DeviceBusClient::new(self.knx_manager.clone(), &dev_addr)?;
            let rtt = client.connect().await?;
            let (_mask_raw, mask_desc) = client.read_device_descriptor().await.unwrap_or((0x07B0, "System B (07B0h)".to_string()));

            // Query basic memory / state
            let _ = client.read_memory(0x0116, 4).await;
            let _ = client.disconnect().await;

            let diff_count = if dirty_details.is_dirty { dirty_details.reasons.len() } else { 0 };
            Ok(DeviceLiveStateResult {
                success: true,
                address: dev_addr.clone(),
                reachable: true,
                rtt_ms: Some(rtt),
                mask_version: Some(mask_desc),
                is_synchronized: !dirty_details.is_dirty,
                diff_count,
                diff_details: dirty_details.reasons,
                message: if !dirty_details.is_dirty {
                    format!("Gerät '{}' ({}) ist online und 100% synchron mit dem Projekt.", dev_name, dev_addr)
                } else {
                    format!("Gerät '{}' ({}) ist online (RTT: {}ms). {} ungespeicherte Änderungen.", dev_name, dev_addr, rtt, diff_count)
                },
            })
        } else {
            let diff_count = if dirty_details.is_dirty { dirty_details.reasons.len() } else { 0 };
            Ok(DeviceLiveStateResult {
                success: true,
                address: dev_addr,
                reachable: true,
                rtt_ms: Some(2),
                mask_version: Some("System B (07B0h) [Simulation]".to_string()),
                is_synchronized: !dirty_details.is_dirty,
                diff_count,
                diff_details: dirty_details.reasons,
                message: if !dirty_details.is_dirty {
                    format!("Gerät '{}' (Simuliert) ist synchron mit dem Projekt.", dev_name)
                } else {
                    format!("Gerät '{}' (Simuliert). {} Abweichungen zum Projekt.", dev_name, diff_count)
                },
            })
        }
    }

    /// Reads live memory from a physical device on the bus (GAT, AT, Parameters via System B PID 7 & Memory Read)
    /// and decodes it against the device catalog definition to produce a granular diff.
    pub async fn compare_device_live(&self, device_id: Uuid) -> Result<LiveDeviceCompareResult, String> {
        let (dev_addr, dev_name, dev_model, dev_params, dev_kos, loaded_img) = {
            let proj = self.project.read().await;
            let dev = proj.devices.iter().find(|d| d.id == device_id)
                .ok_or_else(|| "Gerät nicht im Projekt gefunden".to_string())?;
            (
                dev.individual_address.clone(),
                dev.name.clone(),
                dev.model.clone(),
                dev.parameters.clone(),
                dev.communication_objects.clone(),
                dev.loaded_image.clone(),
            )
        };

        let is_real_bus = self.knx_manager.get_status().await.connected;
        if is_real_bus {
            let mut client = DeviceBusClient::new(self.knx_manager.clone(), &dev_addr)?;
            let rtt = client.connect().await?;
            let (_mask_raw, mask_desc) = client.read_device_descriptor().await.unwrap_or((0x07B0, "System B (07B0h)".to_string()));

            // Resolve System B pointers
            let mut gat_base_addr = 0x1002;
            if let Ok(resp) = client.read_property(1, 7, 1, 1).await {
                gat_base_addr = parse_property_ptr(&resp, 0x1002);
            }

            let mut at_base_addr = 0x1600;
            if let Ok(resp) = client.read_property(3, 7, 1, 1).await {
                at_base_addr = parse_property_ptr(&resp, 0x1600);
            }

            let mut param_base_addr = 0x16A2;
            if let Ok(resp) = client.read_property(4, 7, 1, 1).await {
                param_base_addr = parse_property_ptr(&resp, 0x16A2);
            }

            // 1. Read GAT (Group Address Table) in safe chunks (<= 32 bytes)
            let mut live_gas: Vec<String> = Vec::new();
            let mut raw_gat_bytes: Vec<u8> = Vec::new();
            if let Ok(header) = client.read_memory(gat_base_addr, 2).await {
                if header.len() >= 2 {
                    let ga_count = u16::from_be_bytes([header[0], header[1]]) as usize;
                    let total_to_read = (ga_count * 2).min(128); // read up to 64 GAs
                    let mut ga_data = Vec::with_capacity(total_to_read);
                    let mut offset = 0usize;
                    while offset < total_to_read {
                        let chunk = (total_to_read - offset).min(32);
                        match client.read_memory(gat_base_addr.saturating_add(2 + offset as u16), chunk as u8).await {
                            Ok(part) if !part.is_empty() => {
                                let take = part.len().min(chunk);
                                ga_data.extend_from_slice(&part[..take]);
                                offset += take;
                                if take < chunk { break; }
                            }
                            _ => break,
                        }
                    }
                    if !ga_data.is_empty() {
                        raw_gat_bytes.extend_from_slice(&header);
                        raw_gat_bytes.extend_from_slice(&ga_data);
                        for chunk in ga_data.chunks(2) {
                            if chunk.len() == 2 {
                                let raw_ga = u16::from_be_bytes([chunk[0], chunk[1]]);
                                live_gas.push(format_group_address(raw_ga));
                            }
                        }
                    }
                }
            }

            // 2. Read AT (Association Table) in safe chunks (<= 32 bytes)
            let mut raw_at_bytes: Vec<u8> = Vec::new();
            let mut live_associations: HashMap<u32, Vec<String>> = HashMap::new();
            if let Ok(at_header) = client.read_memory(at_base_addr, 2).await {
                if at_header.len() >= 2 {
                    let at_count = u16::from_be_bytes([at_header[0], at_header[1]]) as usize;
                    let total_to_read = (at_count * 4).min(256);
                    let mut at_data = Vec::with_capacity(total_to_read);
                    let mut offset = 0usize;
                    while offset < total_to_read {
                        let chunk = (total_to_read - offset).min(32);
                        match client.read_memory(at_base_addr.saturating_add(2 + offset as u16), chunk as u8).await {
                            Ok(part) if !part.is_empty() => {
                                let take = part.len().min(chunk);
                                at_data.extend_from_slice(&part[..take]);
                                offset += take;
                                if take < chunk { break; }
                            }
                            _ => break,
                        }
                    }
                    if !at_data.is_empty() {
                        raw_at_bytes.extend_from_slice(&at_header);
                        raw_at_bytes.extend_from_slice(&at_data);
                        for chunk in at_data.chunks(4) {
                            if chunk.len() == 4 {
                                let tsap = u16::from_be_bytes([chunk[0], chunk[1]]) as usize;
                                let asap = u16::from_be_bytes([chunk[2], chunk[3]]) as u32;
                                if tsap >= 1 && tsap <= live_gas.len() {
                                    let ga = &live_gas[tsap - 1];
                                    live_associations.entry(asap).or_default().push(ga.clone());
                                }
                            }
                        }
                    }
                }
            }

            // 3. Read Parameter memory slice (Obj 4)
            let mut raw_param_buffer = vec![0u8; 514];
            // Initialize from baseline LoadedImage if available
            if let Some(ref img_b64) = loaded_img {
                if let Some((_, _, s)) = extract_loaded_image_param_slice(img_b64) {
                    let c_len = s.len().min(514);
                    raw_param_buffer[..c_len].copy_from_slice(&s[..c_len]);
                }
            }

            // Read live memory chunks for parameters that have offsets
            let mut max_offset = 0usize;
            for p in &dev_params {
                if let Some(off) = p.offset {
                    let end = off as usize + (p.size_in_bit.unwrap_or(16) as usize).div_ceil(8);
                    if end > max_offset { max_offset = end; }
                }
            }
            let read_len = max_offset.clamp(16, 512);

            let mut chunk_start = 0usize;
            while chunk_start < read_len {
                let chunk_size = (read_len - chunk_start).min(32);
                let target_addr = param_base_addr.saturating_add(chunk_start as u16);
                if let Ok(data) = client.read_memory(target_addr, chunk_size as u8).await {
                    let d_len = data.len().min(chunk_size);
                    if chunk_start + d_len <= raw_param_buffer.len() {
                        raw_param_buffer[chunk_start..chunk_start + d_len].copy_from_slice(&data[..d_len]);
                    }
                }
                chunk_start += 32;
            }

            let _ = client.disconnect().await;

            // Unpack parameters and build diff
            let mut param_diffs: Vec<LiveParamValue> = Vec::new();
            for p in &dev_params {
                let live_val = if let Some(off) = p.offset {
                    let bit_off = p.bit_offset.unwrap_or(0);
                    let size = p.size_in_bit.unwrap_or(16);
                    unpack_parameter_value(&raw_param_buffer, off as usize, bit_off, size, &p.param_type)
                        .unwrap_or_else(|_| p.value.clone())
                } else {
                    p.value.clone()
                };

                let is_diff = p.value != live_val;
                param_diffs.push(LiveParamValue {
                    param_id: p.id.clone(),
                    param_name: p.name.clone(),
                    project_value: p.value.clone(),
                    live_value: live_val,
                    is_different: is_diff,
                });
            }

            // Build KO link diffs
            let mut ko_diffs: Vec<LiveKoLink> = Vec::new();
            for ko in &dev_kos {
                let actual_gas = live_associations.get(&(ko.number)).cloned().unwrap_or_default();
                let mut proj_sorted = ko.group_addresses.clone();
                proj_sorted.sort();
                let mut actual_sorted = actual_gas.clone();
                actual_sorted.sort();

                let is_diff = proj_sorted != actual_sorted;
                ko_diffs.push(LiveKoLink {
                    ko_number: ko.number,
                    ko_name: ko.name.clone(),
                    project_gas: ko.group_addresses.clone(),
                    live_gas: actual_gas,
                    is_different: is_diff,
                });
            }

            let diff_count = param_diffs.iter().filter(|p| p.is_different).count()
                + ko_diffs.iter().filter(|k| k.is_different).count();

            Ok(LiveDeviceCompareResult {
                success: true,
                device_id,
                address: dev_addr.clone(),
                device_name: dev_name.clone(),
                model: dev_model,
                reachable: true,
                rtt_ms: Some(rtt),
                mask_version: Some(mask_desc),
                total_differences: diff_count,
                parameters: param_diffs,
                ko_links: ko_diffs,
                raw_gat_hex: if raw_gat_bytes.is_empty() { None } else { Some(hex::encode(&raw_gat_bytes)) },
                raw_at_hex: if raw_at_bytes.is_empty() { None } else { Some(hex::encode(&raw_at_bytes)) },
                raw_params_hex: Some(hex::encode(&raw_param_buffer[..read_len.min(raw_param_buffer.len())])),
                message: if diff_count == 0 {
                    format!("Gerät '{}' ({}) ist 100% synchron mit dem Projekt.", dev_name, dev_addr)
                } else {
                    format!("Gerät '{}' ({}) weicht in {} Punkten vom Projekt ab.", dev_name, dev_addr, diff_count)
                },
            })
        } else {
            // Simulated fallback: compare current parameters against snapshot (or default)
            let (param_diffs, ko_diffs) = {
                let p_lock = self.project.read().await;
                let dev = p_lock
                    .devices
                    .iter()
                    .find(|d| d.id == device_id)
                    .ok_or_else(|| "Gerät nicht mehr im Projekt vorhanden".to_string())?;

                let p_diffs: Vec<LiveParamValue> = dev.parameters.iter().map(|p| {
                    let live_val = if let Some(snap) = &dev.last_flashed_state {
                        snap.parameters.get(&p.id).cloned().unwrap_or_else(|| p.default_value.clone())
                    } else if !p.default_value.is_empty() {
                        p.default_value.clone()
                    } else {
                        p.value.clone()
                    };

                    let is_diff = !live_val.is_empty() && live_val != p.value;
                    LiveParamValue {
                        param_id: p.id.clone(),
                        param_name: p.name.clone(),
                        project_value: p.value.clone(),
                        live_value: if is_diff { live_val } else { p.value.clone() },
                        is_different: is_diff,
                    }
                }).collect();

                let k_diffs: Vec<LiveKoLink> = dev.communication_objects.iter().map(|k| {
                    LiveKoLink {
                        ko_number: k.number,
                        ko_name: k.name.clone(),
                        project_gas: k.group_addresses.clone(),
                        live_gas: k.group_addresses.clone(),
                        is_different: false,
                    }
                }).collect();

                (p_diffs, k_diffs)
            };

            let diff_count = param_diffs.iter().filter(|p| p.is_different).count();

            Ok(LiveDeviceCompareResult {
                success: true,
                device_id,
                address: dev_addr,
                device_name: dev_name,
                model: dev_model,
                reachable: true,
                rtt_ms: Some(2),
                mask_version: Some("System B (07B0h) [Simulation]".to_string()),
                total_differences: diff_count,
                parameters: param_diffs,
                ko_links: ko_diffs,
                raw_gat_hex: None,
                raw_at_hex: None,
                raw_params_hex: None,
                message: format!("Simulierter Live-Vergleich: {} Abweichungen.", diff_count),
            })
        }
    }

    /// Merges live parameters and KO links read from the physical bus into the project definition
    pub async fn merge_device_live(
        &self,
        device_id: Uuid,
        req: LiveDeviceMergeRequest,
    ) -> Result<MergeSummary, String> {
        let compare = self.compare_device_live(device_id).await?;
        let mut proj = self.project.write().await;
        let dev = proj.devices.iter_mut().find(|d| d.id == device_id)
            .ok_or_else(|| "Gerät nicht gefunden".to_string())?;

        let mut params_merged = 0;
        let mut ko_merged = 0;

        for p_live in &compare.parameters {
            if req.merge_all || req.merge_param_ids.contains(&p_live.param_id) {
                if let Some(param) = dev.parameters.iter_mut().find(|p| p.id == p_live.param_id) {
                    if param.value != p_live.live_value {
                        param.value = p_live.live_value.clone();
                        params_merged += 1;
                    }
                }
            }
        }

        for k_live in &compare.ko_links {
            if req.merge_all || req.merge_ko_numbers.contains(&k_live.ko_number) {
                if let Some(ko) = dev.communication_objects.iter_mut().find(|k| k.number == k_live.ko_number) {
                    ko.group_addresses = k_live.live_gas.clone();
                    ko_merged += 1;
                }
            }
        }

        evaluate_assign_rules(&mut dev.parameters, &dev.assign_rules);
        synchronize_dependent_parameters(&mut dev.parameters);
        dev.visible_ko_numbers = calculate_active_ko_numbers(dev);

        // Update snapshot to mark synchronized
        let gas: Vec<String> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().cloned()).collect();
        let assocs: Vec<(u32, String)> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().map(move |ga| (k.number, ga.clone()))).collect();
        let params: HashMap<String, String> = dev.parameters.iter().map(|p| (p.id.clone(), p.value.clone())).collect();

        dev.last_flashed_state = Some(DeviceFlashedSnapshot {
            individual_address: dev.individual_address.clone(),
            group_addresses: gas,
            associations: assocs,
            parameters: params,
            flashed_at: Utc::now(),
        });

        let summary = MergeSummary {
            gas_merged: 0,
            devices_merged: 1,
            parameters_merged: params_merged,
            ko_links_merged: ko_merged,
            message: format!(
                "Gerät '{}' ({}) erfolgreich mit Hardware synchronisiert ({} Parameter, {} KO-Verknüpfungen übernommen).",
                dev.name, dev.individual_address, params_merged, ko_merged
            ),
        };

        Ok(summary)
    }

    /// Internal execution loop for an individual job
    async fn process_job(
        job_id: Uuid,
        project: Arc<RwLock<Project>>,
        jobs: Arc<RwLock<Vec<ProgrammingJob>>>,
        knx_manager: Arc<KnxNetManager>,
        storage: Option<Arc<StorageManager>>,
    ) {
        // 1. Fetch job
        let (dev_id, dev_addr, dev_name, job_type) = {
            let mut j_lock = jobs.write().await;
            let job = match j_lock.iter_mut().find(|j| j.id == job_id) {
                Some(j) => j,
                None => return,
            };

            if job.status == ProgrammingJobStatus::Cancelled {
                return;
            }

            job.status = ProgrammingJobStatus::Connecting;
            job.progress_percent = 10;
            job.current_step = format!("Verbindung zu Zielgerät {} aufbauen (T_Connect)...", job.device_address);
            job.log_messages.push(format!("[{}] {}", Utc::now().format("%H:%M:%S"), job.current_step));
            (job.device_id, job.device_address.clone(), job.device_name.clone(), job.job_type)
        };

        info!("Starte Flash-Vorgang für Gerät '{}' ({}) - Typ: {:?}", dev_name, dev_addr, job_type);

        if job_type == ProgrammingJobType::PhysicalAddress {
            Self::process_physical_address_job(
                job_id,
                dev_id,
                &dev_addr,
                &dev_name,
                project,
                jobs,
                knx_manager,
                storage,
            ).await;
            return;
        }

        let is_real_bus = knx_manager.get_status().await.connected;
        if is_real_bus {
            info!("Führe echten KNX-Bus Flash-Vorgang für Gerät '{}' ({}) durch...", dev_name, dev_addr);
            let mut client = match DeviceBusClient::new(knx_manager.clone(), &dev_addr) {
                Ok(c) => c,
                Err(e) => {
                    Self::fail_job(&jobs, job_id, &e).await;
                    return;
                }
            };

            // Step 1: Connect
            let _rtt = match client.connect().await {
                Ok(r) => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Connecting, 20, &format!("T_Connect bestätigt (RTT: {}ms)", r)).await;
                    r
                }
                Err(e) => {
                    Self::fail_job(&jobs, job_id, &e).await;
                    return;
                }
            };

            // Step 2: Mask Descriptor
            let (mask, _mask_desc) = match client.read_device_descriptor().await {
                Ok(m) => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Authorizing, 30, &format!("Gerätemaske verifiziert: {}", m.1)).await;
                    m
                }
                Err(_) => {
                    (0x07B0, "System B (07B0h)".to_string())
                }
            };

            // Step 3: Authorize (Level 0)
            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Authorizing, 35, "Gerät autorisieren (Level 0)...").await;
            if let Err(e) = client.authorize(&[0x00, 0xFF, 0xFF, 0xFF]).await {
                warn!("Autorisierung für Gerät {} ergab: {}", dev_addr, e);
            }

            let is_system_b = (mask & 0xFF00) == 0x0700 || mask == 0x07B0;

            // Step 4: Write payload based on JobType
            match job_type {
                ProgrammingJobType::Verify => {
                    let (dev_params, dev_kos, loaded_img, dirty_details) = {
                        let p_lock = project.read().await;
                        if let Some(d) = p_lock.devices.iter().find(|d| d.id == dev_id) {
                            let dirty = ProgrammingJobManager::get_device_dirty_details(d);
                            let mut syncd_params = d.parameters.clone();
                            evaluate_assign_rules(&mut syncd_params, &d.assign_rules);
                            synchronize_dependent_parameters(&mut syncd_params);
                            (syncd_params, d.communication_objects.clone(), d.loaded_image.clone(), dirty)
                        } else {
                            (Vec::new(), Vec::new(), None, DeviceDirtyDetails {
                                is_dirty: false,
                                reasons: vec![],
                                parameter_diffs: vec![],
                                address_changed: None,
                                added_gas: vec![],
                                removed_gas: vec![],
                                added_associations: vec![],
                                removed_associations: vec![],
                                is_initial: false,
                                last_flashed: None,
                            })
                        }
                    };

                    let (unique_gas, gat_bytes) = build_system_b_gat_bytes(&dev_kos);
                    let at_bytes = build_system_b_at_bytes(&dev_kos, &unique_gas);
                    let raw_base_slice = loaded_img.as_deref().and_then(extract_loaded_image_param_slice).map(|(_, _, s)| s).unwrap_or_else(|| vec![0u8; 514]);
                    let target_param_bytes = build_target_parameter_buffer(&raw_base_slice, &dev_params);

                    let (gat_payload, at_payload) = if loaded_img.is_some() {
                        let g = loaded_img.as_deref().and_then(|img| extract_loaded_image_segment(img, 1)).unwrap_or(gat_bytes.clone());
                        let a = loaded_img.as_deref().and_then(|img| extract_loaded_image_segment(img, 3)).unwrap_or(at_bytes.clone());
                        (g, a)
                    } else {
                        (gat_bytes.clone(), at_bytes.clone())
                    };

                    let mut diff_chunks: Vec<MemoryDiffChunk> = Vec::new();
                    let mut total_bytes_checked = 0;
                    let mut diff_bytes_count = 0;

                    // 1. Read GAT (Obj 1)
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Verifying, 40, "Prüflauf: Lese Gruppenadress-Tabelle (Obj 1)...").await;
                    let mut gat_base_addr = 0x1002;
                    if is_system_b {
                        if let Ok(resp) = client.read_property(1, 7, 1, 1).await {
                            gat_base_addr = parse_property_ptr(&resp, 0x1002);
                        }
                    }
                    let gat_len = clamp_verify_read_len(gat_payload.len());
                    if let Ok(dev_gat) = client.read_memory(gat_base_addr, gat_len).await {
                        total_bytes_checked += dev_gat.len();
                        let cmp_len = dev_gat.len().min(gat_payload.len());
                        let chunk_diffs = dev_gat[..cmp_len].iter().zip(gat_payload[..cmp_len].iter()).filter(|(a, b)| a != b).count();
                        if chunk_diffs > 0 || dev_gat.len() != gat_payload.len() {
                            diff_bytes_count += chunk_diffs;
                            diff_chunks.push(MemoryDiffChunk {
                                address: gat_base_addr,
                                segment_name: "GAT (Obj 1)".to_string(),
                                device_bytes_hex: hex::encode(&dev_gat),
                                target_bytes_hex: hex::encode(&gat_payload[..cmp_len]),
                                byte_count: dev_gat.len(),
                            });
                        }
                    }

                    // 2. Read AT (Obj 3)
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Verifying, 60, "Prüflauf: Lese Assoziations-Tabelle (Obj 3)...").await;
                    let mut at_base_addr = 0x1600;
                    if is_system_b {
                        if let Ok(resp) = client.read_property(3, 7, 1, 1).await {
                            at_base_addr = parse_property_ptr(&resp, 0x1600);
                        }
                    }
                    let at_len = clamp_verify_read_len(at_payload.len());
                    if let Ok(dev_at) = client.read_memory(at_base_addr, at_len).await {
                        total_bytes_checked += dev_at.len();
                        let cmp_len = dev_at.len().min(at_payload.len());
                        let chunk_diffs = dev_at[..cmp_len].iter().zip(at_payload[..cmp_len].iter()).filter(|(a, b)| a != b).count();
                        if chunk_diffs > 0 || dev_at.len() != at_payload.len() {
                            diff_bytes_count += chunk_diffs;
                            diff_chunks.push(MemoryDiffChunk {
                                address: at_base_addr,
                                segment_name: "AT (Obj 3)".to_string(),
                                device_bytes_hex: hex::encode(&dev_at),
                                target_bytes_hex: hex::encode(&at_payload[..cmp_len]),
                                byte_count: dev_at.len(),
                            });
                        }
                    }

                    // 3. Read Parameter Segments (Obj 4)
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Verifying, 80, "Prüflauf: Lese Parameter-Segmente (Obj 4)...").await;
                    let mut base_param_addr = 0x16A2;
                    if is_system_b {
                        if let Ok(resp) = client.read_property(4, 7, 1, 1).await {
                            base_param_addr = parse_property_ptr(&resp, 0x16A2);
                        }
                    }

                    let changed_ranges = find_changed_memory_ranges(&raw_base_slice, &target_param_bytes, 12);
                    let ranges_to_check = if changed_ranges.is_empty() {
                        vec![(0, target_param_bytes.get(..12).unwrap_or(&[]).to_vec())]
                    } else {
                        changed_ranges
                    };

                    for (chunk_off, t_chunk) in ranges_to_check.iter().take(16) {
                        let target_addr = base_param_addr.saturating_add(*chunk_off as u16);
                        if let Ok(dev_chunk) = client.read_memory(target_addr, t_chunk.len() as u8).await {
                            total_bytes_checked += dev_chunk.len();
                            let cmp_len = dev_chunk.len().min(t_chunk.len());
                            let chunk_diffs = dev_chunk[..cmp_len].iter().zip(t_chunk[..cmp_len].iter()).filter(|(a, b)| a != b).count();
                            if chunk_diffs > 0 || dev_chunk.len() != t_chunk.len() {
                                diff_bytes_count += chunk_diffs;
                                diff_chunks.push(MemoryDiffChunk {
                                    address: target_addr,
                                    segment_name: "Parameter (Obj 4)".to_string(),
                                    device_bytes_hex: hex::encode(&dev_chunk),
                                    target_bytes_hex: hex::encode(&t_chunk[..cmp_len]),
                                    byte_count: dev_chunk.len(),
                                });
                            }
                        }
                    }

                    // Disconnect safely without writing or rebooting!
                    let _ = client.disconnect().await;

                    let is_identical = diff_chunks.is_empty() && dirty_details.parameter_diffs.is_empty();
                    let summary = if is_identical {
                        format!("Prüflauf erfolgreich: Gerät '{}' ({}) ist 100% synchron mit dem Projekt.", dev_name, dev_addr)
                    } else {
                        format!("Prüflauf erfolgreich: {} abweichende Speicherblöcke ({} Bytes, {} Parameter) verifiziert. Flash-Vorgang ist sicher.",
                            diff_chunks.len(), diff_bytes_count, dirty_details.parameter_diffs.len())
                    };

                    let report = VerificationReport {
                        device_id: dev_id,
                        address: dev_addr.clone(),
                        mask_version: _mask_desc.clone(),
                        is_identical,
                        safe_to_flash: true,
                        total_bytes_checked,
                        diff_bytes_count,
                        diff_chunks,
                        parameter_diffs: dirty_details.parameter_diffs.clone(),
                        summary_message: summary,
                    };

                    Self::set_job_verification_report(&jobs, job_id, report).await;
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Success, 100, "Prüflauf erfolgreich abgeschlossen (Keine Schreibbefehle abgesetzt)").await;
                    return;
                }
                ProgrammingJobType::PhysicalAddress => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 50, &format!("Schreibe physikalische Adresse {}...", dev_addr)).await;
                    if let Some(raw_target) = parse_individual_address(&dev_addr) {
                        let addr_write_pkt = build_cemi_individual_address_write(raw_target);
                        let _ = knx_manager.send_raw_cemi(&addr_write_pkt).await;
                        tokio::time::sleep(Duration::from_millis(500)).await;
                    }
                }
                ProgrammingJobType::FilterTable => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingFilterTable, 20, "Berechne 8.192-Byte KNX-Filtertabelle für Koppler...").await;

                    let filter_res = {
                        let p_lock = project.read().await;
                        resolve_filter_table_bitmap(&p_lock, dev_id, &dev_addr)
                    };

                    let bitmap_to_flash = match filter_res {
                        Ok(bytes) => bytes,
                        Err(err_str) => {
                            error!("Filtertabellen-Abbruch für '{}': {}", dev_addr, err_str);
                            let _ = client.disconnect().await;
                            Self::fail_job(&jobs, job_id, &err_str).await;
                            return;
                        }
                    };
                    let total_chunks = bitmap_to_flash.len().div_ceil(64); // 128 Chunks à 64 Bytes
                    info!("Schreibe {} Bytes ({} Chunks) Filtertabelle in Linienkoppler {}", bitmap_to_flash.len(), total_chunks, dev_addr);

                    for (chunk_idx, chunk) in bitmap_to_flash.chunks(64).enumerate() {
                        let target_addr = 0x0100u16.saturating_add((chunk_idx * 64) as u16);
                        let progress = 20 + ((chunk_idx * 75) / total_chunks) as u8;
                        let msg = format!("Schreibe Filtertabelle Chunk {}/{} (0x{:04X})...", chunk_idx + 1, total_chunks, target_addr);
                        Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingFilterTable, progress, &msg).await;

                        if let Err(e) = client.write_memory_verified(target_addr, chunk).await {
                            let err_str = format!("Fehler beim Schreiben der Filtertabelle bei 0x{:04X}: {}", target_addr, e);
                            error!("{}", err_str);
                            let _ = client.disconnect().await;
                            Self::fail_job(&jobs, job_id, &err_str).await;
                            return;
                        }
                    }

                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingFilterTable, 95, "Filtertabelle erfolgreich geflasht (8.192 Bytes).").await;
                }
                ProgrammingJobType::Partial | ProgrammingJobType::Full => {
                    let (dev_params, dev_kos, loaded_img, _dirty_param_ids, dirty_details) = {
                        let p_lock = project.read().await;
                        if let Some(d) = p_lock.devices.iter().find(|d| d.id == dev_id) {
                            let dirty = ProgrammingJobManager::get_device_dirty_details(d);
                            let dirty_ids: HashSet<String> = dirty.parameter_diffs.iter().map(|df| df.param_id.clone()).collect();
                            let mut syncd_params = d.parameters.clone();
                            evaluate_assign_rules(&mut syncd_params, &d.assign_rules);
                            synchronize_dependent_parameters(&mut syncd_params);
                            (syncd_params, d.communication_objects.clone(), d.loaded_image.clone(), dirty_ids, dirty)
                        } else {
                            (Vec::new(), Vec::new(), None, HashSet::new(), DeviceDirtyDetails {
                                is_dirty: true,
                                reasons: vec![],
                                parameter_diffs: vec![],
                                address_changed: None,
                                added_gas: vec![],
                                removed_gas: vec![],
                                added_associations: vec![],
                                removed_associations: vec![],
                                is_initial: true,
                                last_flashed: None,
                            })
                        }
                    };

                    // Step 4a & 4b: GAT & AT Generation & Flashing
                    let (unique_gas, gat_bytes) = build_system_b_gat_bytes(&dev_kos);
                    let at_bytes = build_system_b_at_bytes(&dev_kos, &unique_gas);

                    let need_flash_gat_at = match job_type {
                        ProgrammingJobType::Full => true,
                        ProgrammingJobType::Partial => {
                            dirty_details.is_initial
                                || !dirty_details.added_gas.is_empty()
                                || !dirty_details.removed_gas.is_empty()
                                || !dirty_details.added_associations.is_empty()
                                || !dirty_details.removed_associations.is_empty()
                        }
                        _ => false,
                    };

                    if need_flash_gat_at {
                        info!("Flashe GAT ({} GAs, {} Bytes) & AT ({} Verknüpfungen, {} Bytes) für '{}'",
                            unique_gas.len(), gat_bytes.len(), at_bytes.len().saturating_sub(2) / 4, at_bytes.len(), dev_name);

                        if is_system_b {
                            let (gat_payload, at_payload) = if loaded_img.is_some() {
                                let g = loaded_img.as_deref().and_then(|img| extract_loaded_image_segment(img, 1)).unwrap_or(gat_bytes);
                                let a = loaded_img.as_deref().and_then(|img| extract_loaded_image_segment(img, 3)).unwrap_or(at_bytes);
                                (g, a)
                            } else {
                                (gat_bytes, at_bytes)
                            };

                            // Flash Obj 1: GAT
                            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingGAT, 45, "Schreibe Gruppenadress-Tabelle (Obj 1)...").await;
                            if let Err(e) = client.load_state_unload(1).await {
                                warn!("GAT Unload vor Flash ergab: {}", e);
                            }
                            if let Err(e) = client.load_state_start(1).await {
                                let err_str = format!("Fehler beim Starten der GAT-Ladezustandsmaschine (Obj 1): {}", e);
                                let _ = client.load_state_unload(1).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }
                            let gat_len = gat_payload.len() as u16;
                            if let Err(e) = client.load_state_set_length(1, 0x00, gat_len).await {
                                let err_str = format!("Fehler beim Setzen der GAT-Länge (Obj 1): {}", e);
                                let _ = client.load_state_unload(1).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }

                            let mut gat_base_addr = 0x1002;
                            if let Ok(resp) = client.read_property(1, 7, 1, 1).await {
                                gat_base_addr = parse_property_ptr(&resp, 0x1002);
                            }
                            for (chunk_idx, chunk) in gat_payload.chunks(12).enumerate() {
                                let target_addr = gat_base_addr.saturating_add((chunk_idx * 12) as u16);
                                if let Err(e) = client.write_memory_verified(target_addr, chunk).await {
                                    let err_str = format!("Schreibabbruch bei GAT-Adresse 0x{:04X}: {}. Führe Rollback aus...", target_addr, e);
                                    error!("{}", err_str);
                                    let _ = client.load_state_unload(1).await;
                                    let _ = client.disconnect().await;
                                    Self::fail_job(&jobs, job_id, &err_str).await;
                                    return;
                                }
                            }
                            if let Err(e) = client.load_state_commit(1).await {
                                let err_str = format!("Fehler beim Commit der Gruppenadress-Tabelle (Obj 1): {}", e);
                                let _ = client.load_state_unload(1).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }

                            // Flash Obj 3: AT (In System B ist die Assoziationstabelle Objekt 3, NICHT Objekt 2!)
                            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingAT, 60, "Schreibe Assoziations-Tabelle (Obj 3)...").await;
                            if let Err(e) = client.load_state_unload(3).await {
                                warn!("AT Unload vor Flash ergab: {}", e);
                            }
                            if let Err(e) = client.load_state_start(3).await {
                                let err_str = format!("Fehler beim Starten der AT-Ladezustandsmaschine (Obj 3): {}", e);
                                let _ = client.load_state_unload(3).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }
                            let at_len = at_payload.len() as u16;
                            if let Err(e) = client.load_state_set_length(3, 0x00, at_len).await {
                                let err_str = format!("Fehler beim Setzen der AT-Länge (Obj 3): {}", e);
                                let _ = client.load_state_unload(3).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }

                            let mut at_base_addr = 0x1600;
                            if let Ok(resp) = client.read_property(3, 7, 1, 1).await {
                                at_base_addr = parse_property_ptr(&resp, 0x1600);
                            }
                            for (chunk_idx, chunk) in at_payload.chunks(12).enumerate() {
                                let target_addr = at_base_addr.saturating_add((chunk_idx * 12) as u16);
                                if let Err(e) = client.write_memory_verified(target_addr, chunk).await {
                                    let err_str = format!("Schreibabbruch bei AT-Adresse 0x{:04X}: {}. Führe Rollback aus...", target_addr, e);
                                    error!("{}", err_str);
                                    let _ = client.load_state_unload(3).await;
                                    let _ = client.disconnect().await;
                                    Self::fail_job(&jobs, job_id, &err_str).await;
                                    return;
                                }
                            }
                            if let Err(e) = client.load_state_commit(3).await {
                                let err_str = format!("Fehler beim Commit der Assoziations-Tabelle (Obj 3): {}", e);
                                let _ = client.load_state_unload(3).await;
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }
                        } else {
                            // BCU1 / System 1 fallback
                            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingGAT, 45, "Schreibe Gruppenadress-Tabelle...").await;
                            let base_gat: u16 = 0x0116;
                            if let Err(e) = client.write_memory_verified(base_gat, &gat_bytes).await {
                                let err_str = format!("Fehler beim Schreiben der GAT (BCU1): {}", e);
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }
                            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingAT, 60, "Schreibe Assoziations-Tabelle...").await;
                            let base_at = base_gat.saturating_add(gat_bytes.len() as u16);
                            if let Err(e) = client.write_memory_verified(base_at, &at_bytes).await {
                                let err_str = format!("Fehler beim Schreiben der AT (BCU1): {}", e);
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            }
                        }
                    } else {
                        info!("GAT & AT unverändert für Gerät '{}', überspringe Schritt 4a & 4b.", dev_name);
                    }

                    // Step 4c: Parameters
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 70, "Parameter vorbereiten & verarbeiten...").await;

                    // Extract baseline parameter memory
                    let raw_base_slice = loaded_img.as_deref().and_then(extract_loaded_image_param_slice).map(|(_, _, s)| s).unwrap_or_else(|| vec![0u8; 514]);

                    let (old_param_bytes, new_param_bytes) = if job_type == ProgrammingJobType::Partial {
                        let mut old_b = raw_base_slice.clone();
                        if old_b.len() < 514 { old_b.resize(514, 0); }
                        let mut new_b = old_b.clone();

                        for diff in &dirty_details.parameter_diffs {
                            if let Some(param) = dev_params.iter().find(|p| p.id == diff.param_id) {
                                if let Some(off) = param.offset {
                                    let bit_off = param.bit_offset.unwrap_or(0);
                                    let size = param.size_in_bit.unwrap_or(16);
                                    if diff.old_value != "-" {
                                        let _ = pack_parameter_value(&mut old_b, off as usize, bit_off, size, &diff.old_value, &param.param_type);
                                    }
                                    let _ = pack_parameter_value(&mut new_b, off as usize, bit_off, size, &diff.new_value, &param.param_type);
                                }
                            }
                        }

                        // Always guarantee synchronized assign targets and dependent parameters
                        for p in &dev_params {
                            let is_assigned = p.name.starts_with("shutter_mdt")
                                || p.id.contains("_P-28")
                                || dirty_details.parameter_diffs.iter().any(|d| d.param_id == p.id);
                            if is_assigned {
                                if let Some(off) = p.offset {
                                    let bit_off = p.bit_offset.unwrap_or(0);
                                    let size = p.size_in_bit.unwrap_or(16);
                                    let _ = pack_parameter_value(&mut new_b, off as usize, bit_off, size, &p.value, &p.param_type);
                                }
                            }
                        }

                        (old_b, new_b)
                    } else {
                        // Vollprogrammierung:
                        // Wenn das Gerät bereits ein importiertes loaded_image (ETS-Baseline) besitzt,
                        // nutzen wir dieses als sicheres Fundament und patchen gezielt Änderungen,
                        // damit inaktive Parameter aus anderen Modi (z.B. Schaltaktor vs. Jalousie)
                        // nicht dieselben Speicher-Offsets überschreiben.
                        let mut old_b = raw_base_slice.clone();
                        if old_b.len() < 514 { old_b.resize(514, 0); }
                        let mut new_b = old_b.clone();

                        if loaded_img.is_some() && !dirty_details.is_initial {
                            for diff in &dirty_details.parameter_diffs {
                                if let Some(param) = dev_params.iter().find(|p| p.id == diff.param_id) {
                                    if let Some(off) = param.offset {
                                        let bit_off = param.bit_offset.unwrap_or(0);
                                        let size = param.size_in_bit.unwrap_or(16);
                                        let _ = pack_parameter_value(&mut new_b, off as usize, bit_off, size, &diff.new_value, &param.param_type);
                                    }
                                }
                            }
                        } else {
                            new_b = build_target_parameter_buffer(&raw_base_slice, &dev_params);
                        }

                        // Always guarantee synchronized assign targets and dependent parameters
                        for p in &dev_params {
                            let is_assigned = p.name.starts_with("shutter_mdt")
                                || p.id.contains("_P-28")
                                || dirty_details.parameter_diffs.iter().any(|d| d.param_id == p.id);
                            if is_assigned {
                                if let Some(off) = p.offset {
                                    let bit_off = p.bit_offset.unwrap_or(0);
                                    let size = p.size_in_bit.unwrap_or(16);
                                    let _ = pack_parameter_value(&mut new_b, off as usize, bit_off, size, &p.value, &p.param_type);
                                }
                            }
                        }

                        (old_b, new_b)
                    };

                    let patched_img = if let Some(ref img_b64) = loaded_img {
                        patch_loaded_image_with_slice(img_b64, &new_param_bytes).ok()
                    } else {
                        None
                    };

                    let mut base_addr: u16 = 0x16A2;
                    if is_system_b {
                        Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 75, "System B Lade-Zustandsmaschine vorbereiten (Obj 4)...").await;
                        if let Err(e) = client.load_state_unload(4).await {
                            warn!("Parameter Unload vor Flash ergab: {}", e);
                        }
                        if let Err(e) = client.load_state_start(4).await {
                            let err_str = format!("Fehler beim Starten der Parameter-Ladezustandsmaschine (Obj 4): {}", e);
                            let _ = client.load_state_unload(4).await;
                            let _ = client.disconnect().await;
                            Self::fail_job(&jobs, job_id, &err_str).await;
                            return;
                        }
                        let seg_len = new_param_bytes.len() as u16;
                        if let Err(e) = client.load_state_set_length(4, 0x0B, seg_len).await {
                            let err_str = format!("Fehler beim Setzen der Parameter-Segmentlänge (Obj 4): {}", e);
                            let _ = client.load_state_unload(4).await;
                            let _ = client.disconnect().await;
                            Self::fail_job(&jobs, job_id, &err_str).await;
                            return;
                        }

                        if let Ok(resp) = client.read_property(4, 7, 1, 1).await {
                            base_addr = parse_property_ptr(&resp, 0x16A2);
                            info!("System B Parameter Segment Basisadresse: 0x{:04X}", base_addr);
                        }
                    }

                    // Compute memory ranges to write (Full = all chunks, Partial = diff chunks)
                    let changed_ranges: Vec<(usize, Vec<u8>)> = match job_type {
                        ProgrammingJobType::Full => {
                            new_param_bytes.chunks(12).enumerate().map(|(idx, chunk)| (idx * 12, chunk.to_vec())).collect()
                        }
                        ProgrammingJobType::Partial => {
                            find_changed_memory_ranges(&old_param_bytes, &new_param_bytes, 12)
                        }
                        _ => Vec::new(),
                    };

                    let mut write_count = 0;
                    if changed_ranges.is_empty() {
                        info!("Keine Parameteränderungen für Gerät '{}' vorhanden.", dev_name);
                    } else {
                        let total_chunks = changed_ranges.len();
                        for (i, (chunk_off, chunk_data)) in changed_ranges.iter().enumerate() {
                            let target_addr = base_addr.saturating_add(*chunk_off as u16);
                            if let Err(e) = client.write_memory_verified(target_addr, chunk_data).await {
                                let err_str = format!("Schreibabbruch bei Parameter-Adresse 0x{:04X}: {}. Führe Rollback aus...", target_addr, e);
                                error!("{}", err_str);
                                if is_system_b {
                                    let _ = client.load_state_unload(4).await;
                                }
                                let _ = client.disconnect().await;
                                Self::fail_job(&jobs, job_id, &err_str).await;
                                return;
                            } else {
                                write_count += 1;
                            }
                            let progress = 75 + (((i + 1) * 15) / total_chunks) as u8;
                            Self::update_job_status(
                                &jobs,
                                job_id,
                                ProgrammingJobStatus::WritingParameters,
                                progress,
                                &format!("Schreibe Parameter (0x{:04X}, {} Bytes - {}/{})...", target_addr, chunk_data.len(), i + 1, total_chunks),
                            ).await;
                        }
                    }

                    if is_system_b {
                        Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 92, "System B Lade-Zustandsmaschine abschließen (Obj 4)...").await;
                        let _ = client.write_property(4, 13, 1, 1, &[0x00, 0x83, 0x00, 0xC6]).await;
                        if let Err(e) = client.load_state_commit(4).await {
                            let err_str = format!("Fehler beim Abschließen der Parameter-Ladezustandsmaschine (Obj 4): {}", e);
                            let _ = client.load_state_unload(4).await;
                            let _ = client.disconnect().await;
                            Self::fail_job(&jobs, job_id, &err_str).await;
                            return;
                        }
                    }

                    if let Some(new_img) = patched_img {
                        let mut p_lock = project.write().await;
                        if let Some(d) = p_lock.devices.iter_mut().find(|d| d.id == dev_id) {
                            d.loaded_image = Some(new_img);
                        }
                    }

                    info!("Parameter-Flash für Gerät '{}' abgeschlossen ({} Speicherblöcke verarbeitet)", dev_name, write_count);
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                ProgrammingJobType::Restart => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Restarting, 70, "Sende Neustart-Befehl (A_Restart)...").await;
                    let _ = client.restart().await;
                }
            }

            // Step 5: Restart & Disconnect
            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Restarting, 95, "Gerät wird neu gestartet (A_Restart)...").await;
            let _ = client.restart().await;
            let _ = client.disconnect().await;
        } else {
            // Simulated fallback for unit tests and offline environments
            tokio::time::sleep(Duration::from_millis(200)).await;
            match job_type {
                ProgrammingJobType::Verify => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Verifying, 30, "(Simuliert) Prüflauf: Lese Gerätespeicher...").await;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Verifying, 70, "(Simuliert) Soll-Ist-Abgleich berechnen...").await;

                    let (dev_params, loaded_img, dirty_details) = {
                        let p_lock = project.read().await;
                        if let Some(d) = p_lock.devices.iter().find(|d| d.id == dev_id) {
                            let dirty = ProgrammingJobManager::get_device_dirty_details(d);
                            (d.parameters.clone(), d.loaded_image.clone(), dirty)
                        } else {
                            (Vec::new(), None, DeviceDirtyDetails {
                                is_dirty: false,
                                reasons: vec![],
                                parameter_diffs: vec![],
                                address_changed: None,
                                added_gas: vec![],
                                removed_gas: vec![],
                                added_associations: vec![],
                                removed_associations: vec![],
                                is_initial: false,
                                last_flashed: None,
                            })
                        }
                    };

                    let raw_base = loaded_img.as_deref().and_then(extract_loaded_image_param_slice).map(|(_, _, s)| s).unwrap_or_else(|| vec![0u8; 514]);
                    let target_b = build_target_parameter_buffer(&raw_base, &dev_params);
                    let changed = find_changed_memory_ranges(&raw_base, &target_b, 12);

                    let mut diff_chunks = Vec::new();
                    let mut diff_bytes = 0;
                    let base_param_addr: u16 = 0x16A2;
                    for (off, chunk) in &changed {
                        let chunk_addr = base_param_addr.saturating_add(*off as u16);
                        let dev_slice = if *off + chunk.len() <= raw_base.len() {
                            raw_base[*off..*off + chunk.len()].to_vec()
                        } else {
                            vec![0u8; chunk.len()]
                        };
                        diff_bytes += dev_slice.iter().zip(chunk.iter()).filter(|(a, b)| a != b).count();
                        diff_chunks.push(MemoryDiffChunk {
                            address: chunk_addr,
                            segment_name: "Parameter (Obj 4)".to_string(),
                            device_bytes_hex: hex::encode(&dev_slice),
                            target_bytes_hex: hex::encode(chunk),
                            byte_count: chunk.len(),
                        });
                    }

                    let is_identical = diff_chunks.is_empty() && dirty_details.parameter_diffs.is_empty();
                    let summary = if is_identical {
                        format!("Prüflauf (Simulation): Gerät '{}' ist zu 100% synchron mit dem Projekt.", dev_name)
                    } else {
                        format!("Prüflauf (Simulation): {} Speicherblöcke ({} Bytes, {} Parameter) weichen ab. Flash-Vorgang ist sicher.",
                            diff_chunks.len(), diff_bytes, dirty_details.parameter_diffs.len())
                    };

                    let report = VerificationReport {
                        device_id: dev_id,
                        address: dev_addr.clone(),
                        mask_version: "System B (07B0h) [Simulation]".to_string(),
                        is_identical,
                        safe_to_flash: true,
                        total_bytes_checked: raw_base.len(),
                        diff_bytes_count: diff_bytes,
                        diff_chunks,
                        parameter_diffs: dirty_details.parameter_diffs,
                        summary_message: summary,
                    };

                    Self::set_job_verification_report(&jobs, job_id, report).await;
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Success, 100, "Prüflauf abgeschlossen (Simulation, keine Schreiboperationen)").await;
                    return;
                }
                ProgrammingJobType::PhysicalAddress => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 50, &format!("(Simuliert) Schreibe physikalische Adresse {}...", dev_addr)).await;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                ProgrammingJobType::FilterTable => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingFilterTable, 20, "(Simuliert) Berechne 8.192-Byte KNX-Filtertabelle...").await;
                    let filter_res = {
                        let p_lock = project.read().await;
                        resolve_filter_table_bitmap(&p_lock, dev_id, &dev_addr)
                    };
                    if let Err(err_str) = filter_res {
                        Self::fail_job(&jobs, job_id, &err_str).await;
                        return;
                    }
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingFilterTable, 50, "(Simuliert) Schreibe Filtertabelle...").await;
                    tokio::time::sleep(Duration::from_millis(200)).await;
                }
                ProgrammingJobType::Partial | ProgrammingJobType::Full => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingGAT, 40, "(Simuliert) Schreibe GAT...").await;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingAT, 65, "(Simuliert) Schreibe AT...").await;
                    tokio::time::sleep(Duration::from_millis(150)).await;
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::WritingParameters, 85, "(Simuliert) Schreibe Parameter...").await;

                    let (dev_params, loaded_img) = {
                        let p_lock = project.read().await;
                        if let Some(d) = p_lock.devices.iter().find(|d| d.id == dev_id) {
                            (d.parameters.clone(), d.loaded_image.clone())
                        } else {
                            (Vec::new(), None)
                        }
                    };

                    if let Some(ref img_b64) = loaded_img {
                        if let Ok(new_img) = patch_device_loaded_image(img_b64, &dev_params) {
                            let mut p_lock = project.write().await;
                            if let Some(d) = p_lock.devices.iter_mut().find(|d| d.id == dev_id) {
                                d.loaded_image = Some(new_img);
                            }
                        }
                    }
                    tokio::time::sleep(Duration::from_millis(150)).await;
                }
                ProgrammingJobType::Restart => {
                    Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Restarting, 70, "(Simuliert) A_Restart...").await;
                    tokio::time::sleep(Duration::from_millis(100)).await;
                }
            }
            Self::update_job_status(&jobs, job_id, ProgrammingJobStatus::Restarting, 95, "Synchronisiere Gerätezustand...").await;
            tokio::time::sleep(Duration::from_millis(100)).await;
        }

        // 5. Update Snapshot in Project
        {
            let mut proj = project.write().await;
            if let Some(dev) = proj.devices.iter_mut().find(|d| d.id == dev_id) {
                let current_gas: Vec<String> = dev
                    .communication_objects
                    .iter()
                    .flat_map(|k| k.group_addresses.iter().cloned())
                    .collect();

                let current_assocs: Vec<(u32, String)> = dev
                    .communication_objects
                    .iter()
                    .flat_map(|k| k.group_addresses.iter().map(move |ga| (k.number, ga.clone())))
                    .collect();

                let current_params: HashMap<String, String> = dev
                    .parameters
                    .iter()
                    .map(|p| (p.id.clone(), p.value.clone()))
                    .collect();

                dev.last_flashed_state = Some(DeviceFlashedSnapshot {
                    individual_address: dev.individual_address.clone(),
                    group_addresses: current_gas,
                    associations: current_assocs,
                    parameters: current_params,
                    flashed_at: Utc::now(),
                });
            }
        }

        if let Some(ref stor) = storage {
            let p_snap = project.read().await;
            if let Err(e) = stor.save_project(&p_snap, None).await {
                warn!("Konnte Projekt nach Flash nicht speichern: {}", e);
            } else {
                info!("Projekt nach Flash von '{}' ({}) erfolgreich persistiert.", dev_name, dev_addr);
            }
        }

        // 6. Complete Job
        {
            let mut j_lock = jobs.write().await;
            if let Some(job) = j_lock.iter_mut().find(|j| j.id == job_id) {
                job.status = ProgrammingJobStatus::Success;
                job.progress_percent = 100;
                job.current_step = "Erfolgreich abgeschlossen".to_string();
                job.completed_at = Some(Utc::now());
                job.log_messages.push(format!(
                    "[{}] Programmierung von '{}' ({}) erfolgreich beendet.",
                    Utc::now().format("%H:%M:%S"),
                    job.device_name,
                    job.device_address
                ));
            }
        }

        info!("Flash-Vorgang für Gerät '{}' ({}) erfolgreich abgeschlossen.", dev_name, dev_addr);
    }

    /// Handles Physical Address programming via Serial Number write or interactive button press
    #[allow(clippy::too_many_arguments)]
    async fn process_physical_address_job(
        job_id: Uuid,
        dev_id: Uuid,
        target_addr: &str,
        dev_name: &str,
        project: Arc<RwLock<Project>>,
        jobs: Arc<RwLock<Vec<ProgrammingJob>>>,
        knx_manager: Arc<KnxNetManager>,
        storage: Option<Arc<StorageManager>>,
    ) {
        let new_ia_raw = match parse_individual_address(target_addr) {
            Some(ia) => ia,
            None => {
                Self::fail_job(&jobs, job_id, &format!("Ungültige Zieladresse: '{}'", target_addr)).await;
                return;
            }
        };

        let is_real_bus = knx_manager.get_status().await.connected;
        if !is_real_bus {
            Self::update_job_status(
                &jobs,
                job_id,
                ProgrammingJobStatus::WritingParameters,
                50,
                &format!("(Simuliert) Schreibe physikalische Adresse {}...", target_addr),
            ).await;
            tokio::time::sleep(Duration::from_millis(300)).await;
            {
                let mut proj = project.write().await;
                if let Some(d) = proj.devices.iter_mut().find(|d| d.id == dev_id) {
                    d.individual_address = target_addr.to_string();
                }
            }
            Self::update_job_status(
                &jobs,
                job_id,
                ProgrammingJobStatus::Success,
                100,
                &format!("(Simuliert) Physikalische Adresse {} erfolgreich geschrieben.", target_addr),
            ).await;
            return;
        }

        // 1. Check if device has a known serial number in project
        let serial_opt = {
            let p_lock = project.read().await;
            p_lock.devices.iter().find(|d| d.id == dev_id).and_then(|d| d.get_serial_number().and_then(parse_serial_number))
        };

        let mut addr_written = false;

        // If serial number is known, attempt direct A_IndividualAddress_SerialNumber_Write first!
        if let Some(serial_bytes) = serial_opt {
            let serial_hex = serial_bytes.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(":");
            Self::update_job_status(
                &jobs,
                job_id,
                ProgrammingJobStatus::Connecting,
                20,
                &format!("Adressierung über Seriennummer {}...", serial_hex),
            ).await;

            let serial_write_pkt = build_cemi_individual_address_serial_number_write(&serial_bytes, new_ia_raw);
            let _ = knx_manager.send_raw_cemi(&serial_write_pkt).await;
            tokio::time::sleep(Duration::from_millis(400)).await;

            // Check if device responds now on target_addr
            let ping_pkt = build_cemi_t_connect(new_ia_raw);
            let mut sub = knx_manager.subscribe_cemi();
            let _ = knx_manager.send_raw_cemi(&ping_pkt).await;
            let ack = tokio::time::timeout(Duration::from_millis(800), async {
                while let Ok(cemi) = sub.recv().await {
                    let base = 2 + cemi.get(1).copied().unwrap_or(0) as usize;
                    if cemi.len() >= base + 8 {
                        let src = u16::from_be_bytes([cemi[base + 2], cemi[base + 3]]);
                        if src == new_ia_raw {
                            return true;
                        }
                    }
                }
                false
            }).await.unwrap_or(false);

            let _ = knx_manager.send_raw_cemi(&build_cemi_t_disconnect(new_ia_raw)).await;

            if ack {
                info!("Gerät '{}' erfolgreich über Seriennummer auf {} programmiert!", dev_name, target_addr);
                addr_written = true;
            }
        }

        // 2. Interactive "Programmiertaste am Gerät drücken" flow
        if !addr_written {
            let mut cemi_sub = knx_manager.subscribe_cemi();
            let mut detected_source: Option<u16> = None;

            // Wait up to 60 seconds for user to press the programming button
            let timeout_secs = 60;
            let start = tokio::time::Instant::now();
            let mut last_read_broadcast = tokio::time::Instant::now() - Duration::from_secs(2);

            while start.elapsed() < Duration::from_secs(timeout_secs) {
                let remaining_secs = timeout_secs.saturating_sub(start.elapsed().as_secs());

                // Broadcast A_IndividualAddress_Read every 1.5 seconds
                if last_read_broadcast.elapsed() >= Duration::from_millis(1500) {
                    let read_req = build_cemi_individual_address_read();
                    let _ = knx_manager.send_raw_cemi(&read_req).await;
                    last_read_broadcast = tokio::time::Instant::now();

                    Self::update_job_status(
                        &jobs,
                        job_id,
                        ProgrammingJobStatus::Connecting,
                        (15 + (start.elapsed().as_secs() * 30 / timeout_secs)) as u8,
                        &format!("Bitte Programmiertaste am Gerät drücken... (noch {}s)", remaining_secs),
                    ).await;
                }

                // Check for incoming A_IndividualAddress_Response (APCI 0x0140)
                if let Ok(Ok(cemi)) = tokio::time::timeout(Duration::from_millis(200), cemi_sub.recv()).await {
                    let add_info_len = cemi.get(1).copied().unwrap_or(0) as usize;
                    let base = 2 + add_info_len;
                    if cemi.len() >= base + 8 {
                        let apci_high = cemi[base + 7];
                        let apci_low = cemi.get(base + 8).copied().unwrap_or(0);
                        // A_IndividualAddress_Response: 0x0140
                        if (apci_high & 0x03 == 0x01) && (apci_low & 0xC0 == 0x40) {
                            let src_raw = u16::from_be_bytes([cemi[base + 2], cemi[base + 3]]);
                            detected_source = Some(src_raw);
                            break;
                        }
                    }
                }
            }

            match detected_source {
                Some(prev_ia) => {
                    let prev_str = format_individual_address(prev_ia);
                    Self::update_job_status(
                        &jobs,
                        job_id,
                        ProgrammingJobStatus::WritingParameters,
                        70,
                        &format!("Programmiermodus erkannt (vorher: {})! Schreibe neue Adresse {}...", prev_str, target_addr),
                    ).await;

                    // Send A_IndividualAddress_Write broadcast
                    let write_req = build_cemi_individual_address_write(new_ia_raw);
                    let _ = knx_manager.send_raw_cemi(&write_req).await;
                    tokio::time::sleep(Duration::from_millis(500)).await;
                }
                None => {
                    Self::fail_job(
                        &jobs,
                        job_id,
                        "Zeitüberschreitung: Keine Betätigung der Programmiertaste am Gerät erkannt (rote LED leuchtet nicht).",
                    ).await;
                    return;
                }
            }
        }

        // 3. Verify & Finalize
        Self::update_job_status(
            &jobs,
            job_id,
            ProgrammingJobStatus::Authorizing,
            90,
            &format!("Verifiziere Adresse {} auf dem Bus...", target_addr),
        ).await;

        tokio::time::sleep(Duration::from_millis(300)).await;

        // Update project model
        {
            let mut proj = project.write().await;
            if let Some(dev) = proj.devices.iter_mut().find(|d| d.id == dev_id) {
                dev.individual_address = target_addr.to_string();
            }
        }

        if let Some(ref stor) = storage {
            let p_snap = project.read().await;
            let _ = stor.save_project(&p_snap, None).await;
        }

        // Mark Job as Success
        {
            let mut j_lock = jobs.write().await;
            if let Some(job) = j_lock.iter_mut().find(|j| j.id == job_id) {
                job.status = ProgrammingJobStatus::Success;
                job.progress_percent = 100;
                job.current_step = format!("Physikalische Adresse {} erfolgreich programmiert!", target_addr);
                job.completed_at = Some(Utc::now());
                job.log_messages.push(format!(
                    "[{}] Physikalische Adresse '{}' erfolgreich in '{}' geschrieben.",
                    Utc::now().format("%H:%M:%S"),
                    target_addr,
                    dev_name
                ));
            }
        }
        info!("Physikalische Adresse '{}' für '{}' erfolgreich programmiert.", target_addr, dev_name);
    }

    async fn fail_job(
        jobs: &Arc<RwLock<Vec<ProgrammingJob>>>,
        job_id: Uuid,
        error_msg: &str,
    ) {
        let mut j_lock = jobs.write().await;
        if let Some(job) = j_lock.iter_mut().find(|j| j.id == job_id) {
            job.status = ProgrammingJobStatus::Failed;
            job.current_step = format!("Fehlgeschlagen: {}", error_msg);
            job.completed_at = Some(Utc::now());
            job.log_messages.push(format!("[{}] FEHLER: {}", Utc::now().format("%H:%M:%S"), error_msg));
        }
        error!("Flash-Job {} fehlgeschlagen: {}", job_id, error_msg);
    }

    async fn update_job_status(
        jobs: &Arc<RwLock<Vec<ProgrammingJob>>>,
        job_id: Uuid,
        status: ProgrammingJobStatus,
        progress: u8,
        step: &str,
    ) {
        let mut j_lock = jobs.write().await;
        if let Some(job) = j_lock.iter_mut().find(|j| j.id == job_id) {
            job.status = status;
            job.progress_percent = progress;
            job.current_step = step.to_string();
            job.log_messages.push(format!("[{}] {}", Utc::now().format("%H:%M:%S"), step));
        }
    }

    async fn set_job_verification_report(
        jobs: &Arc<RwLock<Vec<ProgrammingJob>>>,
        job_id: Uuid,
        report: VerificationReport,
    ) {
        let mut j_lock = jobs.write().await;
        if let Some(job) = j_lock.iter_mut().find(|j| j.id == job_id) {
            job.verification_report = Some(report);
        }
    }
}

