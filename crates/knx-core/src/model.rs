use serde::{Deserialize, Serialize};
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum DptType {
    #[serde(rename = "1.001")]
    Dpt1_001, // Switch (1 bit: 0=Off, 1=On)
    #[serde(rename = "1.005")]
    Dpt1_005, // Alarm (1 bit: 0=No Alarm, 1=Alarm)
    #[serde(rename = "1.008")]
    Dpt1_008, // Up/Down (1 bit: 0=Up, 1=Down)
    #[serde(rename = "1.010")]
    Dpt1_010, // Start/Stop (1 bit: 0=Stop, 1=Start)
    #[serde(rename = "3.007")]
    Dpt3_007, // Dimming Step (4 bit: Direction + StepCode)
    #[serde(rename = "3.008")]
    Dpt3_008, // Blind Step (4 bit: Direction + StepCode)
    #[serde(rename = "5.001")]
    Dpt5_001, // Scaling / Percentage (8 bit: 0..100%)
    #[serde(rename = "9.001")]
    Dpt9_001, // Temperature (°C, 2-byte float)
    #[serde(rename = "17.001")]
    Dpt17_001, // Scene Number (8 bit: 0..63)
    #[serde(rename = "18.001")]
    Dpt18_001, // Scene Control (8 bit: activate/learn + scene number)
    #[serde(rename = "20.102")]
    Dpt20_102, // HVAC Mode (1 byte: Auto, Comfort, Standby, Economy, Building Protection)
}

impl DptType {
    pub fn as_str(&self) -> &'static str {
        match self {
            DptType::Dpt1_001 => "1.001",
            DptType::Dpt1_005 => "1.005",
            DptType::Dpt1_008 => "1.008",
            DptType::Dpt1_010 => "1.010",
            DptType::Dpt3_007 => "3.007",
            DptType::Dpt3_008 => "3.008",
            DptType::Dpt5_001 => "5.001",
            DptType::Dpt9_001 => "9.001",
            DptType::Dpt17_001 => "17.001",
            DptType::Dpt18_001 => "18.001",
            DptType::Dpt20_102 => "20.102",
        }
    }

    pub fn description(&self) -> &'static str {
        match self {
            DptType::Dpt1_001 => "DPT 1.001 (Schalten)",
            DptType::Dpt1_005 => "DPT 1.005 (Alarm 1-Bit)",
            DptType::Dpt1_008 => "DPT 1.008 (Auf/Ab)",
            DptType::Dpt1_010 => "DPT 1.010 (Start/Stop)",
            DptType::Dpt3_007 => "DPT 3.007 (Dimmen relativ 4-Bit)",
            DptType::Dpt3_008 => "DPT 3.008 (Lamellenverstellung 4-Bit)",
            DptType::Dpt5_001 => "DPT 5.001 (Prozentwert 0-100%)",
            DptType::Dpt9_001 => "DPT 9.001 (Temperatur 2-Byte)",
            DptType::Dpt17_001 => "DPT 17.001 (Szenennummer 1-Byte)",
            DptType::Dpt18_001 => "DPT 18.001 (Szenensteuerung 1-Byte)",
            DptType::Dpt20_102 => "DPT 20.102 (HVAC Betriebsmodus)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FunctionBlockType {
    LightController,
    BlindController,
    ClimateController,
    SceneController,
    StaircaseTimer,
    LogicGate,
    AstroSunProtection,
    TimerScheduler,
    ThresholdSwitch,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PinDirection {
    Input,
    Output,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BlockPin {
    pub id: String,
    pub name: String,
    pub description: String,
    pub dpt: DptType,
    pub direction: PinDirection,
    pub group_address_id: Option<Uuid>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ChannelType {
    SwitchOutput,
    DimmerOutput,
    BlindOutput,
    HeatingOutput,
    PushButtonInput,
    PresenceSensorInput,
    TempSensorInput,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceChannel {
    pub id: Uuid,
    pub device_id: Uuid,
    pub channel_code: String, // e.g. "Kanal A", "Taste 1"
    pub name: String,
    pub channel_type: ChannelType,
    pub room_id: Option<Uuid>,
    #[serde(default)]
    pub position: Option<Position>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ComObjectFlags {
    #[serde(default = "default_true")]
    pub communication: bool, // C-Flag
    #[serde(default)]
    pub read: bool,          // R-Flag
    #[serde(default = "default_true")]
    pub write: bool,         // W-Flag
    #[serde(default)]
    pub transmit: bool,      // T-Flag
    #[serde(default)]
    pub update: bool,        // U-Flag
}

fn default_true() -> bool {
    true
}

impl Default for ComObjectFlags {
    fn default() -> Self {
        Self {
            communication: true,
            read: false,
            write: true,
            transmit: false,
            update: false,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct CommunicationObject {
    pub id: String,                  // e.g. "O-0"
    pub number: u32,                 // e.g. 0
    pub name: String,                // internal identifier e.g. "Global_mud"
    pub object_text: String,         // group/channel e.g. "Kanal A" or "Zentral"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_text_en: Option<String>,
    pub function_text: String,       // function e.g. "Auf/Ab", "Schalten", "Status"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_text_en: Option<String>,
    pub dpt: String,                 // e.g. "1.008", "1.001", "5.001"
    pub object_size: String,         // e.g. "1 Bit", "1 Byte"
    pub flags: ComObjectFlags,
    #[serde(default)]
    pub group_address_ids: Vec<Uuid>,
    #[serde(default)]
    pub group_addresses: Vec<String>, // e.g. ["1/0/0"]
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<ParameterDependency>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub dynamic_variants: Vec<ComObjectDynamicVariant>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct ComObjectDynamicVariant {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_text_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_text: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub function_text_en: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub dpt: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub object_size: Option<String>,
    #[serde(default)]
    pub conditions: Vec<ParameterCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterOption {
    pub value: String,
    pub text: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_en: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterCondition {
    pub param_id: String,
    pub when_values: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterDependency {
    pub param_id: String,
    pub when_values: Vec<String>,
    #[serde(default)]
    pub conditions: Vec<ParameterCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ParameterAssignRule {
    pub target_param_id: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_param_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
    #[serde(default)]
    pub conditions: Vec<ParameterCondition>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct DeviceParameter {
    pub id: String,                  // e.g. "P-10000"
    pub name: String,                // parameter key
    pub text: String,                // user-facing label e.g. "Fahrzeit"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub text_en: Option<String>,     // English label
    pub param_type: String,          // "number", "enum", "text", "boolean"
    pub value: String,               // current value
    pub default_value: String,       // factory default
    #[serde(default)]
    pub suffix: Option<String>,      // e.g. "s", "%", "ms"
    #[serde(default)]
    pub options: Vec<String>,        // dropdown choices for enums
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub enum_options: Vec<ParameterOption>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub page: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pages: Vec<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub depends_on: Option<ParameterDependency>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub access: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub offset: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bit_offset: Option<u8>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub size_in_bit: Option<u32>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub min: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub max: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub step: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_float: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogProduct {
    pub id: String,                  // e.g. "MDT_JAL-B1UP.02"
    pub order_number: String,        // e.g. "JAL-B1UP.02"
    pub manufacturer: String,        // e.g. "MDT Technologies"
    pub name: String,                // e.g. "JAL-B1UP.02 Jalousieaktor 1-fach"
    pub hardware_name: String,       // e.g. "Jalousieaktor 1-fach mit Tastereingang"
    pub application_program: String, // e.g. "Jalousieaktor V3.9"
    pub mask_version: String,        // e.g. "07B0h (System B)"
    pub bus_current_ma: u16,         // e.g. 10
    #[serde(default)]
    pub default_channels: Vec<DeviceChannel>,
    #[serde(default)]
    pub communication_objects: Vec<CommunicationObject>,
    #[serde(default)]
    pub parameters: Vec<DeviceParameter>,
    #[serde(default)]
    pub assign_rules: Vec<ParameterAssignRule>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CatalogProductSummary {
    pub id: String,
    pub order_number: String,
    pub manufacturer: String,
    pub name: String,
    pub hardware_name: String,
    pub application_program: String,
    pub mask_version: String,
    pub bus_current_ma: u16,
    pub channel_count: usize,
    pub ko_count: usize,
    pub param_count: usize,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct KnxDevice {
    pub id: Uuid,
    pub individual_address: String, // e.g. "1.1.1"
    pub manufacturer: String,       // e.g. "MDT Technologies", "Gira"
    pub model: String,              // e.g. "AKD-0424R.02", "Glastaster II Smart"
    pub name: String,
    #[serde(default)]
    pub room_id: Option<Uuid>,
    pub channels: Vec<DeviceChannel>,
    #[serde(default)]
    pub position: Option<Position>,
    #[serde(default)]
    pub order_number: Option<String>,
    #[serde(default)]
    pub application_program: Option<String>,
    #[serde(default)]
    pub mask_version: Option<String>,
    #[serde(default)]
    pub bus_current_ma: Option<u16>,
    #[serde(default)]
    pub communication_objects: Vec<CommunicationObject>,
    #[serde(default)]
    pub parameters: Vec<DeviceParameter>,
    #[serde(default)]
    pub assign_rules: Vec<ParameterAssignRule>,
    #[serde(default)]
    pub visible_ko_numbers: Vec<u32>,
    #[serde(default)]
    pub last_flashed_state: Option<DeviceFlashedSnapshot>,
    #[serde(default)]
    pub security: Option<KnxDataSecureConfig>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub loaded_image: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub checksums: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_device_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product_ref_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hardware2program_ref_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_puid: Option<u32>,
}

impl KnxDevice {
    pub fn get_serial_number(&self) -> Option<&str> {
        self.security.as_ref().and_then(|s| s.serial_number.as_deref())
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Position {
    pub x: f64,
    pub y: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FunctionBlock {
    pub id: Uuid,
    pub name: String,
    pub block_type: FunctionBlockType,
    pub room_id: Option<Uuid>,
    pub position: Position,
    pub inputs: Vec<BlockPin>,
    pub outputs: Vec<BlockPin>,
    pub parameters: serde_json::Value,
    pub state: serde_json::Value,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct WireConnection {
    pub id: Uuid,
    pub from_node_id: Uuid,
    pub from_pin: String,
    pub to_node_id: Uuid,
    pub to_pin: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum GaScheme {
    #[default]
    FloorTradeFunction, // Main = Floor (1=EG, 2=OG...), Middle = Trade (1=Light, 2=Blind...), Sub = Function
    TradeRoomFunction,  // Main = Trade (1=Light, 2=Blind...), Middle = Room (1=WZ, 2=Küche...), Sub = Function
    TradeFunctionDevice,// Main = Trade (1=Light, 2=Blind...), Middle = Function (1=Switch, 2=Dim...), Sub = Device/Block
}

impl GaScheme {
    pub fn label(&self) -> &'static str {
        match self {
            GaScheme::FloorTradeFunction => "Etage / Gewerk / Funktion",
            GaScheme::TradeRoomFunction => "Gewerk / Raum / Funktion",
            GaScheme::TradeFunctionDevice => "Gewerk / Funktion / Baustein",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct GroupAddress {
    pub id: Uuid,
    pub address: String, // "1/1/10"
    pub main: u8,
    pub middle: u8,
    pub sub: u8,
    pub name: String,
    pub dpt: String,
    pub description: String,
    pub origin_block_id: Option<Uuid>,
    pub origin_pin_name: Option<String>,
    #[serde(default)]
    pub is_custom: bool,
    #[serde(default)]
    pub unfiltered: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_ga_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_puid: Option<u32>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Room {
    pub id: Uuid,
    pub floor_id: Uuid,
    pub name: String,
    pub icon: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Floor {
    pub id: Uuid,
    pub building_id: Uuid,
    pub name: String,
    pub level: i32, // 0 = EG, 1 = OG, -1 = KG
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Building {
    pub id: Uuid,
    pub name: String,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum KnxMediumType {
    #[default]
    Tp, // Twisted Pair (TP-256)
    Ip, // KNXnet/IP Routing/Tunneling
    Rf, // Radio Frequency (KNX RF)
    Pl, // Powerline (PL110)
}

impl KnxMediumType {
    pub fn label(&self) -> &'static str {
        match self {
            KnxMediumType::Tp => "TP (Twisted Pair)",
            KnxMediumType::Ip => "IP (Ethernet)",
            KnxMediumType::Rf => "RF (Funk)",
            KnxMediumType::Pl => "PL (Powerline)",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
pub enum LineCouplerFilterMode {
    #[default]
    Filter,   // Normaler Modus: Nur GAs in Filtertabelle passieren lassen
    RouteAll, // Durchzug / Diagnose: Alle Gruppen-Telegramme weiterleiten
    BlockAll, // Sperren: Keine Gruppen-Telegramme weiterleiten
}

impl LineCouplerFilterMode {
    pub fn label(&self) -> &'static str {
        match self {
            LineCouplerFilterMode::Filter => "Filtern (Normal)",
            LineCouplerFilterMode::RouteAll => "Weiterleiten / Durchzug (Diagnose)",
            LineCouplerFilterMode::BlockAll => "Blockieren (Sperren)",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologyLine {
    pub id: Uuid,
    pub area_id: Uuid,
    pub line_number: u8,                  // 0 = Hauptlinie, 1..15 = Sublinie
    pub address: String,                  // "1.1" oder "1.0"
    pub name: String,                     // z.B. "Erdgeschoss TP"
    pub medium: KnxMediumType,            // Tp
    #[serde(default)]
    pub coupler_device_id: Option<Uuid>,  // z.B. Linienkoppler (1.1.0)
    #[serde(default)]
    pub coupler_filter_mode: LineCouplerFilterMode,
    #[serde(default)]
    pub manual_forward_gas: Vec<String>,  // Manuelle GA-Weiterleitungs-Freigaben
    #[serde(default)]
    pub description: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopologyArea {
    pub id: Uuid,
    pub area_number: u8,                  // 0 = Backbone, 1..15 = Bereich
    pub address: String,                  // "1" oder "0"
    pub name: String,                     // z.B. "Hauptgebäude"
    pub medium: KnxMediumType,
    pub lines: Vec<TopologyLine>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize, Default)]
pub struct ProjectTopology {
    pub areas: Vec<TopologyArea>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum FilterAction {
    Forward,
    Block,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterTableEntry {
    pub ga_address: String,
    pub ga_name: String,
    pub dpt: String,
    pub action: FilterAction,
    pub reason: String,
    pub subline_devices: Vec<String>,
    pub extline_devices: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct FilterTableSummary {
    pub line_address: String,
    pub line_name: String,
    pub coupler_address: Option<String>,
    pub filter_mode: LineCouplerFilterMode,
    pub total_gas: usize,
    pub forwarded_count: usize,
    pub filtered_count: usize,
    pub entries: Vec<FilterTableEntry>,
    pub raw_bitmap_hex: String, // 8192 Bytes hex-kodiert (65536 Bits)
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnxTelegram {
    pub id: Uuid,
    pub timestamp: String,
    pub source: String,
    pub destination: String,
    pub dpt: String,
    pub value_raw: Vec<u8>,
    pub value_formatted: String,
    pub telegram_type: String, // "Write", "Read", "Response"
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub is_repeat: Option<bool>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectTraceInfo {
    pub date: String,
    pub user_name: String,
    pub comment: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceCertificateInfo {
    pub serial_number: String,
    pub fdsk: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CadWall {
    pub id: Uuid,
    pub x1: f64,
    pub y1: f64,
    pub x2: f64,
    pub y2: f64,
    #[serde(default = "default_wall_thickness")]
    pub thickness: f64, // z. B. 0.24 (24cm)
    #[serde(default)]
    pub is_outer: bool,
}

fn default_wall_thickness() -> f64 {
    0.24
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum CadOpeningType {
    Door,
    Window,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CadOpening {
    pub id: Uuid,
    pub wall_id: Uuid,
    pub opening_type: CadOpeningType,
    pub position: f64, // 0.0 .. 1.0 entlang der Wandlinie
    pub width: f64,    // z. B. 0.90m
    #[serde(default)]
    pub flip: bool,    // Anschlag
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CadRoomZone {
    pub id: Uuid,
    pub room_id: Option<Uuid>,
    pub name: String,
    pub points: Vec<Position>,
    #[serde(default)]
    pub area_sqm: Option<f64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FloorCadModel {
    #[serde(default)]
    pub walls: Vec<CadWall>,
    #[serde(default)]
    pub openings: Vec<CadOpening>,
    #[serde(default)]
    pub room_zones: Vec<CadRoomZone>,
    #[serde(default = "default_cad_scale")]
    pub scale_pixels_per_meter: f64, // z. B. 40 px/m
}

fn default_cad_scale() -> f64 {
    40.0
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum FloorPlanWidgetType {
    Light,
    Blind,
    Climate,
    Socket,
    Sensor,
    Scene,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FloorPlanWidget {
    pub id: Uuid,
    pub floor_id: Uuid,
    pub room_id: Option<Uuid>,
    pub title: String,
    pub widget_type: FloorPlanWidgetType,
    pub x: f64,
    pub y: f64,
    #[serde(default)]
    pub ga_switch: Option<String>,
    #[serde(default)]
    pub ga_state: Option<String>,
    #[serde(default)]
    pub ga_value: Option<String>,
    #[serde(default)]
    pub dpt: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize, Default)]
pub struct FloorPlan {
    pub floor_id: Uuid,
    #[serde(default)]
    pub background_image: Option<String>,
    #[serde(default)]
    pub background_opacity: Option<f64>,
    #[serde(default)]
    pub cad_model: Option<FloorCadModel>,
    #[serde(default)]
    pub widgets: Vec<FloorPlanWidget>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct Project {
    pub id: Uuid,
    pub name: String,
    #[serde(default)]
    pub ga_scheme: GaScheme,
    pub buildings: Vec<Building>,
    pub floors: Vec<Floor>,
    pub rooms: Vec<Room>,
    pub devices: Vec<KnxDevice>,
    pub blocks: Vec<FunctionBlock>,
    pub connections: Vec<WireConnection>,
    pub group_addresses: Vec<GroupAddress>,
    #[serde(default)]
    pub topology: Option<ProjectTopology>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_project_id: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_guid: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ets_last_used_puid: Option<u32>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ets_traces: Vec<ProjectTraceInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ets_device_certificates: Vec<DeviceCertificateInfo>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub floor_plans: Vec<FloorPlan>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DiscoveredGateway {
    pub ip: String,
    pub port: u16,
    pub name: String,
    pub individual_address: String,
    pub mac_address: String,
    pub medium: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConnectionStatus {
    pub connected: bool,
    pub gateway_ip: Option<String>,
    pub gateway_port: Option<u16>,
    pub gateway_name: Option<String>,
    pub individual_address: Option<String>,
    pub channel_id: Option<u8>,
    pub last_heartbeat: Option<String>,
    pub telegrams_sent: u64,
    pub telegrams_received: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct KnxSecureCredentials {
    pub user_id: u8,
    pub user_password: String,
    #[serde(default)]
    pub device_authentication: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GatewayConnectRequest {
    pub ip: String,
    pub port: Option<u16>,
    pub secure: Option<KnxSecureCredentials>,
}

// ----------------------------------------------------------------------------
// Programming Engine & KNX Data Secure Models
// ----------------------------------------------------------------------------

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DeviceFlashedSnapshot {
    pub individual_address: String,
    pub group_addresses: Vec<String>,
    pub associations: Vec<(u32, String)>, // (ko_number, ga_address)
    pub parameters: std::collections::HashMap<String, String>, // param_id -> value
    pub flashed_at: chrono::DateTime<chrono::Utc>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ParameterDiff {
    pub param_id: String,
    pub param_name: String,
    pub param_text: String,
    pub old_value: String,
    pub new_value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DeviceDirtyDetails {
    pub is_dirty: bool,
    pub reasons: Vec<String>,
    pub parameter_diffs: Vec<ParameterDiff>,
    pub address_changed: Option<(String, String)>,
    pub added_gas: Vec<String>,
    pub removed_gas: Vec<String>,
    pub added_associations: Vec<(u32, String)>,
    pub removed_associations: Vec<(u32, String)>,
    pub is_initial: bool,
    pub last_flashed: Option<chrono::DateTime<chrono::Utc>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct KnxDataSecureConfig {
    pub is_secure_enabled: bool,
    #[serde(default)]
    pub serial_number: Option<String>, // e.g. "00:83:76:8A:0C:65"
    #[serde(default)]
    pub fdsk: Option<String>, // e.g. "01234-56789-ABCDE-FGHIJ-KLMNO-PQRST"
    #[serde(default)]
    pub tool_key: Option<String>, // 16-byte key as hex
    #[serde(default)]
    pub sequence_number: u64, // 48-bit monotonic sequence counter
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgrammingJobType {
    Partial,         // Differential: GAT, AT & modified parameters
    Full,            // Complete rewrite of memory and application
    PhysicalAddress, // Only individual address (A_IndividualAddress_Write)
    FilterTable,     // 8192-byte binary bitmask for line couplers
    Restart,         // Device reboot (A_Restart)
    Verify,          // Non-destructive read & bitwise memory/parameter verification (Dry-Run)
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ProgrammingJobStatus {
    Queued,
    Connecting,
    Authorizing,
    WritingGAT,
    WritingAT,
    WritingParameters,
    WritingFilterTable,
    Verifying,
    Restarting,
    Success,
    Failed,
    Cancelled,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct MemoryDiffChunk {
    pub address: u16,
    pub segment_name: String,     // e.g. "GAT (Obj 1)", "AT (Obj 3)", "Parameter (Obj 4)"
    pub device_bytes_hex: String, // Value on physical device / baseline
    pub target_bytes_hex: String, // Target value in KoNfiX project
    pub byte_count: usize,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct VerificationReport {
    pub device_id: Uuid,
    pub address: String,
    pub mask_version: String,
    pub is_identical: bool,
    pub safe_to_flash: bool,
    pub total_bytes_checked: usize,
    pub diff_bytes_count: usize,
    pub diff_chunks: Vec<MemoryDiffChunk>,
    pub parameter_diffs: Vec<ParameterDiff>,
    pub summary_message: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProgrammingJob {
    pub id: Uuid,
    pub device_id: Uuid,
    pub device_address: String,
    pub device_name: String,
    pub job_type: ProgrammingJobType,
    pub status: ProgrammingJobStatus,
    pub progress_percent: u8,
    pub current_step: String,
    pub created_at: chrono::DateTime<chrono::Utc>,
    pub completed_at: Option<chrono::DateTime<chrono::Utc>>,
    pub log_messages: Vec<String>,
    pub verification_report: Option<VerificationReport>,
}

/// Berechnet die aktiven Kommunikationsobjekt-Nummern eines Geräts anhand seiner aktuellen Parameterwerte und depends_on-Bedingungen.
pub fn calculate_active_ko_numbers(dev: &KnxDevice) -> Vec<u32> {
    let mut active = Vec::new();
    for ko in &dev.communication_objects {
        let is_active = match &ko.depends_on {
            None => true,
            Some(dep) => {
                let fallback = vec![ParameterCondition {
                    param_id: dep.param_id.clone(),
                    when_values: dep.when_values.clone(),
                }];
                let conditions = if !dep.conditions.is_empty() {
                    &dep.conditions
                } else {
                    &fallback
                };

                conditions.iter().all(|c| {
                    let clean_cid = if let Some(pos) = c.param_id.rfind("_R-") {
                        &c.param_id[..pos]
                    } else {
                        &c.param_id
                    };
                    if let Some(param) = dev.parameters.iter().find(|p| {
                        p.id == c.param_id
                            || p.id == clean_cid
                            || p.name == c.param_id
                            || p.name == clean_cid
                            || (p.id.len() > clean_cid.len() && p.id.ends_with(&format!("_{}", clean_cid)))
                            || (clean_cid.len() > p.id.len() && clean_cid.ends_with(&format!("_{}", p.id)))
                    }) {
                        c.when_values.contains(&param.value)
                    } else {
                        false
                    }
                })
            }
        };

        if is_active {
            active.push(ko.number);
        }
    }
    active.sort_unstable();
    active.dedup();
    active
}

/// Dynamisch aktualisiert KO-Texte (FunctionText, ObjectText), DPT und ObjectSize
/// anhand der aktuellen Parameterwerte des Geräts.
pub fn resolve_device_dynamic_kos(dev: &mut KnxDevice) {
    for ko in &mut dev.communication_objects {
        if ko.dynamic_variants.is_empty() {
            continue;
        }

        let mut best_variant: Option<&ComObjectDynamicVariant> = None;
        let mut best_score = 0;

        for variant in &ko.dynamic_variants {
            if variant.conditions.is_empty() {
                if best_variant.is_none() {
                    best_variant = Some(variant);
                }
                continue;
            }

            let matches = variant.conditions.iter().all(|c| {
                let clean_cid = if let Some(pos) = c.param_id.rfind("_R-") {
                    &c.param_id[..pos]
                } else {
                    &c.param_id
                };
                if let Some(param) = dev.parameters.iter().find(|p| {
                    p.id == c.param_id
                        || p.id == clean_cid
                        || p.name == c.param_id
                        || p.name == clean_cid
                        || (p.id.len() > clean_cid.len() && p.id.ends_with(&format!("_{}", clean_cid)))
                        || (clean_cid.len() > p.id.len() && clean_cid.ends_with(&format!("_{}", p.id)))
                }) {
                    c.when_values.contains(&param.value)
                } else {
                    false
                }
            });

            if matches {
                let score = variant.conditions.len();
                if score >= best_score {
                    best_variant = Some(variant);
                    best_score = score;
                }
            }
        }

        if let Some(v) = best_variant {
            if let Some(ref ft) = v.function_text {
                if !ft.is_empty() {
                    ko.function_text = ft.clone();
                }
            }
            if let Some(ref ft_en) = v.function_text_en {
                if !ft_en.is_empty() {
                    ko.function_text_en = Some(ft_en.clone());
                }
            }
            if let Some(ref ot) = v.object_text {
                if !ot.is_empty() && ot != "Kanal" {
                    ko.object_text = ot.clone();
                }
            }
            if let Some(ref ot_en) = v.object_text_en {
                if !ot_en.is_empty() && ot_en != "Channel" {
                    ko.object_text_en = Some(ot_en.clone());
                }
            }
            if let Some(ref dpt) = v.dpt {
                if !dpt.is_empty() {
                    ko.dpt = dpt.clone();
                }
            }
            if let Some(ref sz) = v.object_size {
                if !sz.is_empty() {
                    ko.object_size = sz.clone();
                }
            }
        } else {
            // Fallback: if no condition matched (e.g. modular parameter offset), still apply unanimous DPT/ObjectSize/FunctionText from variants
            let first_dpt = ko.dynamic_variants.iter().find_map(|v| v.dpt.as_ref().filter(|d| !d.is_empty()));
            if let Some(dpt) = first_dpt {
                if ko.dpt.is_empty() || ko.dpt == "1.001" {
                    ko.dpt = dpt.clone();
                }
            }
            let first_sz = ko.dynamic_variants.iter().find_map(|v| v.object_size.as_ref().filter(|s| !s.is_empty()));
            if let Some(sz) = first_sz {
                if ko.object_size.is_empty() {
                    ko.object_size = sz.clone();
                }
            }
            let first_ft = ko.dynamic_variants.iter().find_map(|v| v.function_text.as_ref().filter(|f| !f.is_empty()));
            if let Some(ft) = first_ft {
                if ko.function_text.is_empty() || ko.function_text == "Eingang Stellwert" {
                    ko.function_text = ft.clone();
                }
            }
        }
    }

    // Enrich KO object_text with channel name if the device has named channels (e.g. "Kanal A" -> "Kanal A: HK1 Wohnen 1 Couch")
    for ch in &dev.channels {
        let code = ch.channel_code.trim();
        let ch_name = ch.name.trim();
        if !code.is_empty() && !ch_name.is_empty() && !ch_name.eq_ignore_ascii_case(code) {
            let full_label = format!("{}: {}", code, ch_name);
            for ko in &mut dev.communication_objects {
                let ot = ko.object_text.trim();
                let name_field = ko.name.trim();
                if ot.eq_ignore_ascii_case(code)
                    || ot.starts_with(&format!("{}:", code))
                    || (ot == "Kanal" && name_field.starts_with(&format!("{}:", code)))
                {
                    ko.object_text = full_label.clone();
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_floorplan_and_cad_serialization() {
        let floor_id = Uuid::new_v4();
        let wall_id = Uuid::new_v4();
        let wall = CadWall {
            id: wall_id,
            x1: 0.0,
            y1: 0.0,
            x2: 10.0,
            y2: 0.0,
            thickness: 0.24,
            is_outer: true,
        };
        let door = CadOpening {
            id: Uuid::new_v4(),
            wall_id,
            opening_type: CadOpeningType::Door,
            position: 0.5,
            width: 0.9,
            flip: false,
        };
        let widget = FloorPlanWidget {
            id: Uuid::new_v4(),
            floor_id,
            room_id: None,
            title: "Deckenlampe Wohnzimmer".into(),
            widget_type: FloorPlanWidgetType::Light,
            x: 25.0,
            y: 40.0,
            ga_switch: Some("1/1/1".into()),
            ga_state: Some("1/1/2".into()),
            ga_value: None,
            dpt: Some("1.001".into()),
        };

        let floor_plan = FloorPlan {
            floor_id,
            background_image: None,
            background_opacity: Some(0.5),
            cad_model: Some(FloorCadModel {
                walls: vec![wall],
                openings: vec![door],
                room_zones: vec![],
                scale_pixels_per_meter: 40.0,
            }),
            widgets: vec![widget],
        };

        let mut project = Project {
            name: "CAD Test Project".into(),
            ..Default::default()
        };
        project.floor_plans.push(floor_plan);

        let json = serde_json::to_string(&project).expect("Serialization failed");
        let decoded: Project = serde_json::from_str(&json).expect("Deserialization failed");
        assert_eq!(decoded.floor_plans.len(), 1);
        let fp = &decoded.floor_plans[0];
        assert_eq!(fp.floor_id, floor_id);
        assert_eq!(fp.widgets.len(), 1);
        assert_eq!(fp.widgets[0].title, "Deckenlampe Wohnzimmer");
        assert!(fp.cad_model.is_some());
        let cad = fp.cad_model.as_ref().unwrap();
        assert_eq!(cad.walls.len(), 1);
        assert_eq!(cad.openings.len(), 1);
        assert_eq!(cad.walls[0].thickness, 0.24);
    }

    #[test]
    fn test_resolve_device_dynamic_kos_and_active_ko_numbers() {
        let mut dev = KnxDevice {
            id: Uuid::new_v4(),
            name: "MDT Glastaster II Smart".into(),
            individual_address: "1.1.12".into(),
            parameters: vec![
                DeviceParameter {
                    id: "M-0083_A-008A-28-7B00_P-1014".into(),
                    name: "d_enableGrupMain_0".into(),
                    text: "Zwei-Tastenfunktion".into(),
                    value: "4".into(), // Sollwertverschiebung
                    ..Default::default()
                },
                DeviceParameter {
                    id: "M-0083_A-008A-28-7B00_P-2017".into(),
                    name: "TempShift_0".into(),
                    text: "Schrittweite".into(),
                    value: "2".into(), // 2-Byte
                    ..Default::default()
                },
            ],
            communication_objects: vec![
                CommunicationObject {
                    id: "M-0083_A-008A-28-7B00_O-0".into(),
                    number: 0,
                    name: "Taste 1".into(),
                    object_text: "Taste 1".into(),
                    function_text: "Jalousie Auf/Ab".into(), // Initial wrong static fallback
                    dpt: "1.001".into(),
                    object_size: "1 Bit".into(),
                    depends_on: Some(ParameterDependency {
                        param_id: "M-0083_A-008A-28-7B00_P-1014".into(),
                        when_values: vec!["1".into(), "2".into(), "4".into(), "9".into()],
                        conditions: vec![],
                    }),
                    dynamic_variants: vec![
                        ComObjectDynamicVariant {
                            function_text: Some("Schalten".into()),
                            dpt: Some("1.001".into()),
                            object_size: Some("1 Bit".into()),
                            conditions: vec![ParameterCondition {
                                param_id: "M-0083_A-008A-28-7B00_P-1014_R-1014".into(),
                                when_values: vec!["1".into()],
                            }],
                            ..Default::default()
                        },
                        ComObjectDynamicVariant {
                            function_text: Some("Jalousie Auf/Ab".into()),
                            dpt: Some("1.008".into()),
                            object_size: Some("1 Bit".into()),
                            conditions: vec![ParameterCondition {
                                param_id: "M-0083_A-008A-28-7B00_P-1014_R-1014".into(),
                                when_values: vec!["2".into()],
                            }],
                            ..Default::default()
                        },
                        ComObjectDynamicVariant {
                            function_text: Some("Sollwertverschiebung".into()),
                            dpt: Some("9.002".into()),
                            object_size: Some("2 Bytes".into()),
                            conditions: vec![
                                ParameterCondition {
                                    param_id: "M-0083_A-008A-28-7B00_P-1014_R-1014".into(),
                                    when_values: vec!["4".into()],
                                },
                                ParameterCondition {
                                    param_id: "M-0083_A-008A-28-7B00_P-2017_R-1693".into(),
                                    when_values: vec!["2".into()],
                                },
                            ],
                            ..Default::default()
                        },
                        ComObjectDynamicVariant {
                            function_text: Some("Betriebsartvorwahl (HVAC-Mode)".into()),
                            dpt: Some("20.102".into()),
                            object_size: Some("1 Byte".into()),
                            conditions: vec![ParameterCondition {
                                param_id: "M-0083_A-008A-28-7B00_P-1014_R-1014".into(),
                                when_values: vec!["9".into()],
                            }],
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                },
            ],
            ..Default::default()
        };

        // 1. Initial resolution with P-1014=4 and P-2017=2
        resolve_device_dynamic_kos(&mut dev);
        assert_eq!(dev.communication_objects[0].function_text, "Sollwertverschiebung");
        assert_eq!(dev.communication_objects[0].dpt, "9.002");
        assert_eq!(dev.communication_objects[0].object_size, "2 Bytes");

        let active_kos = calculate_active_ko_numbers(&dev);
        assert_eq!(active_kos, vec![0]);

        // 2. Switch parameter to "1" (Schalten)
        dev.parameters[0].value = "1".into();
        resolve_device_dynamic_kos(&mut dev);
        assert_eq!(dev.communication_objects[0].function_text, "Schalten");
        assert_eq!(dev.communication_objects[0].dpt, "1.001");
        assert_eq!(dev.communication_objects[0].object_size, "1 Bit");

        // 3. Switch parameter to "9" (HVAC)
        dev.parameters[0].value = "9".into();
        resolve_device_dynamic_kos(&mut dev);
        assert_eq!(dev.communication_objects[0].function_text, "Betriebsartvorwahl (HVAC-Mode)");
        assert_eq!(dev.communication_objects[0].dpt, "20.102");
        assert_eq!(dev.communication_objects[0].object_size, "1 Byte");
    }
}


