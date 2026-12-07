use crate::model::*;
use quick_xml::events::Event;
use quick_xml::reader::Reader;
use std::collections::HashMap;
use std::io::Cursor;
use uuid::Uuid;

/// Converts KNX XML DatapointType string (e.g. "DPST-1-8", "DPT-1", "DPST-5-1") into standard DPT format (e.g. "1.008", "1.001", "5.001")
pub fn format_knxprod_dpt(raw: &str) -> String {
    let clean = raw.trim();
    if clean.is_empty() {
        return "1.001".to_string();
    }

    if let Some(rest) = clean.strip_prefix("DPST-") {
        let parts: Vec<&str> = rest.split('-').collect();
        if parts.len() >= 2 {
            let main = parts[0].parse::<u32>().unwrap_or(1);
            let sub = parts[1].parse::<u32>().unwrap_or(1);
            return format!("{}.{:03}", main, sub);
        }
    } else if let Some(rest) = clean.strip_prefix("DPT-") {
        let main = rest.parse::<u32>().unwrap_or(1);
        return format!("{}.001", main);
    }

    if clean.contains('.') {
        clean.to_string()
    } else {
        "1.001".to_string()
    }
}

/// Maximum allowed decompressed size for a single XML file in an archive (64 MB)
const MAX_DECOMPRESSED_ENTRY_SIZE: u64 = 64 * 1024 * 1024;
/// Maximum allowed number of ZIP entries in a .knxprod archive
pub(super) const MAX_ZIP_ENTRIES: usize = 2048;
/// Maximum total decompressed bytes across all entries in a .knxprod archive (256 MB)
const MAX_TOTAL_DECOMPRESSED_BYTES: u64 = 256 * 1024 * 1024;

/// Parses a .knxprod ZIP file and returns all catalog products contained within it
pub fn parse_knxprod(bytes: &[u8]) -> Result<Vec<CatalogProduct>, String> {
    let reader = Cursor::new(bytes);
    let mut zip = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Ungültiges .knxprod ZIP-Archiv: {}", e))?;

    if zip.len() > MAX_ZIP_ENTRIES {
        return Err(format!(
            ".knxprod Archiv enthält zu viele Einträge ({} > {})",
            zip.len(),
            MAX_ZIP_ENTRIES
        ));
    }

    let mut hardware_xmls: Vec<String> = Vec::new();
    let mut app_program_xmls: HashMap<String, String> = HashMap::new();
    let mut total_decompressed: u64 = 0;

    for i in 0..zip.len() {
        if let Ok(mut file) = zip.by_index(i) {
            let safe_path = match file.enclosed_name() {
                Some(p) => p.to_path_buf(),
                None => {
                    return Err(format!(
                        "Unsicherer ZIP-Eintragspfad im .knxprod Archiv: {}",
                        file.name()
                    ));
                }
            };
            let name = safe_path.to_string_lossy().to_string();
            if name.ends_with("Hardware.xml") || name.ends_with("hardware.xml") {
                let mut content = String::new();
                use std::io::Read;
                if file.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok() {
                    if content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
                        total_decompressed = total_decompressed.saturating_add(content.len() as u64);
                        if total_decompressed > MAX_TOTAL_DECOMPRESSED_BYTES {
                            return Err("Dekomprimierte Gesamtgröße des .knxprod Archivs überschreitet 256 MB".to_string());
                        }
                        hardware_xmls.push(content);
                    } else {
                        return Err(format!("Hardware-XML '{}' überschreitet Sicherheitsgrenze von 64 MB (mögliche Decompression-Bomb)", name));
                    }
                }
            } else if (name.contains("_A-") || name.contains("ApplicationProgram")) && name.ends_with(".xml") {
                let mut content = String::new();
                use std::io::Read;
                if file.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok() {
                    if content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
                        total_decompressed = total_decompressed.saturating_add(content.len() as u64);
                        if total_decompressed > MAX_TOTAL_DECOMPRESSED_BYTES {
                            return Err("Dekomprimierte Gesamtgröße des .knxprod Archivs überschreitet 256 MB".to_string());
                        }
                        app_program_xmls.insert(name, content);
                    } else {
                        return Err(format!("AppProgram-XML '{}' überschreitet Sicherheitsgrenze von 64 MB (mögliche Decompression-Bomb)", name));
                    }
                }
            }
        }
    }

    if hardware_xmls.is_empty() {
        // Fallback: Check if any XML contains <Hardware>
        for i in 0..zip.len() {
            if let Ok(mut file) = zip.by_index(i) {
                let safe_path = match file.enclosed_name() {
                    Some(p) => p.to_path_buf(),
                    None => {
                        return Err(format!(
                            "Unsicherer ZIP-Eintragspfad im .knxprod Archiv: {}",
                            file.name()
                        ));
                    }
                };
                let name = safe_path.to_string_lossy().to_string();
                if name.ends_with(".xml") && !name.contains("Catalog") && !name.contains("knx_master") {
                    let mut content = String::new();
                    use std::io::Read;
                    if file.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok()
                        && content.contains("<Hardware")
                    {
                        if content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
                            total_decompressed = total_decompressed.saturating_add(content.len() as u64);
                            if total_decompressed > MAX_TOTAL_DECOMPRESSED_BYTES {
                                return Err("Dekomprimierte Gesamtgröße des .knxprod Archivs überschreitet 256 MB".to_string());
                            }
                            hardware_xmls.push(content);
                        } else {
                            return Err(format!("Hardware-XML '{}' überschreitet Sicherheitsgrenze von 64 MB", name));
                        }
                    }
                }
            }
        }
    }

    let mut products = Vec::new();

    for hw_xml in hardware_xmls {
        let parsed_list = parse_hardware_xml(&hw_xml, &app_program_xmls)?;
        products.extend(parsed_list);
    }

    Ok(products)
}

#[derive(Default, Debug)]
#[allow(dead_code)]
struct RawHwProduct {
    id: String,
    order_number: String,
    text: String,
    hw_name: String,
    bus_current: u16,
    app_ref: String,
    manufacturer_ref: String,
    de_translations: HashMap<String, String>,
}

#[derive(Debug, Clone, Default)]
pub struct ParamTypeMeta {
    pub size_in_bit: Option<u32>,
    pub is_float: Option<bool>,
    pub min: Option<f64>,
    pub max: Option<f64>,
    pub step: Option<f64>,
    pub type_kind: Option<String>,
}

#[derive(Default, Debug)]
struct RawHwBlock {
    #[allow(dead_code)]
    id: String,
    name: String,
    bus_current: u16,
    products: Vec<RawHwProduct>,
    app_refs: Vec<String>,
}

pub fn lookup_knx_manufacturer(ref_id: &str) -> String {
    let clean = ref_id.strip_prefix("M-").unwrap_or(ref_id);
    match clean {
        "0001" => "Siemens".to_string(),
        "0002" => "ABB".to_string(),
        "0004" => "Theben / Jung".to_string(),
        "0005" => "Gira".to_string(),
        "0008" => "Berker / Hager".to_string(),
        "0083" => "MDT Technologies".to_string(),
        "00C5" => "Elsner Elektronik".to_string(),
        "00C7" => "Lingg & Janke".to_string(),
        "00FA" => "Weinzierl Engineering GmbH".to_string(),
        "010F" => "Sation Factory".to_string(),
        "0137" => "Schneider Electric".to_string(),
        _ => {
            if ref_id.starts_with("M-") {
                format!("Hersteller ({})", ref_id)
            } else if !ref_id.is_empty() {
                ref_id.to_string()
            } else {
                "Unbekannter Hersteller".to_string()
            }
        }
    }
}

pub fn get_lang_priority(lang_id: &str) -> u8 {
    if lang_id.eq_ignore_ascii_case("de-DE") {
        3
    } else if lang_id.to_lowercase().starts_with("de") {
        2
    } else if lang_id.to_lowercase().starts_with("en") {
        1
    } else {
        0
    }
}

fn parse_hardware_xml(
    hw_xml: &str,
    app_xmls: &HashMap<String, String>,
) -> Result<Vec<CatalogProduct>, String> {
    let mut reader = Reader::from_str(hw_xml);
    reader.config_mut().trim_text(true);

    let mut manufacturer_name = String::new();
    let mut current_hw_block: Option<RawHwBlock> = None;
    let mut hw_blocks: Vec<RawHwBlock> = Vec::new();

    let mut current_lang_prio: u8 = 0;
    let mut current_tr_ref = String::new();
    let mut translations: HashMap<String, (u8, String)> = HashMap::new();

    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag_name.as_str() {
                    "Manufacturer" => {
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"RefId" => {
                                    let ref_id = String::from_utf8_lossy(&attr.value);
                                    if manufacturer_name.is_empty() {
                                        manufacturer_name = lookup_knx_manufacturer(&ref_id);
                                    }
                                }
                                b"Name" => {
                                    let n = String::from_utf8_lossy(&attr.value).trim().to_string();
                                    if !n.is_empty() {
                                        manufacturer_name = n;
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    "Hardware" => {
                        let mut hw_id = String::new();
                        let mut hw_name = String::new();
                        let mut bus_current = 10u16;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Id" {
                                hw_id = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"Name" {
                                hw_name = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"BusCurrent" {
                                if let Ok(s) = std::str::from_utf8(&attr.value) {
                                    bus_current = s.parse::<u16>().unwrap_or(10);
                                }
                            }
                        }
                        if !hw_id.is_empty() {
                            current_hw_block = Some(RawHwBlock {
                                id: hw_id,
                                name: hw_name,
                                bus_current,
                                products: Vec::new(),
                                app_refs: Vec::new(),
                            });
                        }
                    }
                    "ApplicationProgramRef" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"RefId" {
                                let apr = String::from_utf8_lossy(&attr.value).to_string();
                                if let Some(ref mut block) = current_hw_block {
                                    block.app_refs.push(apr);
                                }
                            }
                        }
                    }
                    "Product" => {
                        let mfr = if !manufacturer_name.is_empty() {
                            manufacturer_name.clone()
                        } else {
                            "Unbekannter Hersteller".to_string()
                        };
                        let mut p = RawHwProduct {
                            hw_name: current_hw_block.as_ref().map(|b| b.name.clone()).unwrap_or_default(),
                            bus_current: current_hw_block.as_ref().map(|b| b.bus_current).unwrap_or(10),
                            app_ref: String::new(),
                            manufacturer_ref: mfr,
                            ..Default::default()
                        };
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Id" {
                                p.id = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"OrderNumber" {
                                p.order_number = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"Text" {
                                p.text = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        if let Some(ref mut block) = current_hw_block {
                            block.products.push(p);
                        }
                    }
                    "Language" => {
                        current_lang_prio = 0;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Identifier" {
                                let id = String::from_utf8_lossy(&attr.value);
                                current_lang_prio = get_lang_priority(&id);
                            }
                        }
                    }
                    "TranslationElement" if current_lang_prio > 0 => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"RefId" {
                                current_tr_ref = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "Translation" if current_lang_prio > 0 && !current_tr_ref.is_empty() => {
                        let mut attr_name = String::new();
                        let mut text_val = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"AttributeName" {
                                attr_name = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"Text" {
                                text_val = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        if attr_name == "Text" && !text_val.is_empty() {
                            match translations.get(&current_tr_ref) {
                                Some((prio, _)) if *prio >= current_lang_prio => {}
                                _ => {
                                    translations.insert(current_tr_ref.clone(), (current_lang_prio, text_val));
                                }
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let tag_name = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag_name == "Hardware" {
                    if let Some(block) = current_hw_block.take() {
                        hw_blocks.push(block);
                    }
                } else if tag_name == "TranslationElement" {
                    current_tr_ref.clear();
                } else if tag_name == "Language" {
                    current_lang_prio = 0;
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => return Err(format!("Fehler beim Parsen von Hardware.xml: {:?}", e)),
            _ => {}
        }
        buf.clear();
    }

    // Pass 2: Sort app_xml keys deterministically and cache parsed ApplicationPrograms
    let mut sorted_app_keys: Vec<String> = app_xmls.keys().cloned().collect();
    sorted_app_keys.sort();

    let mut app_cache: HashMap<String, ParsedAppProgram> = HashMap::new();

    let mut catalog_products = Vec::new();

    for block in hw_blocks {
        let preferred_app_ref = block.app_refs.first().cloned().unwrap_or_default();

        for raw in block.products {
            let display_name = if let Some((_, text)) = translations.get(&raw.id) {
                text.clone()
            } else if !raw.text.is_empty() {
                raw.text.clone()
            } else {
                block.name.clone()
            };

            // Find associated ApplicationProgram XML deterministically
            let mut matched_app_key = None;
            for key in &sorted_app_keys {
                if !preferred_app_ref.is_empty() && (key.contains(&preferred_app_ref) || app_xmls.get(key).map(|c| c.contains(&preferred_app_ref)).unwrap_or(false)) {
                    matched_app_key = Some(key.clone());
                    break;
                }
            }
            if matched_app_key.is_none() && !sorted_app_keys.is_empty() {
                matched_app_key = Some(sorted_app_keys[0].clone());
            }

            let mut cos = Vec::new();
            let mut params = Vec::new();
            let mut assign_rules = Vec::new();
            let mut mask_version = "07B0h (System B)".to_string();
            let mut app_program_name = format!("Applikationsprogramm {}", raw.order_number);

            if let Some(ref app_key) = matched_app_key {
                if let Some(content) = app_xmls.get(app_key) {
                    if !app_cache.contains_key(app_key) {
                        let parsed = parse_app_program_xml(content);
                        app_cache.insert(app_key.clone(), parsed);
                    }
                    if let Some((c, p, m, n, _ptp, a)) = app_cache.get(app_key) {
                        cos = c.clone();
                        params = p.clone();
                        assign_rules = a.clone();
                        if let Some(ref mv) = m {
                            mask_version = mv.clone();
                        }
                        if let Some(ref an) = n {
                            app_program_name = an.clone();
                        }
                    }
                }
            }

            let channels = infer_channels_from_product(&raw.order_number, &display_name, &cos);

            catalog_products.push(CatalogProduct {
                id: raw.id,
                order_number: raw.order_number,
                manufacturer: manufacturer_name.clone(),
                name: display_name,
                hardware_name: block.name.clone(),
                application_program: app_program_name,
                mask_version,
                bus_current_ma: block.bus_current,
                default_channels: channels,
                communication_objects: cos,
                parameters: params,
                assign_rules,
            });
        }
    }

    Ok(catalog_products)
}

/// Helper to clean template strings and HTML entities in KNX XML like "{{ChNo}}" or "{{0:Jalousie}}" or "&quot;"
pub(super) fn clean_knx_template(text: &str) -> String {
    let mut s = text.to_string();
    s = s.replace("&quot;", "\"");
    s = s.replace("&amp;", "&");
    s = s.replace("&lt;", "<");
    s = s.replace("&gt;", ">");
    s = s.replace("&nbsp;", " ");
    s = s.replace("{{ChNo}}", "").replace("{{Channel}}", "");

    // Replace {{index:fallback_text}} with fallback_text, or strip {{index}}
    while let Some(start) = s.find("{{") {
        if let Some(end) = s[start..].find("}}") {
            let full_end = start + end + 2;
            let inner = &s[start + 2..start + end];
            if let Some(colon_pos) = inner.find(':') {
                let default_val = &inner[colon_pos + 1..];
                s = format!("{}{}{}", &s[..start], default_val, &s[full_end..]);
            } else {
                s = format!("{}{}", &s[..start], &s[full_end..]);
            }
        } else {
            break;
        }
    }

    // Clean multiple spaces and trim
    let mut cleaned = String::new();
    let mut last_was_space = false;
    for c in s.trim().trim_matches(':').trim().chars() {
        if c.is_whitespace() {
            if !last_was_space {
                cleaned.push(' ');
                last_was_space = true;
            }
        } else {
            cleaned.push(c);
            last_was_space = false;
        }
    }
    cleaned
}

#[derive(Clone, Default)]
pub struct ParsedComObjectRef {
    pub ref_id: String,
    pub text: Option<String>,
    pub function_text: Option<String>,
    pub dpt: Option<String>,
    pub object_size: Option<String>,
}

pub type ParsedAppProgram = (
    Vec<CommunicationObject>,
    Vec<DeviceParameter>,
    Option<String>,
    Option<String>,
    HashMap<String, String>,
    Vec<ParameterAssignRule>,
);

pub fn parse_app_program_xml(xml: &str) -> ParsedAppProgram {
    // PASS 1: Extract translations (with progressive language priority), ParameterTypes, and ParameterRefs
    let mut reader1 = Reader::from_str(xml);
    reader1.config_mut().trim_text(true);

    let mut de_translations: HashMap<String, HashMap<String, (u8, String)>> = HashMap::new();
    let mut en_translations: HashMap<String, HashMap<String, (u8, String)>> = HashMap::new();
    let mut param_types: HashMap<String, Vec<(String, String, String)>> = HashMap::new();
    let mut param_type_sizes: HashMap<String, u32> = HashMap::new();
    let mut param_type_meta: HashMap<String, ParamTypeMeta> = HashMap::new();
    let mut pref_to_param: HashMap<String, String> = HashMap::new();
    let mut pref_to_access: HashMap<String, String> = HashMap::new();
    let mut coref_to_co: HashMap<String, String> = HashMap::new();
    let mut coref_map: HashMap<String, ParsedComObjectRef> = HashMap::new();

    let mut mask_version = None;
    let mut app_name = None;

    let mut current_lang_id = String::new();
    let mut current_lang_prio: u8 = 0;
    let mut current_tr_ref = String::new();
    let mut current_pt_id = String::new();

    #[derive(Clone, Default)]
    struct RawModuleInstance {
        id: String,
        ref_id: String,
        args: HashMap<String, String>,
    }
    let mut module_arg_names: HashMap<String, String> = HashMap::new(); // arg_id -> arg_name (e.g. ChNo, ObjNumberBase)
    let mut module_instances: Vec<RawModuleInstance> = Vec::new();
    let mut current_module: Option<RawModuleInstance> = None;

    let mut buf = Vec::new();
    loop {
        match reader1.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "ApplicationProgram" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Name" {
                                app_name = Some(String::from_utf8_lossy(&attr.value).to_string());
                            } else if attr.key.as_ref() == b"MaskVersion" {
                                let m = String::from_utf8_lossy(&attr.value);
                                mask_version = Some(format!("{} (System B)", m));
                            }
                        }
                    }
                    "Language" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Identifier" {
                                let id = String::from_utf8_lossy(&attr.value).to_string();
                                current_lang_prio = get_lang_priority(&id);
                                current_lang_id = id;
                            }
                        }
                    }
                    "TranslationElement" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"RefId" {
                                current_tr_ref = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "Translation" if !current_tr_ref.is_empty() => {
                        let mut attr_name = String::new();
                        let mut text_val = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"AttributeName" {
                                attr_name = String::from_utf8_lossy(&attr.value).to_string();
                            } else if attr.key.as_ref() == b"Text" {
                                text_val = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        if !attr_name.is_empty() && !text_val.is_empty() {
                            let is_en = current_lang_id.to_lowercase().starts_with("en");
                            let target_map = if is_en { &mut en_translations } else { &mut de_translations };
                            let entry = target_map.entry(current_tr_ref.clone()).or_default();
                            let should_insert = match entry.get(&attr_name) {
                                Some((prev_prio, _)) => current_lang_prio >= *prev_prio,
                                None => true,
                            };
                            if should_insert {
                                entry.insert(attr_name, (current_lang_prio, text_val));
                            }
                        }
                    }
                    "ParameterType" => {
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"Id" {
                                current_pt_id = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                    }
                    "TypeNumber" if !current_pt_id.is_empty() => {
                        let meta = param_type_meta.entry(current_pt_id.clone()).or_default();
                        meta.is_float = Some(false);
                        meta.type_kind = Some("number".to_string());
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"SizeInBit" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        if let Ok(sz) = s.parse::<u32>() {
                                            meta.size_in_bit = Some(sz);
                                            param_type_sizes.insert(current_pt_id.clone(), sz);
                                        }
                                    }
                                }
                                b"minInclusive" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.min = s.parse::<f64>().ok();
                                    }
                                }
                                b"maxInclusive" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.max = s.parse::<f64>().ok();
                                    }
                                }
                                b"Increment" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.step = s.parse::<f64>().ok();
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    "TypeFloat" if !current_pt_id.is_empty() => {
                        let meta = param_type_meta.entry(current_pt_id.clone()).or_default();
                        meta.is_float = Some(true);
                        meta.type_kind = Some("float".to_string());
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"SizeInBit" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        if let Ok(sz) = s.parse::<u32>() {
                                            meta.size_in_bit = Some(sz);
                                            param_type_sizes.insert(current_pt_id.clone(), sz);
                                        }
                                    }
                                }
                                b"minInclusive" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.min = s.parse::<f64>().ok();
                                    }
                                }
                                b"maxInclusive" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.max = s.parse::<f64>().ok();
                                    }
                                }
                                b"Increment" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        meta.step = s.parse::<f64>().ok();
                                    }
                                }
                                _ => {}
                            }
                        }
                    }
                    "TypeRestriction" | "TypeText" if !current_pt_id.is_empty() => {
                        let meta = param_type_meta.entry(current_pt_id.clone()).or_default();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"SizeInBit" {
                                if let Ok(s) = std::str::from_utf8(&attr.value) {
                                    if let Ok(sz) = s.parse::<u32>() {
                                        meta.size_in_bit = Some(sz);
                                        param_type_sizes.insert(current_pt_id.clone(), sz);
                                    }
                                }
                            }
                        }
                    }
                    "Enumeration" if !current_pt_id.is_empty() => {
                        let meta = param_type_meta.entry(current_pt_id.clone()).or_default();
                        meta.type_kind = Some("enum".to_string());
                        let mut en_id = String::new();
                        let mut en_val = String::new();
                        let mut en_text = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => en_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Value" => en_val = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => en_text = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        param_types
                            .entry(current_pt_id.clone())
                            .or_default()
                            .push((en_id, en_val, en_text));
                    }
                    "ParameterRef" => {
                        let mut pr_id = String::new();
                        let mut pr_ref = String::new();
                        let mut pr_access = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => pr_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"RefId" => pr_ref = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Access" => pr_access = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                _ => {}
                            }
                        }
                        if !pr_id.is_empty() && !pr_ref.is_empty() {
                            pref_to_param.insert(pr_id.clone(), pr_ref);
                        }
                        if !pr_id.is_empty() {
                            if let Some(acc) = pr_access {
                                pref_to_access.insert(pr_id, acc);
                            }
                        }
                    }
                    "ComObjectRef" => {
                        let mut cor_id = String::new();
                        let mut cor_ref = String::new();
                        let mut cor_text = None;
                        let mut cor_func = None;
                        let mut cor_dpt = None;
                        let mut cor_size = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => cor_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"RefId" => cor_ref = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => {
                                    let s = String::from_utf8_lossy(&attr.value).to_string();
                                    if !s.is_empty() {
                                        cor_text = Some(s);
                                    }
                                }
                                b"FunctionText" => {
                                    let s = String::from_utf8_lossy(&attr.value).to_string();
                                    if !s.is_empty() {
                                        cor_func = Some(s);
                                    }
                                }
                                b"DatapointType" => {
                                    let raw_dpt = String::from_utf8_lossy(&attr.value);
                                    let formatted = format_knxprod_dpt(&raw_dpt);
                                    if !formatted.is_empty() {
                                        cor_dpt = Some(formatted);
                                    }
                                }
                                b"ObjectSize" => {
                                    let s = String::from_utf8_lossy(&attr.value).to_string();
                                    if !s.is_empty() {
                                        cor_size = Some(s);
                                    }
                                }
                                _ => {}
                            }
                        }
                        if !cor_id.is_empty() && !cor_ref.is_empty() {
                            coref_to_co.insert(cor_id.clone(), cor_ref.clone());
                            coref_map.insert(
                                cor_id,
                                ParsedComObjectRef {
                                    ref_id: cor_ref,
                                    text: cor_text,
                                    function_text: cor_func,
                                    dpt: cor_dpt,
                                    object_size: cor_size,
                                },
                            );
                        }
                    }
                    "Argument" => {
                        let mut arg_id = String::new();
                        let mut arg_name = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => arg_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Name" => arg_name = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        if !arg_id.is_empty() && !arg_name.is_empty() {
                            module_arg_names.insert(arg_id, arg_name);
                        }
                    }
                    "Module" => {
                        let mut m_id = String::new();
                        let mut m_ref = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => m_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"RefId" => m_ref = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        if !m_id.is_empty() && !m_ref.is_empty() {
                            current_module = Some(RawModuleInstance {
                                id: m_id,
                                ref_id: m_ref,
                                args: HashMap::new(),
                            });
                        }
                    }
                    "NumericArg" | "TextArg" => {
                        if let Some(ref mut cur_mod) = current_module {
                            let mut ref_id = String::new();
                            let mut val = String::new();
                            for attr in e.attributes().flatten() {
                                match attr.key.as_ref() {
                                    b"RefId" => ref_id = String::from_utf8_lossy(&attr.value).to_string(),
                                    b"Value" => val = String::from_utf8_lossy(&attr.value).to_string(),
                                    _ => {}
                                }
                            }
                            if !ref_id.is_empty() {
                                cur_mod.args.insert(ref_id, val);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "TranslationElement" => current_tr_ref.clear(),
                    "ParameterType" => current_pt_id.clear(),
                    "Module" => {
                        if let Some(m) = current_module.take() {
                            if !module_instances.iter().any(|existing| existing.id == m.id) {
                                module_instances.push(m);
                            }
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
        buf.clear();
    }

    let de_translations: HashMap<String, HashMap<String, String>> = de_translations
        .into_iter()
        .map(|(ref_id, attrs)| {
            let mapped = attrs.into_iter().map(|(attr, (_, val))| (attr, val)).collect();
            (ref_id, mapped)
        })
        .collect();

    let en_translations: HashMap<String, HashMap<String, String>> = en_translations
        .into_iter()
        .map(|(ref_id, attrs)| {
            let mapped = attrs.into_iter().map(|(attr, (_, val))| (attr, val)).collect();
            (ref_id, mapped)
        })
        .collect();

    // PASS 2: Parse CommunicationObjects, Parameters, and Dynamic hierarchy
    let mut reader2 = Reader::from_str(xml);
    reader2.config_mut().trim_text(true);

    let mut cos = Vec::new();
    let mut params_map: HashMap<String, DeviceParameter> = HashMap::new();
    let mut param_order: Vec<String> = Vec::new();

    let mut in_dynamic = false;
    let mut current_channel: Option<String> = None;
    let mut current_block: Option<String> = None;
    let mut current_section: Option<String> = None;
    let mut choose_stack: Vec<(String, Option<String>)> = Vec::new();
    let mut assign_rules: Vec<ParameterAssignRule> = Vec::new();
    let mut co_base_number_args: HashMap<String, String> = HashMap::new();

    let parse_co_from_event = |e: &quick_xml::events::BytesStart| -> Option<(CommunicationObject, Option<String>)> {
        let mut co = CommunicationObject {
            id: String::new(),
            number: 0,
            name: String::new(),
            object_text: String::new(),
            object_text_en: None,
            function_text: String::new(),
            function_text_en: None,
            dpt: String::new(),
            object_size: String::new(),
            flags: ComObjectFlags::default(),
            group_address_ids: vec![],
            group_addresses: vec![],
            depends_on: None,
            dynamic_variants: vec![],
        };
        let mut base_num_arg = None;

        for attr in e.attributes().flatten() {
            match attr.key.as_ref() {
                b"Id" => co.id = String::from_utf8_lossy(&attr.value).to_string(),
                b"Number" => {
                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                        co.number = s.parse::<u32>().unwrap_or(0);
                    }
                }
                b"BaseNumber" => {
                    let s = String::from_utf8_lossy(&attr.value).to_string();
                    if !s.is_empty() {
                        base_num_arg = Some(s);
                    }
                }
                b"Name" => co.name = String::from_utf8_lossy(&attr.value).to_string(),
                b"Text" => co.object_text = String::from_utf8_lossy(&attr.value).to_string(),
                b"FunctionText" => co.function_text = String::from_utf8_lossy(&attr.value).to_string(),
                b"ObjectSize" => co.object_size = String::from_utf8_lossy(&attr.value).to_string(),
                b"DatapointType" => {
                    let raw_dpt = String::from_utf8_lossy(&attr.value);
                    co.dpt = format_knxprod_dpt(&raw_dpt);
                }
                b"CommunicationFlag" => co.flags.communication = attr.value.as_ref() == b"Enabled",
                b"ReadFlag" => co.flags.read = attr.value.as_ref() == b"Enabled",
                b"WriteFlag" => co.flags.write = attr.value.as_ref() == b"Enabled",
                b"TransmitFlag" => co.flags.transmit = attr.value.as_ref() == b"Enabled",
                b"UpdateFlag" => co.flags.update = attr.value.as_ref() == b"Enabled",
                _ => {}
            }
        }

        if !co.id.is_empty() {
            Some((co, base_num_arg))
        } else {
            None
        }
    };

    let handle_com_object_ref_ref = |e: &quick_xml::events::BytesStart,
                                     cos: &mut Vec<CommunicationObject>,
                                     coref_map: &HashMap<String, ParsedComObjectRef>,
                                     coref_to_co: &HashMap<String, String>,
                                     de_trans: &HashMap<String, HashMap<String, String>>,
                                     en_trans: &HashMap<String, HashMap<String, String>>,
                                     choose_stack: &[(String, Option<String>)]| {
        let mut corref_id = String::new();
        for attr in e.attributes().flatten() {
            if attr.key.as_ref() == b"RefId" {
                corref_id = String::from_utf8_lossy(&attr.value).to_string();
            }
        }
        if corref_id.is_empty() {
            return;
        }

        let target_co_id = coref_to_co.get(&corref_id).cloned().unwrap_or_else(|| {
            if let Some(pos) = corref_id.rfind("_R-") {
                corref_id[..pos].to_string()
            } else {
                corref_id.clone()
            }
        });

        let active_conditions: Vec<ParameterCondition> = choose_stack
            .iter()
            .filter_map(|(pid, val_opt)| {
                val_opt.as_ref().map(|v| ParameterCondition {
                    param_id: pid.clone(),
                    when_values: vec![v.clone()],
                })
            })
            .collect();

        let mut var_obj_text = None;
        let mut var_obj_text_en = None;
        let mut var_func_text = None;
        let mut var_func_text_en = None;
        let mut var_dpt = None;
        let mut var_size = None;

        if let Some(txt) = de_trans.get(&corref_id).and_then(|m| m.get("Text")) {
            let clean = clean_knx_template(txt);
            if !clean.is_empty() {
                var_obj_text = Some(clean);
            }
        } else if let Some(cor) = coref_map.get(&corref_id) {
            if let Some(ref t) = cor.text {
                let clean = clean_knx_template(t);
                if !clean.is_empty() {
                    var_obj_text = Some(clean);
                }
            }
        }

        if let Some(txt_en) = en_trans.get(&corref_id).and_then(|m| m.get("Text")) {
            let clean_en = clean_knx_template(txt_en);
            if !clean_en.is_empty() {
                var_obj_text_en = Some(clean_en);
            }
        }

        if let Some(ftxt) = de_trans.get(&corref_id).and_then(|m| m.get("FunctionText")) {
            let clean = clean_knx_template(ftxt);
            if !clean.is_empty() {
                var_func_text = Some(clean);
            }
        } else if let Some(cor) = coref_map.get(&corref_id) {
            if let Some(ref ft) = cor.function_text {
                let clean = clean_knx_template(ft);
                if !clean.is_empty() {
                    var_func_text = Some(clean);
                }
            }
        }

        if let Some(ftxt_en) = en_trans.get(&corref_id).and_then(|m| m.get("FunctionText")) {
            let clean_en = clean_knx_template(ftxt_en);
            if !clean_en.is_empty() {
                var_func_text_en = Some(clean_en);
            }
        }

        if let Some(cor) = coref_map.get(&corref_id) {
            var_dpt = cor.dpt.clone();
            var_size = cor.object_size.clone();
        }

        if let Some(co) = cos.iter_mut().find(|c| c.id == target_co_id || c.id == corref_id) {
            let final_func_text = var_func_text.clone().or_else(|| {
                if !co.function_text.is_empty() {
                    Some(co.function_text.clone())
                } else {
                    None
                }
            });
            let final_func_text_en = var_func_text_en.clone().or_else(|| co.function_text_en.clone());
            let final_dpt = var_dpt.clone().or_else(|| {
                if !co.dpt.is_empty() && co.dpt != "1.001" {
                    Some(co.dpt.clone())
                } else {
                    None
                }
            });
            let final_size = var_size.clone().or_else(|| {
                if !co.object_size.is_empty() {
                    Some(co.object_size.clone())
                } else {
                    None
                }
            });

            let is_first_variant = co.dynamic_variants.is_empty();
            let variant = ComObjectDynamicVariant {
                object_text: var_obj_text.clone(),
                object_text_en: var_obj_text_en.clone(),
                function_text: final_func_text,
                function_text_en: final_func_text_en,
                dpt: final_dpt,
                object_size: final_size,
                conditions: active_conditions.clone(),
            };
            if !co.dynamic_variants.contains(&variant) {
                co.dynamic_variants.push(variant);
            }

            // Only overwrite base KO fields on the first variant (or if empty) so subsequent mutually-exclusive <when> branches don't clobber the default
            if is_first_variant || co.object_text.is_empty() {
                if let Some(ref ot) = var_obj_text {
                    co.object_text = ot.clone();
                }
                if let Some(ref ote) = var_obj_text_en {
                    if ote != &co.object_text {
                        co.object_text_en = Some(ote.clone());
                    }
                }
            }
            if is_first_variant || co.function_text.is_empty() {
                if let Some(ref ft) = var_func_text {
                    co.function_text = ft.clone();
                }
                if let Some(ref fte) = var_func_text_en {
                    if fte != &co.function_text {
                        co.function_text_en = Some(fte.clone());
                    }
                }
            }
            if is_first_variant || co.dpt.is_empty() || co.dpt == "1.001" {
                if let Some(ref dpt) = var_dpt {
                    co.dpt = dpt.clone();
                }
            }
            if is_first_variant || co.object_size.is_empty() {
                if let Some(ref sz) = var_size {
                    co.object_size = sz.clone();
                }
            }

            if !active_conditions.is_empty() {
                if let Some(last_cond) = active_conditions.last() {
                    if let Some(ref mut dep) = co.depends_on {
                        if dep.param_id == last_cond.param_id {
                            for v in &last_cond.when_values {
                                if !dep.when_values.contains(v) {
                                    dep.when_values.push(v.clone());
                                }
                            }
                        }
                        for ac in &active_conditions {
                            if let Some(existing_cond) = dep.conditions.iter_mut().find(|c| c.param_id == ac.param_id) {
                                for v in &ac.when_values {
                                    if !existing_cond.when_values.contains(v) {
                                        existing_cond.when_values.push(v.clone());
                                    }
                                }
                            } else {
                                dep.conditions.push(ac.clone());
                            }
                        }
                    } else {
                        co.depends_on = Some(ParameterDependency {
                            param_id: last_cond.param_id.clone(),
                            when_values: last_cond.when_values.clone(),
                            conditions: active_conditions,
                        });
                    }
                }
            }
        }
    };

    let parse_param_from_event = |e: &quick_xml::events::BytesStart,
                                  de_trans: &HashMap<String, HashMap<String, String>>,
                                  en_trans: &HashMap<String, HashMap<String, String>>,
                                  pt_map: &HashMap<String, Vec<(String, String, String)>>,
                                  pt_meta: &HashMap<String, ParamTypeMeta>|
     -> Option<(DeviceParameter, String, Option<u32>, Option<u8>)> {
        let mut p_id = String::new();
        let mut p_name = String::new();
        let mut p_text = String::new();
        let mut p_val = String::new();
        let mut p_suffix = None;
        let mut pt_id = String::new();
        let mut p_access = String::new();
        let mut p_offset: Option<u32> = None;
        let mut p_bit_offset: Option<u8> = None;

        for attr in e.attributes().flatten() {
            match attr.key.as_ref() {
                b"Id" => p_id = String::from_utf8_lossy(&attr.value).to_string(),
                b"Name" => p_name = String::from_utf8_lossy(&attr.value).to_string(),
                b"Text" => p_text = String::from_utf8_lossy(&attr.value).to_string(),
                b"Access" => p_access = String::from_utf8_lossy(&attr.value).to_string(),
                b"Value" => {
                    p_val = String::from_utf8_lossy(&attr.value).to_string();
                }
                b"SuffixText" => {
                    let s = String::from_utf8_lossy(&attr.value).trim().to_string();
                    if !s.is_empty() {
                        p_suffix = Some(s);
                    }
                }
                b"ParameterType" => {
                    pt_id = String::from_utf8_lossy(&attr.value).to_string();
                }
                b"Offset" => {
                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                        p_offset = s.parse::<u32>().ok();
                    }
                }
                b"BitOffset" => {
                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                        p_bit_offset = s.parse::<u8>().ok();
                    }
                }
                _ => {}
            }
        }

        if p_id.is_empty() {
            return None;
        }

        let trans_text = de_trans
            .get(&p_id)
            .and_then(|m| m.get("Text"))
            .cloned()
            .unwrap_or_else(|| {
                if !p_text.is_empty() {
                    p_text.clone()
                } else if !p_name.is_empty() {
                    p_name
                        .strip_prefix("Param_")
                        .unwrap_or(&p_name)
                        .replace('_', " ")
                } else {
                    p_id.clone()
                }
            });
        let clean_text = clean_knx_template(&trans_text);

        let text_en_opt = en_trans
            .get(&p_id)
            .and_then(|m| m.get("Text"))
            .map(|t| clean_knx_template(t))
            .filter(|t| !t.is_empty() && t != &clean_text);

        let mut enum_opts = Vec::new();
        let mut legacy_opts = Vec::new();
        if let Some(opts) = pt_map.get(&pt_id) {
            for (en_id, en_val, en_raw) in opts {
                let en_tr = de_trans
                    .get(en_id)
                    .and_then(|m| m.get("Text"))
                    .cloned()
                    .unwrap_or_else(|| en_raw.clone());
                let clean_en = clean_knx_template(&en_tr);
                let opt_en_text = en_trans
                    .get(en_id)
                    .and_then(|m| m.get("Text"))
                    .map(|t| clean_knx_template(t))
                    .filter(|t| !t.is_empty() && t != &clean_en);

                legacy_opts.push(clean_en.clone());
                enum_opts.push(ParameterOption {
                    value: en_val.clone(),
                    text: clean_en,
                    text_en: opt_en_text,
                });
            }
        }

        let (min, max, step, is_float) = if let Some(meta) = pt_meta.get(&pt_id) {
            let min = meta.min;
            let max = meta.max;
            let mut step = meta.step;
            let mut is_fl = meta.is_float;

            if let Some(ref sfx) = p_suffix {
                let sfx_clean = sfx.trim().to_lowercase();
                if sfx_clean == "s" || sfx_clean == "sek" || sfx_clean == "sekunden" || sfx_clean == "sec"
                    || sfx_clean == "min" || sfx_clean == "minuten" || sfx_clean == "m"
                    || sfx_clean == "h" || sfx_clean == "std" || sfx_clean == "stunden"
                    || sfx_clean == "ms" || sfx_clean == "millisekunden"
                    || sfx_clean == "%" || sfx_clean == "prozent" {
                    is_fl = Some(false);
                    if step.is_none() || step.unwrap_or(1.0) < 1.0 {
                        step = Some(1.0);
                    }
                }
            }
            (min, max, step, is_fl)
        } else {
            let mut is_fl = None;
            let mut step = None;
            if let Some(ref sfx) = p_suffix {
                let sfx_clean = sfx.trim().to_lowercase();
                if sfx_clean == "s" || sfx_clean == "sek" || sfx_clean == "sekunden" || sfx_clean == "sec"
                    || sfx_clean == "min" || sfx_clean == "minuten" || sfx_clean == "m"
                    || sfx_clean == "h" || sfx_clean == "std" || sfx_clean == "stunden"
                    || sfx_clean == "ms" || sfx_clean == "millisekunden"
                    || sfx_clean == "%" || sfx_clean == "prozent" {
                    is_fl = Some(false);
                    step = Some(1.0);
                }
            }
            (None, None, step, is_fl)
        };

        let param_type = if !enum_opts.is_empty() {
            "enum".to_string()
        } else if pt_id.contains("Enable") || pt_id.contains("Binary") {
            "boolean".to_string()
        } else if let Some(meta) = pt_meta.get(&pt_id) {
            if meta.type_kind.as_deref() == Some("float") {
                "float".to_string()
            } else if meta.type_kind.as_deref() == Some("number") {
                "number".to_string()
            } else if meta.type_kind.as_deref() == Some("text") {
                "text".to_string()
            } else if pt_id.contains("Number") || pt_id.contains("Time") || pt_id.contains("Val") {
                "number".to_string()
            } else {
                "text".to_string()
            }
        } else if pt_id.contains("Number") || pt_id.contains("Time") || pt_id.contains("Val") {
            "number".to_string()
        } else {
            "text".to_string()
        };

        let has_real_text = de_trans.get(&p_id).and_then(|m| m.get("Text")).is_some() || !p_text.is_empty();
        let is_dummy = p_name.to_lowercase().starts_with("dummy") || p_text.to_lowercase().starts_with("dummy");
        let is_internal = p_access == "None"
            || is_dummy
            || (!has_real_text && (p_name.contains('_') || p_name.starts_with("logic_") || p_name.starts_with("SetInvisible") || p_name.starts_with("GlobalSwitch") || p_name.starts_with("HWT") || p_name.starts_with("OM_")));

        let access = if is_internal {
            Some("None".to_string())
        } else if !p_access.is_empty() {
            Some(p_access)
        } else {
            None
        };

        Some((
            DeviceParameter {
                id: p_id,
                name: p_name,
                text: clean_text,
                text_en: text_en_opt,
                param_type,
                value: p_val.clone(),
                default_value: p_val,
                suffix: p_suffix,
                options: legacy_opts,
                enum_options: enum_opts,
                page: None,
                pages: Vec::new(),
                section: None,
                depends_on: None,
                access,
                offset: None,
                bit_offset: None,
                size_in_bit: None,
                min,
                max,
                step,
                is_float,
            },
            pt_id,
            p_offset,
            p_bit_offset,
        ))
    };

    #[derive(Default, Clone)]
    struct ActiveUnion {
        size_in_bit: Option<u32>,
        offset: Option<u32>,
        bit_offset: Option<u8>,
    }

    let mut current_union: Option<ActiveUnion> = None;
    let mut current_param_id: Option<String> = None;
    let mut param_to_pt: HashMap<String, String> = HashMap::new();

    buf.clear();
    loop {
        match reader2.read_event_into(&mut buf) {
            Ok(Event::Start(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "Dynamic" => in_dynamic = true,
                    "Channel" if in_dynamic => {
                        let mut ch_id = String::new();
                        let mut ch_text = String::new();
                        let mut ch_name = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => ch_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => ch_text = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Name" => ch_name = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        let raw = de_translations
                            .get(&ch_id)
                            .and_then(|m| m.get("Text"))
                            .cloned()
                            .unwrap_or(if !ch_text.is_empty() { ch_text } else { ch_name });
                        let clean = clean_knx_template(&raw);
                        current_channel = if clean.is_empty() { None } else { Some(clean) };
                        current_block = None;
                        current_section = None;
                    }
                    "ChannelIndependentBlock" if in_dynamic => {
                        current_channel = None;
                        current_block = None;
                        current_section = None;
                    }
                    "ParameterBlock" if in_dynamic => {
                        let mut pb_id = String::new();
                        let mut pb_text = String::new();
                        let mut pb_name = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => pb_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => pb_text = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Name" => pb_name = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        let raw = de_translations
                            .get(&pb_id)
                            .and_then(|m| m.get("Text"))
                            .cloned()
                            .unwrap_or(if !pb_text.is_empty() { pb_text } else { pb_name });
                        let clean = clean_knx_template(&raw);
                        if !clean.is_empty() {
                            current_block = Some(clean);
                        }
                        current_section = None;
                    }
                    "ParameterSeparator" if in_dynamic => {
                        let mut sep_id = String::new();
                        let mut sep_text = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => sep_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => sep_text = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        let raw = de_translations
                            .get(&sep_id)
                            .and_then(|m| m.get("Text"))
                            .cloned()
                            .unwrap_or(sep_text);
                        let clean = raw.trim().to_string();
                        if !clean.is_empty() {
                            current_section = Some(clean);
                        }
                    }
                    "choose" if in_dynamic => {
                        let mut pref_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"ParamRefId" {
                                pref_id = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        let param_id = pref_to_param.get(&pref_id).cloned().unwrap_or(pref_id);
                        choose_stack.push((param_id, None));
                    }
                    "when" if in_dynamic => {
                        let mut test_val = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"test" {
                                test_val = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        if let Some(top) = choose_stack.last_mut() {
                            top.1 = Some(test_val);
                        }
                    }
                    "Assign" if in_dynamic => {
                        let mut target_ref = String::new();
                        let mut source_ref = String::new();
                        let mut val_attr = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"TargetParamRefRef" => target_ref = String::from_utf8_lossy(&attr.value).to_string(),
                                b"SourceParamRefRef" => source_ref = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Value" => val_attr = Some(String::from_utf8_lossy(&attr.value).to_string()),
                                _ => {}
                            }
                        }
                        if !target_ref.is_empty() {
                            let target_id = pref_to_param.get(&target_ref).cloned().unwrap_or_else(|| {
                                if let Some(pos) = target_ref.rfind("_R-") {
                                    target_ref[..pos].to_string()
                                } else {
                                    target_ref.clone()
                                }
                            });
                            let source_id = if !source_ref.is_empty() {
                                Some(pref_to_param.get(&source_ref).cloned().unwrap_or_else(|| {
                                    if let Some(pos) = source_ref.rfind("_R-") {
                                        source_ref[..pos].to_string()
                                    } else {
                                        source_ref.clone()
                                    }
                                }))
                            } else {
                                None
                            };

                            let active_conditions: Vec<ParameterCondition> = choose_stack
                                .iter()
                                .filter_map(|(pid, val_opt)| {
                                    val_opt.as_ref().map(|v| ParameterCondition {
                                        param_id: pid.clone(),
                                        when_values: vec![v.clone()],
                                    })
                                })
                                .collect();

                            assign_rules.push(ParameterAssignRule {
                                target_param_id: target_id,
                                source_param_id: source_id,
                                value: val_attr,
                                conditions: active_conditions,
                            });
                        }
                    }
                    "Union" => {
                        let mut sz_bit = None;
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"SizeInBit" {
                                if let Ok(s) = std::str::from_utf8(&attr.value) {
                                    sz_bit = s.parse::<u32>().ok();
                                }
                            }
                        }
                        current_union = Some(ActiveUnion {
                            size_in_bit: sz_bit,
                            offset: None,
                            bit_offset: None,
                        });
                    }
                    "Memory" => {
                        let mut m_offset = None;
                        let mut m_bit_offset = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Offset" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        m_offset = s.parse::<u32>().ok();
                                    }
                                }
                                b"BitOffset" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        m_bit_offset = s.parse::<u8>().ok();
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(ref pid) = current_param_id {
                            if let Some(p) = params_map.get_mut(pid) {
                                p.offset = m_offset;
                                p.bit_offset = m_bit_offset.or(Some(0));
                                if p.size_in_bit.is_none() {
                                    if let Some(ptid) = param_to_pt.get(pid) {
                                        p.size_in_bit = param_type_sizes.get(ptid).copied();
                                    }
                                }
                            }
                        } else if let Some(ref mut u) = current_union {
                            u.offset = m_offset;
                            u.bit_offset = m_bit_offset.or(Some(0));
                        }
                    }
                    "ComObject" => {
                        if let Some((mut co, base_num_arg)) = parse_co_from_event(&e) {
                            if let Some(bn) = base_num_arg {
                                co_base_number_args.insert(co.id.clone(), bn);
                            }
                            if let Some(txt) = de_translations.get(&co.id).and_then(|m| m.get("Text")) {
                                co.object_text = txt.clone();
                            }
                            if let Some(ftxt) = de_translations.get(&co.id).and_then(|m| m.get("FunctionText")) {
                                co.function_text = ftxt.clone();
                            }
                            if let Some(txt_en) = en_translations.get(&co.id).and_then(|m| m.get("Text")) {
                                let clean_en = clean_knx_template(txt_en);
                                if !clean_en.is_empty() && clean_en != co.object_text {
                                    co.object_text_en = Some(clean_en);
                                }
                            }
                            if let Some(ftxt_en) = en_translations.get(&co.id).and_then(|m| m.get("FunctionText")) {
                                let clean_en = clean_knx_template(ftxt_en);
                                if !clean_en.is_empty() && clean_en != co.function_text {
                                    co.function_text_en = Some(clean_en);
                                }
                            }
                            cos.push(co);
                        }
                    }
                    "Parameter" => {
                        if let Some((mut p, pt_id, attr_offset, attr_bit_offset)) = parse_param_from_event(&e, &de_translations, &en_translations, &param_types, &param_type_meta) {
                            let final_offset = match (current_union.as_ref().and_then(|u| u.offset), attr_offset) {
                                (Some(u_off), Some(p_off)) => Some(u_off + p_off),
                                (Some(u_off), None) => Some(u_off),
                                (None, Some(p_off)) => Some(p_off),
                                (None, None) => None,
                            };
                            let final_bit_offset = match (current_union.as_ref().and_then(|u| u.bit_offset), attr_bit_offset) {
                                (Some(u_bit), Some(p_bit)) => Some(u_bit + p_bit),
                                (Some(u_bit), None) => Some(u_bit),
                                (None, Some(p_bit)) => Some(p_bit),
                                (None, None) => None,
                            };
                            let final_size = current_union.as_ref().and_then(|u| u.size_in_bit)
                                .or_else(|| param_type_sizes.get(&pt_id).copied());

                            p.offset = final_offset;
                            p.bit_offset = final_bit_offset;
                            p.size_in_bit = final_size;

                            let pid = p.id.clone();
                            current_param_id = Some(pid.clone());
                            param_to_pt.insert(pid.clone(), pt_id);
                            param_order.push(pid.clone());
                            params_map.insert(pid, p);
                        }
                    }
                    "ComObjectRefRef" if in_dynamic => {
                        handle_com_object_ref_ref(&e, &mut cos, &coref_map, &coref_to_co, &de_translations, &en_translations, &choose_stack);
                    }
                    _ => {}
                }
            }
            Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "ParameterRefRef" if in_dynamic => {
                        let mut pref_id = String::new();
                        for attr in e.attributes().flatten() {
                            if attr.key.as_ref() == b"RefId" {
                                pref_id = String::from_utf8_lossy(&attr.value).to_string();
                            }
                        }
                        let p_id = pref_to_param.get(&pref_id).cloned().unwrap_or_else(|| {
                            // Fallback: strip _R-... from ID if present
                            if let Some(pos) = pref_id.rfind("_R-") {
                                pref_id[..pos].to_string()
                            } else {
                                pref_id.clone()
                            }
                        });
                        let pref_access = pref_to_access.get(&pref_id).cloned();
                        if let Some(p) = params_map.get_mut(&p_id) {
                            if let Some(ref acc) = pref_access {
                                if acc == "ReadWrite" || acc == "Value" || acc == "Read" {
                                    p.access = Some(acc.clone());
                                } else if acc == "None" && p.access.is_none() {
                                    p.access = Some("None".to_string());
                                }
                            }

                            let is_ref_none = pref_access.as_deref() == Some("None");

                            if !is_ref_none {
                                let page_name_opt = match (&current_channel, &current_block) {
                                    (Some(ch), Some(pb)) => Some(format!("{} > {}", ch, pb)),
                                    (Some(ch), None) => Some(ch.clone()),
                                    (None, Some(pb)) => Some(pb.clone()),
                                    (None, None) => None,
                                };
                                if let Some(page_name) = page_name_opt {
                                    if p.page.is_none() {
                                        p.page = Some(page_name.clone());
                                    }
                                    if !p.pages.contains(&page_name) {
                                        p.pages.push(page_name);
                                    }
                                }
                                if p.section.is_none() && current_section.is_some() {
                                    p.section = current_section.clone();
                                }
                            }

                            let active_conditions: Vec<ParameterCondition> = choose_stack
                                .iter()
                                .filter_map(|(pid, val_opt)| {
                                    val_opt.as_ref().map(|v| ParameterCondition {
                                        param_id: pid.clone(),
                                        when_values: vec![v.clone()],
                                    })
                                })
                                .collect();

                            if !active_conditions.is_empty() {
                                if let Some(last_cond) = active_conditions.last() {
                                    if let Some(ref mut dep) = p.depends_on {
                                        if dep.param_id == last_cond.param_id {
                                            for v in &last_cond.when_values {
                                                if !dep.when_values.contains(v) {
                                                    dep.when_values.push(v.clone());
                                                }
                                            }
                                        }
                                        for ac in &active_conditions {
                                            if let Some(existing_cond) = dep.conditions.iter_mut().find(|c| c.param_id == ac.param_id) {
                                                for v in &ac.when_values {
                                                    if !existing_cond.when_values.contains(v) {
                                                        existing_cond.when_values.push(v.clone());
                                                    }
                                                }
                                            } else {
                                                dep.conditions.push(ac.clone());
                                            }
                                        }
                                    } else {
                                        p.depends_on = Some(ParameterDependency {
                                            param_id: last_cond.param_id.clone(),
                                            when_values: last_cond.when_values.clone(),
                                            conditions: active_conditions,
                                        });
                                    }
                                }
                            }
                        }
                    }
                    "ParameterSeparator" if in_dynamic => {
                        let mut sep_id = String::new();
                        let mut sep_text = String::new();
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Id" => sep_id = String::from_utf8_lossy(&attr.value).to_string(),
                                b"Text" => sep_text = String::from_utf8_lossy(&attr.value).to_string(),
                                _ => {}
                            }
                        }
                        let raw = de_translations
                            .get(&sep_id)
                            .and_then(|m| m.get("Text"))
                            .cloned()
                            .unwrap_or(sep_text);
                        let clean = raw.trim().to_string();
                        if !clean.is_empty() {
                            current_section = Some(clean);
                        }
                    }
                    "ComObject" => {
                        if let Some((mut co, base_num_arg)) = parse_co_from_event(&e) {
                            if let Some(bn) = base_num_arg {
                                co_base_number_args.insert(co.id.clone(), bn);
                            }
                            if let Some(txt) = de_translations.get(&co.id).and_then(|m| m.get("Text")) {
                                co.object_text = txt.clone();
                            }
                            if let Some(ftxt) = de_translations.get(&co.id).and_then(|m| m.get("FunctionText")) {
                                co.function_text = ftxt.clone();
                            }
                            if let Some(txt_en) = en_translations.get(&co.id).and_then(|m| m.get("Text")) {
                                let clean_en = clean_knx_template(txt_en);
                                if !clean_en.is_empty() && clean_en != co.object_text {
                                    co.object_text_en = Some(clean_en);
                                }
                            }
                            if let Some(ftxt_en) = en_translations.get(&co.id).and_then(|m| m.get("FunctionText")) {
                                let clean_en = clean_knx_template(ftxt_en);
                                if !clean_en.is_empty() && clean_en != co.function_text {
                                    co.function_text_en = Some(clean_en);
                                }
                            }
                            cos.push(co);
                        }
                    }
                    "ComObjectRefRef" if in_dynamic => {
                        handle_com_object_ref_ref(&e, &mut cos, &coref_map, &coref_to_co, &de_translations, &en_translations, &choose_stack);
                    }
                    "Memory" => {
                        let mut m_offset = None;
                        let mut m_bit_offset = None;
                        for attr in e.attributes().flatten() {
                            match attr.key.as_ref() {
                                b"Offset" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        m_offset = s.parse::<u32>().ok();
                                    }
                                }
                                b"BitOffset" => {
                                    if let Ok(s) = std::str::from_utf8(&attr.value) {
                                        m_bit_offset = s.parse::<u8>().ok();
                                    }
                                }
                                _ => {}
                            }
                        }
                        if let Some(ref pid) = current_param_id {
                            if let Some(p) = params_map.get_mut(pid) {
                                p.offset = m_offset;
                                p.bit_offset = m_bit_offset.or(Some(0));
                                if p.size_in_bit.is_none() {
                                    if let Some(ptid) = param_to_pt.get(pid) {
                                        p.size_in_bit = param_type_sizes.get(ptid).copied();
                                    }
                                }
                            }
                        } else if let Some(ref mut u) = current_union {
                            u.offset = m_offset;
                            u.bit_offset = m_bit_offset.or(Some(0));
                        }
                    }
                    "Parameter" => {
                        if let Some((mut p, pt_id, attr_offset, attr_bit_offset)) = parse_param_from_event(&e, &de_translations, &en_translations, &param_types, &param_type_meta) {
                            let final_offset = match (current_union.as_ref().and_then(|u| u.offset), attr_offset) {
                                (Some(u_off), Some(p_off)) => Some(u_off + p_off),
                                (Some(u_off), None) => Some(u_off),
                                (None, Some(p_off)) => Some(p_off),
                                (None, None) => None,
                            };
                            let final_bit_offset = match (current_union.as_ref().and_then(|u| u.bit_offset), attr_bit_offset) {
                                (Some(u_bit), Some(p_bit)) => Some(u_bit + p_bit),
                                (Some(u_bit), None) => Some(u_bit),
                                (None, Some(p_bit)) => Some(p_bit),
                                (None, None) => None,
                            };
                            let final_size = current_union.as_ref().and_then(|u| u.size_in_bit)
                                .or_else(|| param_type_sizes.get(&pt_id).copied());

                            p.offset = final_offset;
                            p.bit_offset = final_bit_offset;
                            p.size_in_bit = final_size;

                            let pid = p.id.clone();
                            param_to_pt.insert(pid.clone(), pt_id);
                            param_order.push(pid.clone());
                            params_map.insert(pid, p);
                        }
                    }
                    _ => {}
                }
            }
            Ok(Event::End(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                match tag.as_str() {
                    "Dynamic" => in_dynamic = false,
                    "Channel" => {
                        current_channel = None;
                        current_block = None;
                        current_section = None;
                    }
                    "ParameterBlock" => {
                        current_block = None;
                        current_section = None;
                    }
                    "choose" => {
                        choose_stack.pop();
                    }
                    "when" => {
                        if let Some(top) = choose_stack.last_mut() {
                            top.1 = None;
                        }
                    }
                    "Parameter" => {
                        current_param_id = None;
                    }
                    "Union" => {
                        current_union = None;
                    }
                    _ => {}
                }
            }
            Ok(Event::Eof) => break,
            _ => {}
        }
        buf.clear();
    }

    // Assemble final parameters list: parameters assigned to pages in Dynamic first, followed by others
    let mut final_params = Vec::new();
    let mut added_ids = std::collections::HashSet::new();

    for id in &param_order {
        if let Some(p) = params_map.get(id) {
            if p.page.is_some() && added_ids.insert(id.clone()) {
                final_params.push(p.clone());
            }
        }
    }
    for id in &param_order {
        if let Some(p) = params_map.get(id) {
            if added_ids.insert(id.clone()) {
                final_params.push(p.clone());
            }
        }
    }

    // Expand ModuleDefs (<ModuleDef>) across all <Module> instances (e.g. Kanal A..H on AKH-0800.03)
    if !module_instances.is_empty() {
        let mut expanded_cos: Vec<CommunicationObject> = Vec::new();
        let mut consumed_template_ids: std::collections::HashSet<String> = std::collections::HashSet::new();

        for m in &module_instances {
            // Find channel label argument deterministically (Pass 1: explicit ChNo/Channel/argCH, Pass 2: alphabetic fallback)
            let mut ch_label_opt: Option<String> = None;
            for (arg_ref, arg_val) in &m.args {
                if arg_val.is_empty() {
                    continue;
                }
                let arg_name = module_arg_names.get(arg_ref).map(|s| s.as_str()).unwrap_or("");
                if arg_name.eq_ignore_ascii_case("ChNo")
                    || arg_name.eq_ignore_ascii_case("Channel")
                    || arg_name.eq_ignore_ascii_case("argCH")
                {
                    ch_label_opt = Some(arg_val.clone());
                    break;
                }
            }
            if ch_label_opt.is_none() {
                let mut candidates: Vec<&String> = m
                    .args
                    .values()
                    .filter(|v| !v.is_empty() && v.chars().all(|c| c.is_ascii_alphabetic() || c == '/' || c == ' '))
                    .collect();
                candidates.sort();
                if let Some(first) = candidates.first() {
                    ch_label_opt = Some((*first).clone());
                }
            }

            let prefix = format!("{}_", m.ref_id);
            for co in &cos {
                if co.id.starts_with(&prefix) {
                    consumed_template_ids.insert(co.id.clone());
                    let suffix = &co.id[prefix.len()..];
                    let base_offset: u32 = co_base_number_args
                        .get(&co.id)
                        .and_then(|arg_id| m.args.get(arg_id))
                        .and_then(|val_str| val_str.parse::<u32>().ok())
                        .unwrap_or(0);

                    let mut inst_co = co.clone();
                    inst_co.id = format!("{}_{}", m.id, suffix);
                    inst_co.number = base_offset + co.number;

                    if let Some(ref ch_label) = ch_label_opt {
                        let apply_ch_label = |txt: &str, is_en: bool| -> String {
                            let trimmed = txt.trim();
                            if trimmed == "Kanal" || trimmed == "Kanal A" || trimmed.starts_with("Kanal A:") || trimmed.starts_with("Kanal A ") {
                                if trimmed == "Kanal" || trimmed == "Kanal A" {
                                    format!("Kanal {}", ch_label)
                                } else {
                                    trimmed.replacen("Kanal A", &format!("Kanal {}", ch_label), 1)
                                }
                            } else if trimmed == "Channel" || trimmed == "Channel A" || trimmed.starts_with("Channel A:") || trimmed.starts_with("Channel A ") {
                                if trimmed == "Channel" || trimmed == "Channel A" {
                                    format!("Channel {}", ch_label)
                                } else {
                                    trimmed.replacen("Channel A", &format!("Channel {}", ch_label), 1)
                                }
                            } else if trimmed.is_empty() {
                                if is_en {
                                    format!("Channel {}", ch_label)
                                } else {
                                    format!("Kanal {}", ch_label)
                                }
                            } else {
                                trimmed.to_string()
                            }
                        };

                        inst_co.object_text = apply_ch_label(&inst_co.object_text, false);
                        if let Some(ref en_txt) = inst_co.object_text_en {
                            inst_co.object_text_en = Some(apply_ch_label(en_txt, true));
                        }
                        for var in &mut inst_co.dynamic_variants {
                            if let Some(ref ot) = var.object_text {
                                var.object_text = Some(apply_ch_label(ot, false));
                            }
                            if let Some(ref ote) = var.object_text_en {
                                var.object_text_en = Some(apply_ch_label(ote, true));
                            }
                        }
                    }

                    expanded_cos.push(inst_co);
                }
            }
        }

        if !expanded_cos.is_empty() {
            cos.retain(|c| !consumed_template_ids.contains(&c.id));
            // Deduplicate by KO number + id (keep static override if both exist, or first module instance)
            for exp_co in expanded_cos {
                if let Some(existing) = cos.iter_mut().find(|c| c.number == exp_co.number && c.id == exp_co.id) {
                    if existing.dynamic_variants.is_empty() && !exp_co.dynamic_variants.is_empty() {
                        existing.dynamic_variants = exp_co.dynamic_variants;
                    }
                } else if let Some(existing_same_num) = cos.iter_mut().find(|c| c.number == exp_co.number) {
                    // If a static ComObject (e.g. O-54 on Kanal B) and a Module ComObject (MD-2_M-2_O-2-14) share the same KO number,
                    // prefer the module instance's rich metadata while avoiding duplicate KO pins on the same number!
                    if existing_same_num.id.contains("_MD-") && exp_co.id.contains("_MD-") {
                        // Two alternative module definitions (e.g. Shutter vs Switch on AKU-B2UP) -> merge dynamic variants
                        for v in exp_co.dynamic_variants {
                            if !existing_same_num.dynamic_variants.contains(&v) {
                                existing_same_num.dynamic_variants.push(v);
                            }
                        }
                    } else if !existing_same_num.id.contains("_MD-") {
                        // Replace static duplicate with expanded module KO
                        *existing_same_num = exp_co;
                    }
                } else {
                    cos.push(exp_co);
                }
            }
        }
    }

    cos.sort_by_key(|c| c.number);
    (cos, final_params, mask_version, app_name, pref_to_param, assign_rules)
}

pub fn infer_channels_from_product(
    order_num: &str,
    name: &str,
    _cos: &[CommunicationObject],
) -> Vec<DeviceChannel> {
    let dev_id = Uuid::nil();
    let lower_name = name.to_lowercase();
    let lower_order = order_num.to_lowercase();

    if lower_name.contains("jalousie") || lower_order.contains("jal") {
        let count = if lower_order.contains("04") || lower_name.contains("4-fach") {
            4
        } else if lower_order.contains("08") || lower_name.contains("8-fach") {
            8
        } else {
            1
        };

        (0..count)
            .map(|i| {
                let code_letter = (b'A' + i as u8) as char;
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: dev_id,
                    channel_code: format!("Kanal {}", code_letter),
                    name: format!("Jalousie/Rollo {}", code_letter),
                    channel_type: ChannelType::BlindOutput,
                    room_id: None,
                    position: None,
                }
            })
            .collect()
    } else if lower_name.contains("dimm") || lower_order.contains("akd") {
        let count = if lower_order.contains("04") || lower_name.contains("4-fach") {
            4
        } else if lower_order.contains("02") || lower_name.contains("2-fach") {
            2
        } else {
            4
        };

        (0..count)
            .map(|i| {
                let code_letter = (b'A' + i as u8) as char;
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: dev_id,
                    channel_code: format!("Kanal {}", code_letter),
                    name: format!("Dimmer LED {}", code_letter),
                    channel_type: ChannelType::DimmerOutput,
                    room_id: None,
                    position: None,
                }
            })
            .collect()
    } else if lower_name.contains("taster") || lower_order.contains("be-gt") {
        (1..=4)
            .map(|i| DeviceChannel {
                id: Uuid::new_v4(),
                device_id: dev_id,
                channel_code: format!("Taste {}", i),
                name: format!("Tastenfunktion {}", i),
                channel_type: ChannelType::PushButtonInput,
                room_id: None,
                position: None,
            })
            .collect()
    } else if lower_name.contains("heiz") || lower_order.contains("akh") || lower_name.contains("ventil") {
        let count = if lower_order.contains("08") || lower_name.contains("8-fach") {
            8
        } else if lower_order.contains("04") || lower_name.contains("4-fach") {
            4
        } else if lower_order.contains("06") || lower_name.contains("6-fach") {
            6
        } else {
            2
        };

        (0..count)
            .map(|i| {
                let code_letter = (b'A' + i as u8) as char;
                DeviceChannel {
                    id: Uuid::new_v4(),
                    device_id: dev_id,
                    channel_code: format!("Kanal {}", code_letter),
                    name: format!("Heizkreis {}", code_letter),
                    channel_type: ChannelType::HeatingOutput,
                    room_id: None,
                    position: None,
                }
            })
            .collect()
    } else {
        // Fallback: 2 channels
        vec![
            DeviceChannel {
                id: Uuid::new_v4(),
                device_id: dev_id,
                channel_code: "Kanal A".to_string(),
                name: "Ausgang A".to_string(),
                channel_type: ChannelType::SwitchOutput,
                room_id: None,
                position: None,
            },
            DeviceChannel {
                id: Uuid::new_v4(),
                device_id: dev_id,
                channel_code: "Kanal B".to_string(),
                name: "Ausgang B".to_string(),
                channel_type: ChannelType::SwitchOutput,
                room_id: None,
                position: None,
            },
        ]
    }
}

