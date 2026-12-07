use std::collections::{HashMap, VecDeque};
use std::time::Instant;
use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;
use crate::model::KnxTelegram;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum RecorderState {
    Idle,
    Recording,
    Paused,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct BusStatistics {
    pub total_telegrams: usize,
    pub telegrams_per_sec: f32,
    pub bus_load_percent: f32,
    pub write_count: usize,
    pub read_count: usize,
    pub response_count: usize,
    pub priority_system: usize,
    pub priority_alarm: usize,
    pub priority_normal: usize,
    pub priority_low: usize,
    pub top_senders: Vec<(String, usize)>,
    pub top_destinations: Vec<(String, usize)>,
}

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct TelegramFilter {
    pub source: Option<String>,
    pub destination: Option<String>,
    pub telegram_type: Option<String>,
    pub dpt: Option<String>,
    pub search_text: Option<String>,
}

impl TelegramFilter {
    pub fn matches(&self, tlg: &KnxTelegram) -> bool {
        if let Some(ref s) = self.source {
            let s_lower = s.to_lowercase();
            if s_lower.ends_with('*') {
                let prefix = &s_lower[..s_lower.len() - 1];
                if !tlg.source.to_lowercase().starts_with(prefix) {
                    return false;
                }
            } else if !tlg.source.eq_ignore_ascii_case(s) {
                return false;
            }
        }

        if let Some(ref d) = self.destination {
            let d_lower = d.to_lowercase();
            if d_lower.ends_with('*') {
                let prefix = &d_lower[..d_lower.len() - 1];
                if !tlg.destination.to_lowercase().starts_with(prefix) {
                    return false;
                }
            } else if !tlg.destination.eq_ignore_ascii_case(d) {
                return false;
            }
        }

        if let Some(ref tt) = self.telegram_type {
            if !tlg.telegram_type.eq_ignore_ascii_case(tt) {
                return false;
            }
        }

        if let Some(ref dpt) = self.dpt {
            if !tlg.dpt.to_lowercase().contains(&dpt.to_lowercase()) {
                return false;
            }
        }

        if let Some(ref st) = self.search_text {
            let st_lower = st.to_lowercase();
            let matches_any = tlg.source.to_lowercase().contains(&st_lower)
                || tlg.destination.to_lowercase().contains(&st_lower)
                || tlg.value_formatted.to_lowercase().contains(&st_lower)
                || tlg.telegram_type.to_lowercase().contains(&st_lower);
            if !matches_any {
                return false;
            }
        }

        true
    }
}

struct PreparedFilter<'a> {
    source_prefix_lower: Option<String>,
    source_exact: Option<&'a str>,
    dest_prefix_lower: Option<String>,
    dest_exact: Option<&'a str>,
    telegram_type: Option<&'a str>,
    dpt_lower: Option<String>,
    search_lower: Option<String>,
}

impl<'a> PreparedFilter<'a> {
    fn new(f: &'a TelegramFilter) -> Self {
        let (source_prefix_lower, source_exact) = match f.source.as_deref() {
            Some(s) if s.ends_with('*') => (Some(s[..s.len() - 1].to_lowercase()), None),
            Some(s) => (None, Some(s)),
            None => (None, None),
        };
        let (dest_prefix_lower, dest_exact) = match f.destination.as_deref() {
            Some(d) if d.ends_with('*') => (Some(d[..d.len() - 1].to_lowercase()), None),
            Some(d) => (None, Some(d)),
            None => (None, None),
        };
        Self {
            source_prefix_lower,
            source_exact,
            dest_prefix_lower,
            dest_exact,
            telegram_type: f.telegram_type.as_deref(),
            dpt_lower: f.dpt.as_deref().map(str::to_lowercase),
            search_lower: f.search_text.as_deref().map(str::to_lowercase),
        }
    }

    fn matches(&self, tlg: &KnxTelegram) -> bool {
        if let Some(ref prefix) = self.source_prefix_lower {
            if !tlg.source.to_lowercase().starts_with(prefix) {
                return false;
            }
        } else if let Some(exact) = self.source_exact {
            if !tlg.source.eq_ignore_ascii_case(exact) {
                return false;
            }
        }

        if let Some(ref prefix) = self.dest_prefix_lower {
            if !tlg.destination.to_lowercase().starts_with(prefix) {
                return false;
            }
        } else if let Some(exact) = self.dest_exact {
            if !tlg.destination.eq_ignore_ascii_case(exact) {
                return false;
            }
        }

        if let Some(tt) = self.telegram_type {
            if !tlg.telegram_type.eq_ignore_ascii_case(tt) {
                return false;
            }
        }

        if let Some(ref dpt) = self.dpt_lower {
            if !tlg.dpt.to_lowercase().contains(dpt) {
                return false;
            }
        }

        if let Some(ref st) = self.search_lower {
            let matches_any = tlg.source.to_lowercase().contains(st)
                || tlg.destination.to_lowercase().contains(st)
                || tlg.value_formatted.to_lowercase().contains(st)
                || tlg.telegram_type.to_lowercase().contains(st);
            if !matches_any {
                return false;
            }
        }

        true
    }
}

fn escape_xml(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for c in s.chars() {
        match c {
            '&' => out.push_str("&amp;"),
            '<' => out.push_str("&lt;"),
            '>' => out.push_str("&gt;"),
            '"' => out.push_str("&quot;"),
            '\'' => out.push_str("&apos;"),
            _ => out.push(c),
        }
    }
    out
}

fn classify_telegram_type(telegram_type: &str) -> Option<&'static str> {
    let trimmed = telegram_type.trim().as_bytes();
    if trimmed.get(..5).is_some_and(|b| b.eq_ignore_ascii_case(b"write")) {
        Some("Write")
    } else if trimmed.get(..4).is_some_and(|b| b.eq_ignore_ascii_case(b"read")) {
        Some("Read")
    } else if trimmed.get(..8).is_some_and(|b| b.eq_ignore_ascii_case(b"response")) {
        Some("Response")
    } else {
        None
    }
}

fn sanitize_csv_field(field: &str) -> String {
    let neutralized: std::borrow::Cow<'_, str> = if field.starts_with(['=', '+', '-', '@', '\t', '\r']) {
        std::borrow::Cow::Owned(format!("'{}", field))
    } else {
        std::borrow::Cow::Borrowed(field)
    };

    if neutralized.contains([';', '"', '\n', '\r']) {
        let escaped = neutralized.replace('"', "\"\"");
        format!("\"{}\"", escaped)
    } else {
        neutralized.into_owned()
    }
}

/// TpFrameLoadCalculator
/// Reference: KNX System Specification Volume 3/2/1.
/// Standard KNX TP1 frame:
/// - Control field (1 octet)
/// - Source address (2 octets)
/// - Destination address (2 octets)
/// - Address type / Routing / Length (1 octet)
/// - TPCI / APCI / Data (N octets, min 2)
/// - Checksum (1 octet)
///
///   Minimum frame length: ~9 octets.
///   TP transmission: 1 start bit, 8 data bits, 1 even parity, 1 stop bit = 11 bits/octet.
///   Minimum sync pause between frames: 50 bit times.
///   Baud rate: 9600 bps.
pub struct TpFrameLoadCalculator {
    recent_frame_bits: VecDeque<(Instant, u32)>,
    window_duration_secs: f32,
}

impl TpFrameLoadCalculator {
    pub fn new(window_duration_secs: f32) -> Self {
        Self {
            recent_frame_bits: VecDeque::new(),
            window_duration_secs: window_duration_secs.max(1.0),
        }
    }

    pub fn record_frame(&mut self, payload_len: usize) {
        let total_octets = (7 + payload_len.max(2) + 1) as u32; // Header + Payload + FCS
        let bits = total_octets * 11 + 50; // TP framing + sync pause
        let now = Instant::now();
        self.recent_frame_bits.push_back((now, bits));
        self.prune(now);
    }

    fn prune(&mut self, now: Instant) {
        let Some(cutoff) = now.checked_sub(std::time::Duration::from_secs_f32(self.window_duration_secs)) else {
            return;
        };
        while let Some(&(time, _)) = self.recent_frame_bits.front() {
            if time < cutoff {
                self.recent_frame_bits.pop_front();
            } else {
                break;
            }
        }
    }

    pub fn calculate_load_percent(&mut self) -> f32 {
        let now = Instant::now();
        self.prune(now);
        let sum_bits: u32 = self.recent_frame_bits.iter().map(|(_, b)| *b).sum();
        let max_capacity_bits = 9600.0 * self.window_duration_secs;
        ((sum_bits as f32) / max_capacity_bits * 100.0).clamp(0.0, 100.0)
    }

    pub fn telegrams_per_sec(&mut self) -> f32 {
        let now = Instant::now();
        self.prune(now);
        (self.recent_frame_bits.len() as f32) / self.window_duration_secs
    }
}

pub struct TelegramRecorder {
    state: RecorderState,
    max_capacity: usize,
    buffer: VecDeque<KnxTelegram>,
    load_calculator: TpFrameLoadCalculator,
    start_time: Option<Instant>,
    // Statistics accumulators
    total_recorded: usize,
    write_count: usize,
    read_count: usize,
    response_count: usize,
    priority_system: usize,
    priority_alarm: usize,
    priority_normal: usize,
    priority_low: usize,
    sender_counts: HashMap<String, usize>,
    dest_counts: HashMap<String, usize>,
}

impl TelegramRecorder {
    pub fn new(max_capacity: usize) -> Self {
        Self {
            state: RecorderState::Recording,
            max_capacity: max_capacity.clamp(100, 100_000),
            buffer: VecDeque::with_capacity(1000),
            load_calculator: TpFrameLoadCalculator::new(2.0),
            start_time: Some(Instant::now()),
            total_recorded: 0,
            write_count: 0,
            read_count: 0,
            response_count: 0,
            priority_system: 0,
            priority_alarm: 0,
            priority_normal: 0,
            priority_low: 0,
            sender_counts: HashMap::new(),
            dest_counts: HashMap::new(),
        }
    }

    pub fn state(&self) -> RecorderState {
        self.state
    }

    pub fn start(&mut self) {
        self.state = RecorderState::Recording;
        if self.start_time.is_none() {
            self.start_time = Some(Instant::now());
        }
    }

    pub fn pause(&mut self) {
        if self.state == RecorderState::Recording {
            self.state = RecorderState::Paused;
        }
    }

    pub fn resume(&mut self) {
        if self.state == RecorderState::Paused {
            self.state = RecorderState::Recording;
        }
    }

    pub fn stop(&mut self) {
        self.state = RecorderState::Idle;
    }

    pub fn clear(&mut self) {
        self.buffer.clear();
        self.total_recorded = 0;
        self.write_count = 0;
        self.read_count = 0;
        self.response_count = 0;
        self.priority_system = 0;
        self.priority_alarm = 0;
        self.priority_normal = 0;
        self.priority_low = 0;
        self.sender_counts.clear();
        self.dest_counts.clear();
    }

    pub fn record(&mut self, telegram: KnxTelegram) {
        // Track load even when paused to reflect live TP physical bus
        self.load_calculator.record_frame(telegram.value_raw.len());

        if self.state != RecorderState::Recording {
            return;
        }

        self.total_recorded += 1;
        match classify_telegram_type(&telegram.telegram_type) {
            Some("Write") => self.write_count += 1,
            Some("Read") => self.read_count += 1,
            Some("Response") => self.response_count += 1,
            _ => {}
        }

        if let Some(ref prio) = telegram.priority {
            if prio.eq_ignore_ascii_case("system") {
                self.priority_system += 1;
            } else if prio.eq_ignore_ascii_case("alarm") || prio.eq_ignore_ascii_case("urgent") {
                self.priority_alarm += 1;
            } else if prio.eq_ignore_ascii_case("low") {
                self.priority_low += 1;
            } else {
                self.priority_normal += 1;
            }
        } else {
            self.priority_normal += 1;
        }

        if let Some(c) = self.sender_counts.get_mut(&telegram.source) {
            *c += 1;
        } else {
            self.sender_counts.insert(telegram.source.clone(), 1);
        }
        if let Some(c) = self.dest_counts.get_mut(&telegram.destination) {
            *c += 1;
        } else {
            self.dest_counts.insert(telegram.destination.clone(), 1);
        }

        if self.buffer.len() >= self.max_capacity {
            self.buffer.pop_front();
        }
        self.buffer.push_back(telegram);
    }

    pub fn get_telegrams(&self, filter: Option<&TelegramFilter>, limit: usize) -> Vec<KnxTelegram> {
        let max_items = if limit == 0 { 500 } else { limit.min(10_000) };
        if let Some(f) = filter {
            let prepared = PreparedFilter::new(f);
            self.buffer
                .iter()
                .rev()
                .filter(|t| prepared.matches(t))
                .take(max_items)
                .cloned()
                .collect()
        } else {
            self.buffer
                .iter()
                .rev()
                .take(max_items)
                .cloned()
                .collect()
        }
    }

    pub fn get_statistics(&mut self) -> BusStatistics {
        let bus_load = self.load_calculator.calculate_load_percent();
        let tlg_sec = self.load_calculator.telegrams_per_sec();

        // Top 5 senders (sort references before cloning only top 5)
        let mut sender_refs: Vec<(&String, usize)> = self.sender_counts.iter().map(|(k, &v)| (k, v)).collect();
        sender_refs.sort_by_key(|b| std::cmp::Reverse(b.1));
        sender_refs.truncate(5);
        let senders: Vec<(String, usize)> = sender_refs.into_iter().map(|(k, v)| (k.clone(), v)).collect();

        // Top 5 destinations
        let mut dest_refs: Vec<(&String, usize)> = self.dest_counts.iter().map(|(k, &v)| (k, v)).collect();
        dest_refs.sort_by_key(|b| std::cmp::Reverse(b.1));
        dest_refs.truncate(5);
        let dests: Vec<(String, usize)> = dest_refs.into_iter().map(|(k, v)| (k.clone(), v)).collect();

        BusStatistics {
            total_telegrams: self.total_recorded,
            telegrams_per_sec: (tlg_sec * 10.0).round() / 10.0,
            bus_load_percent: (bus_load * 10.0).round() / 10.0,
            write_count: self.write_count,
            read_count: self.read_count,
            response_count: self.response_count,
            priority_system: self.priority_system,
            priority_alarm: self.priority_alarm,
            priority_normal: self.priority_normal,
            priority_low: self.priority_low,
            top_senders: senders,
            top_destinations: dests,
        }
    }

    /// Export recording in ETS Group Monitor CSV format
    pub fn export_csv(&self) -> String {
        let mut out = String::new();
        out.push_str("#;Zeit;Dienst;Flags;Prio;Quelladresse;Quellname;Zieladresse;Zielname;Rout;Typ;DPT;Nutzdaten\n");

        for (idx, tlg) in self.buffer.iter().enumerate() {
            let prio = tlg.priority.as_deref().unwrap_or("Niedrig");
            let raw_hex = tlg.value_raw.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join(" ");
            let service = match classify_telegram_type(&tlg.telegram_type) {
                Some("Write") => "GroupValue_Write",
                Some("Read") => "GroupValue_Read",
                Some("Response") => "GroupValue_Response",
                _ => tlg.telegram_type.as_str(),
            };
            let payload_cell = if tlg.value_formatted.is_empty() {
                raw_hex
            } else {
                format!("{} (${})", tlg.value_formatted, raw_hex)
            };
            let line = format!(
                "{};{};{};{};{};{};{};{};{};{};{};{};{}\n",
                idx + 1,
                sanitize_csv_field(&tlg.timestamp),
                sanitize_csv_field(service),
                "", // Flags
                sanitize_csv_field(prio),
                sanitize_csv_field(&tlg.source),
                "", // Quellname
                sanitize_csv_field(&tlg.destination),
                "", // Zielname
                "6", // Routing counter default
                "L_Data.ind",
                sanitize_csv_field(&tlg.dpt),
                sanitize_csv_field(&payload_cell)
            );
            out.push_str(&line);
        }

        out
    }

    /// Export recording in standard ETS XML format (`<KNXMonitor>`)
    pub fn export_xml(&self) -> String {
        let mut out = String::new();
        out.push_str("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n");
        out.push_str("<KNXMonitor xmlns=\"http://knx.org/xml/telegrams/01\" Timestamp=\"");
        out.push_str(&Utc::now().to_rfc3339());
        out.push_str("\">\n");

        for (idx, tlg) in self.buffer.iter().enumerate() {
            let raw_hex = tlg.value_raw.iter().map(|b| format!("{:02X}", b)).collect::<Vec<_>>().join("");
            out.push_str(&format!(
                "  <Telegram SequenceNumber=\"{}\" Timestamp=\"{}\" Service=\"{}\" SourceAddress=\"{}\" DestinationAddress=\"{}\" DPT=\"{}\" RawData=\"{}\">\n    <Value>{}</Value>\n  </Telegram>\n",
                idx + 1,
                escape_xml(&tlg.timestamp),
                escape_xml(&tlg.telegram_type),
                escape_xml(&tlg.source),
                escape_xml(&tlg.destination),
                escape_xml(&tlg.dpt),
                raw_hex,
                escape_xml(&tlg.value_formatted)
            ));
        }

        out.push_str("</KNXMonitor>\n");
        out
    }

    /// Import telegrams from standard ETS Group Monitor CSV log
    pub fn import_csv(csv_content: &str) -> Result<Vec<KnxTelegram>, String> {
        let mut telegrams = Vec::new();
        let lines = csv_content.lines();

        for line in lines {
            let trimmed = line.trim();
            if trimmed.is_empty() || trimmed.starts_with('#') || trimmed.starts_with("Nr") {
                continue;
            }

            let parts: Vec<&str> = trimmed.split(';').collect();
            if parts.len() >= 8 {
                let timestamp = parts[1].trim().to_string();
                let svc_raw = parts[2].trim();
                let telegram_type = if svc_raw.contains("Write") {
                    "Write".to_string()
                } else if svc_raw.contains("Read") {
                    "Read".to_string()
                } else if svc_raw.contains("Response") {
                    "Response".to_string()
                } else {
                    "Write".to_string()
                };

                let prio = if parts.len() > 4 && !parts[4].trim().is_empty() {
                    Some(parts[4].trim().to_string())
                } else {
                    None
                };

                let source = parts[5].trim().to_string();
                let destination = parts[7].trim().to_string();
                let dpt = if parts.len() > 11 && !parts[11].trim().is_empty() {
                    parts[11].trim().to_string()
                } else {
                    "1.001".to_string()
                };

                let value_formatted = if parts.len() > 12 {
                    parts[12].trim().to_string()
                } else {
                    "".to_string()
                };

                telegrams.push(KnxTelegram {
                    id: Uuid::new_v4(),
                    timestamp,
                    source,
                    destination,
                    dpt,
                    value_raw: vec![],
                    value_formatted,
                    telegram_type,
                    priority: prio,
                    is_repeat: None,
                });
            }
        }

        if telegrams.is_empty() {
            return Err("Keine gültigen ETS-Telegrammzeilen in der CSV-Datei gefunden.".to_string());
        }

        Ok(telegrams)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_telegram_recorder_lifecycle_and_load_calc() {
        let mut recorder = TelegramRecorder::new(100);
        assert_eq!(recorder.state(), RecorderState::Recording);

        recorder.stop();
        assert_eq!(recorder.state(), RecorderState::Idle);

        recorder.start();
        assert_eq!(recorder.state(), RecorderState::Recording);

        let tlg1 = KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: Utc::now().to_rfc3339(),
            source: "1.1.1".to_string(),
            destination: "2/0/0".to_string(),
            dpt: "1.001".to_string(),
            value_raw: vec![1],
            value_formatted: "1 (Ein)".to_string(),
            telegram_type: "Write".to_string(),
            priority: Some("Normal".to_string()),
            is_repeat: None,
        };

        let tlg2 = KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: Utc::now().to_rfc3339(),
            source: "1.1.2".to_string(),
            destination: "2/0/0".to_string(),
            dpt: "1.001".to_string(),
            value_raw: vec![0],
            value_formatted: "0 (Aus)".to_string(),
            telegram_type: "Write".to_string(),
            priority: Some("Low".to_string()),
            is_repeat: None,
        };

        recorder.record(tlg1);
        recorder.record(tlg2);

        let stats = recorder.get_statistics();
        assert_eq!(stats.total_telegrams, 2);
        assert_eq!(stats.write_count, 2);
        assert_eq!(stats.top_destinations[0].0, "2/0/0");
        assert_eq!(stats.top_destinations[0].1, 2);

        let csv = recorder.export_csv();
        assert!(csv.contains("GroupValue_Write"));
        assert!(csv.contains("2/0/0"));

        let xml = recorder.export_xml();
        assert!(xml.contains("<KNXMonitor"));
        assert!(xml.contains("SourceAddress=\"1.1.1\""));

        let imported = TelegramRecorder::import_csv(&csv).expect("CSV Import should succeed");
        assert_eq!(imported.len(), 2);
        assert_eq!(imported[0].destination, "2/0/0");

        recorder.pause();
        assert_eq!(recorder.state(), RecorderState::Paused);
    }

    #[test]
    fn test_telegram_filter_wildcard_matching() {
        let filter = TelegramFilter {
            source: Some("1.1.*".to_string()),
            destination: Some("2/0/*".to_string()),
            telegram_type: Some("Write".to_string()),
            dpt: None,
            search_text: None,
        };

        let matching_tlg = KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: Utc::now().to_rfc3339(),
            source: "1.1.15".to_string(),
            destination: "2/0/5".to_string(),
            dpt: "1.001".to_string(),
            value_raw: vec![1],
            value_formatted: "1".to_string(),
            telegram_type: "Write".to_string(),
            priority: None,
            is_repeat: None,
        };

        let non_matching_tlg = KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: Utc::now().to_rfc3339(),
            source: "1.2.1".to_string(),
            destination: "2/0/5".to_string(),
            dpt: "1.001".to_string(),
            value_raw: vec![1],
            value_formatted: "1".to_string(),
            telegram_type: "Write".to_string(),
            priority: None,
            is_repeat: None,
        };

        assert!(filter.matches(&matching_tlg));
        assert!(!filter.matches(&non_matching_tlg));
    }

    #[test]
    fn test_recorder_live_counters_and_csv_export_classification() {
        let mut recorder = TelegramRecorder::new(100);
        let mk = |tt: &str| KnxTelegram {
            id: Uuid::new_v4(),
            timestamp: "12:00:00.000".to_string(),
            source: "1.1.1".to_string(),
            destination: "1/1/1".to_string(),
            dpt: "1.001".to_string(),
            value_raw: vec![1],
            value_formatted: "EIN (1)".to_string(),
            telegram_type: tt.to_string(),
            priority: Some("Normal".to_string()),
            is_repeat: Some(false),
        };

        recorder.record(mk("Write (LIVE)"));
        recorder.record(mk("Read (LIVE)"));
        recorder.record(mk("Response (LIVE)"));
        recorder.record(mk("Write (Engine)"));
        recorder.record(mk("Mgmt"));

        let stats = recorder.get_statistics();
        assert_eq!(stats.total_telegrams, 5);
        assert_eq!(stats.write_count, 2);
        assert_eq!(stats.read_count, 1);
        assert_eq!(stats.response_count, 1);

        let csv = recorder.export_csv();
        assert!(csv.contains(";GroupValue_Write;"));
        assert!(csv.contains(";GroupValue_Read;"));
        assert!(csv.contains(";GroupValue_Response;"));
    }

    #[test]
    fn test_export_csv_sanitizes_formula_injection_and_delimiters() {
        let mut recorder = TelegramRecorder::new(100);
        let formulas = [
            "=cmd|'/C calc'!A0",
            "+SUM(A1:A2)",
            "-1+1",
            "@SUM(1,1)",
            "\t=1+1",
            "\r=1+1",
            "val;with;semicolons",
            "val\"with\"quotes\nandnewline",
        ];

        for payload in formulas {
            recorder.record(KnxTelegram {
                id: Uuid::new_v4(),
                timestamp: "12:00:00.000".to_string(),
                source: "1.1.1".to_string(),
                destination: "1/1/1".to_string(),
                dpt: "16.001".to_string(),
                value_raw: vec![0x41],
                value_formatted: payload.to_string(),
                telegram_type: "Write".to_string(),
                priority: None,
                is_repeat: None,
            });
        }

        let csv = recorder.export_csv();
        assert!(csv.contains(";'=cmd|'/C calc'!A0 ($41)\n"));
        assert!(csv.contains(";'+SUM(A1:A2) ($41)\n"));
        assert!(csv.contains(";'-1+1 ($41)\n"));
        assert!(csv.contains(";'@SUM(1,1) ($41)\n"));
        assert!(csv.contains(";\t") == false); // tab prefix neutralized with leading quote
        assert!(csv.contains(";'\t=1+1 ($41)\n"));
        assert!(csv.contains(";\"'\r=1+1 ($41)\"\n"));
        assert!(csv.contains(";\"val;with;semicolons ($41)\"\n"));
        assert!(csv.contains(";\"val\"\"with\"\"quotes\nandnewline ($41)\"\n"));
    }

    #[test]
    fn test_classify_telegram_type_multibyte_utf8_no_panic() {
        assert_eq!(classify_telegram_type("ÄÖÜß"), None);
        assert_eq!(classify_telegram_type("€€"), None);
        assert_eq!(classify_telegram_type("  write (LIVE) "), Some("Write"));
        assert_eq!(classify_telegram_type("READ (LIVE)"), Some("Read"));
        assert_eq!(classify_telegram_type("Response (LIVE)"), Some("Response"));
    }
}
