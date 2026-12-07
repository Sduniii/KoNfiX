use knx_core::ets_export::EtsExporter;
use knx_core::ets_import::{
    enrich_project_from_knxproj, parse_ets_project_xml, parse_knxproj, parse_knxproj_with_catalog_dir,
};
use knx_core::model::*;
use std::collections::HashSet;
use std::io::{Cursor, Read, Write};
use std::path::{Path, PathBuf};
use uuid::Uuid;

struct TempDir {
    path: PathBuf,
}

impl TempDir {
    fn new(prefix: &str) -> Self {
        let path = std::env::temp_dir().join(format!("{}_{}", prefix, Uuid::new_v4()));
        std::fs::create_dir_all(&path).expect("create unique temp dir");
        Self { path }
    }

    fn path(&self) -> &Path {
        &self.path
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.path);
    }
}

fn get_test_knxproj_bytes() -> Option<Vec<u8>> {
    if let Ok(env_path) = std::env::var("KONFIX_TEST_KNXPROJ") {
        if let Ok(bytes) = std::fs::read(&env_path) {
            return Some(bytes);
        }
    }
    None
}

fn build_synthetic_project() -> Project {
    let bldg_id = Uuid::new_v4();
    let floor_id = Uuid::new_v4();
    let room_id = Uuid::new_v4();
    let dev1_id = Uuid::new_v4();
    let dev2_id = Uuid::new_v4();
    let ga_zero_id = Uuid::new_v4();
    let ga1_id = Uuid::new_v4();
    let ga2_id = Uuid::new_v4();

    Project {
        id: Uuid::new_v4(),
        name: "Einfamilienhaus München-Grünwald mit KNX-Automatisierungstechnik ÄÖÜß".to_string(),
        ga_scheme: GaScheme::TradeRoomFunction,
        buildings: vec![Building {
            id: bldg_id,
            name: "Wohnhaus".to_string(),
        }],
        floors: vec![Floor {
            id: floor_id,
            building_id: bldg_id,
            name: "Erdgeschoss".to_string(),
            level: 0,
        }],
        rooms: vec![Room {
            id: room_id,
            floor_id,
            name: "Wohnzimmer".to_string(),
            icon: "sofa".to_string(),
        }],
        devices: vec![
            KnxDevice {
                id: dev1_id,
                individual_address: "1.1.1".to_string(),
                manufacturer: "MDT Technologies".to_string(),
                model: "AKD-0401.02".to_string(),
                name: "Dimmaktor Wohnzimmer".to_string(),
                room_id: Some(room_id),
                order_number: Some("AKD-0401.02".to_string()),
                application_program: Some("AKD-0401.02_V2".to_string()),
                ets_puid: Some(1), // intentionally overlaps with initial puid_counter = 1
                communication_objects: vec![
                    CommunicationObject {
                        id: "O-1_R-1".to_string(),
                        number: 1,
                        name: "Kanal A Schalten".to_string(),
                        object_text: "Kanal A".to_string(),
                        function_text: "Schalten".to_string(),
                        dpt: "9.001".to_string(),
                        object_size: "2 Byte".to_string(),
                        flags: ComObjectFlags {
                            communication: true,
                            read: true,
                            write: true,
                            transmit: false,
                            update: false,
                        },
                        group_addresses: vec!["0/0/1".to_string(), "0/0/0".to_string()],
                        group_address_ids: vec![ga1_id, ga_zero_id],
                        ..Default::default()
                    },
                    CommunicationObject {
                        id: "O-2_R-2".to_string(),
                        number: 2,
                        name: "Kanal B".to_string(),
                        object_text: "Kanal B".to_string(),
                        function_text: "Ohne DPT".to_string(),
                        dpt: "".to_string(),
                        object_size: "1 Bit".to_string(),
                        flags: ComObjectFlags {
                            communication: true,
                            read: false,
                            write: true,
                            transmit: false,
                            update: false,
                        },
                        group_addresses: vec!["1/1/10".to_string()],
                        group_address_ids: vec![ga2_id],
                        ..Default::default()
                    },
                ],
                parameters: vec![DeviceParameter {
                    id: "P-1".to_string(),
                    name: "Dimmzeit".to_string(),
                    text: "Dimmzeit".to_string(),
                    param_type: "Numeric".to_string(),
                    value: "2".to_string(),
                    default_value: "1".to_string(),
                    ..Default::default()
                }],
                visible_ko_numbers: vec![1, 2],
                security: Some(KnxDataSecureConfig {
                    is_secure_enabled: true,
                    serial_number: Some("00:83:7B:40:02:86".to_string()),
                    fdsk: Some("01234-56789-ABCDE-FGHIJ-KLMNO-PQRST".to_string()),
                    tool_key: None,
                    sequence_number: 42,
                }),
                ..Default::default()
            },
            KnxDevice {
                id: dev2_id,
                individual_address: "1.1.2".to_string(),
                manufacturer: "MDT Technologies".to_string(),
                model: "AKK-0816.03".to_string(),
                name: "Schaltaktor Reserve".to_string(),
                room_id: Some(room_id),
                order_number: Some("AKK-0816.03".to_string()),
                ets_puid: Some(1), // duplicate ets_puid must be deduplicated
                security: Some(KnxDataSecureConfig {
                    is_secure_enabled: true,
                    serial_number: Some("NOT-A-VALID-SERIAL".to_string()),
                    fdsk: Some("AAAAA-BBBBB-CCCCC-DDDDD-EEEEE-FFFFF".to_string()),
                    tool_key: None,
                    sequence_number: 1,
                }),
                ..Default::default()
            },
        ],
        group_addresses: vec![
            GroupAddress {
                id: ga_zero_id,
                address: "0/0/0".to_string(),
                main: 0,
                middle: 0,
                sub: 0,
                name: "Ungültige GA 0/0/0".to_string(),
                dpt: "1.001".to_string(),
                description: "Soll beim Export ausgelassen werden".to_string(),
                is_custom: true,
                ..Default::default()
            },
            GroupAddress {
                id: ga1_id,
                address: "0/0/1".to_string(),
                main: 0,
                middle: 0,
                sub: 1,
                name: "Außentemperatur".to_string(),
                dpt: "9.001".to_string(),
                description: "Wetterstation".to_string(),
                is_custom: true,
                ets_ga_id: Some("P-9999-0_GA_TEST_1".to_string()),
                ets_puid: Some(2),
                ..Default::default()
            },
            GroupAddress {
                id: ga2_id,
                address: "1/1/10".to_string(),
                main: 1,
                middle: 1,
                sub: 10,
                name: "Licht Wohnzimmer".to_string(),
                dpt: "".to_string(), // empty DPT must omit DatapointType attribute
                description: "Deckenleuchte".to_string(),
                is_custom: true,
                ets_puid: Some(2), // duplicate ets_puid must be deduplicated
                ..Default::default()
            },
        ],
        ets_project_id: Some("P-0425".to_string()),
        ets_guid: Some("{12345678-1234-1234-1234-1234567890AB}".to_string()),
        ets_last_used_puid: Some(5), // intentionally stale/low
        ets_traces: vec![ProjectTraceInfo {
            date: "2026-12-07T08:00:00Z".to_string(),
            user_name: "KoNfiX-Tester".to_string(),
            comment: "Synthetischer Schema-23-Test".to_string(),
        }],
        ets_device_certificates: vec![
            DeviceCertificateInfo {
                serial_number: "00:83:7B:40:02:85".to_string(),
                fdsk: "11111-22222-33333-44444-55555-66666".to_string(),
            },
            DeviceCertificateInfo {
                serial_number: "SN-BAD-CERT".to_string(),
                fdsk: "77777-88888-99999-00000-11111-22222".to_string(),
            },
        ],
        ..Default::default()
    }
}

#[test]
fn test_synthetic_ets6_schema23_unencrypted_roundtrip() {
    use base64::Engine;
    use quick_xml::events::Event;
    use quick_xml::reader::Reader;

    let project = build_synthetic_project();
    let exported = EtsExporter::export_knxproj(&project, None, None)
        .expect("Synthetic unencrypted export must succeed");

    let mut archive = zip::ZipArchive::new(Cursor::new(&exported)).expect("Valid outer ZIP");
    assert!(archive.by_name("P-0425.zip").is_err(), "Unencrypted export must not contain P-0425.zip");

    let mut xml_0 = String::new();
    archive
        .by_name("P-0425/0.xml")
        .expect("P-0425/0.xml must exist")
        .read_to_string(&mut xml_0)
        .expect("Read P-0425/0.xml");

    let mut project_xml = String::new();
    archive
        .by_name("P-0425/project.xml")
        .expect("P-0425/project.xml must exist")
        .read_to_string(&mut project_xml)
        .expect("Read P-0425/project.xml");

    // 1. Validate project.xml Schema 23 invariants
    let mut last_used_puid: Option<u32> = None;
    let mut cert_serials: Vec<String> = Vec::new();
    let mut p_reader = Reader::from_str(&project_xml);
    let mut buf = Vec::new();
    loop {
        match p_reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                if tag == "ProjectInformation" {
                    for a in e.attributes().flatten() {
                        match a.key.as_ref() {
                            b"Name" => {
                                let name_val = a.unescape_value().expect("unescape Name");
                                assert!(
                                    name_val.chars().count() <= 50,
                                    "ProjectInformation/@Name must be <= 50 chars (got {})",
                                    name_val.chars().count()
                                );
                            }
                            b"LastUsedPuid" => {
                                last_used_puid = String::from_utf8_lossy(&a.value).parse::<u32>().ok();
                            }
                            _ => {}
                        }
                    }
                } else if tag == "DeviceCertificate" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"SerialNumber" {
                            let sn = String::from_utf8_lossy(&a.value).to_string();
                            let decoded = base64::engine::general_purpose::STANDARD
                                .decode(&sn)
                                .expect("DeviceCertificate/@SerialNumber must be valid Base64");
                            assert_eq!(
                                decoded.len(),
                                6,
                                "DeviceCertificate/@SerialNumber must decode to 6 bytes, got {} for '{}'",
                                decoded.len(),
                                sn
                            );
                            cert_serials.push(sn);
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => panic!("project.xml parse error: {:?}", e),
            _ => {}
        }
        buf.clear();
    }

    assert_eq!(
        cert_serials,
        vec!["AIN7QAKF".to_string(), "AIN7QAKG".to_string()],
        "Only valid 6-byte Base64 serials must be emitted in DeviceCertificates"
    );
    let last_used_puid = last_used_puid.expect("LastUsedPuid must be present");

    // 2. Validate 0.xml Schema 23 invariants
    let mut puids: Vec<u32> = Vec::new();
    let mut ga_addresses: Vec<u16> = Vec::new();
    let mut links_seen: Vec<String> = Vec::new();
    let mut x_reader = Reader::from_str(&xml_0);
    buf.clear();
    loop {
        match x_reader.read_event_into(&mut buf) {
            Ok(Event::Start(e)) | Ok(Event::Empty(e)) => {
                let tag = String::from_utf8_lossy(e.name().as_ref()).to_string();
                for a in e.attributes().flatten() {
                    if a.key.as_ref() == b"Puid" {
                        let p = String::from_utf8_lossy(&a.value)
                            .parse::<u32>()
                            .expect("Valid numeric Puid");
                        assert!(p > 0, "Puid must be > 0");
                        puids.push(p);
                    }
                    if (tag == "GroupAddress" || tag == "ComObjectInstanceRef") && a.key.as_ref() == b"DatapointType" {
                        let dpt = String::from_utf8_lossy(&a.value);
                        assert!(
                            !dpt.trim().is_empty(),
                            "DatapointType must never be emitted empty on {}",
                            tag
                        );
                    }
                }
                if tag == "GroupRange" {
                    let mut rs = None;
                    let mut re = None;
                    for a in e.attributes().flatten() {
                        match a.key.as_ref() {
                            b"RangeStart" => rs = String::from_utf8_lossy(&a.value).parse::<u16>().ok(),
                            b"RangeEnd" => re = String::from_utf8_lossy(&a.value).parse::<u16>().ok(),
                            _ => {}
                        }
                    }
                    let rs = rs.expect("RangeStart");
                    let re = re.expect("RangeEnd");
                    assert!(rs >= 1, "GroupRange/@RangeStart must be >= 1, got {}", rs);
                    assert!(rs <= re, "RangeStart ({}) must be <= RangeEnd ({})", rs, re);
                } else if tag == "GroupAddress" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"Address" {
                            let addr = String::from_utf8_lossy(&a.value)
                                .parse::<u16>()
                                .expect("numeric GA Address");
                            assert!(addr >= 1, "Address=0 (0/0/0) must be omitted");
                            ga_addresses.push(addr);
                        }
                    }
                } else if tag == "ComObjectInstanceRef" {
                    for a in e.attributes().flatten() {
                        if a.key.as_ref() == b"Links" {
                            links_seen.push(String::from_utf8_lossy(&a.value).to_string());
                        }
                    }
                }
            }
            Ok(Event::Eof) => break,
            Err(e) => panic!("0.xml parse error: {:?}", e),
            _ => {}
        }
        buf.clear();
    }

    assert_eq!(ga_addresses.len(), 2, "0/0/0 must be omitted leaving 2 GAs");
    let unique_puids: HashSet<u32> = puids.iter().copied().collect();
    assert_eq!(
        puids.len(),
        unique_puids.len(),
        "Every Puid in 0.xml must be globally unique: {:?}",
        puids
    );
    let max_puid = *unique_puids.iter().max().expect("at least one Puid");
    assert_eq!(
        last_used_puid, max_puid,
        "LastUsedPuid ({}) must equal true max Puid emitted ({})",
        last_used_puid, max_puid
    );
    assert!(
        links_seen.iter().any(|l| l.split_whitespace().any(|t| t == "GA_TEST_1")),
        "Links must preserve GA_TEST_1 without splitting on underscore: {:?}",
        links_seen
    );

    // 3. Re-import exported .knxproj cleanly
    let reimported = parse_knxproj(&exported, None, "Reimported")
        .expect("Re-importing synthetic unencrypted .knxproj must succeed");
    assert_eq!(reimported.ets_project_id.as_deref(), Some("P-0425"));
    assert_eq!(reimported.group_addresses.len(), 2);
    assert_eq!(reimported.devices.len(), 2);
    assert_eq!(reimported.rooms.len(), 1);
    assert_eq!(reimported.ets_last_used_puid, Some(max_puid));
    assert_eq!(reimported.ets_device_certificates.len(), 2);
    assert!(
        reimported.devices[0].communication_objects[0]
            .group_addresses
            .contains(&"0/0/1".to_string()),
        "KO 1 link to 0/0/1 must survive roundtrip"
    );

    // 4. Validate 0.xml and project.xml against official ETS 6.2 XSD using xmllint when available
    let schema_path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/knx_project_schema_23_ets_6_2.xsd");
    if schema_path.is_file() {
        let tmp = TempDir::new("konfix_xsd_check");
        let xml_0_file = tmp.path().join("0.xml");
        let proj_xml_file = tmp.path().join("project.xml");
        std::fs::write(&xml_0_file, &xml_0).expect("write 0.xml for xmllint");
        std::fs::write(&proj_xml_file, &project_xml).expect("write project.xml for xmllint");
        if let Ok(output) = std::process::Command::new("xmllint")
            .arg("--noout")
            .arg("--schema")
            .arg(&schema_path)
            .arg(&xml_0_file)
            .arg(&proj_xml_file)
            .output()
        {
            assert!(
                output.status.success(),
                "xmllint XSD validation failed:\nstdout: {}\nstderr: {}",
                String::from_utf8_lossy(&output.stdout),
                String::from_utf8_lossy(&output.stderr)
            );
        }
    }
}

#[test]
fn test_synthetic_ets6_password_protected_roundtrip() {
    let project = build_synthetic_project();
    let password = "Ets6Secret!2026";

    let exported = EtsExporter::export_knxproj(&project, Some(password), None)
        .expect("Password-protected export must succeed");

    // Verify inner P-0425.zip exists and is encrypted (not readable without password)
    let mut outer = zip::ZipArchive::new(Cursor::new(&exported)).expect("Valid outer ZIP");
    assert!(
        outer.by_name("P-0425/0.xml").is_err(),
        "Encrypted export must not expose plaintext P-0425/0.xml"
    );
    let mut inner_bytes = Vec::new();
    outer
        .by_name("P-0425.zip")
        .expect("Encrypted export must contain P-0425.zip")
        .read_to_end(&mut inner_bytes)
        .expect("Read P-0425.zip");

    let mut inner = zip::ZipArchive::new(Cursor::new(&inner_bytes)).expect("Valid inner ZIP");
    assert!(
        inner.by_name("0.xml").is_err(),
        "Inner 0.xml must be AES-encrypted and unreadable without password"
    );

    // Wrong or missing password must fail loudly
    assert!(
        parse_knxproj(&exported, None, "ShouldFail").is_err(),
        "Importing password-protected .knxproj without password must fail"
    );
    assert!(
        parse_knxproj(&exported, Some("WrongPassword!"), "ShouldFail").is_err(),
        "Importing password-protected .knxproj with wrong password must fail"
    );

    // Correct password must roundtrip cleanly
    let reimported = parse_knxproj(&exported, Some(password), "Decrypted")
        .expect("Importing password-protected .knxproj with correct password must succeed");
    assert_eq!(reimported.ets_project_id.as_deref(), Some("P-0425"));
    assert_eq!(reimported.group_addresses.len(), 2);
    assert_eq!(reimported.devices.len(), 2);
    assert_eq!(reimported.rooms.len(), 1);
}

#[test]
fn test_rsa_private_key_rejects_file_probing_and_supports_explicit_file_helper() {
    use rsa::pkcs1::EncodeRsaPrivateKey;

    let tmp = TempDir::new("konfix_rsa_test");
    let key_path = tmp.path().join("signing.pem");

    let mut rng = rand::rngs::OsRng;
    let priv_key = rsa::RsaPrivateKey::new(&mut rng, 1024).expect("RSA keygen");
    let pem = priv_key
        .to_pkcs1_pem(rsa::pkcs1::LineEnding::LF)
        .expect("PEM encode");
    std::fs::write(&key_path, pem.as_str()).expect("write temp key");

    // API-facing parse_rsa_private_key MUST NOT read local files
    assert!(EtsExporter::parse_rsa_private_key("/etc/passwd").is_err());
    assert!(EtsExporter::parse_rsa_private_key(&key_path.to_string_lossy()).is_err());

    // Explicit file helper parses PEM and can sign an export
    let parsed = EtsExporter::parse_rsa_private_key_file(&key_path)
        .expect("parse_rsa_private_key_file must read explicit file path");
    let _ = parsed;

    let project = build_synthetic_project();
    let signed_bytes = EtsExporter::export_knxproj(&project, None, Some(pem.as_str()))
        .expect("Signed export must succeed");
    let mut zip = zip::ZipArchive::new(Cursor::new(&signed_bytes)).expect("Valid signed ZIP");
    assert!(zip.by_name("P-0425.signature").is_ok());
}

#[test]
fn test_ets_import_malformed_group_range_backslash_and_catalog_dir_isolation() {
    // 1. Malformed GroupRange must not underflow/overflow panic
    let malformed_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <Project Id="P-0425">
    <Installations>
      <Installation Name="" DefaultLine="P-0425-0_L-1-1">
        <Topology />
        <Locations />
        <GroupAddresses>
          <GroupRanges>
            <GroupRange Id="P-0425-0_GR-1" RangeStart="5000" RangeEnd="100" Name="Inverted" Puid="1">
              <GroupRange Id="P-0425-0_GR-2" RangeStart="65400" RangeEnd="65535" Name="HighRange" Puid="2">
                <GroupAddress Id="P-0425-0_GA-1" Address="2049" Name="Test" DatapointType="DPST-1-1" Puid="3" />
              </GroupRange>
            </GroupRange>
          </GroupRanges>
        </GroupAddresses>
      </Installation>
    </Installations>
  </Project>
</KNX>"#;
    let parsed = parse_ets_project_xml(malformed_xml, "Malformed", None)
        .expect("Malformed GroupRange must not panic or error");
    assert_eq!(parsed.group_addresses.len(), 1);

    // 2. Windows backslash P-0425\0.xml enrichment must work
    let mut zip_buf = Vec::new();
    {
        let mut w = zip::ZipWriter::new(Cursor::new(&mut zip_buf));
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("P-0425\\0.xml", opt).unwrap();
        let xml_0 = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <Project Id="P-0425">
    <Installations>
      <Installation Name="">
        <Topology>
          <Area Id="P-0425-0_A-1" Address="1" Puid="1">
            <Line Id="P-0425-0_L-1-1" Address="1" Puid="2">
              <Segment Id="P-0425-0_S-1-1" Number="0" MediumTypeRefId="MT-0" Puid="3">
                <DeviceInstance Id="P-0425-0_DI-4" Address="1" Name="TestDev" ProductRefId="M-0083_H-1_P-1" LoadedImage="AQID" SerialNumber="AIN7QAKF" Puid="4" />
              </Segment>
            </Line>
          </Area>
        </Topology>
        <Locations />
        <GroupAddresses><GroupRanges /></GroupAddresses>
      </Installation>
    </Installations>
  </Project>
</KNX>"#;
        w.write_all(xml_0.as_bytes()).unwrap();
        w.finish().unwrap();
    }
    let mut enrich_proj = Project {
        id: Uuid::new_v4(),
        name: "EnrichTest".to_string(),
        devices: vec![KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.1".to_string(),
            name: "TestDev".to_string(),
            ..Default::default()
        }],
        ..Default::default()
    };
    let enriched = enrich_project_from_knxproj(&mut enrich_proj, &zip_buf, None)
        .expect("Backslash 0.xml enrichment must succeed");
    assert_eq!(enriched, 2);
    assert_eq!(enrich_proj.devices[0].loaded_image.as_deref(), Some("AQID"));
    assert_eq!(
        enrich_proj.devices[0]
            .security
            .as_ref()
            .and_then(|s| s.serial_number.as_deref()),
        Some("00:83:7B:40:02:85")
    );

    // 3. Explicit catalog_dir writes JSON only when provided
    let cat_tmp = TempDir::new("konfix_cat_dir");
    let mut hw_zip = Vec::new();
    {
        let mut w = zip::ZipWriter::new(Cursor::new(&mut hw_zip));
        let opt = zip::write::SimpleFileOptions::default();
        w.start_file("M-0083/Hardware.xml", opt).unwrap();
        w.write_all(
            br#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <ManufacturerData>
    <Manufacturer RefId="M-0083">
      <Hardware>
        <Hardware Id="M-0083_H-1" Name="TestHW" BusCurrent="10">
          <Products>
            <Product Id="M-0083_H-1_P-1" Text="TestProduct" OrderNumber="TP-1" />
          </Products>
          <Hardware2Programs>
            <Hardware2Program Id="M-0083_H-1_HP-1" />
          </Hardware2Programs>
        </Hardware>
      </Hardware>
    </Manufacturer>
  </ManufacturerData>
</KNX>"#,
        )
        .unwrap();
        w.start_file("P-0425/0.xml", opt).unwrap();
        w.write_all(
            br#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <Project Id="P-0425">
    <Installations>
      <Installation Name="">
        <Topology />
        <Locations />
        <GroupAddresses><GroupRanges /></GroupAddresses>
      </Installation>
    </Installations>
  </Project>
</KNX>"#,
        )
        .unwrap();
        w.finish().unwrap();
    }
    parse_knxproj_with_catalog_dir(&hw_zip, None, "CatTest", Some(cat_tmp.path()))
        .expect("Import with explicit catalog_dir must succeed");
    assert!(
        cat_tmp.path().join("M-0083_H-1_P-1.json").is_file(),
        "Explicit catalog_dir should receive extracted product JSON"
    );
}

#[test]
fn test_comobject_links_guard_non_matching_prefix() {
    let ga_id = Uuid::new_v4();
    let project = Project {
        id: Uuid::new_v4(),
        name: "LinkGuard".to_string(),
        ets_project_id: Some("P-0425".to_string()),
        devices: vec![KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.1".to_string(),
            name: "Dev".to_string(),
            communication_objects: vec![CommunicationObject {
                id: "O-1_R-1".to_string(),
                number: 1,
                name: "Obj".to_string(),
                object_text: "Obj".to_string(),
                function_text: "Fn".to_string(),
                dpt: "1.001".to_string(),
                group_addresses: vec!["1/1/1".to_string()],
                group_address_ids: vec![ga_id],
                ..Default::default()
            }],
            ..Default::default()
        }],
        group_addresses: vec![GroupAddress {
            id: ga_id,
            address: "1/1/1".to_string(),
            main: 1,
            middle: 1,
            sub: 1,
            name: "ForeignGA".to_string(),
            dpt: "1.001".to_string(),
            ets_ga_id: Some("P-9999_GA-7".to_string()), // does not start with P-0425-0_ and has no -0_
            ..Default::default()
        }],
        ..Default::default()
    };

    let xml_0 = EtsExporter::generate_installation_0_xml(&project, "P-0425");
    assert!(
        !xml_0.contains("Links=\"GA-7\"") && !xml_0.contains("Links=\""),
        "Links must be guarded when GA Id does not start with P-0425-0_: {}",
        xml_0
    );
}

#[test]
fn test_unfiltered_ga_roundtrip_and_xsd_valid() {
    let mut project = build_synthetic_project();
    // group_addresses[0] is 0/0/0 (intentionally skipped on export); [1] is 0/0/1
    project.group_addresses[1].unfiltered = true;

    let exported = EtsExporter::export_knxproj(&project, None, None)
        .expect("Export with Unfiltered GA must succeed");

    // Verify XML contains Unfiltered="true" and passes XSD Schema 23
    let xml_0 = EtsExporter::generate_installation_0_xml(&project, "P-0425");
    assert!(
        xml_0.contains("Unfiltered=\"true\""),
        "Exported 0.xml must contain Unfiltered=\"true\""
    );

    let xmllint_path = std::path::Path::new("/usr/bin/xmllint");
    let xsd_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../docs/knx_project_schema_23_ets_6_2.xsd");
    if xmllint_path.exists() && xsd_path.exists() {
        let tmp = TempDir::new("konfix_unfiltered_xsd");
        let xml_path = tmp.path().join("0.xml");
        std::fs::write(&xml_path, &xml_0).unwrap();
        let out = std::process::Command::new(xmllint_path)
            .arg("--noout")
            .arg("--schema")
            .arg(&xsd_path)
            .arg(&xml_path)
            .output()
            .expect("xmllint execution");
        assert!(
            out.status.success(),
            "XSD validation failed: {}",
            String::from_utf8_lossy(&out.stderr)
        );
    }

    let reimported = parse_knxproj(&exported, None, "UnfilteredRoundtrip")
        .expect("Reimport must succeed");
    assert!(
        reimported.group_addresses.iter().any(|g| g.unfiltered),
        "Reimported GA must preserve unfiltered=true"
    );

    // Also verify CSV export outputs True for Unfiltered
    let csv = EtsExporter::to_ets_csv(&project);
    assert!(csv.contains("\"True\""), "CSV must export Unfiltered='True'");
}

#[test]
fn test_ets_project_import_and_export() {
    let bytes = match get_test_knxproj_bytes() {
        Some(b) => b,
        None => {
            eprintln!("Skipping test_ets_project_import_and_export: test .knxproj not found (set KONFIX_TEST_KNXPROJ).");
            return;
        }
    };
    let password = std::env::var("KONFIX_TEST_PASSWORD").ok();

    let project = parse_knxproj(&bytes, password.as_deref(), "ets_roundtrip_test")
        .expect("Import failed");

    assert!(!project.group_addresses.is_empty(), "GAs should not be empty");
    assert!(!project.devices.is_empty(), "Devices should not be empty");

    let exported_bytes = EtsExporter::export_knxproj(&project, password.as_deref(), None)
        .expect("Export failed");

    let reimported = parse_knxproj(&exported_bytes, password.as_deref(), "ets_roundtrip_reimported")
        .expect("Re-importing exported .knxproj failed");

    assert_eq!(reimported.group_addresses.len(), project.group_addresses.len(), "GA count must match");
    assert_eq!(reimported.devices.len(), project.devices.len(), "Device count must match");
    assert_eq!(reimported.rooms.len(), project.rooms.len(), "Room count must match");
    assert_eq!(reimported.ets_project_id, project.ets_project_id, "Project ID must match");
}

#[test]
fn test_ets_project_unencrypted_export_and_reexport_comparison() {
    let bytes = match get_test_knxproj_bytes() {
        Some(b) => b,
        None => {
            eprintln!("Skipping test_ets_project_unencrypted_export_and_reexport_comparison: test .knxproj not found (set KONFIX_TEST_KNXPROJ).");
            return;
        }
    };
    let password = std::env::var("KONFIX_TEST_PASSWORD").ok();
    let temp_dir = TempDir::new("konfix_roundtrip_compare");

    let project_orig = parse_knxproj(&bytes, password.as_deref(), "ets_roundtrip_initial")
        .expect("Initial import failed");

    let exported_1 = EtsExporter::export_knxproj(&project_orig, None, None)
        .expect("Export 1 without password failed");
    std::fs::write(temp_dir.path().join("konfix_unencrypted_1.knxproj"), &exported_1)
        .expect("Failed to write unencrypted export 1");

    let project_reimported = parse_knxproj(&exported_1, None, "ets_roundtrip_reimported_unencrypted")
        .expect("Re-importing unencrypted Export 1 failed");

    assert_eq!(project_reimported.group_addresses.len(), project_orig.group_addresses.len(), "All GAs must be preserved");
    assert_eq!(project_reimported.devices.len(), project_orig.devices.len(), "All devices must be preserved");
    assert_eq!(project_reimported.rooms.len(), project_orig.rooms.len(), "All rooms must be preserved");
    assert_eq!(project_reimported.ets_project_id, project_orig.ets_project_id);

    let exported_2 = EtsExporter::export_knxproj(&project_reimported, None, None)
        .expect("Export 2 without password failed");
    std::fs::write(temp_dir.path().join("konfix_unencrypted_2.knxproj"), &exported_2)
        .expect("Failed to write unencrypted export 2");

    let mut zip_1 = zip::ZipArchive::new(Cursor::new(&exported_1)).unwrap();
    let mut zip_2 = zip::ZipArchive::new(Cursor::new(&exported_2)).unwrap();

    assert_eq!(zip_1.len(), zip_2.len(), "File count in both archives must be identical");
    let pid = project_orig.ets_project_id.as_deref().unwrap_or("P-0001");
    let zip_name = format!("{}.zip", pid);
    assert!(zip_1.by_name(&zip_name).is_err(), "Unencrypted export must not contain {}", zip_name);
    assert!(zip_2.by_name(&zip_name).is_err(), "Unencrypted re-export must not contain {}", zip_name);

    let xml_0_path = format!("{}/0.xml", pid);
    let mut xml_0_1 = String::new();
    zip_1.by_name(&xml_0_path).unwrap().read_to_string(&mut xml_0_1).unwrap();

    let mut xml_0_2 = String::new();
    zip_2.by_name(&xml_0_path).unwrap().read_to_string(&mut xml_0_2).unwrap();

    assert_eq!(xml_0_1.len(), xml_0_2.len(), "0.xml size must be identical between Export 1 and Export 2");
    assert_eq!(xml_0_1, xml_0_2, "0.xml must be 100% identical between Export 1 and Export 2");

    let px_path = format!("{}/project.xml", pid);
    let mut px_1 = String::new();
    zip_1.by_name(&px_path).unwrap().read_to_string(&mut px_1).unwrap();
    let mut px_2 = String::new();
    zip_2.by_name(&px_path).unwrap().read_to_string(&mut px_2).unwrap();

    let normalize_project_xml = |s: &str| -> String {
        s.lines()
            .map(|l| {
                if l.contains("<ProjectInformation") {
                    l.split_whitespace()
                        .filter(|token| !token.starts_with("LastModified=") && !token.starts_with("ProjectStart="))
                        .collect::<Vec<_>>()
                        .join(" ")
                } else {
                    l.to_string()
                }
            })
            .collect::<Vec<_>>()
            .join("\n")
    };

    assert_eq!(
        normalize_project_xml(&px_1),
        normalize_project_xml(&px_2),
        "project.xml (excluding timestamp) must be 100% identical between Export 1 and Export 2"
    );
}

#[tokio::test]
async fn test_export_and_sign_knx_projekt_test() {
    if std::env::var("KONFIX_TEST_KNXPROJ").is_err() {
        eprintln!("Skipping test_export_and_sign_knx_projekt_test: KONFIX_TEST_KNXPROJ not set.");
        return;
    }

    let storage = knx_core::storage::StorageManager::new();
    let project = match storage.load_project("KNX_Projekt_Test").await {
        Ok(p) => p,
        Err(e) => {
            eprintln!("Skipping test_export_and_sign_knx_projekt_test: {}", e);
            return;
        }
    };
    let settings = storage.get_settings().await;
    let key = settings.signing_key.unwrap_or_else(|| {
        use rsa::pkcs1::EncodeRsaPrivateKey;
        let mut rng = rand::rngs::OsRng;
        let priv_key = rsa::RsaPrivateKey::new(&mut rng, 1024).expect("RSA key generation failed");
        priv_key.to_pkcs1_pem(rsa::pkcs1::LineEnding::LF).expect("PEM encoding failed").to_string()
    });

    let bytes = EtsExporter::export_knxproj(&project, None, Some(&key))
        .expect("Export of KNX_Projekt_Test failed");

    let cursor = Cursor::new(&bytes);
    let zip = zip::ZipArchive::new(cursor).expect("Failed to read exported zip");
    let names: Vec<String> = zip.file_names().map(|s| s.to_string()).collect();

    assert!(names.contains(&"P-0425.signature".to_string()), "Exported zip MUST contain P-0425.signature!");
    assert!(names.contains(&"P-0425/0.xml".to_string()), "Exported zip MUST contain P-0425/0.xml!");
    assert!(names.contains(&"P-0425/project.xml".to_string()), "Exported zip MUST contain P-0425/project.xml!");
    assert!(names.contains(&"M-0083.signature".to_string()), "Exported zip MUST contain M-0083.signature!");

    let temp_dir = TempDir::new("konfix_signed_export");
    let temp_target = temp_dir.path().join("KNX_Projekt_Test.knxproj");
    std::fs::write(&temp_target, &bytes).expect("Failed to write knxproj file to temp");

    if let Ok(export_dir) = std::env::var("KONFIX_TEST_EXPORT_DIR") {
        let dir = Path::new(&export_dir);
        if dir.is_dir() {
            let _ = std::fs::write(dir.join("KNX_Projekt_Test.knxproj"), &bytes);
        }
    }
}
