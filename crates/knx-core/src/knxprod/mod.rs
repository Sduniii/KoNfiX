pub mod parser;
pub mod catalog;

pub use parser::*;
pub use catalog::*;

#[cfg(test)]
mod tests {
    use super::*;
    use crate::model::*;
    use uuid::Uuid;

    #[test]
    fn test_format_knxprod_dpt() {
        assert_eq!(format_knxprod_dpt("DPST-1-8"), "1.008");
        assert_eq!(format_knxprod_dpt("DPST-1-1"), "1.001");
        assert_eq!(format_knxprod_dpt("DPST-5-1"), "5.001");
        assert_eq!(format_knxprod_dpt("DPT-1"), "1.001");
        assert_eq!(format_knxprod_dpt("9.001"), "9.001");
    }

    #[test]
    fn test_parse_real_mdt_knxprod() {
        let path = "database/mdt/MDT_KP_JAL_B1UP_02_Shutter_Actuator_V39.knxprod";
        if let Ok(bytes) = std::fs::read(path) {
            let products = parse_knxprod(&bytes).expect("Failed to parse real MDT knxprod");
            assert!(!products.is_empty());
            let p = &products[0];
            assert_eq!(p.manufacturer, "MDT Technologies");
            assert!(p.order_number.contains("JAL-B1UP.02"));
            assert!(!p.communication_objects.is_empty(), "Must have communication objects");
            assert!(p.communication_objects.len() >= 50, "Should have ~72 KOs");
            assert!(!p.parameters.is_empty(), "Must have parameters");
            assert!(p.parameters.len() >= 100, "Should have ~274 parameters");
        }
    }

    #[test]
    fn test_clean_knx_template() {
        assert_eq!(clean_knx_template("{{0:Jalousie}} &quot;Auf/Ab&quot;"), "Jalousie \"Auf/Ab\"");
        assert_eq!(clean_knx_template("{{ChNo}} Funktion: {{1:Schalten}}"), "Funktion: Schalten");
        assert_eq!(clean_knx_template("{{0}} {{1}} Parameter"), "Parameter");
    }

    #[test]
    fn test_hierarchical_conditions_serialization() {
        let dep = ParameterDependency {
            param_id: "P-1".to_string(),
            when_values: vec!["1".to_string()],
            conditions: vec![
                ParameterCondition { param_id: "P-CH".to_string(), when_values: vec!["1".to_string()] },
                ParameterCondition { param_id: "P-MODE".to_string(), when_values: vec!["2".to_string()] },
            ],
        };
        let json = serde_json::to_string(&dep).unwrap();
        let deserialized: ParameterDependency = serde_json::from_str(&json).unwrap();
        assert_eq!(deserialized.conditions.len(), 2);
        assert_eq!(deserialized.conditions[0].param_id, "P-CH");
    }

    #[test]
    fn test_two_identical_devices_consistent_parameters() {
        let path = "database/mdt/AKD-02x0CC-02_MDT_KP_V31.knxprod";
        if let Ok(bytes) = std::fs::read(path) {
            let products = parse_knxprod(&bytes).expect("parse knxprod");
            assert!(!products.is_empty());
            let prod1 = &products[0];
            
            // Re-parse to simulate loading second identical device
            let products2 = parse_knxprod(&bytes).expect("parse knxprod second time");
            let prod2 = &products2[0];

            assert_eq!(prod1.parameters.len(), prod2.parameters.len(), "Parameter count must be identical");
            assert_eq!(prod1.communication_objects.len(), prod2.communication_objects.len(), "KO count must be identical");
            assert_eq!(prod1.name, prod2.name);
            assert_eq!(prod1.order_number, prod2.order_number);
        }
    }

    #[test]
    fn test_enrich_device_with_catalog_preserves_values_and_gas() {
        let cat_prod = CatalogProduct {
            id: "MDT_TEST_01".to_string(),
            order_number: "TEST-01".to_string(),
            manufacturer: "MDT Technologies".to_string(),
            name: "MDT Testaktor 4-fach".to_string(),
            hardware_name: "Testaktor HW".to_string(),
            application_program: "App V1.0".to_string(),
            mask_version: "07B0h".to_string(),
            bus_current_ma: 10,
            default_channels: vec![],
            communication_objects: vec![
                CommunicationObject {
                    id: "KO_0".to_string(),
                    number: 0,
                    name: "Switch_A".to_string(),
                    object_text: "Kanal A".to_string(),
                    object_text_en: None,
                    function_text: "Schalten Ein/Aus".to_string(),
                    function_text_en: None,
                    dpt: "1.001".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags::default(),
                    group_address_ids: vec![],
                    group_addresses: vec![],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
            ],
            parameters: vec![
                DeviceParameter {
                    id: "P_TIME".to_string(),
                    name: "staircase_time".to_string(),
                    text: "Treppenlicht-Zeit".to_string(),
                    text_en: None,
                    param_type: "number".to_string(),
                    value: "60".to_string(), // Catalog default
                    default_value: "60".to_string(),
                    suffix: Some("s".to_string()),
                    options: vec![],
                    enum_options: vec![],
                    page: Some("Kanal A".to_string()),
                    pages: vec![],
                    section: None,
                    depends_on: None,
                    access: None,
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    min: Some(1.0),
                    max: Some(3600.0),
                    step: Some(1.0),
                    is_float: Some(false),
                },
            ],
            assign_rules: vec![],
        };

        // Existing project device with custom name, custom configured parameter, and linked GA
        let ga_uuid = Uuid::new_v4();
        let mut device = KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.10".to_string(),
            manufacturer: "MDT".to_string(),
            model: "TEST-01".to_string(),
            name: "Mein Wohnzimmer Aktor".to_string(),
            room_id: None,
            channels: vec![],
            position: None,
            order_number: Some("TEST-01".to_string()),
            application_program: None,
            mask_version: None,
            bus_current_ma: None,
            communication_objects: vec![
                CommunicationObject {
                    id: "KO_0".to_string(),
                    number: 0,
                    name: "KO_0".to_string(),
                    object_text: String::new(),
                    object_text_en: None,
                    function_text: "".to_string(),
                    function_text_en: None,
                    dpt: "1.001".to_string(),
                    object_size: "1 Bit".to_string(),
                    flags: ComObjectFlags::default(),
                    group_address_ids: vec![ga_uuid],
                    group_addresses: vec!["1/1/1".to_string()],
                    depends_on: None,
                    dynamic_variants: vec![],
                },
            ],
            parameters: vec![
                DeviceParameter {
                    id: "P_TIME".to_string(),
                    name: "staircase_time".to_string(),
                    text: "Treppenlicht".to_string(),
                    text_en: None,
                    param_type: "number".to_string(),
                    value: "180".to_string(), // USER CONFIGURED VALUE! Must NOT be overwritten
                    default_value: "60".to_string(),
                    suffix: None,
                    options: vec![],
                    enum_options: vec![],
                    page: None,
                    pages: vec![],
                    section: None,
                    depends_on: None,
                    access: None,
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    min: Some(1.0),
                    max: Some(3600.0),
                    step: Some(1.0),
                    is_float: Some(false),
                },
            ],
            assign_rules: vec![],
            visible_ko_numbers: vec![],
            last_flashed_state: None,
            security: None,
            loaded_image: None,
            checksums: None,
            ..Default::default()
        };

        CatalogManager::enrich_device_with_catalog(&mut device, &cat_prod);

        // Verify custom name is preserved
        assert_eq!(device.name, "Mein Wohnzimmer Aktor");
        // Verify manufacturer and metadata enriched
        assert_eq!(device.manufacturer, "MDT Technologies");
        assert_eq!(device.application_program.as_deref(), Some("App V1.0"));
        // Verify KO GA links are strictly preserved!
        assert_eq!(device.communication_objects[0].group_addresses, vec!["1/1/1".to_string()]);
        assert_eq!(device.communication_objects[0].group_address_ids, vec![ga_uuid]);
        // Verify KO text is enriched
        assert_eq!(device.communication_objects[0].object_text, "Kanal A");
        assert_eq!(device.communication_objects[0].function_text, "Schalten Ein/Aus");
        // Verify user-configured value "180" is preserved, NOT reset to catalog default "60"!
        assert_eq!(device.parameters[0].value, "180");
        // Verify parameter metadata enriched (page and suffix)
        assert_eq!(device.parameters[0].page.as_deref(), Some("Kanal A"));
        assert_eq!(device.parameters[0].suffix.as_deref(), Some("s"));
    }

    #[tokio::test]
    async fn test_sqlite_catalog_manager_operations() {
        let mgr = CatalogManager::new_in_memory();

        // 1. Verify summaries
        let summaries = mgr.get_all_summaries().await;
        assert!(!summaries.is_empty(), "Built-in catalog must be seeded");
        let first = &summaries[0];
        assert!(!first.order_number.is_empty());
        assert!(!first.name.is_empty());
        assert!(first.ko_count > 0);

        // 2. Verify on-demand full product fetch
        let full_prod = mgr.get_product(&first.id).await.expect("Must find product by ID");
        assert_eq!(full_prod.id, first.id);
        assert_eq!(full_prod.order_number, first.order_number);
        assert_eq!(full_prod.communication_objects.len(), first.ko_count);
        assert_eq!(full_prod.parameters.len(), first.param_count);

        // 3. Verify matching by device model
        let dev = KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.20".to_string(),
            manufacturer: "".to_string(),
            model: first.order_number.clone(),
            name: "Test".to_string(),
            room_id: None,
            channels: vec![],
            position: None,
            order_number: Some(first.order_number.clone()),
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
        };

        let matched = mgr.find_matching_product(&dev).await.expect("Must match product");
        assert_eq!(matched.order_number, first.order_number);

        // 4. Verify VD4 rejection
        let fake_vd4_bytes = {
            let mut buf = Vec::new();
            {
                let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
                let options = zip::write::SimpleFileOptions::default();
                zip.start_file("Programme/Ets3/Database/ets.vd_", options).unwrap();
                use std::io::Write;
                zip.write_all(b"fake encrypted").unwrap();
                zip.finish().unwrap();
            }
            buf
        };

        let err = mgr.import_knxprod_bytes(&fake_vd4_bytes).await.unwrap_err();
        assert!(err.contains("veraltetes ETS3-Format"), "Must reject .vd4 with informative message");
    }

    #[test]
    fn test_dynamic_parameter_page_and_section_parsing() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/20">
  <ManufacturerData>
    <Manufacturer RefId="M-0002">
      <ApplicationPrograms>
        <ApplicationProgram Id="M-0002_A-1234-10-0000" ApplicationNumber="1234" ApplicationVersion="10" ProgramVersion="1.0">
          <Static>
            <Parameters>
              <Parameter Id="M-0002_A-1234-10-0000_P-1" Name="GlobalMode" ParameterType="PT-1" Value="0" />
              <Parameter Id="M-0002_A-1234-10-0000_P-2" Name="ChannelOpMode" ParameterType="PT-1" Value="1" />
              <Parameter Id="M-0002_A-1234-10-0000_P-3" Name="TimerDuration" ParameterType="PT-1" Value="60" />
            </Parameters>
            <ParameterRefRefs>
              <ParameterRefRef Id="M-0002_A-1234-10-0000_P-1_R-1" RefId="M-0002_A-1234-10-0000_P-1" />
              <ParameterRefRef Id="M-0002_A-1234-10-0000_P-2_R-2" RefId="M-0002_A-1234-10-0000_P-2" />
              <ParameterRefRef Id="M-0002_A-1234-10-0000_P-3_R-3" RefId="M-0002_A-1234-10-0000_P-3" />
            </ParameterRefRefs>
            <ComObjectTable>
              <ComObject Id="M-0002_A-1234-10-0000_O-1" Number="1" Name="Output_A" Text="Schaltaktor" FunctionText="Schalten" DatapointType="DPST-1-1" ObjectSize="1 Bit" />
            </ComObjectTable>
          </Static>
          <Dynamic>
            <ParameterRefRef RefId="M-0002_A-1234-10-0000_P-1_R-1" />
            <Channel Id="M-0002_A-1234-10-0000_CH-1" Name="Output A" Text="Ausgang A">
              <ParameterBlock Id="M-0002_A-1234-10-0000_PB-1" Name="Operation" Text="Betriebsart">
                <ParameterSeparator Id="M-0002_A-1234-10-0000_PS-1" Text="Grundkonfiguration" />
                <ParameterRefRef RefId="M-0002_A-1234-10-0000_P-2_R-2" />
                <ParameterSeparator Id="M-0002_A-1234-10-0000_PS-2" Text="Zeiteinstellungen" />
                <ParameterRefRef RefId="M-0002_A-1234-10-0000_P-3_R-3" />
              </ParameterBlock>
            </Channel>
          </Dynamic>
          <Languages>
            <Language Identifier="en-US">
              <TranslationElement RefId="M-0002_A-1234-10-0000_CH-1">
                <Translation AttributeName="Text" Text="Output A" />
              </TranslationElement>
            </Language>
            <Language Identifier="de-DE">
              <TranslationElement RefId="M-0002_A-1234-10-0000_CH-1">
                <Translation AttributeName="Text" Text="Ausgang A (DE)" />
              </TranslationElement>
              <TranslationElement RefId="M-0002_A-1234-10-0000_PB-1">
                <Translation AttributeName="Text" Text="Betriebsart (DE)" />
              </TranslationElement>
            </Language>
          </Languages>
        </ApplicationProgram>
      </ApplicationPrograms>
    </Manufacturer>
  </ManufacturerData>
</KNX>"#;

        let (cos, params, _app_name, _mask, _param_names, _assign_rules) = parse_app_program_xml(xml);

        assert_eq!(params.len(), 3);
        // P-1 has no channel/block -> page must be None, NOT "Allgemein"!
        let p1 = params.iter().find(|p| p.id.ends_with("_P-1")).expect("P-1 must exist");
        assert_eq!(p1.page, None);
        assert!(p1.pages.is_empty());

        // P-2 has channel "Ausgang A (DE)" and block "Betriebsart (DE)"
        let p2 = params.iter().find(|p| p.id.ends_with("_P-2")).expect("P-2 must exist");
        assert_eq!(p2.page.as_deref(), Some("Ausgang A (DE) > Betriebsart (DE)"));
        assert_eq!(p2.section.as_deref(), Some("Grundkonfiguration"));

        // P-3 has section "Zeiteinstellungen"
        let p3 = params.iter().find(|p| p.id.ends_with("_P-3")).expect("P-3 must exist");
        assert_eq!(p3.page.as_deref(), Some("Ausgang A (DE) > Betriebsart (DE)"));
        assert_eq!(p3.section.as_deref(), Some("Zeiteinstellungen"));

        // Verify CO
        assert_eq!(cos.len(), 1);
        assert_eq!(cos[0].object_text, "Schaltaktor");
        assert_eq!(cos[0].function_text, "Schalten");
        assert_eq!(cos[0].dpt, "1.001");
    }

    #[test]
    fn test_dynamic_com_object_ref_ref() {
        let xml = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <ManufacturerData>
    <Manufacturer RefId="M-0002">
      <ApplicationPrograms>
        <ApplicationProgram Id="M-0002_A-TEST" Name="Dynamic KO Test" ApplicationNumber="1" ApplicationVersion="1" ProgramVersion="1.0" MaskVersion="MV-07B0">
          <Static>
            <Parameters>
              <Parameter Id="M-0002_A-TEST_P-MODE" Name="ChannelMode" ParameterType="PT-1" Value="1" />
            </Parameters>
            <ParameterTypes>
              <ParameterType Id="PT-1">
                <TypeRestriction Base="Value" SizeInBit="8" />
              </ParameterType>
            </ParameterTypes>
            <ParameterRefs>
              <ParameterRef Id="M-0002_A-TEST_P-MODE_R" RefId="M-0002_A-TEST_P-MODE" />
            </ParameterRefs>
            <ComObjectTable>
              <ComObject Id="M-0002_A-TEST_O-1" Number="0" Name="Switch_KO" Text="Kanal A" FunctionText="Schalten" ObjectSize="1 Bit" DatapointType="DPST-1-1" />
              <ComObject Id="M-0002_A-TEST_O-2" Number="1" Name="Blind_KO" Text="Kanal A" FunctionText="Auf/Ab" ObjectSize="1 Bit" DatapointType="DPST-1-8" />
            </ComObjectTable>
            <ComObjectRefs>
              <ComObjectRef Id="M-0002_A-TEST_O-1_R" RefId="M-0002_A-TEST_O-1" Text="Kanal A Schalten" />
              <ComObjectRef Id="M-0002_A-TEST_O-2_R" RefId="M-0002_A-TEST_O-2" Text="Kanal A Jalousie" />
            </ComObjectRefs>
          </Static>
          <Dynamic>
            <Channel Id="M-0002_A-TEST_CH-1" Name="Kanal A">
              <choose ParamRefId="M-0002_A-TEST_P-MODE_R">
                <when test="1">
                  <ComObjectRefRef RefId="M-0002_A-TEST_O-1_R" />
                </when>
                <when test="2">
                  <ComObjectRefRef RefId="M-0002_A-TEST_O-2_R" />
                </when>
              </choose>
            </Channel>
          </Dynamic>
        </ApplicationProgram>
      </ApplicationPrograms>
    </Manufacturer>
  </ManufacturerData>
</KNX>"#;

        let (cos, params, _, _, _, _) = parse_app_program_xml(xml);
        assert_eq!(cos.len(), 2);

        // Verify O-1 has dependency on P-MODE == "1"
        let ko1 = cos.iter().find(|c| c.number == 0).expect("KO 0 must exist");
        assert_eq!(ko1.object_text, "Kanal A Schalten");
        assert!(ko1.depends_on.is_some(), "KO 0 must have depends_on");
        let dep1 = ko1.depends_on.as_ref().unwrap();
        assert_eq!(dep1.when_values, vec!["1"]);
        assert!(!ko1.dynamic_variants.is_empty(), "KO 0 must have dynamic_variants");
        assert_eq!(ko1.dynamic_variants[0].conditions[0].when_values, vec!["1"]);

        // Verify O-2 has dependency on P-MODE == "2"
        let ko2 = cos.iter().find(|c| c.number == 1).expect("KO 1 must exist");
        assert_eq!(ko2.object_text, "Kanal A Jalousie");
        assert!(ko2.depends_on.is_some(), "KO 1 must have depends_on");
        let dep2 = ko2.depends_on.as_ref().unwrap();
        assert_eq!(dep2.when_values, vec!["2"]);

        // Test calculate_active_ko_numbers
        let mut dev = KnxDevice {
            id: Uuid::new_v4(),
            individual_address: "1.1.1".to_string(),
            communication_objects: cos.clone(),
            parameters: params.clone(),
            ..Default::default()
        };

        // When mode is "1": only KO 0 is active
        dev.parameters[0].value = "1".to_string();
        let active = crate::model::calculate_active_ko_numbers(&dev);
        assert_eq!(active, vec![0]);

        // When mode is "2": only KO 1 is active
        dev.parameters[0].value = "2".to_string();
        let active2 = crate::model::calculate_active_ko_numbers(&dev);
        assert_eq!(active2, vec![1]);

        // When mode is "3": neither is active
        dev.parameters[0].value = "3".to_string();
        let active3 = crate::model::calculate_active_ko_numbers(&dev);
        assert!(active3.is_empty());
    }

    #[test]
    fn test_parse_knxprod_rejects_zip_traversal_and_too_many_entries() {
        use std::io::Write;
        // 1. Path traversal entry
        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("../evil/Hardware.xml", opts).unwrap();
            zip.write_all(b"<KNX />").unwrap();
            zip.finish().unwrap();
        }
        let err = parse_knxprod(&buf).unwrap_err();
        assert!(
            err.contains("Unsicherer ZIP-Eintragspfad"),
            "Expected path traversal error, got: {}",
            err
        );

        // 2. Entry count limit > MAX_ZIP_ENTRIES
        let mut many_buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut many_buf));
            let opts = zip::write::SimpleFileOptions::default()
                .compression_method(zip::CompressionMethod::Stored);
            for i in 0..=(MAX_ZIP_ENTRIES) {
                zip.start_file(format!("e_{}.txt", i), opts).unwrap();
            }
            zip.finish().unwrap();
        }
        let err_many = parse_knxprod(&many_buf).unwrap_err();
        assert!(
            err_many.contains("zu viele Einträge"),
            "Expected entry limit error, got: {}",
            err_many
        );
    }

    #[tokio::test]
    async fn test_catalog_manager_poisoned_mutex_resilience() {
        let mgr = CatalogManager::new_in_memory();
        let conn_arc = mgr.conn.clone();
        let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _guard = conn_arc.lock().unwrap();
            panic!("intentional mutex poison");
        }));
        // Subsequent async query must recover via lock_conn_arc instead of panicking
        let summaries = mgr.get_all_summaries().await;
        assert!(!summaries.is_empty());
    }

    #[tokio::test]
    async fn test_parse_synthetic_knxprod_end_to_end() {
        use std::io::Write;
        let hardware_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <ManufacturerData>
    <Manufacturer RefId="M-0083">
      <Hardware>
        <Hardware Id="M-0083_H-SYNTH" Name="Synthetischer Schaltaktor" SerialNumber="SYNTH-1" VersionNumber="1" BusCurrent="12" IsAccessory="false" HasIndividualAddress="true" HasApplicationProgram="true">
          <Products>
            <Product Id="M-0083_H-SYNTH_P-1" Text="MDT Schaltaktor 4-fach Synth" OrderNumber="AKS-0416.03-SYNTH" IsRailMounted="true" DefaultLanguage="de-DE" />
          </Products>
          <Hardware2Programs>
            <Hardware2Program Id="M-0083_H-SYNTH_HP-1">
              <ApplicationProgramRef RefId="M-0083_A-SYNTH" />
            </Hardware2Program>
          </Hardware2Programs>
        </Hardware>
      </Hardware>
    </Manufacturer>
  </ManufacturerData>
</KNX>"#;
        let app_xml = r#"<?xml version="1.0" encoding="utf-8"?>
<KNX xmlns="http://knx.org/xml/project/23">
  <ManufacturerData>
    <Manufacturer RefId="M-0083">
      <ApplicationPrograms>
        <ApplicationProgram Id="M-0083_A-SYNTH" Name="Schalten 4-fach" ApplicationNumber="1" ApplicationVersion="1" ProgramVersion="1.0" MaskVersion="MV-07B0">
          <Static>
            <Parameters>
              <Parameter Id="M-0083_A-SYNTH_P-1" Name="DelayTime" Text="Verzögerung" ParameterType="PT-1" Value="5" />
            </Parameters>
            <ParameterTypes>
              <ParameterType Id="PT-1"><TypeNumber Type="unsignedInt" SizeInBit="8" minInclusive="0" maxInclusive="60" /></ParameterType>
            </ParameterTypes>
            <ParameterRefs>
              <ParameterRef Id="M-0083_A-SYNTH_P-1_R" RefId="M-0083_A-SYNTH_P-1" />
            </ParameterRefs>
            <ComObjectTable>
              <ComObject Id="M-0083_A-SYNTH_O-1" Number="0" Name="ChA_Switch" Text="Kanal A" FunctionText="Schalten" ObjectSize="1 Bit" DatapointType="DPST-1-1" />
            </ComObjectTable>
            <ComObjectRefs>
              <ComObjectRef Id="M-0083_A-SYNTH_O-1_R" RefId="M-0083_A-SYNTH_O-1" />
            </ComObjectRefs>
          </Static>
          <Dynamic />
        </ApplicationProgram>
      </ApplicationPrograms>
    </Manufacturer>
  </ManufacturerData>
</KNX>"#;

        let mut buf = Vec::new();
        {
            let mut zip = zip::ZipWriter::new(std::io::Cursor::new(&mut buf));
            let opts = zip::write::SimpleFileOptions::default();
            zip.start_file("M-0083/Hardware.xml", opts).unwrap();
            zip.write_all(hardware_xml.as_bytes()).unwrap();
            zip.start_file("M-0083/M-0083_A-SYNTH.xml", opts).unwrap();
            zip.write_all(app_xml.as_bytes()).unwrap();
            zip.finish().unwrap();
        }

        let products = parse_knxprod(&buf).expect("Synthetic knxprod must parse");
        assert_eq!(products.len(), 1);
        assert_eq!(products[0].order_number, "AKS-0416.03-SYNTH");
        assert_eq!(products[0].communication_objects.len(), 1);
        assert_eq!(products[0].communication_objects[0].dpt, "1.001");
        assert_eq!(products[0].parameters.len(), 1);

        let mgr = CatalogManager::new_in_memory();
        let summaries = mgr.import_knxprod_bytes(&buf).await.expect("SQLite import must succeed");
        assert_eq!(summaries.len(), 1);
        let fetched = mgr.get_product(&summaries[0].id).await.expect("Product must exist in DB");
        assert_eq!(fetched.order_number, "AKS-0416.03-SYNTH");
    }
}

