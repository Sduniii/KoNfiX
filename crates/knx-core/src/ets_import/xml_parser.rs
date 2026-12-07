use super::{
    attr_unescaped, canonicalize_room_name, decode_ets_serial_number, extract_ko_number,
    extract_module_and_o_part, get_room_icon, infer_channel_target_room_id, infer_dpt_from_name,
    KnxprojCatalogContext, RawComObjectInstanceRef, RawDeviceInstance,
};
use crate::knxprod::{format_knxprod_dpt, infer_channels_from_product};
use crate::model::*;
use std::collections::HashMap;
use tracing::info;
use uuid::Uuid;

/// Parses ETS 0.xml content with catalog context
pub fn parse_ets_project_xml(
    xml: &str,
    project_name: &str,
    catalog: Option<&KnxprojCatalogContext>,
) -> Result<Project, String> {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    struct PendingKoLink {
        dev_id: Uuid,
        ko_number: u32,
        ko_id: String,
        links: String,
    }

    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);

    let building_id = Uuid::new_v4();
    let mut buildings = Vec::new();
    let mut floors = Vec::new();
    let mut rooms = Vec::new();
    let mut group_addresses = Vec::new();
    let mut devices = Vec::new();

    let mut current_building_id = building_id;
    let mut current_floor_id = Uuid::new_v4();
    let mut current_room_id: Option<Uuid> = None;
    let mut device_ref_to_room: HashMap<String, Uuid> = HashMap::new();

    let mut current_main_name = "Zentral".to_string();
    let mut current_mid_name = "Zentral".to_string();
    let mut ga_by_id: HashMap<String, (Uuid, String)> = HashMap::new();
    let mut dev_xml_ids: HashMap<Uuid, String> = HashMap::new();
    let mut pending_ko_links: Vec<PendingKoLink> = Vec::new();

    let mut current_area_addr = "1".to_string();
    let mut current_line_addr = "1".to_string();
    let mut current_device: Option<RawDeviceInstance> = None;

    let mut buf = Vec::new();

    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag_name.as_str() {
                    "Space" => {
                        let mut space_type = String::new();
                        let mut space_name = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Type" => space_type = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Name" => space_name = attr_unescaped(&attr.value),
                                _ => {}
                            }
                        }

                        if space_type == "Building" || space_type == "BuildingPart" {
                            let b_id = Uuid::new_v4();
                            current_building_id = b_id;
                            buildings.push(Building {
                                id: b_id,
                                name: if space_name.is_empty() { "Gebäude".to_string() } else { space_name },
                            });
                        } else if space_type == "Floor" {
                            let f_id = Uuid::new_v4();
                            current_floor_id = f_id;
                            let level = if space_name.contains("OG") || space_name.contains("Ober") {
                                1
                            } else if space_name.contains("KG") || space_name.contains("Keller") || space_name.contains("UG") {
                                -1
                            } else {
                                0
                            };
                            floors.push(Floor {
                                id: f_id,
                                building_id: current_building_id,
                                name: if space_name.is_empty() { "Erdgeschoss".to_string() } else { space_name },
                                level,
                            });
                        } else if space_type == "Room" && !space_name.is_empty() {
                            let r_id = Uuid::new_v4();
                            current_room_id = Some(r_id);
                            rooms.push(Room {
                                id: r_id,
                                floor_id: current_floor_id,
                                name: space_name.clone(),
                                icon: get_room_icon(&space_name).to_string(),
                            });
                        }
                    }
                    "DeviceInstanceRef" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"RefId" {
                                let ref_id = String::from_utf8_lossy(&attr.value).to_string();
                                if let Some(r_id) = current_room_id {
                                    device_ref_to_room.insert(ref_id, r_id);
                                }
                            }
                        }
                    }
                    "GroupRange" => {
                        let mut range_start = 0u16;
                        let mut range_end = 0u16;
                        let mut gr_name = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"RangeStart" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        range_start = s.parse::<u16>().unwrap_or(0);
                                    }
                                }
                                b"RangeEnd" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        range_end = s.parse::<u16>().unwrap_or(0);
                                    }
                                }
                                b"Name" => gr_name = attr_unescaped(&attr.value),
                                _ => {}
                            }
                        }
                        if range_end.saturating_sub(range_start) > 256
                            || (range_start.is_multiple_of(2048) && range_end > range_start.saturating_add(256))
                        {
                            if !gr_name.is_empty() {
                                current_main_name = gr_name;
                            }
                        } else if !gr_name.is_empty() {
                            current_mid_name = gr_name;
                        }
                    }
                    "GroupAddress" => {
                        let mut ga_addr = 0u16;
                        let mut ga_id = String::new();
                        let mut ga_name = String::new();
                        let mut ga_desc = String::new();
                        let mut dpt_str = String::new();
                        let mut ga_puid: Option<u32> = None;
                        let mut ga_unfiltered = false;

                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => ga_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Address" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        ga_addr = s.parse::<u16>().unwrap_or(0);
                                    }
                                }
                                b"Name" => ga_name = attr_unescaped(&attr.value),
                                b"Description" => ga_desc = attr_unescaped(&attr.value),
                                b"DatapointType" | b"DPTs" => dpt_str = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Puid" => ga_puid = String::from_utf8_lossy(&attr.value).parse::<u32>().ok(),
                                b"Unfiltered" => {
                                    let val = String::from_utf8_lossy(&attr.value);
                                    ga_unfiltered = val.eq_ignore_ascii_case("true") || val == "1";
                                }
                                _ => {}
                            }
                        }

                        if ga_addr > 0 {
                            let main = ((ga_addr >> 11) & 0x1F) as u8;
                            let mid = ((ga_addr >> 8) & 0x07) as u8;
                            let sub = (ga_addr & 0xFF) as u8;
                            let addr_str = format!("{}/{}/{}", main, mid, sub);

                            let effective_dpt = if dpt_str.is_empty() || dpt_str == "None" {
                                infer_dpt_from_name(&ga_name).to_string()
                            } else {
                                format_knxprod_dpt(&dpt_str)
                            };

                            let uuid = Uuid::new_v4();
                            ga_by_id.insert(ga_id.clone(), (uuid, addr_str.clone()));
                            if let Some(pos) = ga_id.find('_') {
                                ga_by_id.insert(ga_id[pos + 1..].to_string(), (uuid, addr_str.clone()));
                            }
                            if let Some(pos) = ga_id.rfind('_') {
                                ga_by_id
                                    .entry(ga_id[pos + 1..].to_string())
                                    .or_insert_with(|| (uuid, addr_str.clone()));
                            }

                            group_addresses.push(GroupAddress {
                                id: uuid,
                                address: addr_str,
                                main,
                                middle: mid,
                                sub,
                                name: ga_name,
                                dpt: effective_dpt,
                                description: if !ga_desc.is_empty() { ga_desc } else { format!("{} / {}", current_main_name, current_mid_name) },
                                origin_block_id: None,
                                origin_pin_name: None,
                                is_custom: true,
                                unfiltered: ga_unfiltered,
                                ets_ga_id: if ga_id.is_empty() { None } else { Some(ga_id.clone()) },
                                ets_puid: ga_puid,
                            });
                        }
                    }
                    "Area" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Address" {
                                current_area_addr = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "Line" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Address" {
                                current_line_addr = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "DeviceInstance" => {
                        let mut raw_dev = RawDeviceInstance::default();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => raw_dev.id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Address" => raw_dev.address = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Name" => raw_dev.name = attr_unescaped(&attr.value),
                                b"ProductRefId" => raw_dev.product_ref_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Hardware2ProgramRefId" => raw_dev.hardware2program_ref_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"LoadedImage" => raw_dev.loaded_image = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                b"CheckSums" => raw_dev.checksums = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                b"SerialNumber" => raw_dev.serial_number = decode_ets_serial_number(&String::from_utf8_lossy(&attr.value)),
                                b"Puid" => raw_dev.puid = String::from_utf8_lossy(&attr.value).parse::<u32>().ok(),
                                _ => {}
                            }
                        }
                        current_device = Some(raw_dev);
                    }
                    "ComObjectInstanceRef" => {
                        if let Some(dev) = current_device.as_mut() {
                            let mut raw_co = RawComObjectInstanceRef::default();
                            for attr in e.attributes().flatten() {
                                match attr.key.as_ref() {
                                    b"RefId" => raw_co.ref_id = String::from_utf8_lossy(&attr.value).to_string(),
                                    b"Text" => raw_co.text = attr_unescaped(&attr.value),
                                    b"FunctionText" => raw_co.function_text = attr_unescaped(&attr.value),
                                    b"DatapointType" => raw_co.dpt = String::from_utf8_lossy(&attr.value).to_string(),
                                    b"Links" => raw_co.links = String::from_utf8_lossy(&attr.value).to_string(),
                                    b"CommunicationFlag" => raw_co.communication_flag = Some(attr.value.as_ref() == b"Enabled"),
                                    b"ReadFlag" => raw_co.read_flag = Some(attr.value.as_ref() == b"Enabled"),
                                    b"WriteFlag" => raw_co.write_flag = Some(attr.value.as_ref() == b"Enabled"),
                                    b"TransmitFlag" => raw_co.transmit_flag = Some(attr.value.as_ref() == b"Enabled"),
                                    b"UpdateFlag" => raw_co.update_flag = Some(attr.value.as_ref() == b"Enabled"),
                                    _ => {}
                                }
                            }
                            dev.cos.push(raw_co);
                        }
                    }
                    "ParameterInstanceRef" => {
                        if let Some(dev) = current_device.as_mut() {
                            let mut pref_id = String::new();
                            let mut pval = String::new();
                            for attr in e.attributes().flatten() {
                                match attr.key.as_ref() {
                                    b"RefId" => pref_id = String::from_utf8_lossy(&attr.value).to_string(),
                                    b"Value" => pval = attr_unescaped(&attr.value),
                                    _ => {}
                                }
                            }
                            if !pref_id.is_empty() {
                                dev.params.push((pref_id, pval));
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "Space" {
                    if current_room_id.is_some() {
                        current_room_id = None;
                    }
                } else if tag_name == "DeviceInstance" {
                    if let Some(dev) = current_device.take() {
                        let ia = format!("{}.{}.{}", current_area_addr, current_line_addr, dev.address);
                        let dev_id = Uuid::new_v4();
                        dev_xml_ids.insert(dev_id, dev.id.clone());
                        let room_id = device_ref_to_room.get(&dev.id).copied();

                        // Find product & app program in catalog context
                        let prod_info = catalog.and_then(|c| c.hardware_products.get(&dev.product_ref_id));
                        let app_ref = catalog.and_then(|c| c.hardware2program.get(&dev.hardware2program_ref_id));
                        let app_info = app_ref.and_then(|r| catalog.and_then(|c| c.app_programs.get(r)));

                        let dev_name = if !dev.name.is_empty() {
                            dev.name.clone()
                        } else if let Some(p) = prod_info {
                            if !p.german_text.is_empty() {
                                p.german_text.clone()
                            } else if !p.text.is_empty() {
                                p.text.clone()
                            } else {
                                p.hardware_name.clone()
                            }
                        } else {
                            format!("KNX Gerät {}", ia)
                        };

                        let model = prod_info.map(|p| p.order_number.clone()).unwrap_or_default();
                        let manufacturer = prod_info.map(|p| p.manufacturer_name.clone()).unwrap_or_else(|| {
                            let mfr_id = dev.product_ref_id.split('_').next().unwrap_or("");
                            if !mfr_id.is_empty() {
                                catalog.and_then(|c| c.manufacturers.get(mfr_id)).cloned().unwrap_or_else(|| {
                                    crate::knxprod::lookup_knx_manufacturer(mfr_id)
                                })
                            } else {
                                "Unbekannter Hersteller".to_string()
                            }
                        });
                        let mask_version = app_info.map(|a| a.mask_version.clone());
                        let app_program_name = app_info.map(|a| a.name.clone());
                        let bus_current = prod_info.map(|p| p.bus_current_ma);

                        // Communication objects
                        let mut cos = app_info.map(|a| a.communication_objects.clone()).unwrap_or_default();

                        for raw_co in &dev.cos {
                            let mut matched_idx = cos.iter().position(|c| c.id == raw_co.ref_id);

                            if matched_idx.is_none() {
                                matched_idx = cos.iter().position(|c| {
                                    (c.id.len() < raw_co.ref_id.len() && raw_co.ref_id.ends_with(&format!("_{}", c.id)))
                                        || (raw_co.ref_id.len() < c.id.len() && c.id.ends_with(&format!("_{}", raw_co.ref_id)))
                                });
                            }

                            if matched_idx.is_none() {
                                let (mod_part_opt, o_part_opt) = extract_module_and_o_part(&raw_co.ref_id);
                                if let (Some(mod_part), Some(o_part)) = (mod_part_opt.as_ref(), o_part_opt.as_ref()) {
                                    let combined = format!("{}_{}", mod_part, o_part);
                                    matched_idx = cos.iter().position(|c| {
                                        c.id == combined || c.id.ends_with(&format!("_{}", combined))
                                    });
                                }
                                if matched_idx.is_none() {
                                    if let Some(o_part) = o_part_opt {
                                        matched_idx = cos.iter().position(|c| c.id == o_part || c.id.ends_with(&format!("_{}", o_part)));
                                    }
                                }
                            }

                            let num = extract_ko_number(&raw_co.ref_id);
                            if matched_idx.is_none() {
                                if let Some(n) = num {
                                    matched_idx = cos.iter().position(|c| c.number == n);
                                }
                            }

                            let co = if let Some(idx) = matched_idx {
                                &mut cos[idx]
                            } else {
                                let new_co = CommunicationObject {
                                    id: raw_co.ref_id.clone(),
                                    number: num.unwrap_or(0),
                                    name: raw_co.ref_id.clone(),
                                    object_text: raw_co.text.clone(),
                                    object_text_en: None,
                                    function_text: raw_co.function_text.clone(),
                                    function_text_en: None,
                                    dpt: if !raw_co.dpt.is_empty() { format_knxprod_dpt(&raw_co.dpt) } else { String::new() },
                                    object_size: String::new(),
                                    flags: ComObjectFlags::default(),
                                    group_address_ids: vec![],
                                    group_addresses: vec![],
                                    depends_on: None,
                                    dynamic_variants: vec![],
                                };
                                cos.push(new_co);
                                cos.last_mut().unwrap()
                            };

                            if !raw_co.text.is_empty() {
                                co.object_text = raw_co.text.clone();
                            }
                            if !raw_co.function_text.is_empty() {
                                co.function_text = raw_co.function_text.clone();
                            }
                            if !raw_co.dpt.is_empty() {
                                co.dpt = format_knxprod_dpt(&raw_co.dpt);
                            }
                            if let Some(cf) = raw_co.communication_flag { co.flags.communication = cf; }
                            if let Some(rf) = raw_co.read_flag { co.flags.read = rf; }
                            if let Some(wf) = raw_co.write_flag { co.flags.write = wf; }
                            if let Some(tf) = raw_co.transmit_flag { co.flags.transmit = tf; }
                            if let Some(uf) = raw_co.update_flag { co.flags.update = uf; }

                            if !raw_co.links.is_empty() {
                                pending_ko_links.push(PendingKoLink {
                                    dev_id,
                                    ko_number: co.number,
                                    ko_id: co.id.clone(),
                                    links: raw_co.links.clone(),
                                });
                            }
                        }

                        cos.sort_by_key(|c| c.number);

                        // Parameters
                        let mut params = app_info.map(|a| a.parameters.clone()).unwrap_or_default();
                        for (pref_id, pval) in &dev.params {
                            let base_id = if let Some(pos) = pref_id.rfind("_R-") {
                                &pref_id[..pos]
                            } else {
                                pref_id.as_str()
                            };

                            let resolved_target_id = app_info
                                .and_then(|a| a.pref_to_param.get(pref_id))
                                .map(|s| s.as_str());

                            if let Some(p) = params.iter_mut().find(|p| {
                                if let Some(rid) = resolved_target_id {
                                    if p.id == rid {
                                        return true;
                                    }
                                }
                                if p.id == base_id {
                                    return true;
                                }
                                (p.id.len() < base_id.len() && base_id.ends_with(&format!("_{}", p.id)))
                                    || (base_id.len() < p.id.len() && p.id.ends_with(&format!("_{}", base_id)))
                            }) {
                                p.value = pval.clone();
                            }
                        }

                        // Channels
                        let mut channels = infer_channels_from_product(&model, &dev_name, &cos);
                        for (_pref_id, pval) in &dev.params {
                            if pval.starts_with("HK") || pval.contains("Rolladen") || pval.contains("Jalousie") || pval.contains("Licht") {
                                if pval.starts_with("HK") && pval.len() > 3 {
                                    if let Ok(ch_num) = pval[2..3].parse::<usize>() {
                                        if ch_num > 0 && ch_num <= channels.len() {
                                            channels[ch_num - 1].name = pval.clone();
                                        }
                                    }
                                } else if !channels.is_empty() {
                                    channels[0].name = pval.clone();
                                }
                            }
                        }

                        for ch in &mut channels {
                            ch.device_id = dev_id;
                            ch.room_id = room_id;
                        }

                        devices.push(KnxDevice {
                            id: dev_id,
                            individual_address: ia,
                            manufacturer,
                            model,
                            name: dev_name,
                            room_id,
                            channels,
                            position: None,
                            order_number: prod_info.map(|p| p.order_number.clone()),
                            application_program: app_program_name,
                            mask_version,
                            bus_current_ma: bus_current,
                            communication_objects: cos,
                            parameters: params,
                            assign_rules: app_info.map(|a| a.assign_rules.clone()).unwrap_or_default(),
                            visible_ko_numbers: Vec::new(),
                            last_flashed_state: None,
                            security: dev.serial_number.clone().map(|sn| crate::model::KnxDataSecureConfig {
                                is_secure_enabled: false,
                                serial_number: Some(sn),
                                fdsk: None,
                                tool_key: None,
                                sequence_number: 0,
                            }),
                            loaded_image: dev.loaded_image.clone(),
                            checksums: dev.checksums.clone(),
                            ets_device_id: Some(dev.id.clone()),
                            product_ref_id: if dev.product_ref_id.is_empty() { None } else { Some(dev.product_ref_id.clone()) },
                            hardware2program_ref_id: if dev.hardware2program_ref_id.is_empty() { None } else { Some(dev.hardware2program_ref_id.clone()) },
                            ets_puid: dev.puid,
                        });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("XML-Parsing Fehler in 0.xml: {:?}", e)),
            _ => {}
        }
        buf.clear();
    }

    // Associate devices with rooms if rooms were parsed after devices (Locations is after Topology in ETS 0.xml)
    for dev in &mut devices {
        if dev.room_id.is_none() {
            if let Some(xml_id) = dev_xml_ids.get(&dev.id) {
                if let Some(r_id) = device_ref_to_room.get(xml_id) {
                    dev.room_id = Some(*r_id);
                }
            }
        }
        let dev_room = dev.room_id;
        for ch in &mut dev.channels {
            ch.room_id = infer_channel_target_room_id(&ch.name, &rooms, dev_room);
        }
    }

    // Resolve KO links to GroupAddresses (now that ga_by_id is fully populated from <GroupAddresses>)
    for pending in &pending_ko_links {
        if let Some(dev) = devices.iter_mut().find(|d| d.id == pending.dev_id) {
            if let Some(co) = dev.communication_objects.iter_mut().find(|c| c.number == pending.ko_number || c.id == pending.ko_id) {
                for link_token in pending.links.split_whitespace() {
                    if let Some((ga_id, ga_addr)) = ga_by_id.get(link_token) {
                        if !co.group_addresses.contains(ga_addr) {
                            co.group_addresses.push(ga_addr.clone());
                        }
                        if !co.group_address_ids.contains(ga_id) {
                            co.group_address_ids.push(*ga_id);
                        }
                    }
                }
            }
        }
    }

    // Initialize last_flashed_state snapshot for imported devices, as they represent the programmed state in the physical installation
    let import_time = chrono::Utc::now();
    for dev in &mut devices {
        let gas: Vec<String> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().cloned()).collect();
        let assocs: Vec<(u32, String)> = dev.communication_objects.iter().flat_map(|k| k.group_addresses.iter().map(move |ga| (k.number, ga.clone()))).collect();
        let params: HashMap<String, String> = dev.parameters.iter().map(|p| (p.id.clone(), p.value.clone())).collect();
        dev.last_flashed_state = Some(DeviceFlashedSnapshot {
            individual_address: dev.individual_address.clone(),
            group_addresses: gas,
            associations: assocs,
            parameters: params,
            flashed_at: import_time,
        });
    }

    // Sort devices by individual address (1.1.1 .. 1.1.16)
    devices.sort_by(|a, b| {
        let parse_ia = |s: &str| -> (u8, u8, u8) {
            let parts: Vec<u8> = s.split('.').filter_map(|p| p.parse::<u8>().ok()).collect();
            (parts.first().copied().unwrap_or(0), parts.get(1).copied().unwrap_or(0), parts.get(2).copied().unwrap_or(0))
        };
        parse_ia(&a.individual_address).cmp(&parse_ia(&b.individual_address))
    });

    if buildings.is_empty() {
        buildings.push(Building {
            id: building_id,
            name: "Haus".to_string(),
        });
    }

    if floors.is_empty() {
        current_floor_id = Uuid::new_v4();
        floors.push(Floor {
            id: current_floor_id,
            building_id,
            name: "Erdgeschoss".to_string(),
            level: 0,
        });
    }

    let default_floor_id = floors[0].id;

    // Fallback: discover rooms from group address "|Room| Function" ONLY if 0.xml contained NO rooms
    if rooms.is_empty() {
        let mut room_by_name: HashMap<String, Uuid> = HashMap::new();
        for ga in &group_addresses {
            if ga.name.starts_with('|') {
                if let Some(end_idx) = ga.name[1..].find('|') {
                    let r_raw = ga.name[1..1 + end_idx].trim();
                    let (canonical_r, _) = canonicalize_room_name(r_raw);
                    if !room_by_name.contains_key(&canonical_r) && !canonical_r.is_empty() {
                        let r_id = Uuid::new_v4();
                        room_by_name.insert(canonical_r.clone(), r_id);
                        rooms.push(Room {
                            id: r_id,
                            floor_id: default_floor_id,
                            name: canonical_r.clone(),
                            icon: get_room_icon(&canonical_r).to_string(),
                        });
                    }
                }
            }
        }
    }

    if rooms.is_empty() {
        rooms.push(Room {
            id: Uuid::new_v4(),
            floor_id: default_floor_id,
            name: "Erdgeschoss".to_string(),
            icon: "home".to_string(),
        });
    }

    // Auto-generate functional blocks & wires
    let mut blocks = Vec::new();
    let mut connections = Vec::new();

    // 1. BlindController blocks for blinds
    let blind_devices: Vec<&KnxDevice> = devices.iter()
        .filter(|d| d.model.contains("AKU") || d.model.contains("JAL") || d.name.to_lowercase().contains("rolladen") || d.name.to_lowercase().contains("jalousie"))
        .collect();

    if !blind_devices.is_empty() {
        for (i, dev) in blind_devices.iter().enumerate() {
            let block_id = Uuid::new_v4();
            let mut block_name = dev.name.clone();
            if block_name.starts_with("Rolladensteuerung ") {
                block_name = format!("Jalousie {}", &block_name["Rolladensteuerung ".len()..]);
            } else if !block_name.starts_with("Jalousie") {
                block_name = format!("Jalousie {}", block_name);
            }

            let move_ga = dev.communication_objects.iter()
                .find(|c| c.function_text.contains("Auf/Ab") || c.function_text.contains("Schalten") || c.number == 1 || c.number == 31)
                .and_then(|c| c.group_address_ids.first().copied());

            let stop_ga = dev.communication_objects.iter()
                .find(|c| c.function_text.contains("Stop") || c.function_text.contains("Lamelle") || c.function_text.contains("Schritt") || c.number == 2 || c.number == 33)
                .and_then(|c| c.group_address_ids.first().copied());

            let pos_ga = dev.communication_objects.iter()
                .find(|c| c.function_text.contains("Position") && !c.function_text.contains("Status"))
                .and_then(|c| c.group_address_ids.first().copied());

            blocks.push(FunctionBlock {
                id: block_id,
                name: block_name,
                block_type: FunctionBlockType::BlindController,
                room_id: dev.room_id,
                position: Position { x: 480.0, y: 120.0 + (i as f64 * 160.0) },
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
                    BlockPin {
                        id: format!("{}-in-pos", block_id),
                        name: "in-pos".to_string(),
                        description: "Soll-Position (0-100%)".to_string(),
                        dpt: DptType::Dpt5_001,
                        direction: PinDirection::Input,
                        group_address_id: pos_ga,
                    },
                    BlockPin {
                        id: format!("{}-in-alarm", block_id),
                        name: "alarm".to_string(),
                        description: "Windalarm Sicherheitsfahrt".to_string(),
                        dpt: DptType::Dpt1_005,
                        direction: PinDirection::Input,
                        group_address_id: None,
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

    // 2. Weather & Astro
    let wind_ga = group_addresses.iter().find(|g| g.name.contains("Wind") && (g.name.contains("Avg") || g.name.contains("Bresser"))).map(|g| g.id);
    let rain_ga = group_addresses.iter().find(|g| g.name.contains("Regen")).map(|g| g.id);
    let lux_ga = group_addresses.iter().find(|g| g.name.contains("Lichtintensität") || g.name.contains("Helligkeit")).map(|g| g.id);
    let temp_ga = group_addresses.iter().find(|g| g.name.contains("Temperatur") && (g.name.contains("Bresser") || g.name.contains("Aussen"))).map(|g| g.id);

    if wind_ga.is_some() || lux_ga.is_some() {
        let astro_id = Uuid::new_v4();
        let target_room_id = blocks.iter()
            .find(|b| b.block_type == FunctionBlockType::BlindController)
            .and_then(|b| b.room_id)
            .or_else(|| rooms.iter().find(|r| r.name == "Wohnen 1").map(|r| r.id))
            .or_else(|| rooms.first().map(|r| r.id));

        blocks.push(FunctionBlock {
            id: astro_id,
            name: "Astro & Sonnenschutz".to_string(),
            block_type: FunctionBlockType::AstroSunProtection,
            room_id: target_room_id,
            position: Position { x: 50.0, y: 120.0 },
            inputs: vec![
                BlockPin {
                    id: format!("{}-in-wind", astro_id),
                    name: "wind_speed".to_string(),
                    description: "Bresser Windgeschwindigkeit".to_string(),
                    dpt: DptType::Dpt9_001,
                    direction: PinDirection::Input,
                    group_address_id: wind_ga,
                },
                BlockPin {
                    id: format!("{}-in-lux", astro_id),
                    name: "brightness".to_string(),
                    description: "Bresser Helligkeit".to_string(),
                    dpt: DptType::Dpt9_001,
                    direction: PinDirection::Input,
                    group_address_id: lux_ga,
                },
                BlockPin {
                    id: format!("{}-in-rain", astro_id),
                    name: "rain".to_string(),
                    description: "Bresser Regen".to_string(),
                    dpt: DptType::Dpt1_001,
                    direction: PinDirection::Input,
                    group_address_id: rain_ga,
                },
                BlockPin {
                    id: format!("{}-in-temp", astro_id),
                    name: "temp".to_string(),
                    description: "Bresser Außentemperatur".to_string(),
                    dpt: DptType::Dpt9_001,
                    direction: PinDirection::Input,
                    group_address_id: temp_ga,
                },
            ],
            outputs: vec![
                BlockPin {
                    id: format!("{}-out-alarm", astro_id),
                    name: "wind_alarm".to_string(),
                    description: "Windalarm Sicherheitsfahrt".to_string(),
                    dpt: DptType::Dpt1_005,
                    direction: PinDirection::Output,
                    group_address_id: None,
                },
                BlockPin {
                    id: format!("{}-out-sun", astro_id),
                    name: "sun_active".to_string(),
                    description: "Sonnenschutz aktiv".to_string(),
                    dpt: DptType::Dpt1_001,
                    direction: PinDirection::Output,
                    group_address_id: None,
                },
                BlockPin {
                    id: format!("{}-out-pos", astro_id),
                    name: "target_pos".to_string(),
                    description: "Soll-Position Jalousie".to_string(),
                    dpt: DptType::Dpt5_001,
                    direction: PinDirection::Output,
                    group_address_id: None,
                },
            ],
            parameters: serde_json::json!({
                "facade_orientation_deg": 180.0,
                "wind_alarm_threshold": 12.0,
                "sun_brightness_threshold": 35000.0,
                "sun_elevation_min": 10.0,
                "blind_protection_pos": 80,
                "blade_protection_pos": 45,
            }),
            state: serde_json::json!({
                "wind_speed": 3.2,
                "rain": false,
                "brightness": 42000,
                "temp": 22.4,
                "is_wind_alarm": false,
                "is_sun_protecting": false,
                "target_pos": 0,
                "calculated_azimuth": 183.4,
                "calculated_elevation": 60.9,
                "solar_direction": "Süd (S)",
            }),
        });

        // Wire Astro block to the first blind in that room
        if let Some(blind_block) = blocks.iter().find(|b| b.block_type == FunctionBlockType::BlindController && b.room_id == target_room_id) {
            connections.push(WireConnection {
                id: Uuid::new_v4(),
                from_node_id: astro_id,
                from_pin: "target_pos".to_string(),
                to_node_id: blind_block.id,
                to_pin: "in-pos".to_string(),
            });
            connections.push(WireConnection {
                id: Uuid::new_v4(),
                from_node_id: astro_id,
                from_pin: "wind_alarm".to_string(),
                to_node_id: blind_block.id,
                to_pin: "alarm".to_string(),
            });
        }

        // 3. SceneController & LightController in target room
        if let Some(target_room_id) = target_room_id {
            let sc_id = Uuid::new_v4();
            let light_id = Uuid::new_v4();

            let led_ga = group_addresses.iter()
                .find(|g| g.name.contains("LED") && g.name.contains("schalten"))
                .map(|g| g.id);

            blocks.push(FunctionBlock {
                id: sc_id,
                name: "Lichtszenen & Stimmungen".to_string(),
                block_type: FunctionBlockType::SceneController,
                room_id: Some(target_room_id),
                position: Position { x: 50.0, y: 440.0 },
                inputs: vec![
                    BlockPin {
                        id: format!("{}-in-trig", sc_id),
                        name: "trig".to_string(),
                        description: "Szene weiterschalten".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Input,
                        group_address_id: None,
                    },
                    BlockPin {
                        id: format!("{}-in-prev", sc_id),
                        name: "prev".to_string(),
                        description: "Vorherige Szene".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Input,
                        group_address_id: None,
                    },
                    BlockPin {
                        id: format!("{}-in-scene", sc_id),
                        name: "scene".to_string(),
                        description: "Szene Direktanwahl".to_string(),
                        dpt: DptType::Dpt18_001,
                        direction: PinDirection::Input,
                        group_address_id: None,
                    },
                    BlockPin {
                        id: format!("{}-in-all-off", sc_id),
                        name: "all_off".to_string(),
                        description: "Alles Aus".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Input,
                        group_address_id: None,
                    },
                ],
                outputs: vec![
                    BlockPin {
                        id: format!("{}-out-scene", sc_id),
                        name: "scene_ctrl".to_string(),
                        description: "Szenensteuerung".to_string(),
                        dpt: DptType::Dpt18_001,
                        direction: PinDirection::Output,
                        group_address_id: None,
                    },
                    BlockPin {
                        id: format!("{}-out-all-off", sc_id),
                        name: "all_off".to_string(),
                        description: "Alles Aus Status".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Output,
                        group_address_id: None,
                    },
                    BlockPin {
                        id: format!("{}-out-ch1-val", sc_id),
                        name: "ch1_val".to_string(),
                        description: "Kreis 1 Dimmwert".to_string(),
                        dpt: DptType::Dpt5_001,
                        direction: PinDirection::Output,
                        group_address_id: None,
                    },
                ],
                parameters: serde_json::json!({
                    "fade_time_sec": 1.5,
                    "circuits": [
                        { "id": "c1", "name": "LED Fenster", "type": "dimmer", "color": "#f59e0b" },
                        { "id": "c2", "name": "LED Esstisch", "type": "dimmer", "color": "#ec4899" }
                    ],
                    "scenes": [
                        { "no": 1, "name": "Normal / Hell", "icon": "☀️", "fade_time": 1.5, "values": { "c1": 90, "c2": 70 } },
                        { "no": 2, "name": "Kochen / Essen", "icon": "🍳", "fade_time": 1.5, "values": { "c1": 100, "c2": 80 } },
                        { "no": 3, "name": "TV / Relax", "icon": "🍿", "fade_time": 2.0, "values": { "c1": 0, "c2": 25 } },
                        { "no": 4, "name": "Nacht / Orientierung", "icon": "🌙", "fade_time": 2.5, "values": { "c1": 0, "c2": 10 } },
                        { "no": 5, "name": "Alles Aus", "icon": "🌑", "fade_time": 1.0, "values": { "c1": 0, "c2": 0 } }
                    ]
                }),
                state: serde_json::json!({
                    "active_scene": 1,
                    "scene_name": "Normal / Hell",
                    "scene_icon": "☀️",
                    "fader_values": { "c1": 90, "c2": 70 },
                    "is_all_off": false
                }),
            });

            blocks.push(FunctionBlock {
                id: light_id,
                name: "LED Beleuchtung".to_string(),
                block_type: FunctionBlockType::LightController,
                room_id: Some(target_room_id),
                position: Position { x: 480.0, y: 440.0 },
                inputs: vec![
                    BlockPin {
                        id: format!("{}-in-t", light_id),
                        name: "t".to_string(),
                        description: "Taster-Eingang".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Input,
                        group_address_id: led_ga,
                    },
                    BlockPin {
                        id: format!("{}-in-val", light_id),
                        name: "val".to_string(),
                        description: "Dimmwert (0-100%)".to_string(),
                        dpt: DptType::Dpt5_001,
                        direction: PinDirection::Input,
                        group_address_id: None,
                    },
                ],
                outputs: vec![
                    BlockPin {
                        id: format!("{}-out-sw", light_id),
                        name: "sw".to_string(),
                        description: "Schalten".to_string(),
                        dpt: DptType::Dpt1_001,
                        direction: PinDirection::Output,
                        group_address_id: led_ga,
                    },
                ],
                parameters: serde_json::json!({}),
                state: serde_json::json!({
                    "is_on": true,
                    "brightness": 90
                }),
            });

            connections.push(WireConnection {
                id: Uuid::new_v4(),
                from_node_id: sc_id,
                from_pin: "ch1_val".to_string(),
                to_node_id: light_id,
                to_pin: "val".to_string(),
            });
        }
    }

    // 4. ClimateController blocks for heating
    let heating_dev_pos = devices.iter().position(|d| d.model.contains("AKH") || d.name.contains("Heizung"));
    if let Some(h_idx) = heating_dev_pos {
        let heating_channels = devices[h_idx].channels.clone();
        for (idx, ch) in heating_channels.iter().enumerate() {
            if ch.channel_type == ChannelType::HeatingOutput {
                let target_room_id = rooms.iter()
                    .find(|r| ch.name.to_lowercase().contains(&r.name.to_lowercase()))
                    .map(|r| r.id)
                    .or_else(|| rooms.iter().find(|r| r.name == "Wohnen 1").map(|r| r.id))
                    .or(ch.room_id);

                let cur_temp_ga = group_addresses.iter()
                    .find(|g| g.name.contains("Temperatur") && (g.name.contains("Esstisch") || g.name.contains("Wohn") || g.name.contains("HK1")) && !g.name.contains("Bresser") && !g.name.contains("Aussen"))
                    .map(|g| g.id);

                let set_temp_ga = group_addresses.iter()
                    .find(|g| g.name.contains("Sollwert") && !g.name.contains("verschiebung") && (g.name.contains("Esstisch") || g.name.contains("Wohn") || g.name.contains("HK1")))
                    .map(|g| g.id);

                let valve_ga = group_addresses.iter()
                    .find(|g| g.name.contains("Stellwert") && !g.name.contains("Status") && (g.name.contains("Esstisch") || g.name.contains("Wohn") || g.name.contains("HK1")))
                    .map(|g| g.id);

                let blk_id = Uuid::new_v4();
                blocks.push(FunctionBlock {
                    id: blk_id,
                    name: format!("Klima {}", ch.name),
                    block_type: FunctionBlockType::ClimateController,
                    room_id: target_room_id,
                    position: Position { x: 820.0, y: 140.0 + (idx as f64 * 220.0) },
                    inputs: vec![
                        BlockPin {
                            id: format!("{}-in-t-act", blk_id),
                            name: "t_act".to_string(),
                            description: "Ist-Temperatur (Sensor)".to_string(),
                            dpt: DptType::Dpt9_001,
                            direction: PinDirection::Input,
                            group_address_id: cur_temp_ga,
                        },
                        BlockPin {
                            id: format!("{}-in-t-set", blk_id),
                            name: "t_set".to_string(),
                            description: "Soll-Temperatur".to_string(),
                            dpt: DptType::Dpt9_001,
                            direction: PinDirection::Input,
                            group_address_id: set_temp_ga,
                        },
                    ],
                    outputs: vec![
                        BlockPin {
                            id: format!("{}-out-valve", blk_id),
                            name: "valve".to_string(),
                            description: "Stellwert Ventil (0-100%)".to_string(),
                            dpt: DptType::Dpt5_001,
                            direction: PinDirection::Output,
                            group_address_id: valve_ga,
                        },
                    ],
                    parameters: serde_json::json!({
                        "comfort_temp": 21.5,
                        "eco_temp": 19.0,
                    }),
                    state: serde_json::json!({
                        "target_temp": 21.5,
                        "act_temp": 21.2,
                        "valve_pwm": 35,
                    }),
                });

                // Place Taster channel and wire to ClimateController for the first room circuit
                if idx == 0 {
                    if let Some(taster_dev) = devices.iter_mut().find(|d| d.individual_address == "1.1.5" || d.name.contains("Taster WZ Esstisch")) {
                        if let Some(t_ch) = taster_dev.channels.first_mut() {
                            t_ch.position = Some(Position { x: 440.0, y: 160.0 });
                            t_ch.room_id = target_room_id;
                            let t_ch_id = t_ch.id;

                            connections.push(WireConnection {
                                id: Uuid::new_v4(),
                                from_node_id: t_ch_id,
                                from_pin: "out".to_string(),
                                to_node_id: blk_id,
                                to_pin: "t_act".to_string(),
                            });
                        }
                    }
                }
            }
        }
    }

    // 1. Auto-generate visible_ko_numbers and layout for devices
    let mut sensor_y = 60.0;
    let mut actuator_y = 60.0;

    for dev in &mut devices {
        // Active pins: only KOs linked to at least one GA
        let active_kos: Vec<u32> = dev
            .communication_objects
            .iter()
            .filter(|k| !k.group_addresses.is_empty() || !k.group_address_ids.is_empty())
            .map(|k| k.number)
            .collect();
        dev.visible_ko_numbers = active_kos;

        let name_lower = dev.name.to_lowercase();
        let model_lower = dev.model.to_lowercase();

        // Distinct classification: True sensors vs Actuators vs Gateway
        let is_sensor = name_lower.contains("taster")
            || model_lower.contains("taster")
            || name_lower.contains("wetter")
            || name_lower.contains("sensor")
            || name_lower.contains("präsenz")
            || name_lower.contains("bewegung");

        let is_gateway = name_lower.contains("ip interface") || model_lower.contains("ip000") || name_lower.contains("schnittstelle");

        // Estimated height: Header (70px) + pins (each 38px) + padding (30px)
        let est_height = 80.0 + (dev.visible_ko_numbers.len().max(1) as f64) * 38.0 + 30.0;

        if is_sensor || is_gateway {
            dev.position = Some(Position {
                x: 80.0,
                y: sensor_y,
            });
            sensor_y += est_height + 40.0;
        } else {
            dev.position = Some(Position {
                x: 1180.0,
                y: actuator_y,
            });
            actuator_y += est_height + 40.0;
        }
    }

    // 2. Auto-Wiring: For each GA, connect sender KOs to receiver KOs
    for ga in &group_addresses {
        // Find all (device_id, ko) that have this GA
        let mut endpoints: Vec<(Uuid, u32, bool)> = Vec::new();
        for dev in &devices {
            let is_sensor_device = dev.name.to_lowercase().contains("taster")
                || dev.model.to_lowercase().contains("taster")
                || dev.name.to_lowercase().contains("wetter")
                || dev.name.to_lowercase().contains("sensor");

            for ko in &dev.communication_objects {
                if ko.group_addresses.contains(&ga.address)
                    || ko.group_address_ids.contains(&ga.id)
                {
                    // A true sender has transmit=true and write=false
                    // Receivers have write=true
                    let is_sender = if is_sensor_device {
                        ko.flags.transmit && !ko.flags.write
                    } else {
                        // Actuator status output or Gateway broadcast
                        ko.flags.transmit && !ko.flags.write
                    };
                    endpoints.push((dev.id, ko.number, is_sender));
                }
            }
        }

        if endpoints.len() < 2 {
            continue;
        }

        let senders: Vec<_> = endpoints.iter().filter(|e| e.2).cloned().collect();
        let receivers: Vec<_> = endpoints.iter().filter(|e| !e.2).cloned().collect();

        if !senders.is_empty() && !receivers.is_empty() {
            for s in &senders {
                for r in &receivers {
                    if s.0 != r.0 || s.1 != r.1 {
                        // Never wire pushbutton/sensor directly to pushbutton/sensor
                        let is_input_device = |dev_id: Uuid| -> bool {
                            devices.iter().find(|d| d.id == dev_id).map(|d| {
                                let name_lower = d.name.to_lowercase();
                                name_lower.contains("taster") || name_lower.contains("sensor") || name_lower.contains("pushbutton") || name_lower.contains("button")
                                    || d.channels.iter().any(|ch| ch.channel_type == ChannelType::PushButtonInput)
                            }).unwrap_or(false)
                        };
                        if is_input_device(s.0) && is_input_device(r.0) {
                            continue;
                        }

                        let from_pin = format!("ko-{}", s.1);
                        let to_pin = format!("ko-{}", r.1);
                        if !connections.iter().any(|c| {
                            c.from_node_id == s.0 && c.from_pin == from_pin && c.to_node_id == r.0 && c.to_pin == to_pin
                        }) {
                            connections.push(WireConnection {
                                id: Uuid::new_v4(),
                                from_node_id: s.0,
                                from_pin,
                                to_node_id: r.0,
                                to_pin,
                            });
                        }
                    }
                }
            }
        }
    }

    info!(
        "ETS 0.xml Import erfolgreich: {} Gruppenadressen, {} Räume, {} Geräte, {} Blöcke, {} Verbindungen",
        group_addresses.len(),
        rooms.len(),
        devices.len(),
        blocks.len(),
        connections.len()
    );

    let mut project = Project {
        id: Uuid::new_v4(),
        name: project_name.to_string(),
        ga_scheme: GaScheme::TradeRoomFunction,
        buildings,
        floors,
        rooms,
        devices,
        blocks,
        connections,
        group_addresses,
        topology: None,
        ..Default::default()
    };
    crate::topology::TopologyManager::ensure_topology(&mut project);
    Ok(project)
}

