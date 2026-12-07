import type {
  LineCouplerFilterMode,
  KnxMediumType,
  TopologyValidationIssue,
  ProjectTopology,
} from './topology'

export type DptType =
  | '1.001'
  | '1.005'
  | '1.008'
  | '1.010'
  | '1.019'
  | '3.007'
  | '3.008'
  | '5.001'
  | '7.600'
  | '9.001'
  | '17.001'
  | '18.001'
  | '20.102'

export type FunctionBlockType =
  | 'LightController'
  | 'BlindController'
  | 'ClimateController'
  | 'SceneController'
  | 'StaircaseTimer'
  | 'LogicGate'
  | 'AstroSunProtection'
  | 'TimerScheduler'
  | 'ThresholdSwitch'

export type PinDirection = 'Input' | 'Output'

export interface BlockPin {
  id: string
  name: string
  description: string
  dpt: DptType
  direction: PinDirection
  group_address_id: string | null
}

export type ChannelType =
  | 'SwitchOutput'
  | 'DimmerOutput'
  | 'BlindOutput'
  | 'HeatingOutput'
  | 'PushButtonInput'
  | 'PresenceSensorInput'
  | 'TempSensorInput'

export interface DeviceChannel {
  id: string
  device_id: string
  channel_code: string
  name: string
  channel_type: ChannelType
  room_id: string | null
  position?: Position | null
}

export interface ComObjectFlags {
  communication: boolean
  read: boolean
  write: boolean
  transmit: boolean
  update: boolean
}

export interface ComObjectDynamicVariant {
  object_text?: string | null
  object_text_en?: string | null
  function_text?: string | null
  function_text_en?: string | null
  dpt?: string | null
  object_size?: string | null
  conditions: ParameterCondition[]
}

export interface CommunicationObject {
  id: string
  number: number
  name: string
  object_text: string
  object_text_en?: string | null
  function_text: string
  function_text_en?: string | null
  dpt: string
  object_size: string
  flags: ComObjectFlags
  group_addresses: string[]
  group_address_ids: string[]
  depends_on?: ParameterDependency | null
  dynamic_variants?: ComObjectDynamicVariant[]
}

export interface ParameterOption {
  value: string
  text: string
  text_en?: string | null
}

export interface ParameterCondition {
  param_id: string
  when_values: string[]
}

export interface ParameterDependency {
  param_id: string
  when_values: string[]
  conditions?: ParameterCondition[]
}

export interface ParameterAssignRule {
  target_param_id: string
  source_param_id?: string
  value?: string
  conditions: ParameterCondition[]
}

export interface DeviceParameter {
  id: string
  name: string
  text: string
  text_en?: string | null
  param_type: string
  value: string
  default_value: string
  suffix?: string | null
  options?: string[]
  enum_options?: ParameterOption[]
  page?: string | null
  pages?: string[]
  section?: string | null
  depends_on?: ParameterDependency | null
  access?: string | null
  offset?: number | null
  bit_offset?: number | null
  size_in_bit?: number | null
  min?: number | null
  max?: number | null
  step?: number | null
  is_float?: boolean | null
}

export interface CatalogProduct {
  id: string
  order_number: string
  manufacturer: string
  name: string
  hardware_name: string
  application_program: string
  mask_version: string
  bus_current_ma: number
  default_channels: DeviceChannel[]
  communication_objects: CommunicationObject[]
  parameters: DeviceParameter[]
  assign_rules?: ParameterAssignRule[]
}

export interface CatalogProductSummary {
  id: string
  order_number: string
  manufacturer: string
  name: string
  hardware_name: string
  application_program: string
  mask_version: string
  bus_current_ma: number
  channel_count: number
  ko_count: number
  param_count: number
}

export interface OnlineCatalogManufacturer {
  id: number
  code: string
  knx_id: string
  name: string
}

export interface OnlineCatalogDevice {
  id: number
  order_number: string
  name: string
  description?: string | null
  hardware_name?: string | null
  hardware_version?: string | null
  bus_current_ma?: number | null
  manufacturer: OnlineCatalogManufacturer
  com_objects_count: number
  parameters_count: number
  yaml_url?: string
}

export interface OnlineCatalogSearchResponse {
  total: number
  page: number
  page_size: number
  devices: OnlineCatalogDevice[]
}

import type { KnxDataSecureConfig, DeviceFlashedSnapshot } from './programming'

export interface KnxDevice {
  id: string
  individual_address: string
  manufacturer: string
  model: string
  name: string
  room_id?: string | null
  channels: DeviceChannel[]
  position?: Position | null
  order_number?: string | null
  application_program?: string | null
  mask_version?: string | null
  bus_current_ma?: number | null
  communication_objects?: CommunicationObject[]
  parameters?: DeviceParameter[]
  assign_rules?: ParameterAssignRule[]
  visible_ko_numbers?: number[]
  last_flashed_state?: DeviceFlashedSnapshot | null
  security?: KnxDataSecureConfig | null
  loaded_image?: string | null
  checksums?: string | null
}

export interface Position {
  x: number
  y: number
}

export interface LightCircuit {
  id: string
  name: string
  type: 'dimmer' | 'switch' | 'rgbw'
  color?: string
}

export interface SceneDefinition {
  no: number
  name: string
  icon?: string
  fade_time?: number
  values: Record<string, number>
}

export interface FunctionBlock {
  id: string
  name: string
  block_type: FunctionBlockType
  room_id: string | null
  position: Position
  inputs: BlockPin[]
  outputs: BlockPin[]
  parameters: Record<string, any>
  state: Record<string, any>
}

export interface WireConnection {
  id: string
  from_node_id: string
  from_pin: string
  to_node_id: string
  to_pin: string
}

export type GaScheme = 'FloorTradeFunction' | 'TradeRoomFunction' | 'TradeFunctionDevice'

export interface GroupAddress {
  id: string
  address: string // e.g. "1/1/10"
  main: number
  middle: number
  sub: number
  name: string
  dpt: string
  description: string
  origin_block_id: string | null
  origin_pin_name: string | null
  is_custom?: boolean
  unfiltered?: boolean
}

export interface Room {
  id: string
  floor_id: string
  name: string
  icon: string
}

export interface Floor {
  id: string
  building_id: string
  name: string
  level: number
}

export interface Building {
  id: string
  name: string
}

export interface KnxTelegram {
  id: string
  timestamp: string
  source: string
  destination: string
  dpt: string
  value_raw: number[]
  value_formatted: string
  telegram_type: string
}

export interface CadWall {
  id: string
  x1: number
  y1: number
  x2: number
  y2: number
  thickness: number
  is_outer?: boolean
}

export type CadOpeningType = 'Door' | 'Window'

export interface CadOpening {
  id: string
  wall_id: string
  opening_type: CadOpeningType
  position: number // 0.0 .. 1.0 entlang Wand
  width: number    // Meter
  flip?: boolean
}

export interface CadRoomZone {
  id: string
  room_id?: string | null
  name: string
  points: Position[]
  area_sqm?: number | null
}

export interface FloorCadModel {
  walls: CadWall[]
  openings: CadOpening[]
  room_zones: CadRoomZone[]
  scale_pixels_per_meter: number // Standard z. B. 40
}

export type FloorPlanWidgetType = 'Light' | 'Blind' | 'Climate' | 'Socket' | 'Sensor' | 'Scene'

export interface FloorPlanWidget {
  id: string
  floor_id: string
  room_id?: string | null
  title: string
  widget_type: FloorPlanWidgetType
  x: number
  y: number
  ga_switch?: string | null
  ga_state?: string | null
  ga_value?: string | null
  dpt?: string | null
}

export interface FloorPlan {
  floor_id: string
  background_image?: string | null
  background_opacity?: number | null
  cad_model?: FloorCadModel | null
  widgets: FloorPlanWidget[]
}

export interface ProjectTraceInfo {
  date: string
  user_name: string
  comment: string
}

export interface DeviceCertificateInfo {
  serial_number: string
  fdsk: string
}

export interface Project {
  id: string
  name: string
  ga_scheme?: GaScheme
  buildings: Building[]
  floors: Floor[]
  rooms: Room[]
  devices: KnxDevice[]
  blocks: FunctionBlock[]
  connections: WireConnection[]
  group_addresses: GroupAddress[]
  topology?: ProjectTopology | null
  ets_project_id?: string | null
  ets_guid?: string | null
  ets_last_used_puid?: number | null
  ets_traces?: ProjectTraceInfo[]
  ets_device_certificates?: DeviceCertificateInfo[]
  floor_plans?: FloorPlan[]
}

export interface DiscoveredGateway {
  ip: string
  port: number
  name: string
  mac_address?: string | null
  individual_address?: string | null
  medium: string
  project_install_id?: number | null
}

export interface GatewayConnectionStatus {
  connected: boolean
  gateway_ip: string | null
  gateway_port: number | null
  gateway_name: string | null
  individual_address: string | null
  channel_id: number | null
  last_heartbeat: string | null
  telegrams_sent: number
  telegrams_received: number
}

export interface KnxSecureCredentials {
  user_id: number
  user_password: string
  device_authentication?: string | null
}

export interface GatewayConnectRequest {
  ip: string
  port?: number
  secure?: KnxSecureCredentials | null
}

export interface KeyringTunnel {
  individual_address: string
  user_id: number
  password: string
  authentication?: string | null
  host?: string | null
}

export interface DecryptedKeyring {
  project_name: string
  created: string
  tunnels: KeyringTunnel[]
}

export interface DetectedImportFile {
  path: string
  name: string
  file_type: 'knxproj' | 'csv'
  size_bytes: number
}

export interface ImportSummary {
  success: boolean
  file_name: string
  project_name: string
  group_address_count: number
  room_count: number
  floor_count: number
  block_count: number
  message: string
}

export type AddressScanStatus = 'Free' | 'Occupied' | 'Scanning' | 'Gateway' | 'ProgrammingMode'

export interface ScannedAddressInfo {
  address: string
  raw_address: number
  status: AddressScanStatus
  mask_version?: string | null
  mask_version_hex?: string | null
  manufacturer?: string | null
  rtt_ms?: number | null
  in_prog_mode: boolean
  device_name?: string | null
  last_seen?: string | null
}

export interface LineScanProgress {
  is_running: boolean
  line: string
  current_address?: string | null
  scanned_count: number
  total_count: number
  occupied_count: number
  percent: number
}

export interface DeviceProgModeInfo {
  address: string
  detected_at: string
  mask_version?: string | null
}

export interface DeviceDetailedInfo {
  address: string
  reachable: boolean
  mask_version?: string | null
  mask_version_raw?: number | null
  manufacturer?: string | null
  manufacturer_id?: number | null
  firmware_version?: string | null
  serial_number?: string | null
  prog_mode: boolean
  rtt_ms?: number | null
}

export interface ProgramAddressResult {
  success: boolean
  old_address?: string | null
  new_address: string
  message: string
}

export interface DeviceLiveStateResult {
  success: boolean
  address: string
  reachable: boolean
  rtt_ms?: number | null
  mask_version?: string | null
  is_synchronized: boolean
  diff_count: number
  diff_details: string[]
  message: string
}

// =========================================================================
// Bus Monitor & Recorder Types
// =========================================================================

export interface BusStatistics {
  total_telegrams: number
  telegrams_per_sec: number
  bus_load_percent: number
  write_count: number
  read_count: number
  response_count: number
  priority_system: number
  priority_alarm: number
  priority_normal: number
  priority_low: number
  top_senders: [string, number][]
  top_destinations: [string, number][]
}

export interface TelegramFilter {
  source?: string
  destination?: string
  telegram_type?: string
  dpt?: string
  search_text?: string
}

// =========================================================================
// Hardware Diagnostics Wizard Types
// =========================================================================

export interface AddressCollisionInfo {
  address: string
  count: number
  device_names: string[]
  is_bus_collision: boolean
}

export interface ProgramBySerialRequest {
  serial_number: string
  target_address: string
}

export interface LocateDeviceRequest {
  address: string
  duration_secs?: number
}

// =========================================================================
// Project Compare & Diff Types
// =========================================================================

export type DiffStatus = 'Added' | 'Deleted' | 'Modified' | 'Unchanged'

export interface DeviceDiff {
  individual_address: string
  name_base?: string | null
  name_compare?: string | null
  model_base?: string | null
  model_compare?: string | null
  status: DiffStatus
}

export interface GaDiff {
  address: string
  name_base?: string | null
  name_compare?: string | null
  dpt_base?: string | null
  dpt_compare?: string | null
  status: DiffStatus
}

export interface ParameterDiff {
  device_address: string
  device_name: string
  param_id: string
  param_name: string
  value_base?: string | null
  value_compare?: string | null
}

export interface KoLinkDiff {
  device_address: string
  device_name: string
  ko_number: number
  ko_name: string
  gas_base: string[]
  gas_compare: string[]
}

export interface ProjectDiff {
  base_project_name: string
  compare_project_name: string
  total_differences: number
  devices: DeviceDiff[]
  group_addresses: GaDiff[]
  parameters: ParameterDiff[]
  ko_links: KoLinkDiff[]
}

export interface ParameterMergeItem {
  device_address: string
  param_id: string
  value: string
}

export interface KoLinkMergeItem {
  device_address: string
  ko_number: number
  gas: string[]
}

export interface SelectiveMergeRequest {
  compare_project?: Project | null
  compare_project_filename?: string | null
  merge_gas: string[]
  merge_devices: string[]
  merge_parameters: ParameterMergeItem[]
  merge_ko_links: KoLinkMergeItem[]
  merge_all: boolean
}

export interface MergeSummary {
  gas_merged: number
  devices_merged: number
  parameters_merged: number
  ko_links_merged: number
  message: string
}

export interface LiveParamValue {
  param_id: string
  param_name: string
  project_value: string
  live_value: string
  is_different: boolean
}

export interface LiveKoLink {
  ko_number: number
  ko_name: string
  project_gas: string[]
  live_gas: string[]
  is_different: boolean
}

export interface LiveDeviceCompareResult {
  success: boolean
  device_id: string
  address: string
  device_name: string
  model: string
  reachable: boolean
  rtt_ms?: number | null
  mask_version?: string | null
  total_differences: number
  parameters: LiveParamValue[]
  ko_links: LiveKoLink[]
  raw_gat_hex?: string | null
  raw_at_hex?: string | null
  raw_params_hex?: string | null
  message: string
}

export interface LiveDeviceMergeRequest {
  merge_all: boolean
  merge_param_ids: string[]
  merge_ko_numbers: number[]
}

// =========================================================================
// Topology Diagnostics Types
// =========================================================================

export interface CouplerDiagnosticInfo {
  coupler_address: string
  line_address: string
  is_configured: boolean
  filter_mode: LineCouplerFilterMode
  forwarded_gas_count: number
  blocked_gas_count: number
  blocked_cross_line_gas: string[]
}

export interface LineBandwidthInfo {
  line_address: string
  medium: KnxMediumType
  device_count: number
  total_kos: number
  estimated_load_percent: number
  status: 'Optimal' | 'Normal' | 'Hoch' | string
}

export interface TopologyHealthReport {
  health_score: number
  total_areas: number
  total_lines: number
  total_couplers: number
  couplers: CouplerDiagnosticInfo[]
  lines: LineBandwidthInfo[]
  isolated_devices: string[]
  issues: TopologyValidationIssue[]
}

