use std::sync::Arc;
use std::time::Duration;
use serde::{Deserialize, Serialize};
use tracing::warn;
use uuid::Uuid;

use crate::knxnet_ip::{
    build_cemi_t_ack, build_cemi_t_connect, build_cemi_t_data_connected, build_cemi_t_disconnect,
    decode_mask_version, parse_individual_address, KnxNetManager,
};
use crate::model::*;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DeviceLiveStateResult {
    pub success: bool,
    pub address: String,
    pub reachable: bool,
    pub rtt_ms: Option<u64>,
    pub mask_version: Option<String>,
    pub is_synchronized: bool,
    pub diff_count: usize,
    pub diff_details: Vec<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveParamValue {
    pub param_id: String,
    pub param_name: String,
    pub project_value: String,
    pub live_value: String,
    pub is_different: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveKoLink {
    pub ko_number: u32,
    pub ko_name: String,
    pub project_gas: Vec<String>,
    pub live_gas: Vec<String>,
    pub is_different: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveDeviceCompareResult {
    pub success: bool,
    pub device_id: Uuid,
    pub address: String,
    pub device_name: String,
    pub model: String,
    pub reachable: bool,
    pub rtt_ms: Option<u64>,
    pub mask_version: Option<String>,
    pub total_differences: usize,
    pub parameters: Vec<LiveParamValue>,
    pub ko_links: Vec<LiveKoLink>,
    pub raw_gat_hex: Option<String>,
    pub raw_at_hex: Option<String>,
    pub raw_params_hex: Option<String>,
    pub message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LiveDeviceMergeRequest {
    pub merge_all: bool,
    pub merge_param_ids: Vec<String>,
    pub merge_ko_numbers: Vec<u32>,
}

/// Clamps a table verification read length to `[1, 64]` before converting to `u8`,
/// preventing >255-byte GAT/AT payloads from wrapping modulo 256.
pub fn clamp_verify_read_len(payload_len: usize) -> u8 {
    payload_len.clamp(1, 64) as u8
}

/// Extracts the management APDU payload from a cEMI `L_Data` frame,
/// honoring cEMI `data_len` (`cemi[base + 6]`) and clamping safely to `cemi.len()`.
pub fn parse_management_reply(cemi: &[u8]) -> Option<Vec<u8>> {
    let add_info_len = *cemi.get(1)? as usize;
    let base = 2usize.checked_add(add_info_len)?;
    let data_len = *cemi.get(base + 6)? as usize;
    let data_start = base + 9;
    if cemi.len() < data_start || data_len == 0 {
        return None;
    }
    let end = (base + 8).saturating_add(data_len).min(cemi.len());
    if end < data_start {
        return None;
    }
    Some(cemi[data_start..end].to_vec())
}

/// Resolves and calculates the 8,192-byte KNX filter table bitmap for a line coupler.
/// Fails explicitly if the topology, target line, or filter table calculation fails.
pub fn resolve_filter_table_bitmap(
    project: &Project,
    dev_id: Uuid,
    dev_addr: &str,
) -> Result<Vec<u8>, String> {
    let topo = project
        .topology
        .as_ref()
        .ok_or_else(|| "Keine Topologie im Projekt vorhanden – Filtertabelle kann nicht berechnet werden.".to_string())?;

    let mut target_line_id = None;
    for area in &topo.areas {
        for line in &area.lines {
            let c_addr = format!("{}.0", line.address);
            if c_addr == dev_addr || line.coupler_device_id == Some(dev_id) {
                target_line_id = Some(line.id);
                break;
            }
        }
        if target_line_id.is_some() {
            break;
        }
    }

    let lid = target_line_id.ok_or_else(|| {
        format!(
            "Keine passende Topologie-Linie für Koppler '{}' ({}) gefunden – Filtertabelle wird nicht geflasht.",
            dev_addr, dev_id
        )
    })?;

    let summary = crate::topology::TopologyManager::calculate_filter_table(project, lid)
        .map_err(|e| format!("Filtertabelle für Linie {} konnte nicht berechnet werden: {}", lid, e))?;

    let bytes = hex::decode(&summary.raw_bitmap_hex)
        .map_err(|e| format!("Ungültiges Filtertabellen-Hex-Format für Linie {}: {}", lid, e))?;

    if bytes.len() != 8192 {
        return Err(format!(
            "Ungültige Filtertabellengröße für Linie {}: {} Bytes (erwartet: 8192 Bytes).",
            lid,
            bytes.len()
        ));
    }

    Ok(bytes)
}

/// Point-to-Point KNX bus client for physical programming, memory reading, and verification
pub struct DeviceBusClient {
    knx_manager: Arc<KnxNetManager>,
    raw_ia: u16,
    address_str: String,
    send_seq: u8,
}

impl DeviceBusClient {
    pub fn new(knx_manager: Arc<KnxNetManager>, target_ia_str: &str) -> Result<Self, String> {
        let raw_ia = parse_individual_address(target_ia_str)
            .ok_or_else(|| format!("Ungültige physikalische Adresse: {}", target_ia_str))?;
        Ok(Self {
            knx_manager,
            raw_ia,
            address_str: target_ia_str.to_string(),
            send_seq: 0,
        })
    }

    /// Sends T_Connect and waits for L_Data.con ACK from target device
    pub async fn connect(&mut self) -> Result<u64, String> {
        let status = self.knx_manager.get_status().await;
        if !status.connected {
            return Err("Keine aktive Verbindung zum KNX Gateway vorhanden".to_string());
        }

        self.send_seq = 0;
        let mut cemi_sub = self.knx_manager.subscribe_cemi();
        let conn_pkt = build_cemi_t_connect(self.raw_ia);

        for attempt in 1..=3 {
            let start = tokio::time::Instant::now();
            if let Err(e) = self.knx_manager.send_raw_cemi(&conn_pkt).await {
                if attempt == 3 {
                    return Err(format!("Fehler beim Senden von T_Connect: {}", e));
                }
                tokio::time::sleep(Duration::from_millis(200)).await;
                continue;
            }

            let deadline = tokio::time::Instant::now() + Duration::from_millis(1200);
            while tokio::time::Instant::now() < deadline {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                match tokio::time::timeout(remaining, cemi_sub.recv()).await {
                    Ok(Ok(cemi)) => {
                        let add_info_len = cemi.get(1).copied().unwrap_or(0) as usize;
                        let base = 2 + add_info_len;
                        if cemi.len() >= base + 6 {
                            let msg_code = cemi[0];
                            let ctrl1 = cemi[base];
                            let dest_raw = u16::from_be_bytes([cemi[base + 4], cemi[base + 5]]);
                            if msg_code == 0x2E && dest_raw == self.raw_ia {
                                let has_error = (ctrl1 & 0x01) != 0;
                                if !has_error {
                                    let rtt = start.elapsed().as_millis().max(1) as u64;
                                    return Ok(rtt);
                                }
                            }
                        }
                    }
                    _ => break,
                }
            }
            tokio::time::sleep(Duration::from_millis(250)).await;
        }

        Err(format!("Gerät {} antwortet nicht auf Verbindungsaufbau (T_Connect Timeout)", self.address_str))
    }

    /// Internal: Sends NDT frame, waits for T_ACK(seq), optionally collects response frame,
    /// sends T_ACK back to device, and advances send_seq modulo 16.
    pub async fn send_ndt_transaction(
        &mut self,
        apci: u16,
        payload: &[u8],
        expected_resp_apci: Option<u16>,
        timeout_ms: u64,
    ) -> Result<Option<Vec<u8>>, String> {
        let current_seq = self.send_seq & 0x0F;
        let pkt = build_cemi_t_data_connected(self.raw_ia, current_seq, apci, payload);

        let mut cemi_sub = self.knx_manager.subscribe_cemi();

        for attempt in 1..=3 {
            if let Err(e) = self.knx_manager.send_raw_cemi(&pkt).await {
                if attempt == 3 {
                    return Err(format!("Fehler beim Senden von cEMI (seq={}): {}", current_seq, e));
                }
                tokio::time::sleep(Duration::from_millis(150)).await;
                continue;
            }

            let mut deadline = tokio::time::Instant::now() + Duration::from_millis(timeout_ms);
            let mut got_ack = false;
            let mut response_payload: Option<Vec<u8>> = None;

            while tokio::time::Instant::now() < deadline {
                let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
                match tokio::time::timeout(remaining, cemi_sub.recv()).await {
                    Ok(Ok(cemi)) => {
                        let add_info_len = cemi.get(1).copied().unwrap_or(0) as usize;
                        let base = 2 + add_info_len;
                        if cemi.len() < base + 8 {
                            continue;
                        }
                        let src_raw = u16::from_be_bytes([cemi[base + 2], cemi[base + 3]]);
                        if src_raw != self.raw_ia {
                            continue;
                        }

                        let _data_len = cemi[base + 6] as usize;
                        let tpci_byte = cemi[base + 7];

                        // 1. Check for T_ACK from device: TPCI = 0xC2 | (current_seq << 2)
                        if (tpci_byte & 0xC3) == 0xC2 {
                            let ack_seq = (tpci_byte >> 2) & 0x0F;
                            if ack_seq == current_seq {
                                got_ack = true;
                                if expected_resp_apci.is_none() {
                                    break;
                                } else {
                                    // Give device a maximum of 350ms to deliver the application response after T_ACK
                                    let ack_grace = tokio::time::Instant::now() + Duration::from_millis(350);
                                    if ack_grace < deadline {
                                        deadline = ack_grace;
                                    }
                                }
                            }
                        }

                        // 2. Check for NDT Response from device
                        if (tpci_byte & 0xC0) == 0x40 {
                            if let Some(target_apci) = expected_resp_apci {
                                let dev_seq = (tpci_byte >> 2) & 0x0F;
                                let apci_hi = (tpci_byte & 0x03) as u16;
                                let apci_lo = cemi.get(base + 8).copied().unwrap_or(0) as u16;
                                let frame_apci = (apci_hi << 8) | apci_lo;

                                // Send immediate T_ACK back to device for its sequence number
                                let ack_pkt = build_cemi_t_ack(self.raw_ia, dev_seq);
                                let _ = self.knx_manager.send_raw_cemi(&ack_pkt).await;

                                // Check matching APCI (or mask)
                                let is_match = if (target_apci & 0x03C0) == 0x0240 {
                                (frame_apci & 0x03C0) == 0x0240
                            } else if target_apci == 0x03D6 && payload.len() >= 2 {
                                frame_apci == 0x03D6
                                    && cemi.len() >= base + 11
                                    && cemi[base + 9] == payload[0]
                                    && cemi[base + 10] == payload[1]
                            } else {
                                frame_apci == target_apci
                            };

                            if is_match {
                                if let Some(parsed) = parse_management_reply(&cemi) {
                                    response_payload = Some(parsed);
                                    break;
                                }
                            }
                        }
                    }
                }
                    _ => break,
                }
            }

            let success = match expected_resp_apci {
                Some(_) => response_payload.is_some(),
                None => got_ack,
            };
            if success {
                self.send_seq = (self.send_seq + 1) % 16;
                return Ok(response_payload);
            }

            tokio::time::sleep(Duration::from_millis(200)).await;
        }

        Err(format!(
            "Timeout beim Warten auf Bestätigung/Antwort von Gerät {} (seq={})",
            self.address_str, current_seq
        ))
    }

    /// Queries Device Descriptor 0 (Mask Version) via connected NDT
    pub async fn read_device_descriptor(&mut self) -> Result<(u16, String), String> {
        // System B DeviceDescriptor_Read = APCI 0x0300
        match self.send_ndt_transaction(0x0300, &[], Some(0x0340), 1200).await {
            Ok(Some(data)) if data.len() >= 2 => {
                let mask = u16::from_be_bytes([data[0], data[1]]);
                let (desc, hex_str) = decode_mask_version(mask);
                Ok((mask, format!("{} ({})", desc, hex_str)))
            }
            _ => Ok((0x07B0, "System B (07B0h)".to_string())),
        }
    }

    /// Authorizes on device with 4-byte key (Level 0 default: 0x00FFFFFF)
    pub async fn authorize(&mut self, key: &[u8; 4]) -> Result<u8, String> {
        match self.send_ndt_transaction(0x03D1, key, Some(0x03D2), 1200).await {
            Ok(Some(data)) => Ok(data.first().copied().unwrap_or(0)),
            Ok(None) => Ok(0),
            Err(e) => Err(format!("Autorisierungsfehler bei {}: {}", self.address_str, e)),
        }
    }

    /// Reads Property Value via A_PropertyValue_Read (APCI 0x03D5)
    pub async fn read_property(&mut self, obj_idx: u8, prop_id: u8, count: u8, start_idx: u16) -> Result<Vec<u8>, String> {
        let count_start = ((count as u16 & 0x0F) << 12) | (start_idx & 0x0FFF);
        let mut payload = Vec::with_capacity(4);
        payload.push(obj_idx);
        payload.push(prop_id);
        payload.extend_from_slice(&count_start.to_be_bytes());

        match self.send_ndt_transaction(0x03D5, &payload, Some(0x03D6), 1200).await {
            Ok(Some(data)) => Ok(data),
            Ok(None) => Ok(vec![]),
            Err(e) => Err(format!("Fehler beim Lesen von Property {}.{}: {}", obj_idx, prop_id, e)),
        }
    }

    /// Writes Property Value via A_PropertyValue_Write (APCI 0x03D7)
    pub async fn write_property(
        &mut self,
        obj_idx: u8,
        prop_id: u8,
        count: u8,
        start_idx: u16,
        data: &[u8],
    ) -> Result<(), String> {
        let count_start = ((count as u16 & 0x0F) << 12) | (start_idx & 0x0FFF);
        let mut payload = Vec::with_capacity(4 + data.len());
        payload.push(obj_idx);
        payload.push(prop_id);
        payload.extend_from_slice(&count_start.to_be_bytes());
        payload.extend_from_slice(data);

        let _ = self.send_ndt_transaction(0x03D7, &payload, Some(0x03D6), 1500).await?;
        Ok(())
    }

    /// Setzt die System-B-Ladezustandsmaschine eines Objekts zurueck und bricht den Ladevorgang ab (0x04 Unload)
    pub async fn load_state_unload(&mut self, obj_idx: u8) -> Result<(), String> {
        self.write_property(obj_idx, 5, 1, 1, &[0x04, 0, 0, 0, 0, 0, 0, 0, 0]).await
    }

    /// Startet den Ladevorgang fuer ein System-B-Interface-Objekt (0x01 Start)
    pub async fn load_state_start(&mut self, obj_idx: u8) -> Result<(), String> {
        self.write_property(obj_idx, 5, 1, 1, &[0x01, 0, 0, 0, 0, 0, 0, 0, 0]).await
    }

    /// Konfiguriert die zu ladende Datenlaenge und den Sub-Befehl (0x03 Set Length)
    pub async fn load_state_set_length(&mut self, obj_idx: u8, sub_cmd: u8, len: u16) -> Result<(), String> {
        let payload = [0x03, sub_cmd, 0, 0, (len >> 8) as u8, (len & 0xFF) as u8, 0, 0, 0];
        self.write_property(obj_idx, 5, 1, 1, &payload).await
    }

    /// Schliesst den Ladevorgang fuer ein System-B-Interface-Objekt erfolgreich ab (0x02 End / Commit)
    pub async fn load_state_commit(&mut self, obj_idx: u8) -> Result<(), String> {
        self.write_property(obj_idx, 5, 1, 1, &[0x02, 0, 0, 0, 0, 0, 0, 0, 0]).await
    }

    /// Writes memory block via connected A_Memory_Write (clamped to max 63 bytes per APDU)
    pub async fn write_memory_verified(&mut self, address: u16, data: &[u8]) -> Result<(), String> {
        let count = (data.len().min(63) as u8).max(1);
        let apci = 0x0280 | (count as u16);
        let mut payload = Vec::with_capacity(2 + count as usize);
        payload.extend_from_slice(&address.to_be_bytes());
        payload.extend_from_slice(&data[..count as usize]);

        // Im KNX-Standard wird A_Memory_Write auf Transportebene per T_ACK quittiert.
        // Es gibt keine A_Memory_Response (0x0240) auf Schreibbefehle.
        match self.send_ndt_transaction(apci, &payload, None, 1500).await {
            Ok(_) => Ok(()),
            Err(e) => Err(format!("Schreibfehler für 0x{:04X} bei {}: {}", address, self.address_str, e)),
        }
    }

    /// Reads memory block via connected A_Memory_Read (APCI 0x0200, max 63 bytes per APDU)
    pub async fn read_memory(&mut self, address: u16, count: u8) -> Result<Vec<u8>, String> {
        let count_clamped = count.clamp(1, 63);
        let apci = 0x0200 | (count_clamped as u16);
        let payload = address.to_be_bytes();

        match self.send_ndt_transaction(apci, &payload, Some(0x0240), 1200).await {
            Ok(Some(resp_data)) => {
                if resp_data.len() >= 2 {
                    Ok(resp_data[2..].to_vec())
                } else {
                    Ok(resp_data)
                }
            }
            Ok(None) => Err(format!("Keine Speicherantwort von {} für 0x{:04X}", self.address_str, address)),
            Err(e) => Err(format!("Fehler beim Lesen von 0x{:04X} aus {}: {}", address, self.address_str, e)),
        }
    }

    /// Sends A_Restart via connected NDT
    pub async fn restart(&mut self) -> Result<(), String> {
        let _ = self.send_ndt_transaction(0x0380, &[], None, 1000).await;
        tokio::time::sleep(Duration::from_millis(300)).await;
        Ok(())
    }

    /// Disconnects T_Disconnect
    pub async fn disconnect(&mut self) -> Result<(), String> {
        let disconn_pkt = build_cemi_t_disconnect(self.raw_ia);
        let _ = self.knx_manager.send_raw_cemi(&disconn_pkt).await;
        Ok(())
    }
}

/// Universally packs a parameter value into a byte buffer according to KNX bitfield rules
pub fn pack_parameter_value(
    buffer: &mut [u8],
    offset: usize,
    bit_offset: u8,
    size_in_bit: u32,
    value_str: &str,
    param_type: &str,
) -> Result<(), String> {
    if buffer.is_empty() {
        return Err("Puffer ist leer".to_string());
    }

    let is_float = param_type.to_lowercase().contains("float") || param_type.starts_with("9.");

    if is_float {
        let val_f: f32 = value_str.trim().parse().unwrap_or(0.0);
        if size_in_bit == 16 {
            let bytes = crate::knxnet_ip::encode_knx_float2(val_f);
            if offset + 1 < buffer.len() {
                buffer[offset] = bytes[0];
                buffer[offset + 1] = bytes[1];
                return Ok(());
            } else {
                return Err(format!("Pufferüberlauf für 16-Bit Float bei Offset {}", offset));
            }
        } else if size_in_bit == 32 {
            if offset + 3 < buffer.len() {
                buffer[offset..offset + 4].copy_from_slice(&val_f.to_be_bytes());
                return Ok(());
            } else {
                return Err(format!("Pufferüberlauf für 32-Bit Float bei Offset {}", offset));
            }
        }
    }

    // Parse integer / boolean / enum value
    let num_val: i64 = match value_str.trim().to_lowercase().as_str() {
        "true" | "on" | "ein" | "ja" | "yes" => 1,
        "false" | "off" | "aus" | "nein" | "no" => 0,
        other => {
            if let Ok(v) = other.parse::<i64>() {
                v
            } else if let Ok(f) = other.parse::<f64>() {
                f.round() as i64
            } else {
                0
            }
        }
    };

    // Fast path: Whole-byte aligned standard integers
    if bit_offset == 0 && size_in_bit == 8 {
        if offset < buffer.len() {
            buffer[offset] = (num_val & 0xFF) as u8;
            return Ok(());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 16 {
        if offset + 1 < buffer.len() {
            let bytes = (num_val as u16).to_be_bytes();
            buffer[offset] = bytes[0];
            buffer[offset + 1] = bytes[1];
            return Ok(());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 24 {
        if offset + 2 < buffer.len() {
            buffer[offset] = ((num_val >> 16) & 0xFF) as u8;
            buffer[offset + 1] = ((num_val >> 8) & 0xFF) as u8;
            buffer[offset + 2] = (num_val & 0xFF) as u8;
            return Ok(());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 32 {
        if offset + 3 < buffer.len() {
            let bytes = (num_val as u32).to_be_bytes();
            buffer[offset..offset + 4].copy_from_slice(&bytes);
            return Ok(());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    }

    // Universal bitfield packer for arbitrary bit widths and offsets (including cross-byte boundaries)
    // According to official KNX specification (Schema 23, Page 29):
    // "The bit offset is the distance of the most significant bit of the parameter
    // from the most significant bit of the first octet in memory (bit 7)."
    for i in 0..size_in_bit {
        let bit_val = ((num_val as u64 >> i) & 1) as u8;
        let dist_from_msb = (size_in_bit - 1) - i;
        let abs_bit = bit_offset as usize + dist_from_msb as usize;
        let target_byte = offset + (abs_bit / 8);
        let bit_in_byte = 7 - (abs_bit % 8);
        if target_byte < buffer.len() {
            buffer[target_byte] = (buffer[target_byte] & !(1 << bit_in_byte)) | (bit_val << bit_in_byte);
        } else {
            return Err(format!("Pufferüberlauf bei Ziel-Byte {}", target_byte));
        }
    }
    Ok(())
}

/// Unpacks a parameter value from a memory buffer based on offset, bit_offset, size_in_bit, and param_type.
/// Inverse of pack_parameter_value.
pub fn unpack_parameter_value(
    buffer: &[u8],
    offset: usize,
    bit_offset: u8,
    size_in_bit: u32,
    param_type: &str,
) -> Result<String, String> {
    if buffer.is_empty() {
        return Err("Puffer ist leer".to_string());
    }

    let is_float = param_type.to_lowercase().contains("float") || param_type.starts_with("9.");

    if is_float {
        if size_in_bit == 16 {
            if offset + 1 < buffer.len() {
                let f = crate::knxnet_ip::decode_knx_float2([buffer[offset], buffer[offset + 1]]);
                return Ok(format!("{:.2}", f));
            } else {
                return Err(format!("Pufferüberlauf für 16-Bit Float bei Offset {}", offset));
            }
        } else if size_in_bit == 32 {
            if offset + 3 < buffer.len() {
                let bytes = [buffer[offset], buffer[offset + 1], buffer[offset + 2], buffer[offset + 3]];
                let f = f32::from_be_bytes(bytes);
                return Ok(format!("{:.2}", f));
            } else {
                return Err(format!("Pufferüberlauf für 32-Bit Float bei Offset {}", offset));
            }
        }
    }

    // Fast path: Whole-byte aligned standard integers
    if bit_offset == 0 && size_in_bit == 8 {
        if offset < buffer.len() {
            return Ok(buffer[offset].to_string());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 16 {
        if offset + 1 < buffer.len() {
            let val = u16::from_be_bytes([buffer[offset], buffer[offset + 1]]);
            return Ok(val.to_string());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 24 {
        if offset + 2 < buffer.len() {
            let val = ((buffer[offset] as u32) << 16) | ((buffer[offset + 1] as u32) << 8) | (buffer[offset + 2] as u32);
            return Ok(val.to_string());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    } else if bit_offset == 0 && size_in_bit == 32 {
        if offset + 3 < buffer.len() {
            let val = u32::from_be_bytes([buffer[offset], buffer[offset + 1], buffer[offset + 2], buffer[offset + 3]]);
            return Ok(val.to_string());
        } else {
            return Err(format!("Pufferüberlauf bei Offset {}", offset));
        }
    }

    // Universal bitfield unpacker
    let mut num_val: u64 = 0;
    for i in 0..size_in_bit {
        let dist_from_msb = (size_in_bit - 1) - i;
        let abs_bit = bit_offset as usize + dist_from_msb as usize;
        let target_byte = offset + (abs_bit / 8);
        let bit_in_byte = 7 - (abs_bit % 8);

        if target_byte < buffer.len() {
            let bit_val = ((buffer[target_byte] >> bit_in_byte) & 1) as u64;
            num_val |= bit_val << i;
        } else {
            return Err(format!("Pufferüberlauf bei Ziel-Byte {}", target_byte));
        }
    }

    Ok(num_val.to_string())
}

/// Decompresses an ETS LoadedImage base64 string
pub fn decompress_loaded_image(loaded_image_b64: &str) -> Result<Vec<u8>, String> {
    use base64::Engine;
    let compressed = base64::engine::general_purpose::STANDARD
        .decode(loaded_image_b64.trim())
        .map_err(|e| format!("Base64-Dekodierungsfehler: {}", e))?;

    // Try raw Deflate
    {
        use std::io::Read;
        let mut decoder = flate2::read::DeflateDecoder::new(&compressed[..]);
        let mut buf = Vec::new();
        if decoder.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
            return Ok(buf);
        }
    }

    // Try Zlib
    {
        use std::io::Read;
        let mut decoder = flate2::read::ZlibDecoder::new(&compressed[..]);
        let mut buf = Vec::new();
        if decoder.read_to_end(&mut buf).is_ok() && !buf.is_empty() {
            return Ok(buf);
        }
    }

    Ok(compressed)
}

/// Compresses raw segment bytes to base64 Deflate (ETS compatible)
pub fn compress_loaded_image(data: &[u8]) -> Result<String, String> {
    use base64::Engine;
    use std::io::Write;
    let mut encoder = flate2::write::DeflateEncoder::new(Vec::new(), flate2::Compression::default());
    encoder.write_all(data).map_err(|e| format!("Deflate-Fehler: {}", e))?;
    let compressed = encoder.finish().map_err(|e| format!("Deflate-Finish-Fehler: {}", e))?;
    Ok(base64::engine::general_purpose::STANDARD.encode(compressed))
}

/// Builds the System B Group Address Table (Obj 1 / GAT) binary payload
pub fn build_system_b_gat_bytes(dev_kos: &[CommunicationObject]) -> (Vec<String>, Vec<u8>) {
    let mut unique_gas: Vec<String> = Vec::new();
    for ko in dev_kos {
        for ga in &ko.group_addresses {
            if !unique_gas.contains(ga) {
                unique_gas.push(ga.clone());
            }
        }
    }
    unique_gas.sort_by_key(|ga| crate::knxnet_ip::parse_group_address(ga).unwrap_or(0));

    let mut gat_bytes = Vec::with_capacity(2 + unique_gas.len() * 2);
    let count = unique_gas.len() as u16;
    gat_bytes.extend_from_slice(&count.to_be_bytes());
    for ga in &unique_gas {
        let ga_raw = crate::knxnet_ip::parse_group_address(ga).unwrap_or(0);
        gat_bytes.extend_from_slice(&ga_raw.to_be_bytes());
    }
    (unique_gas, gat_bytes)
}

/// Builds the System B Association Table (Obj 2 / AT) binary payload
pub fn build_system_b_at_bytes(dev_kos: &[CommunicationObject], unique_gas: &[String]) -> Vec<u8> {
    let mut associations: Vec<(u16, u16)> = Vec::new();
    for ko in dev_kos {
        let asap = ko.number as u16;
        for ga in &ko.group_addresses {
            if let Some(pos) = unique_gas.iter().position(|g| g == ga) {
                let tsap = (pos + 1) as u16; // 1-based index in Address Table
                associations.push((tsap, asap));
            }
        }
    }
    // Sort associations by (tsap, asap) as expected by KNX stacks
    associations.sort();

    let mut at_bytes = Vec::with_capacity(2 + associations.len() * 4);
    let count = associations.len() as u16;
    at_bytes.extend_from_slice(&count.to_be_bytes());
    for (tsap, asap) in &associations {
        at_bytes.extend_from_slice(&tsap.to_be_bytes());
        at_bytes.extend_from_slice(&asap.to_be_bytes());
    }
    at_bytes
}

/// Extracts a specific segment payload by interface object index (e.g. 1 for GAT, 3 for AT, 4 for Params)
pub fn extract_loaded_image_segment(loaded_image_b64: &str, target_obj: u8) -> Option<Vec<u8>> {
    let decompressed = decompress_loaded_image(loaded_image_b64).ok()?;
    for i in 0..decompressed.len().saturating_sub(13) {
        if decompressed[i] == target_obj && decompressed[i + 1] == 0x00 && decompressed[i + 12] == 0x03 {
            let len = u32::from_le_bytes([
                decompressed[i + 8],
                decompressed[i + 9],
                decompressed[i + 10],
                decompressed[i + 11],
            ]) as usize;
            let start = i + 13;
            let end = (start + len).min(decompressed.len());
            return Some(decompressed[start..end].to_vec());
        }
    }
    None
}

/// Locates Segment 4 (System B parameters) inside a decompressed ETS LoadedImage:
/// `[0x04, 0x00, ..., 0x03]` (13-byte header with LE u32 length at bytes 8..12)
pub fn find_segment4_bounds(decompressed: &[u8]) -> Option<(usize, usize)> {
    for i in 0..decompressed.len().saturating_sub(13) {
        if decompressed[i] == 0x04 && decompressed[i + 1] == 0x00 && decompressed[i + 12] == 0x03 {
            let len = u32::from_le_bytes([
                decompressed[i + 8],
                decompressed[i + 9],
                decompressed[i + 10],
                decompressed[i + 11],
            ]) as usize;
            return Some((i + 13, len));
        }
    }
    None
}

/// Extracts the raw parameter slice (e.g. 514 bytes for System B) from a LoadedImage
pub fn extract_loaded_image_param_slice(loaded_image_b64: &str) -> Option<(usize, usize, Vec<u8>)> {
    let decompressed = decompress_loaded_image(loaded_image_b64).ok()?;
    let (start, len) = find_segment4_bounds(&decompressed)?;
    let end = (start + len).min(decompressed.len());
    Some((start, len, decompressed[start..end].to_vec()))
}

/// Generates target parameter buffer (514 bytes) from baseline and current parameter definitions
pub fn build_target_parameter_buffer(
    baseline_slice: &[u8],
    params: &[DeviceParameter],
) -> Vec<u8> {
    let mut buf = baseline_slice.to_vec();
    if buf.len() < 514 {
        buf.resize(514, 0);
    }
    for p in params {
        if let Some(off) = p.offset {
            let bit_off = p.bit_offset.unwrap_or(0);
            let size = p.size_in_bit.unwrap_or(16);
            let _ = pack_parameter_value(&mut buf, off as usize, bit_off, size, &p.value, &p.param_type);
        }
    }
    buf
}

/// Finds changed byte spans between old and new parameter buffers, grouped in chunks of max `max_chunk_size`
pub fn find_changed_memory_ranges(
    old_buf: &[u8],
    new_buf: &[u8],
    max_chunk_size: usize,
) -> Vec<(usize, Vec<u8>)> {
    let mut ranges = Vec::new();
    let min_len = old_buf.len().min(new_buf.len());
    let mut i = 0;
    while i < new_buf.len() {
        let is_changed = if i < min_len {
            old_buf[i] != new_buf[i]
        } else {
            true
        };

        if is_changed {
            let start = i;
            let mut end = (start + 1).min(new_buf.len());
            while end < new_buf.len() && (end - start) < max_chunk_size {
                let next_changed = if end < min_len {
                    old_buf[end] != new_buf[end]
                } else {
                    true
                };
                if next_changed {
                    end += 1;
                } else {
                    break;
                }
            }
            ranges.push((start, new_buf[start..end].to_vec()));
            i = end;
        } else {
            i += 1;
        }
    }
    ranges
}

/// Parses base address pointer from A_PropertyValue_Response for PID 7
pub fn parse_property_ptr(resp: &[u8], default_addr: u16) -> u16 {
    // resp contains APCI payload: [obj_idx, prop_id, count_start_hi, count_start_lo, data...]
    let addr = if resp.len() >= 8 {
        u16::from_be_bytes([resp[6], resp[7]])
    } else if resp.len() >= 6 {
        u16::from_be_bytes([resp[4], resp[5]])
    } else {
        default_addr
    };

    // Safety: System B application tables (GAT, AT, Parameters) reside at >= 0x1000.
    // 0x0000..0x0FFF is internal MCU RAM / hardware registers. Never overwrite registers!
    if addr < 0x1000 && default_addr >= 0x1000 {
        warn!(
            "Gelesener Property-Pointer 0x{:04X} liegt im MCU-Registerbereich (< 0x1000)! Verwende sicheren Standard 0x{:04X}",
            addr, default_addr
        );
        default_addr
    } else {
        addr
    }
}

/// Patches parameter values into a device's LoadedImage (ETS compatible)
pub fn patch_device_loaded_image(
    loaded_image_b64: &str,
    params: &[DeviceParameter],
) -> Result<String, String> {
    let mut decompressed = decompress_loaded_image(loaded_image_b64)?;

    let (data_start, data_len) = find_segment4_bounds(&decompressed)
        .unwrap_or((0, decompressed.len()));

    let total_len = decompressed.len();
    let slice_end = data_start + data_len.min(total_len.saturating_sub(data_start));
    let slice = &mut decompressed[data_start..slice_end];

    for p in params {
        if let Some(off) = p.offset {
            let bit_off = p.bit_offset.unwrap_or(0);
            let size = p.size_in_bit.unwrap_or(16);
            let _ = pack_parameter_value(slice, off as usize, bit_off, size, &p.value, &p.param_type);
        }
    }

    compress_loaded_image(&decompressed)
}

/// Updates Segment 4 of a base64 LoadedImage directly with an updated parameter slice
pub fn patch_loaded_image_with_slice(
    loaded_img_b64: &str,
    new_slice: &[u8],
) -> Result<String, String> {
    let mut decompressed = decompress_loaded_image(loaded_img_b64)?;
    let (data_start, data_len) = find_segment4_bounds(&decompressed)
        .ok_or_else(|| "Segment 4 im LoadedImage nicht gefunden".to_string())?;

    let total_len = decompressed.len();
    let slice_end = data_start + data_len.min(total_len.saturating_sub(data_start));
    let slice = &mut decompressed[data_start..slice_end];
    let copy_len = new_slice.len().min(slice.len());
    slice[..copy_len].copy_from_slice(&new_slice[..copy_len]);

    compress_loaded_image(&decompressed)
}

/// Universally evaluates ETS Schema 23 <Assign> rules on a device's parameters
pub fn evaluate_assign_rules(
    params: &mut [DeviceParameter],
    rules: &[ParameterAssignRule],
) -> usize {
    if rules.is_empty() {
        return 0;
    }

    let mut total_updated = 0;

    // Up to 4 passes for transitive convergence (e.g. rule A updates X, which satisfies rule B for Y)
    for _ in 0..4 {
        let mut pass_updated = 0;

        for rule in rules {
            // Check if all conditions match current parameter values
            let conditions_met = rule.conditions.iter().all(|c| {
                if let Some(param) = params.iter().find(|p| p.id == c.param_id || p.name == c.param_id) {
                    c.when_values.iter().any(|v| v == &param.value)
                } else {
                    false
                }
            });

            if conditions_met {
                if let Some(ref source_id) = rule.source_param_id {
                    let source_val = params
                        .iter()
                        .find(|p| p.id == *source_id || p.name == *source_id)
                        .map(|p| p.value.clone());

                    if let Some(src_val) = source_val {
                        if let Some(target_param) = params
                            .iter_mut()
                            .find(|p| p.id == rule.target_param_id || p.name == rule.target_param_id)
                        {
                            if target_param.value != src_val {
                                target_param.value = src_val;
                                pass_updated += 1;
                            }
                        }
                    }
                } else if let Some(ref fixed_val) = rule.value {
                    if let Some(target_param) = params
                        .iter_mut()
                        .find(|p| p.id == rule.target_param_id || p.name == rule.target_param_id)
                    {
                        if target_param.value != *fixed_val {
                            target_param.value = fixed_val.clone();
                            pass_updated += 1;
                        }
                    }
                }
            }
        }

        total_updated += pass_updated;
        if pass_updated == 0 {
            break;
        }
    }

    total_updated
}

/// Enforces ETS <Assign> rules and parameter dependencies before diffing and memory serialization
pub fn synchronize_dependent_parameters(params: &mut [DeviceParameter]) -> usize {
    let mut updated_count = 0;

    // 1. Shutter up/down movement times synchronization (e.g. MDT AKU-B2UP, JAL, etc.)
    // If "Verfahrzeit für Auf/Ab" (P-26 / d_Verfahrzeit Auf/Ab) is 0 ("gleich") or not set to 1 ("unterschiedlich"),
    // then "Verfahrzeit Fahrtrichtung Ab" (P-28 / shutter_mdt_0) must match "Verfahrzeit" (P-27 / shutter_mudt_0).
    let is_different = params.iter().any(|p| {
        (p.name.starts_with("d_Verfahrzeit Auf/Ab") || (p.id.ends_with("_P-26") && !p.id.contains("MD-")))
            && (p.value == "1" || p.value.to_lowercase() == "unterschiedlich")
    });

    if !is_different {
        let mudt_val = params.iter().find(|p| {
            p.name.starts_with("shutter_mudt") || (p.id.ends_with("_P-27") && !p.id.contains("MD-"))
        }).map(|p| p.value.clone());

        if let Some(mudt) = mudt_val {
            for p in params.iter_mut() {
                if (p.name.starts_with("shutter_mdt") || (p.id.ends_with("_P-28") && !p.id.contains("MD-"))) && p.value != mudt {
                    p.value = mudt.clone();
                    updated_count += 1;
                }
            }
        }
    }

    updated_count
}

/// Synchronizes a KnxDevice by running its assign_rules first, and then fallback dependencies
pub fn synchronize_device_parameters(device: &mut KnxDevice) -> usize {
    let mut updated = evaluate_assign_rules(&mut device.parameters, &device.assign_rules);
    updated += synchronize_dependent_parameters(&mut device.parameters);
    updated
}

