pub mod encoding;
pub mod flashing;

pub use encoding::*;
pub use flashing::*;

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::Duration;
    use chrono::Utc;
    use tokio::sync::RwLock;
    use uuid::Uuid;
    use crate::knxnet_ip::KnxNetManager;
    use crate::model::*;
    use crate::sample_data::create_demo_project;
    use crate::simulator::Simulator;

    #[tokio::test]
    async fn test_differential_dirty_state_detection() {
        let mut proj = create_demo_project();
        let dev = &mut proj.devices[0];

        // 1. Initial state without snapshot: Must be dirty!
        assert!(ProgrammingJobManager::check_device_dirty_state(dev));

        // 2. Set snapshot identical to current state: Must be NOT dirty!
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

        assert!(!ProgrammingJobManager::check_device_dirty_state(dev));

        // 3. Change individual address: Must be dirty!
        dev.individual_address = "1.1.99".to_string();
        assert!(ProgrammingJobManager::check_device_dirty_state(dev));

        // 4. Test detailed dirty reasons
        let details = ProgrammingJobManager::get_device_dirty_details(dev);
        assert!(details.is_dirty);
        assert!(details.reasons.iter().any(|r| r.contains("Physikalische Adresse")));
        assert!(details.address_changed.is_some());
    }

    #[tokio::test]
    async fn test_programming_job_lifecycle() {
        let project = Arc::new(RwLock::new(create_demo_project()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator));
        let job_mgr = ProgrammingJobManager::new(project.clone(), knx_manager, None);

        let dev_id = {
            let proj = project.read().await;
            proj.devices[0].id
        };

        // Enqueue Partial job
        let job = job_mgr.enqueue_job(dev_id, ProgrammingJobType::Partial).await.expect("Enqueue failed");
        assert_eq!(job.status, ProgrammingJobStatus::Queued);
        assert_eq!(job.progress_percent, 0);

        // Wait for worker to finish (takes approx 3 seconds in test)
        tokio::time::sleep(Duration::from_millis(3800)).await;

        let jobs = job_mgr.get_jobs().await;
        let finished_job = jobs.iter().find(|j| j.id == job.id).expect("Job not found");
        assert_eq!(finished_job.status, ProgrammingJobStatus::Success);
        assert_eq!(finished_job.progress_percent, 100);

        // Device must now have an active last_flashed_state snapshot
        let proj = project.read().await;
        let dev = proj.devices.iter().find(|d| d.id == dev_id).unwrap();
        assert!(dev.last_flashed_state.is_some());
    }

    #[tokio::test]
    async fn test_read_device_live_state() {
        let project = Arc::new(RwLock::new(create_demo_project()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator));
        let job_mgr = ProgrammingJobManager::new(project.clone(), knx_manager, None);

        let dev_id = {
            let proj = project.read().await;
            proj.devices[0].id
        };

        let result = job_mgr.read_device_live_state(dev_id).await.expect("Read live state failed");
        assert!(result.success);
        assert!(result.reachable);
        assert_eq!(result.address, "1.1.1");
        assert!(!result.message.is_empty());
    }

    #[test]
    fn test_pack_parameter_value_mdt_shutter() {
        let mut buffer = [0u8; 16];
        // MDT AKU-B2UP.03: P-27 (Verfahrzeit Auf) = 28s at offset 4, 16-bit
        pack_parameter_value(&mut buffer, 4, 0, 16, "28", "number").unwrap();
        // MDT AKU-B2UP.03: P-28 (Verfahrzeit Ab) = 26s at offset 6, 16-bit
        pack_parameter_value(&mut buffer, 6, 0, 16, "26", "number").unwrap();

        assert_eq!(buffer[4], 0x00);
        assert_eq!(buffer[5], 0x1C); // 28 = 0x001C
        assert_eq!(buffer[6], 0x00);
        assert_eq!(buffer[7], 0x1A); // 26 = 0x001A
    }

    #[test]
    fn test_pack_parameter_value_bitfields_and_floats() {
        let mut buffer = [0u8; 8];
        // 1-bit flag at bit_offset 0 -> MSB (0x80)
        pack_parameter_value(&mut buffer, 0, 0, 1, "1", "enum").unwrap();
        assert_eq!(buffer[0], 0x80);

        // 1-bit flag at bit_offset 7 -> LSB (0x01)
        pack_parameter_value(&mut buffer, 0, 7, 1, "1", "enum").unwrap();
        assert_eq!(buffer[0], 0x81);

        // 2-bit enum at bit_offset 1 (bits 6,5) value 2 (0b10) -> shift 5 -> 0x40
        pack_parameter_value(&mut buffer, 0, 1, 2, "2", "enum").unwrap();
        assert_eq!(buffer[0], 0xC1); // 0x80 | 0x40 | 0x01

        // 16-bit Float at offset 2
        pack_parameter_value(&mut buffer, 2, 0, 16, "21.5", "Float").unwrap();
        let f_decoded = crate::knxnet_ip::decode_knx_float2([buffer[2], buffer[3]]);
        assert!((f_decoded - 21.5).abs() < 0.1);

        // Test inverse: unpack_parameter_value
        let val_bit0 = unpack_parameter_value(&buffer, 0, 0, 1, "enum").unwrap();
        assert_eq!(val_bit0, "1");

        let val_bit7 = unpack_parameter_value(&buffer, 0, 7, 1, "enum").unwrap();
        assert_eq!(val_bit7, "1");

        let val_enum = unpack_parameter_value(&buffer, 0, 1, 2, "enum").unwrap();
        assert_eq!(val_enum, "2");

        let val_float = unpack_parameter_value(&buffer, 2, 0, 16, "Float").unwrap();
        let f_unpacked: f32 = val_float.parse().unwrap();
        assert!((f_unpacked - 21.5).abs() < 0.1);
    }

    #[tokio::test]
    async fn test_compare_and_merge_device_live() {
        let project = Arc::new(RwLock::new(create_demo_project()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator));
        let job_mgr = ProgrammingJobManager::new(project.clone(), knx_manager, None);

        let dev_id = {
            let proj = project.read().await;
            proj.devices[0].id
        };

        // Modify a parameter in project so there is a diff
        {
            let mut proj = project.write().await;
            let dev = proj.devices.iter_mut().find(|d| d.id == dev_id).unwrap();
            dev.parameters[0].value = "999".to_string();
        }

        let comp = job_mgr.compare_device_live(dev_id).await.expect("Compare failed");
        assert!(comp.success);
        assert_eq!(comp.address, "1.1.1");
        assert!(comp.total_differences >= 1);

        // Merge live values back
        let req = LiveDeviceMergeRequest {
            merge_all: true,
            merge_param_ids: vec![],
            merge_ko_numbers: vec![],
        };
        let merge_summary = job_mgr.merge_device_live(dev_id, req).await.expect("Merge failed");
        assert!(merge_summary.parameters_merged >= 1);
        assert_eq!(merge_summary.devices_merged, 1);
    }

    #[test]
    fn test_patch_device_loaded_image_roundtrip() {
        // Construct a synthetic LoadedImage with Segment 4 header (13 bytes) + 16 bytes of data
        let mut raw = Vec::new();
        // Header for Segment 4: [0x04, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x03]
        raw.extend_from_slice(&[0x04, 0x00, 0x07, 0x00, 0x00, 0x00, 0x00, 0x00, 0x10, 0x00, 0x00, 0x00, 0x03]);
        // 16 bytes initial data (e.g. 24s at offset 4 and 6)
        raw.extend_from_slice(&[
            0x01, 0x00, 0x01, 0xF4,
            0x00, 0x18, // offset 4: 24s
            0x00, 0x18, // offset 6: 24s
            0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00, 0x00,
        ]);

        let img_b64 = compress_loaded_image(&raw).unwrap();

        let params = vec![
            DeviceParameter {
                id: "P-27".to_string(),
                name: "shutter_mudt_0".to_string(),
                text: "Verfahrzeit".to_string(),
                text_en: None,
                param_type: "number".to_string(),
                value: "28".to_string(),
                default_value: "45".to_string(),
                suffix: Some("s".to_string()),
                options: vec![],
                enum_options: vec![],
                page: None,
                pages: vec![],
                access: Some("ReadWrite".to_string()),
                section: None,
                depends_on: None,
                offset: Some(4),
                bit_offset: Some(0),
                size_in_bit: Some(16),
                min: Some(1.0),
                max: Some(3600.0),
                step: Some(1.0),
                is_float: Some(false),
            },
            DeviceParameter {
                id: "P-28".to_string(),
                name: "shutter_mdt_0".to_string(),
                text: "Verfahrzeit Fahrtrichtung Ab".to_string(),
                text_en: None,
                param_type: "number".to_string(),
                value: "26".to_string(),
                default_value: "45".to_string(),
                suffix: Some("s".to_string()),
                options: vec![],
                enum_options: vec![],
                page: None,
                pages: vec![],
                access: Some("ReadWrite".to_string()),
                section: None,
                depends_on: None,
                offset: Some(6),
                bit_offset: Some(0),
                size_in_bit: Some(16),
                min: Some(1.0),
                max: Some(3600.0),
                step: Some(1.0),
                is_float: Some(false),
            },
        ];

        let patched_b64 = patch_device_loaded_image(&img_b64, &params).unwrap();
        let decomp = decompress_loaded_image(&patched_b64).unwrap();

        // Header is 13 bytes, data offset 4 is byte 17, offset 6 is byte 19
        assert_eq!(decomp[13 + 4], 0x00);
        assert_eq!(decomp[13 + 5], 0x1C); // 28
        assert_eq!(decomp[13 + 6], 0x00);
        assert_eq!(decomp[13 + 7], 0x1A); // 26
    }

    #[test]
    fn test_patch_real_device_1_1_11_loaded_image() {
        let real_1_1_11_b64 = "7VJBDsIgEJxdaDHG2ENN2pOP8CP4iH7Kq6/xB37EOy4UKmhiNDFpD85mYXe7HWCAQGAAG3EFA49ziI8tgpk2VFt8gy66DdYJgzXIaiWuWWy3n67hFg8vqo6isqisCHRDL3YR2Z9BrHRVm5f6aWoYhjWTSymHyBDJZWk/hJyqjLEk8veMBqPAK+f3Jh5njrP8o3RqLjgOwA5NPeV7OQWP3ynzDOks/KB604XfdZFABiwPcz/JP+bGHQ==";

        let params = vec![
            DeviceParameter {
                id: "M-0083_A-00C6-41-59D6_P-27".to_string(),
                name: "shutter_mudt_0".to_string(),
                text: "Verfahrzeit".to_string(),
                param_type: "number".to_string(),
                value: "28".to_string(),
                default_value: "45".to_string(),
                suffix: Some("s".to_string()),
                offset: Some(4),
                bit_offset: Some(0),
                size_in_bit: Some(16),
                ..Default::default()
            },
            DeviceParameter {
                id: "M-0083_A-00C6-41-59D6_P-28".to_string(),
                name: "shutter_mdt_0".to_string(),
                text: "Verfahrzeit Fahrtrichtung Ab".to_string(),
                param_type: "number".to_string(),
                value: "26".to_string(),
                default_value: "45".to_string(),
                suffix: Some("s".to_string()),
                offset: Some(6),
                bit_offset: Some(0),
                size_in_bit: Some(16),
                ..Default::default()
            },
        ];

        let patched_b64 = patch_device_loaded_image(real_1_1_11_b64, &params).unwrap();
        let decomp = decompress_loaded_image(&patched_b64).unwrap();

        // In real 1.1.11 LoadedImage, Segment 4 data begins at 366 (0x016E)
        assert_eq!(decomp[366 + 4], 0x00);
        assert_eq!(decomp[366 + 5], 0x1C); // 28s
        assert_eq!(decomp[366 + 6], 0x00);
        assert_eq!(decomp[366 + 7], 0x1A); // 26s
    }

    #[test]
    fn test_parse_system_b_pid7_base_addr_and_differential_selection() {
        // Test PID 7 32-bit address parsing
        let resp_32bit = [0x04, 0x07, 0x10, 0x01, 0x00, 0x00, 0x16, 0xA2];
        let addr_32 = if resp_32bit.len() >= 8 {
            u16::from_be_bytes([resp_32bit[6], resp_32bit[7]])
        } else {
            0
        };
        assert_eq!(addr_32, 0x16A2);

        // Test PID 7 16-bit address parsing
        let resp_16bit = [0x04, 0x07, 0x10, 0x01, 0x16, 0x00];
        let addr_16 = if resp_16bit.len() >= 6 {
            u16::from_be_bytes([resp_16bit[4], resp_16bit[5]])
        } else {
            0
        };
        assert_eq!(addr_16, 0x1600);

        // Test differential parameter filtering
        let mut params = Vec::new();
        for i in 0..50 {
            params.push(DeviceParameter {
                id: format!("P-{}", i),
                name: format!("param_{}", i),
                value: "0".to_string(),
                offset: Some(i as u32 * 2),
                ..Default::default()
            });
        }
        let dirty_ids: std::collections::HashSet<String> = vec!["P-4".to_string()].into_iter().collect();

        // Partial mode should ONLY select P-4
        let partial_selection: Vec<&DeviceParameter> = params
            .iter()
            .filter(|p| p.offset.is_some() && dirty_ids.contains(&p.id))
            .collect();
        assert_eq!(partial_selection.len(), 1);
        assert_eq!(partial_selection[0].id, "P-4");
        assert_eq!(partial_selection[0].offset, Some(8));

        // Full mode should select all 50
        let full_selection: Vec<&DeviceParameter> = params
            .iter()
            .filter(|p| p.offset.is_some())
            .collect();
        assert_eq!(full_selection.len(), 50);
    }

    #[test]
    fn test_build_system_b_gat_and_at_bytes() {
        let kos = vec![
            CommunicationObject {
                id: Uuid::new_v4().to_string(),
                number: 31,
                name: "Mud".to_string(),
                object_text: "Kanal A".to_string(),
                object_text_en: None,
                function_text: "Auf/Ab".to_string(),
                function_text_en: None,
                dpt: "1.008".to_string(),
                object_size: "1 Bit".to_string(),
                flags: ComObjectFlags::default(),
                group_address_ids: vec![],
                group_addresses: vec!["2/0/0".to_string()],
                depends_on: None,
                dynamic_variants: vec![],
            },
            CommunicationObject {
                id: Uuid::new_v4().to_string(),
                number: 33,
                name: "Stop".to_string(),
                object_text: "Kanal A".to_string(),
                object_text_en: None,
                function_text: "Stop".to_string(),
                function_text_en: None,
                dpt: "1.017".to_string(),
                object_size: "1 Bit".to_string(),
                flags: ComObjectFlags::default(),
                group_address_ids: vec![],
                group_addresses: vec!["2/0/1".to_string()],
                depends_on: None,
                dynamic_variants: vec![],
            },
            CommunicationObject {
                id: Uuid::new_v4().to_string(),
                number: 38,
                name: "Sapbp".to_string(),
                object_text: "Kanal A".to_string(),
                object_text_en: None,
                function_text: "Position".to_string(),
                function_text_en: None,
                dpt: "5.001".to_string(),
                object_size: "1 Byte".to_string(),
                flags: ComObjectFlags::default(),
                group_address_ids: vec![],
                group_addresses: vec!["2/0/5".to_string()],
                depends_on: None,
                dynamic_variants: vec![],
            },
        ];

        let (unique_gas, gat_bytes) = build_system_b_gat_bytes(&kos);
        assert_eq!(unique_gas.len(), 3);
        assert_eq!(unique_gas, vec!["2/0/0", "2/0/1", "2/0/5"]);

        // GAT: 2 bytes count (3) + 3 * 2 bytes GA = 8 bytes
        assert_eq!(gat_bytes.len(), 8);
        assert_eq!(u16::from_be_bytes([gat_bytes[0], gat_bytes[1]]), 3);
        assert_eq!(u16::from_be_bytes([gat_bytes[2], gat_bytes[3]]), 0x1000); // 2/0/0 = 0x1000
        assert_eq!(u16::from_be_bytes([gat_bytes[4], gat_bytes[5]]), 0x1001); // 2/0/1 = 0x1001
        assert_eq!(u16::from_be_bytes([gat_bytes[6], gat_bytes[7]]), 0x1005); // 2/0/5 = 0x1005

        // AT: 2 bytes count (3) + 3 * 4 bytes (tsap, asap) = 14 bytes
        let at_bytes = build_system_b_at_bytes(&kos, &unique_gas);
        assert_eq!(at_bytes.len(), 14);
        assert_eq!(u16::from_be_bytes([at_bytes[0], at_bytes[1]]), 3);

        // First assoc: TSAP=1 (2/0/0), ASAP=31
        assert_eq!(u16::from_be_bytes([at_bytes[2], at_bytes[3]]), 1);
        assert_eq!(u16::from_be_bytes([at_bytes[4], at_bytes[5]]), 31);

        // Second assoc: TSAP=2 (2/0/1), ASAP=33
        assert_eq!(u16::from_be_bytes([at_bytes[6], at_bytes[7]]), 2);
        assert_eq!(u16::from_be_bytes([at_bytes[8], at_bytes[9]]), 33);

        // Third assoc: TSAP=3 (2/0/5), ASAP=38
        assert_eq!(u16::from_be_bytes([at_bytes[10], at_bytes[11]]), 3);
        assert_eq!(u16::from_be_bytes([at_bytes[12], at_bytes[13]]), 38);
    }

    #[test]
    fn test_find_changed_memory_ranges() {
        let old_buf = vec![0u8; 514];
        let mut new_buf = vec![0u8; 514];

        // Modify 2 bytes at offset 4
        new_buf[4] = 0x01;
        new_buf[5] = 0x1C; // 28

        // Modify 1 byte at offset 50
        new_buf[50] = 0xFF;

        let diffs = find_changed_memory_ranges(&old_buf, &new_buf, 12);
        assert_eq!(diffs.len(), 2);

        // First chunk at offset 4
        assert_eq!(diffs[0].0, 4);
        assert_eq!(diffs[0].1, vec![0x01, 0x1C]);

        // Second chunk at offset 50
        assert_eq!(diffs[1].0, 50);
        assert_eq!(diffs[1].1, vec![0xFF]);
    }

    #[test]
    fn test_shutter_parameter_synchronization_equal_times() {
        let mut params = vec![
            DeviceParameter {
                id: "M-0083_A-00C6-41-59D6_P-26".to_string(),
                name: "d_Verfahrzeit Auf/Ab_0".to_string(),
                value: "0".to_string(), // gleich
                offset: None,
                ..Default::default()
            },
            DeviceParameter {
                id: "M-0083_A-00C6-41-59D6_P-27".to_string(),
                name: "shutter_mudt_0".to_string(),
                value: "2".to_string(), // User set 2 seconds
                offset: Some(4),
                size_in_bit: Some(16),
                param_type: "number".to_string(),
                ..Default::default()
            },
            DeviceParameter {
                id: "M-0083_A-00C6-41-59D6_P-28".to_string(),
                name: "shutter_mdt_0".to_string(),
                value: "26".to_string(), // Stale value 26s
                offset: Some(6),
                size_in_bit: Some(16),
                param_type: "number".to_string(),
                ..Default::default()
            },
        ];

        let updated = synchronize_dependent_parameters(&mut params);
        assert_eq!(updated, 1);
        assert_eq!(params[2].value, "2"); // mdt synchronized to mudt!

        // Verify packing into buffer
        let mut buffer = vec![0u8; 514];
        for p in &params {
            if let Some(off) = p.offset {
                pack_parameter_value(&mut buffer, off as usize, 0, 16, &p.value, &p.param_type).unwrap();
            }
        }

        // Both offset 4 and offset 6 must have value 2 (0x0002)
        assert_eq!(u16::from_be_bytes([buffer[4], buffer[5]]), 2);
        assert_eq!(u16::from_be_bytes([buffer[6], buffer[7]]), 2);
    }

    #[test]
    fn test_universal_cross_byte_bitfield_packing() {
        let mut buffer = vec![0u8; 32];
        // 6-bit value spanning across byte 10 and byte 11:
        // Byte 10, bit_offset 5, size 6. Value = 0b101011 (43 in dec).
        pack_parameter_value(&mut buffer, 10, 5, 6, "43", "number").unwrap();

        // Byte 10 bits 2..0 should be 1, 0, 1 -> 0x05
        assert_eq!(buffer[10], 0b00000101);
        // Byte 11 bits 7..5 should be 0, 1, 1 -> 0b01100000 = 0x60
        assert_eq!(buffer[11], 0b01100000);
    }

    #[test]
    fn test_generic_parameter_assign_rules() {
        use crate::model::{ParameterAssignRule, ParameterCondition};

        let mut params = vec![
            DeviceParameter {
                id: "P-MODE".to_string(),
                value: "0".to_string(),
                ..Default::default()
            },
            DeviceParameter {
                id: "P-SRC".to_string(),
                value: "42".to_string(),
                ..Default::default()
            },
            DeviceParameter {
                id: "P-TGT".to_string(),
                value: "10".to_string(),
                ..Default::default()
            },
            DeviceParameter {
                id: "P-TRANS".to_string(),
                value: "0".to_string(),
                ..Default::default()
            },
        ];

        let rules = vec![
            // If P-MODE == "0", copy P-SRC to P-TGT
            ParameterAssignRule {
                target_param_id: "P-TGT".to_string(),
                source_param_id: Some("P-SRC".to_string()),
                value: None,
                conditions: vec![
                    ParameterCondition {
                        param_id: "P-MODE".to_string(),
                        when_values: vec!["0".to_string()],
                    },
                ],
            },
            // If P-TGT == "42", set P-TRANS = "99" (Transitive check)
            ParameterAssignRule {
                target_param_id: "P-TRANS".to_string(),
                source_param_id: None,
                value: Some("99".to_string()),
                conditions: vec![
                    ParameterCondition {
                        param_id: "P-TGT".to_string(),
                        when_values: vec!["42".to_string()],
                    },
                ],
            },
        ];

        let updated = evaluate_assign_rules(&mut params, &rules);
        assert_eq!(updated, 2);
        assert_eq!(params.iter().find(|p| p.id == "P-TGT").unwrap().value, "42");
        assert_eq!(params.iter().find(|p| p.id == "P-TRANS").unwrap().value, "99");
    }

    #[tokio::test]
    async fn test_verify_job_lifecycle() {
        let project = Arc::new(RwLock::new(create_demo_project()));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator));
        let job_mgr = ProgrammingJobManager::new(project.clone(), knx_manager, None);

        let dev_id = {
            let proj = project.read().await;
            proj.devices[0].id
        };

        // Enqueue non-destructive Verify job
        let job = job_mgr.enqueue_job(dev_id, ProgrammingJobType::Verify).await.expect("Enqueue failed");
        assert_eq!(job.status, ProgrammingJobStatus::Queued);

        // Wait for worker to finish (simulation takes ~300ms)
        tokio::time::sleep(Duration::from_millis(1500)).await;

        let jobs = job_mgr.get_jobs().await;
        let finished_job = jobs.iter().find(|j| j.id == job.id).expect("Job not found");
        assert_eq!(finished_job.status, ProgrammingJobStatus::Success);
        assert_eq!(finished_job.progress_percent, 100);

        // Verification report must be present
        assert!(finished_job.verification_report.is_some());
        let report = finished_job.verification_report.as_ref().unwrap();
        assert_eq!(report.device_id, dev_id);
        assert!(report.safe_to_flash);
        assert!(!report.summary_message.is_empty());
    }

    #[test]
    fn test_system_b_load_state_machine_payloads() {
        // KNX System B Specification Property 5 (Load State Control)
        // 0x04 = Unload
        let unload_payload = [0x04, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(unload_payload[0], 0x04);

        // 0x01 = Start Loading
        let start_payload = [0x01, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(start_payload[0], 0x01);

        // 0x03 = Set Length with sub-command (e.g. 514 bytes for parameters)
        let seg_len: u16 = 514;
        let sub_cmd: u8 = 0x0B;
        let len_payload = [0x03, sub_cmd, 0, 0, (seg_len >> 8) as u8, (seg_len & 0xFF) as u8, 0, 0, 0];
        assert_eq!(len_payload[0], 0x03);
        assert_eq!(len_payload[1], 0x0B);
        assert_eq!(u16::from_be_bytes([len_payload[4], len_payload[5]]), 514);

        // 0x02 = End / Commit
        let commit_payload = [0x02, 0, 0, 0, 0, 0, 0, 0, 0];
        assert_eq!(commit_payload[0], 0x02);
    }

    #[test]
    fn test_system_b_sequence_number_rollover() {
        // NDT sequence numbers in KNX cEMI connected frames are 4-bit (0..=15)
        let mut seq: u8 = 0;
        for i in 0..32 {
            assert_eq!(seq, (i % 16) as u8);
            seq = (seq + 1) % 16;
        }
    }

    #[test]
    fn test_patch_loaded_image_with_slice_roundtrip_and_missing_segment() {
        use base64::prelude::*;
        use flate2::{write::DeflateEncoder, Compression};
        use std::io::Write;

        // Build a synthetic LoadedImage containing Segment 4 ([0x04, 0x00, ..., len=4 LE, 0x03])
        let mut raw = vec![0xAAu8; 4]; // prefix bytes before Segment 4
        let mut seg4_hdr = [0u8; 13];
        seg4_hdr[0] = 0x04;
        seg4_hdr[1] = 0x00;
        seg4_hdr[8..12].copy_from_slice(&4u32.to_le_bytes());
        seg4_hdr[12] = 0x03;
        raw.extend_from_slice(&seg4_hdr);
        raw.extend_from_slice(&[0x11, 0x22, 0x33, 0x44]);

        let mut enc = DeflateEncoder::new(Vec::new(), Compression::default());
        enc.write_all(&raw).unwrap();
        let compressed = enc.finish().unwrap();
        let b64 = BASE64_STANDARD.encode(&compressed);

        let patched = patch_loaded_image_with_slice(&b64, &[0xDE, 0xAD, 0xBE, 0xEF]).unwrap();
        let (start, len, slice) = extract_loaded_image_param_slice(&patched).unwrap();
        assert_eq!(start, 4 + 13);
        assert_eq!(len, 4);
        assert_eq!(slice, vec![0xDE, 0xAD, 0xBE, 0xEF]);

        // Image without Segment 4 must return Err rather than corrupting offset 0
        let mut enc2 = DeflateEncoder::new(Vec::new(), Compression::default());
        enc2.write_all(&[0x01, 0x02, 0x03, 0x04]).unwrap();
        let b64_no_seg4 = BASE64_STANDARD.encode(enc2.finish().unwrap());
        assert!(patch_loaded_image_with_slice(&b64_no_seg4, &[0xFF]).is_err());
    }

    #[test]
    fn test_clamp_verify_read_len_no_u8_wraparound() {
        assert_eq!(clamp_verify_read_len(0), 1);
        assert_eq!(clamp_verify_read_len(1), 1);
        assert_eq!(clamp_verify_read_len(16), 16);
        assert_eq!(clamp_verify_read_len(64), 64);
        assert_eq!(clamp_verify_read_len(255), 64);
        // Previously `(256usize as u8).clamp(1, 64)` wrapped to 0 and clamped to 1!
        assert_eq!(clamp_verify_read_len(256), 64);
        assert_eq!(clamp_verify_read_len(257), 64);
        assert_eq!(clamp_verify_read_len(1024), 64);
    }

    #[test]
    fn test_parse_management_reply_honors_data_len() {
        // cEMI L_Data.ind: add_info_len=0 -> base=2, data_len at idx 8, payload starts at idx 11
        let mut frame = vec![
            0x29, 0x00, // msg_code, add_info_len
            0xB2, 0x60, // ctrl1, ctrl2
            0x11, 0x01, // src IA
            0x11, 0xFC, // dest IA
            0x03,       // data_len = 3 (1 byte APCI_lo + 2 bytes payload)
            0x43, 0x40, // TPCI + APCI_lo (0x0340)
            0x07, 0xB0, // 2 payload bytes
            0xDE, 0xAD, 0xBE, 0xEF, // trailing garbage bytes beyond data_len
        ];
        assert_eq!(parse_management_reply(&frame), Some(vec![0x07, 0xB0]));

        // Truncated buffer shorter than declared data_len clamps safely without panic
        frame[8] = 20;
        assert_eq!(
            parse_management_reply(&frame),
            Some(vec![0x07, 0xB0, 0xDE, 0xAD, 0xBE, 0xEF])
        );

        // data_len == 0 has no APCI_lo or payload -> None
        frame[8] = 0;
        assert_eq!(parse_management_reply(&frame), None);

        // data_len == 1 -> empty payload
        frame[8] = 1;
        assert_eq!(parse_management_reply(&frame), Some(vec![]));

        // Additional info bytes (add_info_len = 2 -> base = 4)
        let with_add_info = vec![
            0x29, 0x02, 0xAA, 0xBB, // msg_code, add_info_len=2, 2 bytes add_info
            0xB2, 0x60, 0x11, 0x01, 0x11, 0xFC,
            0x02,       // data_len = 2 (APCI_lo + 1 byte payload)
            0x43, 0xD2, // TPCI + APCI_lo
            0x05,       // 1 byte payload
            0xFF, 0xEE, // trailing garbage
        ];
        assert_eq!(parse_management_reply(&with_add_info), Some(vec![0x05]));
    }

    #[test]
    fn test_resolve_filter_table_bitmap_fails_on_missing_topology_or_line() {
        let mut proj = create_demo_project();
        proj.topology = None;
        let dev_id = proj.devices[0].id;
        let dev_addr = proj.devices[0].individual_address.clone();

        // Missing topology must return Err (no 0xFF fallback)
        assert!(resolve_filter_table_bitmap(&proj, dev_id, &dev_addr).is_err());

        // Topology with unrelated line must return Err
        let area_id = Uuid::new_v4();
        let line_id = Uuid::new_v4();
        proj.topology = Some(ProjectTopology {
            areas: vec![TopologyArea {
                id: area_id,
                area_number: 2,
                address: "2".to_string(),
                name: "OG".to_string(),
                medium: KnxMediumType::Tp,
                lines: vec![TopologyLine {
                    id: line_id,
                    area_id,
                    line_number: 1,
                    address: "2.1".to_string(),
                    name: "Linie 2.1".to_string(),
                    medium: KnxMediumType::Tp,
                    coupler_device_id: None,
                    coupler_filter_mode: LineCouplerFilterMode::Filter,
                    manual_forward_gas: vec![],
                    description: String::new(),
                }],
            }],
        });
        assert!(resolve_filter_table_bitmap(&proj, dev_id, "1.1.0").is_err());

        // Matching coupler must resolve to 8192-byte calculated bitmap (not all 0xFF)
        let bytes = resolve_filter_table_bitmap(&proj, Uuid::new_v4(), "2.1.0").unwrap();
        assert_eq!(bytes.len(), 8192);
        assert!(bytes.iter().any(|&b| b != 0xFF));
    }

    #[tokio::test]
    async fn test_filter_table_job_fails_cleanly_when_line_missing() {
        let mut proj = create_demo_project();
        proj.topology = None;
        let dev_id = proj.devices[0].id;

        let project = Arc::new(RwLock::new(proj));
        let simulator = Arc::new(Simulator::new(project.clone()));
        let knx_manager = Arc::new(KnxNetManager::new(simulator));
        let job_mgr = ProgrammingJobManager::new(project, knx_manager, None);

        let job = job_mgr
            .enqueue_job(dev_id, ProgrammingJobType::FilterTable)
            .await
            .expect("Enqueue failed");

        tokio::time::sleep(Duration::from_millis(600)).await;

        let jobs = job_mgr.get_jobs().await;
        let finished = jobs.iter().find(|j| j.id == job.id).expect("Job not found");
        assert_eq!(finished.status, ProgrammingJobStatus::Failed);
        assert!(finished.current_step.contains("Fehlgeschlagen"));
    }
}


