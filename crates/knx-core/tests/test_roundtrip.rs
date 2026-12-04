use knx_core::ets_export::EtsExporter;
use knx_core::ets_import::parse_knxproj;

fn get_test_knxproj_bytes() -> Option<Vec<u8>> {
    if let Ok(env_path) = std::env::var("KONFIX_TEST_KNXPROJ") {
        if let Ok(bytes) = std::fs::read(&env_path) {
            return Some(bytes);
        }
    }
    None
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
    
    // Import
    let project = parse_knxproj(&bytes, password.as_deref(), "ets_roundtrip_test")
        .expect("Import failed");
    
    println!("Imported project: name='{}', GAs={}, devices={}, rooms={}", 
        project.name, project.group_addresses.len(), project.devices.len(), project.rooms.len());
    
    assert!(!project.group_addresses.is_empty(), "GAs should not be empty");
    assert!(!project.devices.is_empty(), "Devices should not be empty");
    
    // Export
    let exported_bytes = EtsExporter::export_knxproj(&project, password.as_deref(), None)
        .expect("Export failed");
    
    // Re-import exported project
    let reimported = parse_knxproj(&exported_bytes, password.as_deref(), "ets_roundtrip_reimported")
        .expect("Re-importing exported .knxproj failed");

    println!("Re-imported project: name='{}', GAs={}, devices={}, rooms={}",
        reimported.name, reimported.group_addresses.len(), reimported.devices.len(), reimported.rooms.len());

    assert_eq!(reimported.group_addresses.len(), project.group_addresses.len(), "GA count must match");
    assert_eq!(reimported.devices.len(), project.devices.len(), "Device count must match");
    assert_eq!(reimported.rooms.len(), project.rooms.len(), "Room count must match");
    assert_eq!(reimported.ets_project_id, project.ets_project_id, "Project ID must match");

    println!("Successfully exported {} bytes and verified complete roundtrip!", exported_bytes.len());
}

#[test]
fn test_ets_project_unencrypted_export_and_reexport_comparison() {
    use std::io::Read;

    let bytes = match get_test_knxproj_bytes() {
        Some(b) => b,
        None => {
            eprintln!("Skipping test_ets_project_unencrypted_export_and_reexport_comparison: test .knxproj not found (set KONFIX_TEST_KNXPROJ).");
            return;
        }
    };
    let password = std::env::var("KONFIX_TEST_PASSWORD").ok();

    // Step 1: Initial import from reference knxproj
    let project_orig = parse_knxproj(&bytes, password.as_deref(), "ets_roundtrip_initial")
        .expect("Initial import failed");

    // Step 2: Export 1 without password (unencrypted)
    let exported_1 = EtsExporter::export_knxproj(&project_orig, None, None)
        .expect("Export 1 without password failed");
    std::fs::write("/tmp/konfix_unencrypted_1.knxproj", &exported_1)
        .expect("Failed to write /tmp/konfix_unencrypted_1.knxproj");

    println!("Export 1 (unencrypted) size: {} bytes", exported_1.len());

    // Step 3: Re-import Export 1 without password
    let project_reimported = parse_knxproj(&exported_1, None, "ets_roundtrip_reimported_unencrypted")
        .expect("Re-importing unencrypted Export 1 failed");

    assert_eq!(project_reimported.group_addresses.len(), project_orig.group_addresses.len(), "All GAs must be preserved");
    assert_eq!(project_reimported.devices.len(), project_orig.devices.len(), "All devices must be preserved");
    assert_eq!(project_reimported.rooms.len(), project_orig.rooms.len(), "All rooms must be preserved");
    assert_eq!(project_reimported.ets_project_id, project_orig.ets_project_id);

    // Step 4: Export 2 without password (re-export of re-imported)
    let exported_2 = EtsExporter::export_knxproj(&project_reimported, None, None)
        .expect("Export 2 without password failed");
    std::fs::write("/tmp/konfix_unencrypted_2.knxproj", &exported_2)
        .expect("Failed to write /tmp/konfix_unencrypted_2.knxproj");

    println!("Export 2 (unencrypted) size: {} bytes", exported_2.len());

    // Step 5: Extract and compare 0.xml and project.xml from Export 1 and Export 2
    let mut zip_1 = zip::ZipArchive::new(std::io::Cursor::new(&exported_1)).unwrap();
    let mut zip_2 = zip::ZipArchive::new(std::io::Cursor::new(&exported_2)).unwrap();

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

    // Verify 0.xml contents match
    assert_eq!(xml_0_1.len(), xml_0_2.len(), "0.xml size must be identical between Export 1 and Export 2");
    assert_eq!(xml_0_1, xml_0_2, "0.xml must be 100% identical between Export 1 and Export 2");

    println!("0.xml identical comparison: SUCCESS ({} characters)", xml_0_1.len());

    // Verify project.xml contents match (excluding dynamic UTC export timestamps)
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

    let px_1_clean = normalize_project_xml(&px_1);
    let px_2_clean = normalize_project_xml(&px_2);

    assert_eq!(px_1_clean, px_2_clean, "project.xml (excluding timestamp) must be 100% identical between Export 1 and Export 2");
    println!("project.xml identical comparison: SUCCESS ({} characters)", px_1.len());
}

#[tokio::test]
async fn test_export_and_sign_knx_projekt_test() {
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

    println!("Exporting KNX_Projekt_Test (ID: {:?}) with signing key...", project.ets_project_id);
    let bytes = EtsExporter::export_knxproj(&project, None, Some(&key))
        .expect("Export of KNX_Projekt_Test failed");

    // Verify ZIP contains P-0425.signature and assets
    let cursor = std::io::Cursor::new(&bytes);
    let zip = zip::ZipArchive::new(cursor).expect("Failed to read exported zip");
    let names: Vec<String> = zip.file_names().map(|s| s.to_string()).collect();

    assert!(names.contains(&"P-0425.signature".to_string()), "Exported zip MUST contain P-0425.signature!");
    assert!(names.contains(&"P-0425/0.xml".to_string()), "Exported zip MUST contain P-0425/0.xml!");
    assert!(names.contains(&"P-0425/project.xml".to_string()), "Exported zip MUST contain P-0425/project.xml!");
    assert!(names.contains(&"M-0083.signature".to_string()), "Exported zip MUST contain M-0083.signature!");

    println!("Export succeeded: {} files, {} bytes", names.len(), bytes.len());

    let temp_target = std::env::temp_dir().join("KNX_Projekt_Test.knxproj");
    std::fs::write(&temp_target, &bytes).expect("Failed to write knxproj file to temp");
    println!("Successfully wrote signed export to {}", temp_target.display());

    if let Ok(export_dir) = std::env::var("KONFIX_TEST_EXPORT_DIR") {
        let dir = std::path::Path::new(&export_dir);
        if dir.is_dir() {
            let _ = std::fs::write(dir.join("KNX_Projekt_Test.knxproj"), &bytes);
        }
    }
}

