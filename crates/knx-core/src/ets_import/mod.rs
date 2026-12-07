pub mod csv_import;
pub mod enrich;
pub mod xml_parser;

pub use csv_import::*;
pub use enrich::*;
pub use xml_parser::*;

use crate::knxprod::parse_app_program_xml;
use crate::model::*;
use std::collections::HashMap;

/// Derives ETS6 decryption key using PBKDF2-HMAC-SHA256 with standard ETS6 salt
pub fn derive_ets6_key(password: &str) -> String {
    use base64::Engine;
    use base64::prelude::BASE64_STANDARD;
    use sha2::Sha256;

    let pw_u16: Vec<u8> = password.encode_utf16().flat_map(|u| u.to_le_bytes()).collect();
    let salt = b"21.project.ets.knx.org";
    let mut key = [0u8; 32];
    pbkdf2::pbkdf2_hmac::<Sha256>(&pw_u16, salt, 65536, &mut key);
    BASE64_STANDARD.encode(key)
}

/// Imports .knxproj archive, extracting project.xml and 0.xml
#[derive(Debug, Default, Clone)]
pub struct RawProductInfo {
    pub id: String,
    pub order_number: String,
    pub text: String,
    pub german_text: String,
    pub manufacturer_name: String,
    pub hardware_name: String,
    pub bus_current_ma: u16,
}

#[derive(Debug, Default, Clone)]
pub struct RawAppProgramInfo {
    pub id: String,
    pub name: String,
    pub mask_version: String,
    pub communication_objects: Vec<CommunicationObject>,
    pub parameters: Vec<DeviceParameter>,
    pub pref_to_param: HashMap<String, String>,
    pub assign_rules: Vec<ParameterAssignRule>,
}

#[derive(Debug, Default, Clone)]
pub struct KnxprojCatalogContext {
    pub manufacturers: HashMap<String, String>,
    pub hardware_products: HashMap<String, RawProductInfo>,
    pub hardware2program: HashMap<String, String>,
    pub app_programs: HashMap<String, RawAppProgramInfo>,
}

/// Maximum allowed decompressed size for an XML entry in a project archive (64 MB)
pub(super) const MAX_DECOMPRESSED_ENTRY_SIZE: u64 = 64 * 1024 * 1024;

pub fn extract_catalog_context(outer_zip: &mut zip::ZipArchive<std::io::Cursor<&[u8]>>) -> KnxprojCatalogContext {
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;
    use std::io::Read;

    let mut ctx = KnxprojCatalogContext::default();

    // 1. Read knx_master.xml
    if let Ok(mut f) = outer_zip.by_name("knx_master.xml") {
        let mut content = String::new();
        if f.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok() && content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
            let mut reader = Reader::from_str(&content);
            reader.config_mut().trim_text(true);
            let mut buf = Vec::new();
            while let Ok(ev) = reader.read_event_into(&mut buf) {
                match ev {
                    Event::Start(e) | Event::Empty(e) => {
                        let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                        if tag == "Manufacturer" {
                            let mut id = String::new();
                            let mut name = String::new();
                            for attr in e.attributes().flatten() {
                                if attr.key.as_ref() == b"Id" {
                                    id = String::from_utf8_lossy(&attr.value).to_string();
                                } else if attr.key.as_ref() == b"Name" {
                                    name = String::from_utf8_lossy(&attr.value).to_string();
                                }
                            }
                            if !id.is_empty() && !name.is_empty() {
                                ctx.manufacturers.insert(id, name);
                            }
                        }
                    }
                    Event::Eof => break,
                    _ => {}
                }
                buf.clear();
            }
        }
    }

    // 2. Scan Hardware.xml and ApplicationProgram XMLs
    let file_names: Vec<String> = (0..outer_zip.len())
        .filter_map(|i| outer_zip.by_index(i).ok().map(|f| f.name().to_string()))
        .collect();

    for name in &file_names {
        if name.ends_with("Hardware.xml") {
            let mut content = String::new();
            if let Ok(mut f) = outer_zip.by_name(name) {
                if f.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok() && content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
                    let mfr_id = name.split('/').next().unwrap_or("").to_string();
                    let mfr_name = ctx.manufacturers.get(&mfr_id).cloned().unwrap_or_else(|| {
                        crate::knxprod::lookup_knx_manufacturer(&mfr_id)
                    });

                    let mut reader = Reader::from_str(&content);
                    reader.config_mut().trim_text(true);
                    let mut de_trans: HashMap<String, String> = HashMap::new();
                    let mut in_de = false;
                    let mut current_tr_ref = String::new();
                    let mut current_hw_name = String::new();
                    let mut current_bus_current = 10u16;
                    let mut current_h2p_id = String::new();
                    let mut buf = Vec::new();

                    while let Ok(ev) = reader.read_event_into(&mut buf) {
                        match ev {
                            Event::Start(e) | Event::Empty(e) => {
                                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                                match tag.as_str() {
                                    "Hardware" => {
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"Name" {
                                                current_hw_name = String::from_utf8_lossy(&attr.value).to_string();
                                            } else if attr.key.as_ref() == b"BusCurrent" {
                                                if let Ok(s) = std::str::from_utf8(&attr.value) {
                                                    current_bus_current = s.parse::<u16>().unwrap_or(10);
                                                }
                                            }
                                        }
                                    }
                                    "Hardware2Program" => {
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"Id" {
                                                current_h2p_id = String::from_utf8_lossy(&attr.value).to_string();
                                            }
                                        }
                                    }
                                    "ApplicationProgramRef" => {
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"RefId" {
                                                let apr_id = String::from_utf8_lossy(&attr.value).to_string();
                                                if !current_h2p_id.is_empty() {
                                                    ctx.hardware2program.insert(current_h2p_id.clone(), apr_id);
                                                }
                                            }
                                        }
                                    }
                                    "Product" => {
                                        let mut pid = String::new();
                                        let mut order = String::new();
                                        let mut text = String::new();
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"Id" {
                                                pid = String::from_utf8_lossy(&attr.value).to_string();
                                            } else if attr.key.as_ref() == b"OrderNumber" {
                                                order = String::from_utf8_lossy(&attr.value).to_string();
                                            } else if attr.key.as_ref() == b"Text" {
                                                text = String::from_utf8_lossy(&attr.value).to_string();
                                            }
                                        }
                                        if !pid.is_empty() {
                                            ctx.hardware_products.insert(pid.clone(), RawProductInfo {
                                                id: pid,
                                                order_number: order,
                                                text: text.clone(),
                                                german_text: text,
                                                manufacturer_name: mfr_name.clone(),
                                                hardware_name: current_hw_name.clone(),
                                                bus_current_ma: current_bus_current,
                                            });
                                        }
                                    }
                                    "Language" => {
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"Identifier" && attr.value.as_ref() == b"de-DE" {
                                                in_de = true;
                                            }
                                        }
                                    }
                                    "TranslationElement" if in_de => {
                                        for attr in e.attributes().flatten() {
                                            if attr.key.as_ref() == b"RefId" {
                                                current_tr_ref = String::from_utf8_lossy(&attr.value).to_string();
                                            }
                                        }
                                    }
                                    "Translation" if in_de && !current_tr_ref.is_empty() => {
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
                                            de_trans.insert(current_tr_ref.clone(), text_val);
                                        }
                                    }
                                    _ => {}
                                }
                            }
                            Event::End(e) => {
                                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                                if tag == "Language" {
                                    in_de = false;
                                } else if tag == "TranslationElement" {
                                    current_tr_ref.clear();
                                }
                            }
                            Event::Eof => break,
                            _ => {}
                        }
                        buf.clear();
                    }

                    // Apply German product translations
                    for (ref_id, de_text) in de_trans {
                        if let Some(prod) = ctx.hardware_products.get_mut(&ref_id) {
                            prod.german_text = de_text;
                        }
                    }
                }
            }
        } else if (name.contains("_A-") || name.contains("ApplicationProgram")) && name.ends_with(".xml") {
            let mut content = String::new();
            if let Ok(mut f) = outer_zip.by_name(name) {
                if f.by_ref().take(MAX_DECOMPRESSED_ENTRY_SIZE + 1).read_to_string(&mut content).is_ok() && content.len() as u64 <= MAX_DECOMPRESSED_ENTRY_SIZE {
                    let (mut cos, params, mask_version, app_name, pref_to_param, assign_rules) = parse_app_program_xml(&content);

                    // Also extract de-DE translations for KOs
                    let mut reader = Reader::from_str(&content);
                    reader.config_mut().trim_text(true);
                    let mut in_de = false;
                    let mut current_tr_ref = String::new();
                    let mut de_text_by_ref: HashMap<String, String> = HashMap::new();
                    let mut de_func_by_ref: HashMap<String, String> = HashMap::new();
                    let mut app_id = String::new();
                    let mut buf = Vec::new();

                    while let Ok(ev) = reader.read_event_into(&mut buf) {
                        match ev {
                            Event::Start(e) | Event::Empty(e) => {
                                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                                if tag == "ApplicationProgram" {
                                    for attr in e.attributes().flatten() {
                                        if attr.key.as_ref() == b"Id" {
                                            app_id = String::from_utf8_lossy(&attr.value).to_string();
                                        }
                                    }
                                } else if tag == "Language" {
                                    for attr in e.attributes().flatten() {
                                        if attr.key.as_ref() == b"Identifier" && attr.value.as_ref() == b"de-DE" {
                                            in_de = true;
                                        }
                                    }
                                } else if tag == "TranslationElement" && in_de {
                                    for attr in e.attributes().flatten() {
                                        if attr.key.as_ref() == b"RefId" {
                                            current_tr_ref = String::from_utf8_lossy(&attr.value).to_string();
                                        }
                                    }
                                } else if tag == "Translation" && in_de && !current_tr_ref.is_empty() {
                                    let mut attr_name = String::new();
                                    let mut text_val = String::new();
                                    for attr in e.attributes().flatten() {
                                        if attr.key.as_ref() == b"AttributeName" {
                                            attr_name = String::from_utf8_lossy(&attr.value).to_string();
                                        } else if attr.key.as_ref() == b"Text" {
                                            text_val = String::from_utf8_lossy(&attr.value).to_string();
                                        }
                                    }
                                    if attr_name == "Text" {
                                        de_text_by_ref.insert(current_tr_ref.clone(), text_val);
                                    } else if attr_name == "FunctionText" {
                                        de_func_by_ref.insert(current_tr_ref.clone(), text_val);
                                    }
                                }
                            }
                            Event::End(e) => {
                                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                                if tag == "Language" {
                                    in_de = false;
                                } else if tag == "TranslationElement" {
                                    current_tr_ref.clear();
                                }
                            }
                            Event::Eof => break,
                            _ => {}
                        }
                        buf.clear();
                    }

                    // Apply translations to COs
                    for co in &mut cos {
                        if let Some(txt) = de_text_by_ref.get(&co.id) {
                            co.object_text = txt.clone();
                        }
                        if let Some(f_txt) = de_func_by_ref.get(&co.id) {
                            co.function_text = f_txt.clone();
                        }
                    }

                    let raw_app = RawAppProgramInfo {
                        id: app_id.clone(),
                        name: app_name.unwrap_or_else(|| name.clone()),
                        mask_version: mask_version.unwrap_or_else(|| "07B0h (System B)".to_string()),
                        communication_objects: cos,
                        parameters: params,
                        pref_to_param,
                        assign_rules,
                    };

                    if !app_id.is_empty() {
                        ctx.app_programs.insert(app_id, raw_app.clone());
                    }
                    ctx.app_programs.insert(name.clone(), raw_app);
                }
            }
        }
    }

    ctx
}

pub(super) fn extract_ko_number(ref_id: &str) -> Option<u32> {
    if let Some(pos) = ref_id.find("O-") {
        let rest = &ref_id[pos + 2..];
        let token = rest.split('_').next()?;
        if let Ok(n) = token.parse::<u32>() {
            return Some(n);
        }
        if let Some(dash_pos) = token.rfind('-') {
            if let Ok(n) = token[dash_pos + 1..].parse::<u32>() {
                return Some(n);
            }
        }
    }
    None
}

pub(super) fn extract_o_part(ref_id: &str) -> Option<String> {
    if let Some(pos) = ref_id.find("O-") {
        let rest = &ref_id[pos..];
        let token = rest.split('_').next()?;
        return Some(token.to_string());
    }
    None
}

pub(super) fn extract_module_and_o_part(ref_id: &str) -> (Option<String>, Option<String>) {
    let mut mod_part = None;
    if let Some(md_pos) = ref_id.find("MD-") {
        let rest = &ref_id[md_pos..];
        let parts: Vec<&str> = rest.split('_').collect();
        if parts.len() >= 2 && parts[1].starts_with("M-") {
            mod_part = Some(format!("{}_{}", parts[0], parts[1]));
        }
    }
    (mod_part, extract_o_part(ref_id))
}

pub(super) fn attr_unescaped(val: &[u8]) -> String {
    let raw = String::from_utf8_lossy(val);
    quick_xml::escape::unescape(&raw).unwrap_or(std::borrow::Cow::Borrowed(&raw)).to_string()
}

/// Decodes a KNX device serial number from ETS XML (base64Binary or hex string) into standard colon format "00:83:76:8A:0C:65"
pub fn decode_ets_serial_number(s: &str) -> Option<String> {
    use base64::prelude::BASE64_STANDARD;
    use base64::Engine;

    let s = s.trim();
    if s.is_empty() {
        return None;
    }
    // If it's already a 12-char hex string (like "00837B400286") or colon/dash separated
    if let Some(bytes) = crate::knxnet_ip::parse_serial_number(s) {
        return Some(format!(
            "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
            bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
        ));
    }
    // Otherwise try base64 decode (ETS Schema 23: xs:base64Binary, 6 bytes e.g. "AIN2igxl")
    if let Ok(bytes) = BASE64_STANDARD.decode(s) {
        if bytes.len() == 6 {
            return Some(format!(
                "{:02X}:{:02X}:{:02X}:{:02X}:{:02X}:{:02X}",
                bytes[0], bytes[1], bytes[2], bytes[3], bytes[4], bytes[5]
            ));
        }
    }
    None
}

#[derive(Default)]
pub(super) struct RawDeviceInstance {
    pub(super) id: String,
    pub(super) address: String,
    pub(super) name: String,
    pub(super) product_ref_id: String,
    pub(super) hardware2program_ref_id: String,
    pub(super) serial_number: Option<String>,
    pub(super) cos: Vec<RawComObjectInstanceRef>,
    pub(super) params: Vec<(String, String)>,
    pub(super) loaded_image: Option<String>,
    pub(super) checksums: Option<String>,
    pub(super) puid: Option<u32>,
}

#[derive(Default)]
pub(super) struct RawComObjectInstanceRef {
    pub(super) ref_id: String,
    pub(super) text: String,
    pub(super) function_text: String,
    pub(super) dpt: String,
    pub(super) links: String,
    pub(super) communication_flag: Option<bool>,
    pub(super) read_flag: Option<bool>,
    pub(super) write_flag: Option<bool>,
    pub(super) transmit_flag: Option<bool>,
    pub(super) update_flag: Option<bool>,
}

/// Bundles all non-project files (M-*, *.signature, knx_master.xml) into an asset zip
pub fn extract_project_assets<R: std::io::Read + std::io::Seek>(outer_zip: &mut zip::ZipArchive<R>) -> Vec<u8> {
    use std::io::Write;
    let mut buf = Vec::new();
    {
        let mut writer = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
        let options = zip::write::SimpleFileOptions::default()
            .compression_method(zip::CompressionMethod::Deflated);
        use std::io::Read;
        for i in 0..outer_zip.len() {
            if let Ok(f) = outer_zip.by_index(i) {
                let safe_name = match f.enclosed_name() {
                    Some(p) => p.to_string_lossy().to_string(),
                    None => continue,
                };
                if safe_name == "knx_master.xml" || safe_name.ends_with(".signature") || safe_name.starts_with("M-") {
                    let mut content = Vec::new();
                    if f.take(64 * 1024 * 1024).read_to_end(&mut content).is_ok()
                        && writer.start_file(&safe_name, options).is_ok()
                    {
                        let _ = writer.write_all(&content);
                    }
                }
            }
        }
        let _ = writer.finish();
    }
    buf
}

#[derive(Debug, Default)]
pub struct RawProjectInfo {
    pub id: Option<String>,
    pub name: Option<String>,
    pub guid: Option<String>,
    pub last_used_puid: Option<u32>,
    pub traces: Vec<ProjectTraceInfo>,
    pub certificates: Vec<DeviceCertificateInfo>,
}

pub fn parse_ets_project_info_xml(xml: &str) -> RawProjectInfo {
    use quick_xml::events::Event;
    use quick_xml::Reader;

    let mut info = RawProjectInfo::default();
    let mut reader = Reader::from_str(xml);
    reader.config_mut().trim_text(true);
    let mut buf = Vec::new();
    loop {
        match reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "Project" {
                    for attr in e.attributes().flatten() {
                        if attr.key.as_ref() == b"Id" {
                            info.id = Some(String::from_utf8_lossy(&attr.value).to_string());
                        }
                    }
                } else if tag == "ProjectInformation" {
                    for attr in e.attributes().flatten() {
                        match attr.key.as_ref() {
                            b"Name" => info.name = Some(String::from_utf8_lossy(&attr.value).to_string()),
                            b"Guid" => info.guid = Some(String::from_utf8_lossy(&attr.value).to_string()),
                            b"LastUsedPuid" => {
                                if let Ok(val) = String::from_utf8_lossy(&attr.value).parse::<u32>() {
                                    info.last_used_puid = Some(val);
                                }
                            }
                            _ => {}
                        }
                    }
                } else if tag == "ProjectTrace" {
                    let mut date = String::new();
                    let mut user_name = String::new();
                    let mut comment = String::new();
                    for attr in e.attributes().flatten() {
                        match attr.key.as_ref() {
                            b"Date" => date = String::from_utf8_lossy(&attr.value).to_string(),
                            b"UserName" => user_name = String::from_utf8_lossy(&attr.value).to_string(),
                            b"Comment" => comment = String::from_utf8_lossy(&attr.value).to_string(),
                            _ => {}
                        }
                    }
                    info.traces.push(ProjectTraceInfo { date, user_name, comment });
                } else if tag == "DeviceCertificate" {
                    let mut serial_number = String::new();
                    let mut fdsk = String::new();
                    for attr in e.attributes().flatten() {
                        match attr.key.as_ref() {
                            b"SerialNumber" => serial_number = String::from_utf8_lossy(&attr.value).to_string(),
                            b"FDSK" => fdsk = String::from_utf8_lossy(&attr.value).to_string(),
                            _ => {}
                        }
                    }
                    if !serial_number.is_empty() && !fdsk.is_empty() {
                        info.certificates.push(DeviceCertificateInfo { serial_number, fdsk });
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(_) => break,
            _ => {}
        }
        buf.clear();
    }
    info
}

/// Imports .knxproj archive, extracting project.xml and 0.xml without writing catalog JSONs or assets to disk.
pub fn parse_knxproj(file_bytes: &[u8], password: Option<&str>, default_name: &str) -> Result<Project, String> {
    parse_knxproj_with_catalog_dir(file_bytes, password, default_name, None)
}

/// Imports .knxproj archive and returns both the parsed `Project` and the extracted raw assets ZIP bytes,
/// without performing implicit disk writes.
pub fn parse_knxproj_with_assets(
    file_bytes: &[u8],
    password: Option<&str>,
    default_name: &str,
) -> Result<(Project, Vec<u8>), String> {
    parse_knxproj_internal(file_bytes, password, default_name, None)
}

/// Imports .knxproj archive, extracting project.xml and 0.xml, and optionally caching extracted
/// catalog product JSONs into `catalog_dir` (without implicit asset disk writes).
pub fn parse_knxproj_with_catalog_dir(
    file_bytes: &[u8],
    password: Option<&str>,
    default_name: &str,
    catalog_dir: Option<&std::path::Path>,
) -> Result<Project, String> {
    let (project, _assets) = parse_knxproj_internal(file_bytes, password, default_name, catalog_dir)?;
    Ok(project)
}

fn parse_knxproj_internal(
    file_bytes: &[u8],
    password: Option<&str>,
    default_name: &str,
    catalog_dir: Option<&std::path::Path>,
) -> Result<(Project, Vec<u8>), String> {
    use std::io::Cursor;
    let reader = Cursor::new(file_bytes);
    let mut outer_zip = zip::ZipArchive::new(reader)
        .map_err(|e| format!("Ungültiges .knxproj ZIP-Archiv: {}", e))?;

    // Extract catalog metadata and asset bundle from outer zip (Hardware.xml, knx_master.xml, ApplicationPrograms, signatures)
    let catalog_ctx = extract_catalog_context(&mut outer_zip);
    let assets_bytes = extract_project_assets(&mut outer_zip);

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

    let mut xml_0_content = Vec::new();
    let mut xml_project_content = Vec::new();
    let mut decrypt_success = false;
    let p_zip_name_resolved;

    if let Some(pid) = direct_project_id {
        // Direct unencrypted project folder in outer archive (standard ETS unencrypted format)
        use std::io::Read;
        const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;
        p_zip_name_resolved = format!("{}.zip", pid);
        let path_0_fwd = format!("{}/0.xml", pid);
        let path_0_bck = format!("{}\\0.xml", pid);
        let path_p_fwd = format!("{}/project.xml", pid);
        let path_p_bck = format!("{}\\project.xml", pid);

        let mut found_0 = false;
        if let Ok(f0) = outer_zip.by_name(&path_0_fwd) {
            if std::io::copy(&mut f0.take(MAX_XML_BYTES), &mut xml_0_content).is_ok() {
                found_0 = true;
            } else {
                xml_0_content.clear();
            }
        }
        if !found_0 {
            if let Ok(f0) = outer_zip.by_name(&path_0_bck) {
                if std::io::copy(&mut f0.take(MAX_XML_BYTES), &mut xml_0_content).is_err() {
                    xml_0_content.clear();
                }
            }
        }

        let mut found_p = false;
        if let Ok(fp) = outer_zip.by_name(&path_p_fwd) {
            if std::io::copy(&mut fp.take(MAX_XML_BYTES), &mut xml_project_content).is_ok() {
                found_p = true;
            } else {
                xml_project_content.clear();
            }
        }
        if !found_p {
            if let Ok(fp) = outer_zip.by_name(&path_p_bck) {
                if std::io::copy(&mut fp.take(MAX_XML_BYTES), &mut xml_project_content).is_err() {
                    xml_project_content.clear();
                }
            }
        }

        if !xml_0_content.is_empty() {
            decrypt_success = true;
        }
    } else if let Some(p_name) = p_zip_name {
        use std::io::Read;
        const MAX_XML_BYTES: u64 = 64 * 1024 * 1024;
        p_zip_name_resolved = p_name.clone();
        let mut p_zip_bytes = Vec::new();
        {
            let p_file = outer_zip
                .by_name(&p_name)
                .map_err(|e| format!("Fehler beim Lesen von {}: {}", p_name, e))?;
            std::io::copy(&mut p_file.take(128 * 1024 * 1024), &mut p_zip_bytes)
                .map_err(|e| format!("Fehler beim Extrahieren von {}: {}", p_name, e))?;
        }

        let derived_ets6_key = password
            .filter(|pwd| !pwd.trim().is_empty())
            .map(derive_ets6_key);

        // 1. Try in-memory zip decryption with zip crate
        let p_reader = Cursor::new(&p_zip_bytes);
        if let Ok(mut inner_zip) = zip::ZipArchive::new(p_reader) {
            let mut passwords: Vec<Option<String>> = Vec::new();
            if let Some(ref dk) = derived_ets6_key {
                passwords.push(Some(dk.clone()));
            }
            if let Some(pwd) = password.filter(|p| !p.trim().is_empty()) {
                passwords.push(Some(pwd.to_string()));
            }
            passwords.push(None);

            for p_opt in passwords {
                xml_0_content.clear();
                let res_0 = match &p_opt {
                    Some(p) => inner_zip
                        .by_name_decrypt("0.xml", p.as_bytes())
                        .and_then(|f| std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_0_content).map_err(zip::result::ZipError::Io)),
                    None => inner_zip
                        .by_name("0.xml")
                        .and_then(|f| std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_0_content).map_err(zip::result::ZipError::Io)),
                };
                if res_0.is_ok() && !xml_0_content.is_empty() {
                    decrypt_success = true;
                    xml_project_content.clear();
                    let res_p = match &p_opt {
                        Some(p) => inner_zip
                            .by_name_decrypt("project.xml", p.as_bytes())
                            .and_then(|f| std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_project_content).map_err(zip::result::ZipError::Io)),
                        None => inner_zip
                            .by_name("project.xml")
                            .and_then(|f| std::io::copy(&mut f.take(MAX_XML_BYTES), &mut xml_project_content).map_err(zip::result::ZipError::Io)),
                    };
                    if res_p.is_err() {
                        xml_project_content.clear();
                    }
                    break;
                }
                xml_0_content.clear();
            }
        }
    } else {
        return Err("Keine Projektdatei (P-*.zip oder P-*/0.xml) im .knxproj Archiv gefunden.".to_string());
    }

    if !decrypt_success || xml_0_content.is_empty() {
        return Err("Entpacken von 0.xml fehlgeschlagen. Bitte Projektpasswort prüfen.".to_string());
    }

    let xml_str = String::from_utf8(xml_0_content)
        .map_err(|_| "0.xml ist keine gültige UTF-8 Datei".to_string())?;

    let res = parse_ets_project_xml(&xml_str, default_name, Some(&catalog_ctx));

    // Optionally cache extracted catalog products to explicit catalog_dir
    if let Some(catalog_dir) = catalog_dir {
        if std::fs::create_dir_all(catalog_dir).is_ok() {
            for (prod_id, prod) in &catalog_ctx.hardware_products {
                let app_ref = catalog_ctx.hardware2program.get(prod_id);
                let app = app_ref.and_then(|r| catalog_ctx.app_programs.get(r));
                let cat_prod = CatalogProduct {
                    id: prod_id.clone(),
                    order_number: prod.order_number.clone(),
                    manufacturer: prod.manufacturer_name.clone(),
                    name: if !prod.german_text.is_empty() {
                        prod.german_text.clone()
                    } else if !prod.text.is_empty() {
                        prod.text.clone()
                    } else {
                        prod.hardware_name.clone()
                    },
                    hardware_name: prod.hardware_name.clone(),
                    application_program: app.map(|a| a.name.clone()).unwrap_or_default(),
                    mask_version: app.map(|a| a.mask_version.clone()).unwrap_or_else(|| "07B0h (System B)".to_string()),
                    bus_current_ma: prod.bus_current_ma,
                    default_channels: vec![],
                    communication_objects: app.map(|a| a.communication_objects.clone()).unwrap_or_default(),
                    parameters: app.map(|a| a.parameters.clone()).unwrap_or_default(),
                    assign_rules: app.map(|a| a.assign_rules.clone()).unwrap_or_default(),
                };

                let safe_prod_id = prod_id.replace(['/', '\\', ':'], "_").replace("..", "_");
                let filename = format!("{}.json", safe_prod_id);
                if let Ok(json) = serde_json::to_string_pretty(&cat_prod) {
                    let _ = std::fs::write(catalog_dir.join(filename), json);
                }
            }
        }
    }

    if let Ok(mut project) = res {
        let extracted_project_id = p_zip_name_resolved.strip_suffix(".zip").unwrap_or("P-0425").to_string();
        project.ets_project_id = Some(extracted_project_id);

        if !xml_project_content.is_empty() {
            let p_info = parse_ets_project_info_xml(&String::from_utf8_lossy(&xml_project_content));
            if let Some(id) = p_info.id {
                project.ets_project_id = Some(id);
            }
            if let Some(name) = p_info.name {
                if !name.trim().is_empty() {
                    project.name = name;
                }
            }
            if let Some(guid) = p_info.guid {
                project.ets_guid = Some(guid);
            }
            if let Some(puid) = p_info.last_used_puid {
                project.ets_last_used_puid = Some(puid);
            }
            if !p_info.traces.is_empty() {
                project.ets_traces = p_info.traces;
            }
            if !p_info.certificates.is_empty() {
                project.ets_device_certificates = p_info.certificates;
            }
        }

        Ok((project, assets_bytes))
    } else {
        res.map(|p| (p, assets_bytes))
    }
}

/// Enriches an existing Project with parameter offsets, bit offsets, sizes, and LoadedImage from a .knxproj archive

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_parse_ets_csv_sample() {
        let csv_sample = r#"
"Zentralfunktion";;;"0/-/-"
;"Zentral";;"0/0/-"
;;"|Wetter| Temperatur";"0/0/1"
"Rollos";;;"1/-/-"
;"EG";;"1/0/-"
;;"|Wohnzimmer| Auf/Ab";"1/0/0"
;;"|Wohnzimmer| Stopp";"1/0/1"
;;"|Küche| Schalten";"2/0/0"
"#;

        let proj = parse_ets_csv(csv_sample, "Test Projekt").unwrap();
        assert_eq!(proj.group_addresses.len(), 4);
        assert_eq!(proj.group_addresses[1].address, "1/0/0");
        assert_eq!(proj.group_addresses[1].dpt, "1.008");
        assert_eq!(proj.group_addresses[2].dpt, "1.010");
        assert!(proj.rooms.len() >= 2);
    }

    #[test]
    fn test_derive_ets6_key() {
        let key = derive_ets6_key("TestSecret2026!");
        assert_eq!(key, "C7+xUhElHT+todNnjyZlO0SflC2e96bZfmlkjZbec2Y=");
    }

    #[test]
    fn test_decode_ets_serial_number() {
        // Example Base64 serial numbers from ETS project 0.xml
        assert_eq!(decode_ets_serial_number("AIN2igxl"), Some("00:83:76:8A:0C:65".to_string()));
        assert_eq!(decode_ets_serial_number("AIN7QAKF"), Some("00:83:7B:40:02:85".to_string()));
        assert_eq!(decode_ets_serial_number("AIN7QAKG"), Some("00:83:7B:40:02:86".to_string()));

        // Hex formats (from .knxkeys)
        assert_eq!(decode_ets_serial_number("00837B400286"), Some("00:83:7B:40:02:86".to_string()));
        assert_eq!(decode_ets_serial_number("00:83:76:8A:0C:65"), Some("00:83:76:8A:0C:65".to_string()));

        // Invalid
        assert_eq!(decode_ets_serial_number(""), None);
        assert_eq!(decode_ets_serial_number("short"), None);
    }
}
