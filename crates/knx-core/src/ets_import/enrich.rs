use super::{
    decode_ets_serial_number, derive_ets6_key, extract_catalog_context, RawAppProgramInfo,
};
use crate::model::*;
use std::collections::HashMap;
use uuid::Uuid;

pub fn enrich_project_from_knxproj(
    project: &mut Project,
    file_bytes: &[u8],
    password: Option<&str>,
) -> Result<usize, String> {
    use std::io::Cursor;
    let reader = Cursor::new(file_bytes);
    let mut outer_zip = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Ungültiges .knxproj Archiv: {}", e))?;

    let catalog_ctx = extract_catalog_context(&mut outer_zip);

    // Try extracting 0.xml to get device images and serial numbers
    let mut dev_images: HashMap<String, (String, Option<String>)> = HashMap::new(); // IA -> (LoadedImage, CheckSums)
    let mut dev_images_by_name: HashMap<String, (String, Option<String>)> = HashMap::new();
    let mut dev_serials: HashMap<String, String> = HashMap::new(); // IA -> Serial
    let mut dev_serials_by_name: HashMap<String, String> = HashMap::new();
    let mut dev_products: HashMap<String, (String, String, Option<u32>, Option<String>)> = HashMap::new(); // IA -> (prod_ref, h2p_ref, puid, dev_id)
    let mut dev_products_by_name: HashMap<String, (String, String, Option<u32>, Option<String>)> = HashMap::new();

    // Look for P-XXXX.zip OR direct unencrypted P-XXXX/0.xml in outer zip
    let mut p_zip_name = None;
    let mut direct_project_id = None;
    for i in 0..outer_zip.len() {
        if let Ok(f) = outer_zip.by_index(i) {
            let name = f.name().to_string();
            if name.starts_with("P-") && name.ends_with(".zip") {
                p_zip_name = Some(name);
                break;
            } else if name.starts_with("P-") && (name.ends_with("/0.xml") || name.ends_with("\\0.xml")) {
                let pid = name.split(['/', '\\']).next().unwrap_or("P-0425");
                direct_project_id = Some(pid.to_string());
            }
        }
    }

    const MAX_XML_BYTES: u64 = 128 * 1024 * 1024;
    let mut xml_content = Vec::new();

    if let Some(pid) = direct_project_id {
        use std::io::Read;
        let path_0_fwd = format!("{}/0.xml", pid);
        let path_0_bck = format!("{}\\0.xml", pid);
        let mut found_0 = false;
        if let Ok(f0) = outer_zip.by_name(&path_0_fwd) {
            if std::io::copy(&mut f0.take(MAX_XML_BYTES), &mut xml_content).is_ok() {
                found_0 = true;
            } else {
                xml_content.clear();
            }
        }
        if !found_0 {
            if let Ok(f0) = outer_zip.by_name(&path_0_bck) {
                if std::io::copy(&mut f0.take(MAX_XML_BYTES), &mut xml_content).is_err() {
                    xml_content.clear();
                }
            }
        }
    } else if let Some(p_name) = p_zip_name {
        use std::io::Read;
        let mut p_zip_bytes = Vec::new();
        if let Ok(p_file) = outer_zip.by_name(&p_name) {
            if std::io::copy(&mut p_file.take(MAX_XML_BYTES), &mut p_zip_bytes).is_err() {
                p_zip_bytes.clear();
            }
        }

        let p_reader = Cursor::new(&p_zip_bytes);
        if let Ok(mut inner_zip) = zip::ZipArchive::new(p_reader) {
            if password.is_none() {
                if let Ok(f) = inner_zip.by_name("0.xml") {
                    if std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_content).is_ok() && !xml_content.is_empty() {
                        // decrypted / read cleanly
                    } else {
                        xml_content.clear();
                    }
                }
            } else if let Some(pwd) = password {
                let derived = derive_ets6_key(pwd);
                let mut ok = false;
                if let Ok(f) = inner_zip.by_name_decrypt("0.xml", derived.as_bytes()) {
                    if std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_content).is_ok() && !xml_content.is_empty() {
                        ok = true;
                    } else {
                        xml_content.clear();
                    }
                }
                if !ok {
                    if let Ok(f) = inner_zip.by_name_decrypt("0.xml", pwd.as_bytes()) {
                        if std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_content).is_err() {
                            xml_content.clear();
                        }
                    }
                }
            }
        }
    }

    if let Ok(xml_str) = String::from_utf8(xml_content) {
        use quick_xml::events::Event;
        use quick_xml::reader::Reader;
        let mut r = Reader::from_str(&xml_str);
        r.config_mut().trim_text(true);
            let mut cur_area = String::new();
            let mut cur_line = String::new();
            let mut buf = Vec::new();
            while let Ok(ev) = r.read_event_into(&mut buf) {
                match ev {
                    Event::Start(e) | Event::Empty(e) => {
                        let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                        if tag == "Area" {
                            for a in e.attributes().flatten() {
                                if a.key.as_ref() == b"Address" {
                                    cur_area = String::from_utf8_lossy(&a.value).to_string();
                                }
                            }
                        } else if tag == "Line" {
                            for a in e.attributes().flatten() {
                                if a.key.as_ref() == b"Address" {
                                    cur_line = String::from_utf8_lossy(&a.value).to_string();
                                }
                            }
                        } else if tag == "DeviceInstance" {
                            let mut did = None;
                            let mut addr = String::new();
                            let mut name = String::new();
                            let mut prod_ref = String::new();
                            let mut h2p_ref = String::new();
                            let mut puid = None;
                            let mut img = None;
                            let mut chk = None;
                            let mut serial = None;
                            for a in e.attributes().flatten() {
                                match a.key.as_ref() {
                                    b"Id" => did = Some(String::from_utf8_lossy(&a.value).to_string()),
                                    b"Address" => addr = String::from_utf8_lossy(&a.value).to_string(),
                                    b"Name" => name = String::from_utf8_lossy(&a.value).to_string(),
                                    b"ProductRefId" => prod_ref = String::from_utf8_lossy(&a.value).to_string(),
                                    b"Hardware2ProgramRefId" => h2p_ref = String::from_utf8_lossy(&a.value).to_string(),
                                    b"Puid" => puid = String::from_utf8_lossy(&a.value).parse::<u32>().ok(),
                                    b"LoadedImage" => img = Some(String::from_utf8_lossy(&a.value).to_string()),
                                    b"CheckSums" => chk = Some(String::from_utf8_lossy(&a.value).to_string()),
                                    b"SerialNumber" => serial = decode_ets_serial_number(&String::from_utf8_lossy(&a.value)),
                                    _ => {}
                                }
                            }
                            if let Some(i) = img {
                                if !addr.is_empty() {
                                    let full_ia = format!("{}.{}.{}", cur_area, cur_line, addr);
                                    dev_images.insert(full_ia, (i.clone(), chk.clone()));
                                }
                                if !name.is_empty() {
                                    dev_images_by_name.insert(name.clone(), (i, chk));
                                }
                            }
                            if let Some(sn) = serial {
                                if !addr.is_empty() {
                                    let full_ia = format!("{}.{}.{}", cur_area, cur_line, addr);
                                    dev_serials.insert(full_ia, sn.clone());
                                }
                                if !name.is_empty() {
                                    dev_serials_by_name.insert(name.clone(), sn);
                                }
                            }
                            if !prod_ref.is_empty() || !h2p_ref.is_empty() {
                                if !addr.is_empty() {
                                    let full_ia = format!("{}.{}.{}", cur_area, cur_line, addr);
                                    dev_products.insert(full_ia, (prod_ref.clone(), h2p_ref.clone(), puid, did.clone()));
                                }
                                if !name.is_empty() {
                                    dev_products_by_name.insert(name, (prod_ref, h2p_ref, puid, did));
                                }
                            }
                        }
                    }
                    Event::Eof => break,
                    _ => {}
                }
                buf.clear();
            }
        }

    // Now enrich devices in project
    let mut enriched_count = 0;
    for dev in &mut project.devices {
        // 1. Populate LoadedImage if missing
        if dev.loaded_image.is_none() {
            if let Some((img, chk)) = dev_images.get(&dev.individual_address).or_else(|| dev_images_by_name.get(&dev.name)) {
                dev.loaded_image = Some(img.clone());
                if dev.checksums.is_none() {
                    dev.checksums = chk.clone();
                }
            }
        }

        // 1b. Populate SerialNumber if missing
        if dev.get_serial_number().is_none() {
            if let Some(sn) = dev_serials.get(&dev.individual_address).or_else(|| dev_serials_by_name.get(&dev.name)) {
                if let Some(ref mut sec) = dev.security {
                    sec.serial_number = Some(sn.clone());
                } else {
                    dev.security = Some(crate::model::KnxDataSecureConfig {
                        is_secure_enabled: false,
                        serial_number: Some(sn.clone()),
                        fdsk: None,
                        tool_key: None,
                        sequence_number: 0,
                    });
                }
                enriched_count += 1;
            }
        }

        // 1c. Populate ProductRefId, Hardware2ProgramRefId, Puid, DeviceId if missing
        if dev.product_ref_id.is_none() || dev.hardware2program_ref_id.is_none() {
            if let Some((p, h, puid, did)) = dev_products.get(&dev.individual_address).or_else(|| dev_products_by_name.get(&dev.name)) {
                if dev.product_ref_id.is_none() && !p.is_empty() {
                    dev.product_ref_id = Some(p.clone());
                    enriched_count += 1;
                }
                if dev.hardware2program_ref_id.is_none() && !h.is_empty() {
                    dev.hardware2program_ref_id = Some(h.clone());
                    enriched_count += 1;
                }
                if dev.ets_puid.is_none() {
                    dev.ets_puid = *puid;
                }
                if dev.ets_device_id.is_none() {
                    dev.ets_device_id = did.clone();
                }
            }
        }

        // 2. Find matching application program parameters and assign rules
        let app_match: Option<&RawAppProgramInfo> = {
            let mut found = None;
            for (app_id, raw_app) in &catalog_ctx.app_programs {
                if let Some(ref dev_app) = dev.application_program {
                    if app_id == dev_app
                        || dev_app.contains(app_id)
                        || app_id.contains(dev_app)
                        || &raw_app.name == dev_app
                        || dev_app.contains(&raw_app.name)
                        || raw_app.name.contains(dev_app)
                    {
                        found = Some(raw_app);
                        break;
                    }
                }
                if found.is_none() && !dev.parameters.is_empty() {
                    let first_pid = &dev.parameters[0].id;
                    if first_pid.starts_with(app_id) || raw_app.parameters.iter().any(|p| &p.id == first_pid) {
                        found = Some(raw_app);
                        break;
                    }
                }
            }
            found
        };

        if let Some(raw_app) = app_match {
            if dev.assign_rules.is_empty() && !raw_app.assign_rules.is_empty() {
                dev.assign_rules = raw_app.assign_rules.clone();
                enriched_count += 1;
            }
            let cat_params = &raw_app.parameters;
            let param_by_id: HashMap<&str, &DeviceParameter> = cat_params.iter().map(|p| (p.id.as_str(), p)).collect();
            let param_by_name: HashMap<&str, &DeviceParameter> = cat_params.iter().map(|p| (p.name.as_str(), p)).collect();

            for p in &mut dev.parameters {
                if p.offset.is_none() {
                    let matched = param_by_id.get(p.id.as_str()).or_else(|| param_by_name.get(p.name.as_str()));
                    if let Some(cat_p) = matched {
                        if cat_p.offset.is_some() {
                            p.offset = cat_p.offset;
                            p.bit_offset = cat_p.bit_offset;
                            p.size_in_bit = cat_p.size_in_bit;
                            if p.min.is_none() { p.min = cat_p.min; }
                            if p.max.is_none() { p.max = cat_p.max; }
                            if p.step.is_none() { p.step = cat_p.step; }
                            if p.is_float.is_none() { p.is_float = cat_p.is_float; }
                            enriched_count += 1;
                        }
                    }
                }
            }

            for cat_ko in &raw_app.communication_objects {
                if let Some(existing_ko) = dev.communication_objects.iter_mut().find(|k| k.number == cat_ko.number) {
                    if !cat_ko.dynamic_variants.is_empty()
                        && (existing_ko.dynamic_variants.is_empty()
                            || existing_ko.function_text == "Eingang Stellwert")
                    {
                        existing_ko.dynamic_variants = cat_ko.dynamic_variants.clone();
                        if !cat_ko.function_text.is_empty() {
                            existing_ko.function_text = cat_ko.function_text.clone();
                        }
                        enriched_count += 1;
                    }
                    if existing_ko.depends_on.is_none() && cat_ko.depends_on.is_some() {
                        existing_ko.depends_on = cat_ko.depends_on.clone();
                    }
                }
            }
            crate::model::resolve_device_dynamic_kos(dev);
        }
    }

    Ok(enriched_count)
}

/// Infers the best matching target room for a device channel based on its name (e.g. "HK1 Wohnen 1 Couch" -> "Wohnen 1", "HK6 Bad" -> "Badezimmer", "HK7 Wohnen 2" -> "Schlafzimmer")
pub fn infer_channel_target_room_id(ch_name: &str, rooms: &[Room], fallback_room_id: Option<Uuid>) -> Option<Uuid> {
    let lower = ch_name.to_lowercase();
    if lower.is_empty() {
        return fallback_room_id;
    }

    // 1. Direct substring match with room name
    for r in rooms {
        let r_lower = r.name.to_lowercase();
        if !r_lower.is_empty() && lower.contains(&r_lower) {
            return Some(r.id);
        }
    }

    // 2. Semantic aliases (e.g. "Bad" -> "Badezimmer", "Wohnen 2" / "HK7" -> "Schlafzimmer", "Wohnzimmer" -> "Wohnen 1")
    if lower.contains("bad") {
        if let Some(r) = rooms.iter().find(|r| r.name.to_lowercase().contains("bad")) {
            return Some(r.id);
        }
    }
    if lower.contains("schlaf") || lower.contains("wohnen 2") || lower.contains("hk7") {
        if let Some(r) = rooms.iter().find(|r| {
            let rl = r.name.to_lowercase();
            rl.contains("schlaf") || rl.contains("wohnen 2") || rl.contains("kind")
        }) {
            return Some(r.id);
        }
    }
    if lower.contains("wohnzimmer") || lower.contains("wohnen") || lower.contains("couch") || lower.contains("esstisch") {
        if let Some(r) = rooms.iter().find(|r| {
            let rl = r.name.to_lowercase();
            rl.contains("wohnen") || rl.contains("wohnzimmer")
        }) {
            return Some(r.id);
        }
    }
    if lower.contains("küche") || lower.contains("kueche") {
        if let Some(r) = rooms.iter().find(|r| {
            let rl = r.name.to_lowercase();
            rl.contains("küche") || rl.contains("kueche")
        }) {
            return Some(r.id);
        }
    }
    if lower.contains("flur") || lower.contains("diele") {
        if let Some(r) = rooms.iter().find(|r| {
            let rl = r.name.to_lowercase();
            rl.contains("flur") || rl.contains("diele")
        }) {
            return Some(r.id);
        }
    }

    fallback_room_id
}

/// Enriches an existing Project with dynamic KO variants, expanded ModuleDef channels, parameter offsets, and metadata from an assets.zip archive
pub fn enrich_project_from_assets_zip(project: &mut Project, assets_zip_bytes: &[u8]) -> usize {
    use std::io::Cursor;
    let reader = Cursor::new(assets_zip_bytes);
    let mut zip = match zip::ZipArchive::new(reader) {
        Ok(z) => z,
        Err(_) => return 0,
    };
    let catalog_ctx = extract_catalog_context(&mut zip);
    let mut enriched_count = 0;

    // Build GA address -> (ga_id, ga_name) map
    let ga_info_map: HashMap<String, (Uuid, String)> = project
        .group_addresses
        .iter()
        .map(|g| (g.address.clone(), (g.id, g.name.clone())))
        .collect();

    // Also build a map of which device IDs own which GA addresses (for re-routing connections after splitting multi-channel KOs)
    let mut pending_conn_rewires: Vec<(Uuid, u32, u32, String)> = Vec::new(); // (actuator_dev_id, old_ko_num, new_ko_num, ga_addr)

    let rooms_snapshot = project.rooms.clone();

    for dev in &mut project.devices {
        // Auto-assign channel target rooms if all channels currently point to the device's distribution room
        for ch in &mut dev.channels {
            let inferred_room = infer_channel_target_room_id(&ch.name, &rooms_snapshot, ch.room_id.or(dev.room_id));
            if inferred_room.is_some() && ch.room_id != inferred_room && ch.room_id == dev.room_id {
                ch.room_id = inferred_room;
                enriched_count += 1;
            }
        }

        let app_match = {
            let mut found = None;
            for (app_id, raw_app) in &catalog_ctx.app_programs {
                if let Some(ref dev_app) = dev.application_program {
                    if app_id == dev_app
                        || dev_app.contains(app_id)
                        || app_id.contains(dev_app)
                        || &raw_app.name == dev_app
                        || dev_app.contains(&raw_app.name)
                        || raw_app.name.contains(dev_app)
                    {
                        found = Some(raw_app);
                        break;
                    }
                }
                if found.is_none() && !dev.parameters.is_empty() {
                    let first_pid = &dev.parameters[0].id;
                    if first_pid.starts_with(app_id) || raw_app.parameters.iter().any(|p| &p.id == first_pid) {
                        found = Some(raw_app);
                        break;
                    }
                }
            }
            found
        };

        if let Some(raw_app) = app_match {
            if dev.assign_rules.is_empty() && !raw_app.assign_rules.is_empty() {
                dev.assign_rules = raw_app.assign_rules.clone();
            }

            // 1. Add any newly expanded <Module> KOs (e.g. Kanal B..H KOs #41..#315) that were previously missing
            for cat_ko in &raw_app.communication_objects {
                if let Some(existing_ko) = dev.communication_objects.iter_mut().find(|k| k.number == cat_ko.number) {
                    if !cat_ko.dynamic_variants.is_empty()
                        && (existing_ko.dynamic_variants.is_empty()
                            || existing_ko.function_text == "Eingang Stellwert")
                    {
                        existing_ko.dynamic_variants = cat_ko.dynamic_variants.clone();
                        if !cat_ko.function_text.is_empty() {
                            existing_ko.function_text = cat_ko.function_text.clone();
                        }
                        enriched_count += 1;
                    }
                    if existing_ko.depends_on.is_none() && cat_ko.depends_on.is_some() {
                        existing_ko.depends_on = cat_ko.depends_on.clone();
                    }
                    if !existing_ko.id.contains("_M-") && cat_ko.id.contains("_M-") {
                        existing_ko.id = cat_ko.id.clone();
                        if !cat_ko.dpt.is_empty() && (existing_ko.dpt.is_empty() || existing_ko.dpt == "1.001") {
                            existing_ko.dpt = cat_ko.dpt.clone();
                        }
                        enriched_count += 1;
                    }
                    if (existing_ko.object_text.is_empty() || existing_ko.object_text == "Kanal")
                        && !cat_ko.object_text.is_empty()
                        && cat_ko.object_text != "Kanal"
                    {
                        existing_ko.object_text = cat_ko.object_text.clone();
                        enriched_count += 1;
                    }
                } else {
                    dev.communication_objects.push(cat_ko.clone());
                    enriched_count += 1;
                }
            }

            // Deduplicate if both a legacy static KO and a module KO existed on the same number (e.g. two KO #14 or #15)
            let mut deduped_cos: Vec<CommunicationObject> = Vec::with_capacity(dev.communication_objects.len());
            for ko in dev.communication_objects.drain(..) {
                if let Some(prev) = deduped_cos.iter_mut().find(|c| c.number == ko.number) {
                    for ga in ko.group_addresses {
                        if !prev.group_addresses.contains(&ga) {
                            prev.group_addresses.push(ga);
                        }
                    }
                    for gid in ko.group_address_ids {
                        if !prev.group_address_ids.contains(&gid) {
                            prev.group_address_ids.push(gid);
                        }
                    }
                    if ko.id.contains("_M-") && !prev.id.contains("_M-") {
                        prev.id = ko.id;
                    }
                    if prev.dynamic_variants.is_empty() && !ko.dynamic_variants.is_empty() {
                        prev.dynamic_variants = ko.dynamic_variants;
                    }
                    if (prev.object_text.is_empty() || prev.object_text == "Kanal")
                        && !ko.object_text.is_empty()
                        && ko.object_text != "Kanal"
                    {
                        prev.object_text = ko.object_text;
                    }
                } else {
                    deduped_cos.push(ko);
                }
            }
            dev.communication_objects = deduped_cos;
            dev.communication_objects.sort_by_key(|c| c.number);

            // 2. Migrate collapsed multi-channel GAs from Kanal A (KOs #1..#40) onto their respective channels (Kanal B #41..#80, ..., Kanal G #241..#280)
            let has_collapsed_channels = dev.channels.len() >= 4
                && dev.communication_objects.iter().any(|k| k.number <= 40 && k.group_addresses.len() >= 4);

            if has_collapsed_channels {
                let mut moves: Vec<(u32, u32, String, Option<Uuid>)> = Vec::new(); // (from_ko, to_ko, ga_addr, ga_id)
                for ko in &dev.communication_objects {
                    if ko.number >= 1 && ko.number <= 40 && ko.group_addresses.len() > 1 {
                        for (idx, ga_addr) in ko.group_addresses.iter().enumerate() {
                            let ga_meta = ga_info_map.get(ga_addr);
                            let ga_id_opt = ga_meta.map(|m| m.0);
                            let ga_name_lower = ga_meta.map(|m| m.1.to_lowercase()).unwrap_or_default();

                            // Determine target channel index (0 = Kanal A, 1 = Kanal B, ..., 6 = Kanal G)
                            let ch_idx = if ga_name_lower.contains("heizkreis 1") || ga_name_lower.contains("hk1") || ga_name_lower.contains("wohnzimmer fenster") || ga_name_lower.contains("wohnzimmer couch") {
                                0
                            } else if ga_name_lower.contains("heizkreis 2") || ga_name_lower.contains("hk2") || ga_name_lower.contains("wohnzimmer esstisch") {
                                1
                            } else if ga_name_lower.contains("heizkreis 3") || ga_name_lower.contains("hk3") || ga_name_lower.contains("küche tisch") {
                                2
                            } else if ga_name_lower.contains("heizkreis 4") || ga_name_lower.contains("hk4") || ga_name_lower.contains("küche arbeitsbereich") {
                                3
                            } else if ga_name_lower.contains("heizkreis 5") || ga_name_lower.contains("hk5") || ga_name_lower.contains("flur") {
                                4
                            } else if ga_name_lower.contains("heizkreis 6") || ga_name_lower.contains("hk6") || ga_name_lower.contains("bad") {
                                5
                            } else if ga_name_lower.contains("heizkreis 7") || ga_name_lower.contains("hk7") || ga_name_lower.contains("schlafzimmer") || ga_name_lower.contains("wohnen 2") {
                                6
                            } else {
                                idx
                            };

                            if ch_idx > 0 && ch_idx < 8 {
                                let target_ko_num = (ch_idx as u32) * 40 + ko.number;
                                moves.push((ko.number, target_ko_num, ga_addr.clone(), ga_id_opt));
                            }
                        }
                    }
                }

                for (from_ko_num, to_ko_num, ga_addr, ga_id_opt) in moves {
                    let target_exists = dev.communication_objects.iter().any(|k| k.number == to_ko_num);
                    if target_exists {
                        if let Some(src_ko) = dev.communication_objects.iter_mut().find(|k| k.number == from_ko_num) {
                            src_ko.group_addresses.retain(|a| a != &ga_addr);
                            if let Some(gid) = ga_id_opt {
                                src_ko.group_address_ids.retain(|id| *id != gid);
                            }
                        }
                        if let Some(dst_ko) = dev.communication_objects.iter_mut().find(|k| k.number == to_ko_num) {
                            if !dst_ko.group_addresses.contains(&ga_addr) {
                                dst_ko.group_addresses.push(ga_addr.clone());
                            }
                            if let Some(gid) = ga_id_opt {
                                if !dst_ko.group_address_ids.contains(&gid) {
                                    dst_ko.group_address_ids.push(gid);
                                }
                            }
                        }
                        pending_conn_rewires.push((dev.id, from_ko_num, to_ko_num, ga_addr));
                        enriched_count += 1;
                    }
                }
            }

            crate::model::resolve_device_dynamic_kos(dev);

            // Refresh visible_ko_numbers to include newly populated channel KOs
            let active_linked: Vec<u32> = dev
                .communication_objects
                .iter()
                .filter(|k| !k.group_addresses.is_empty() || !k.group_address_ids.is_empty())
                .map(|k| k.number)
                .collect();
            for num in active_linked {
                if !dev.visible_ko_numbers.contains(&num) {
                    dev.visible_ko_numbers.push(num);
                }
            }
            dev.visible_ko_numbers.sort_unstable();
            dev.visible_ko_numbers.dedup();
        }
    }

    // Rewire project.connections for split multi-channel KOs
    if !pending_conn_rewires.is_empty() {
        // Build lookup of (device_id, pin_name) -> Vec<String> (GAs on that pin)
        let mut pin_gas: HashMap<(Uuid, String), Vec<String>> = HashMap::new();
        for d in &project.devices {
            for k in &d.communication_objects {
                pin_gas.insert((d.id, format!("ko-{}", k.number)), k.group_addresses.clone());
            }
        }

        for conn in &mut project.connections {
            for (act_id, old_ko, new_ko, ga_addr) in &pending_conn_rewires {
                let old_pin = format!("ko-{}", old_ko);
                let new_pin = format!("ko-{}", new_ko);
                if conn.to_node_id == *act_id && conn.to_pin == old_pin {
                    if let Some(other_gas) = pin_gas.get(&(conn.from_node_id, conn.from_pin.clone())) {
                        if other_gas.contains(ga_addr) {
                            conn.to_pin = new_pin;
                            enriched_count += 1;
                            break;
                        }
                    }
                } else if conn.from_node_id == *act_id && conn.from_pin == old_pin {
                    if let Some(other_gas) = pin_gas.get(&(conn.to_node_id, conn.to_pin.clone())) {
                        if other_gas.contains(ga_addr) {
                            conn.from_pin = new_pin;
                            enriched_count += 1;
                            break;
                        }
                    }
                }
            }
        }
    }

    // Clean up any orphaned GA links where a wire was previously deleted from project.connections
    // Specifically: if two device KOs share a GA (like 3/0/72 between 1.1.12 KO #108 and 1.1.2 KO #241),
    // but there is NO WireConnection between them in project.connections (because the user deleted the wire earlier),
    // unlink that orphaned GA from both KOs so the deleted wire doesn't leave phantom GA badges behind!
    let mut connected_ko_pairs: std::collections::HashSet<(Uuid, String, Uuid, String)> = std::collections::HashSet::new();
    for c in &project.connections {
        connected_ko_pairs.insert((c.from_node_id, c.from_pin.clone(), c.to_node_id, c.to_pin.clone()));
        connected_ko_pairs.insert((c.to_node_id, c.to_pin.clone(), c.from_node_id, c.from_pin.clone()));
    }

    // Collect all GAs that are linked to at least one pushbutton/sensor AND one actuator, but have 0 connections between any of their endpoints
    let mut ga_endpoints: HashMap<String, Vec<(Uuid, u32, bool)>> = HashMap::new();
    for d in &project.devices {
        let is_sensor = d.name.to_lowercase().contains("taster") || d.model.to_lowercase().contains("taster");
        for k in &d.communication_objects {
            for ga in &k.group_addresses {
                ga_endpoints.entry(ga.clone()).or_default().push((d.id, k.number, is_sensor));
            }
        }
    }

    let mut orphaned_gas_to_unlink: Vec<(Uuid, u32, String)> = Vec::new();
    for (ga_addr, eps) in &ga_endpoints {
        // Check if this GA has both a sensor endpoint and an actuator endpoint, AND originally would have been auto-wired
        let has_sensor = eps.iter().any(|e| e.2);
        let has_actuator = eps.iter().any(|e| !e.2);
        if has_sensor && has_actuator && eps.len() == 2 {
            let (d1, k1, _) = eps[0];
            let (d2, k2, _) = eps[1];
            let p1 = format!("ko-{}", k1);
            let p2 = format!("ko-{}", k2);
            // Check if both pins have transmit/write flags that would have created a WireConnection
            let would_wire = {
                let ko1 = project.devices.iter().find(|d| d.id == d1).and_then(|d| d.communication_objects.iter().find(|k| k.number == k1));
                let ko2 = project.devices.iter().find(|d| d.id == d2).and_then(|d| d.communication_objects.iter().find(|k| k.number == k2));
                if let (Some(c1), Some(c2)) = (ko1, ko2) {
                    let s1 = c1.flags.transmit && !c1.flags.write;
                    let s2 = c2.flags.transmit && !c2.flags.write;
                    (s1 && !s2) || (!s1 && s2)
                } else {
                    false
                }
            };
            if would_wire && !connected_ko_pairs.contains(&(d1, p1, d2, p2)) {
                orphaned_gas_to_unlink.push((d1, k1, ga_addr.clone()));
                orphaned_gas_to_unlink.push((d2, k2, ga_addr.clone()));
            }
        }
    }

    for (dev_id, ko_num, ga_addr) in orphaned_gas_to_unlink {
        let ga_id_opt = ga_info_map.get(&ga_addr).map(|m| m.0);
        if let Some(d) = project.devices.iter_mut().find(|d| d.id == dev_id) {
            if let Some(k) = d.communication_objects.iter_mut().find(|k| k.number == ko_num) {
                k.group_addresses.retain(|a| a != &ga_addr);
                if let Some(gid) = ga_id_opt {
                    k.group_address_ids.retain(|id| *id != gid);
                }
                enriched_count += 1;
            }
        }
    }

    enriched_count
}

