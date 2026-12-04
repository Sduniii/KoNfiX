# KoNfiX — The Visual KNX Configurator

[![Rust](https://img.shields.io/badge/Rust-1.75+-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19.0-blue.svg?logo=react)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-blue.svg?logo=typescript)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8.3+-purple.svg?logo=vite)](https://vitejs.dev/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-blue?logo=tauri)](https://tauri.app/)
[![Tests](https://img.shields.io/badge/Tests-91%20passed-brightgreen.svg)](crates/knx-core/tests/test_roundtrip.rs)
[![Platform](https://img.shields.io/badge/Platform-Linux%20|%20Windows%20|%20macOS-lightgrey.svg)](https://github.com/Sduniii/KoNfiX/releases)
[![KNX IP Secure](https://img.shields.io/badge/KNX-IP%20Secure%20(TCP)-green.svg)](https://www.knx.org/)
[![KNX Data Secure](https://img.shields.io/badge/KNX-Data%20Secure%20(TP)-emerald.svg)](https://www.knx.org/)
[![Storage ~/.konfix](https://img.shields.io/badge/Storage-~%2F.konfix-cyan.svg)](https://github.com/)
[![License](https://img.shields.io/badge/License-AGPLv3-blue.svg)](LICENSE)

A modern, cross-platform, open-source alternative to classical ETS (Engineering Tool Software).

**KoNfiX** combines the uncompromised reliability and interoperability of the worldwide **KNX industry standard** with an intuitive visual function block architecture and native filesystem persistence in `~/.konfix/`. Instead of manually entering thousands of group addresses into abstract tabular matrices, you wire your installation visually with **intelligent function blocks**, utilize a **studio lighting console**, enjoy **autonomous astro solar tracking**, manage your installation with a comprehensive **topology & filter table manager**, leverage a **differential flashing engine with KNX Data Secure**, and communicate directly via **KNX IP Secure live bus connection**.

<p align="center">
  <img src="docs/screenshots/hero_canvas.png" alt="KoNfiX — Visual KNX Configurator Blueprint Canvas, Room Portals & Live Bus Monitor" width="100%" />
</p>

> **Visual Blueprint Canvas in Action:** Direct hardware KO wiring (e.g. MDT Glass Push Button II, AKD Dimming Actuators), inter-room signal portals (`AUS RAUM` / `NACH RAUM` with 1-click jump navigation), 24/7 real-time bus monitor with live cEMI telegram decoding, and instant 1-click workspace switching (*Project & Canvas*, *2D-CAD Hausplan*, *Topology & Filter*, *ETS Diagnostics*).

---

## Workspace Showcase

| 🎨 **1. Visual Blueprint Canvas** | 📐 **2. 2D-CAD Architectural Floorplan** |
|:---:|:---:|
| [![Logic & Blueprint Canvas](docs/screenshots/hero_canvas.png)](docs/screenshots/hero_canvas.png) | [![2D-CAD Floorplan](docs/screenshots/cad_floorplan.png)](docs/screenshots/cad_floorplan.png) |
| *Visual function block wiring, MDT hardware KOs, live minimap, room portals & 24/7 bus monitor.* | *Interactive architectural CAD editor, orthogonal wall snapping, doors, windows & live KNX widgets.* |
| 🌐 **3. Topology & Coupler Filters** | 🔍 **4. ETS Diagnostics & Addressing** |
| [![KNX Topology & Filter Tables](docs/screenshots/topology_workspace.png)](docs/screenshots/topology_workspace.png) | [![ETS Diagnostics](docs/screenshots/ets_diagnostics.png)](docs/screenshots/ets_diagnostics.png) |
| *Hierarchical areas & lines, automatic 8192-byte coupler bitmasks, bus load modeling & integrity score.* | *Point-to-point line scanner (16x16 matrix), programming mode locator & direct physical address flasher.* |

---

## Table of Contents

- [The Four Primary Workspaces](#the-four-primary-workspaces)
  - [1. Project & Canvas (Visual Logic & Blueprint Wiring)](#1-project--canvas-visual-logic--blueprint-wiring)
  - [2. 2D-CAD Architectural Floorplan (Walls, Openings & Live Widgets)](#2-2d-cad-architectural-floorplan-walls-openings--live-widgets)
  - [3. Topology & Filters (Areas, Lines, Filter Tables & Coupler Health)](#3-topology--filters-areas-lines-filter-tables--coupler-health)
  - [4. ETS Diagnostics & Addressing (Line Scanner, Wizard & Flasher)](#4-ets-diagnostics--addressing-line-scanner-wizard--flasher)
- [Project Management, Filesystem & Storage (~/.konfix)](#project-management-filesystem--storage-konfix)
- [Additional Core Features](#additional-core-features)
  - [Professional Bus Monitor & Telegram Recorder (TP Bus Load & ETS Formats)](#professional-bus-monitor--telegram-recorder-tp-bus-load--ets-formats)
  - [Project Comparison & Revision Diff (Project Diff & Selective Merge)](#project-comparison--revision-diff-project-diff--selective-merge)
  - [Differential Programming Engine & KNX Data Secure (TP)](#differential-programming-engine--knx-data-secure-tp)
  - [Parameter Memory Mapping & LoadedImage Patching](#parameter-memory-mapping--loadedimage-patching)
  - [KNX Datapoint Type (DPT) Registry & Input Validation](#knx-datapoint-type-dpt-registry--input-validation)
  - [KoNfiX KNX Sniffer & Transparent Proxy (knx_sniffer)](#konfix-knx-sniffer--transparent-proxy-knx_sniffer)
  - [Visual Wiring (Blueprint Approach for Hardware Devices)](#visual-wiring-blueprint-approach-for-hardware-devices)
  - [Native .knxprod Catalog & Dynamic ETS Parameter/KO Engine](#native-knxprod-catalog--dynamic-ets-parameterko-engine)
  - [Autonomous NOAA Astro Engine & Weather Station](#autonomous-noaa-astro-engine--weather-station)
  - [Studio Lighting Console & DPT 18.001 Scenes](#studio-lighting-console--dpt-18001-scenes)
  - [Complete .knxproj Roundtrip Export (ETS 5 & ETS 6.2 Schema 23)](#complete-knxproj-roundtrip-export-ets-5--ets-62-schema-23)
  - [KNX IP Secure Live Gateway & Session Management](#knx-ip-secure-live-gateway--session-management)
  - [Model Context Protocol (MCP) & AI Integration](#model-context-protocol-mcp--ai-integration)
- [System Architecture](#system-architecture)
- [Quickstart Guide](#quickstart-guide)
- [Development Mode & Testing](#development-mode--testing)
- [Project Structure](#project-structure)
- [Documentation & License](#documentation--license)

---

## The Four Primary Workspaces

The header features a clean, modern three-zone layout (Left: Branding, key metrics, quick-save & central "Project & ETS" menu; Center: Centered workspace switcher; Right: Contextual tools, language switcher & combined Gateway/Core status):

```
┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ [K] KoNfiX (KNX)                │ [ Canvas │ Hausplan │ Topologie │ Diagnose ] │ [⚡ Auto-GA] [▶ Sim]   │
│     Residential • 436 GAs       │                                              │ [🇬🇧 EN ▾]             │
│     [💾 Save] [Project & ETS ▾] │                                              │ [● KNX: 192.168.1.50] │
└────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

### 1. Project & Canvas (Visual Logic & Blueprint Wiring)
* **Visual Function Blocks (React Flow):**
  * *Lighting Control:* Dimmers, switches, staircase timers, master-off.
  * *Automatic Blinds / Shutters:* Travel time calibration, slat positioning, solar elevation tracking.
  * *Astro Solar Shading:* Autonomous facade shading tracking sun azimuth & elevation without cloud dependence.
  * *Light Scenes:* 8 ambient moods per room with DPT 18.001 multi-signal distribution.
  * *Universal Logic Gates:* AND, OR, XOR, NOT, NAND, NOR, RS-Flip-Flop with live status LEDs.
  * *Weekly Timers:* Schedules for Mon–Sun with minute precision.
  * *Threshold Switches:* Configurable switching hysteresis for illuminance, wind, or temperature.
* **Blueprint Hardware Blocks (`KnxDeviceBlockNode`):**
  * Place physical KNX devices (e.g. MDT Glass Push Button, Dimming Actuator) directly onto the canvas.
  * Every communication object (KO) appears as an interactive pin (Inputs / Outputs).
  * Draw a wire from a push button pin to an actuator pin — the system automatically generates and assigns the proper group address in the background!
* **Room Portals for Cross-Room Connections (`RoomPortalNode`):**
  * Connections across room boundaries (e.g., push button in living room controls dimmer in distribution board, or outdoor weather station broadcasts to bedroom blinds) are represented on both canvases as elegant **Portal Pills**.
  * Displays target room badge (e.g. `📍 Distribution Cabinet`), device name, channel label, and group address.
  * **Interactive Jump Navigation:** Clicking the jump button instantly switches the room tab to the destination room and highlights the connected device!
* **Intelligent Signal Flow Auto-Layout:**
  * **Barycentric Row Alignment (Swimlanes):** Connected partners (Inputs/Sensors left ➔ Function blocks center ➔ Actuators/Portals right) align dynamically with connected terminal pins on the same horizontal axis.
  * **Crossing-Free Wires:** Connections run straight horizontally from left to right instead of diagonal wire tangles.
  * **Persistent Layout Protection:** Custom and auto-calculated node positions are strictly preserved across live bus telegrams, parameter updates, and wire connections/deletions without snapping back to initial import coordinates.
  * **Zero-Latency Wire Deletion (`/api/wiring/disconnect-batch`):** Optimistic 0ms single and multi-wire disconnection via corner-pin delete badges (`×`), keyboard shortcuts (`Delete` / `Backspace`), or the KO management modal.
  * **Organized Staging Area:** Unconnected devices or blocks are neatly stacked in a clean grid below the active signal chains.
* **Room & Floor Navigation & Responsive Mobile UI:** Floor navigation (Ground Floor, Upper Floor, Basement, Outdoor) with cleanly separated working areas, responsive slide-over drawers, and a dedicated mobile bottom navigation bar (`MobileBottomNav`).

---

### 2. 2D-CAD Architectural Floorplan (Walls, Openings & Live Widgets)
* **Architectural Blueprint CAD Construction (`CadCanvas`):**
  * **Interactive Vector Drawing:** Draw exterior walls (24cm / 36cm) and interior partition walls (12cm / 17.5cm) with 5cm grid snapping.
  * **90° Orthogonal & Vertex Snapping:** Walls automatically align to horizontal/vertical axes and magnetize to existing wall endpoints for watertight polygons.
  * **DIN Openings:** Insert doors with realistic DIN swing arc graphics (flippable left/right) and windows with multi-pane architectural styling.
  * **Tracing Template Overlay:** Import architectural drawings (PNG, JPEG, SVG) as a blueprint tracing template with adjustable background opacity and scale calibration.
* **Autonomous Room Zone Area Calculation (Shoelace Formula):**
  * Define room boundaries to automatically calculate exact living space areas in square meters ($m^2$) using the geometric Shoelace formula.
* **Interactive Live KNX Floorplan Widgets:**
  * **Direct Hardware Binding:** Place Lights, Blinds, HVAC Thermostats, and Sockets directly into room plans.
  * **Live KNX Bus Triggers:** Click widgets to send real-time `GroupValue_Write` telegrams directly over the KNX IP Secure connection.
  * **WebSocket State Sync:** Widget icons dynamically reflect the true physical state of the building based on incoming cEMI telegrams.
* **Dual Interaction Modes:**
  * **CAD-Editor Mode:** Complete architectural drafting toolbox for walls, doors, windows, and widget positioning.
  * **Live-Bedienung Mode:** Distraction-free, clean architectural visualization for wall-mounted touch tablets and daily building operation.

---

### 3. Topology & Filters (Areas, Lines, Filter Tables & Coupler Health)
* **Hierarchical KNX Topology:**
  * Management of areas (0..15) and lines (x.0..x.15).
  * Support for multiple transmission media: **TP** (Twisted Pair), **IP** (KNXnet/IP Routing), **RF** (Radio Frequency).
  * Automatic detection and reconstruction of line topology during `.knxproj` imports.
* **Deterministic 8192-Byte Filter Table Calculation:**
  * Line couplers and IP routers isolate sublines from the main line to prevent bus overload.
  * The engine analyzes the visual canvas wiring and project group addresses automatically:
    * **Forward (`Bit = 1`):** When a group address is required both on the subline and externally (on other lines or consumed by 24/7 server canvas blocks).
    * **Filter / Block (`Bit = 0`):** Purely line-internal telegrams are filtered at the coupler boundary, reducing main line bus load by up to 95%.
* **Topologie-Integrität & Coupler Health Dashboard:**
  * **0–100% Topology Health Score:** Live evaluation of hierarchical line consistency, isolated devices, and routing issues.
  * **Cross-Line Filter Validation:** Proactively detects group addresses communicating across coupler boundaries that are erroneously blocked by line couplers (`blocked_cross_line_gas`), displaying actionable warning badges.
  * **Line Bandwidth & Bus Load Modeling:** Live table displaying medium (TP/IP), device density, communication object counts, and estimated relative bus load (Optimal, Normal, High).
* **Selectable Coupler Modes:**
  * *Filter (Normal):* Fully automatic protection mode according to calculated filter table.
  * *Route / Forward (Diagnostics):* All telegrams pass unfiltered (ideal for commissioning and troubleshooting).
  * *Block:* All inter-line traffic is completely blocked at the coupler.
* **Manual Overrides & Hardware Export:**
  * 1-click manual bypass per group address.
  * **`.bin` Export:** Download the real 8192-byte binary file (65,536 bits representing $0/0/0$ to $31/7/255$) ready for line coupler programming.
* **Device Migration:**
  * Move physical devices to a different line with a single click.
  * The system automatically allocates the next free physical address on the destination line (e.g., `1.2.1`).

---

### 4. ETS Diagnostics & Addressing (Line Scanner, Wizard & Flasher)
* **255-Address Matrix (16x16 Line Scan):**
  * Fast line scan of all physical addresses on a line (e.g. `1.1.1` to `1.1.255`).
  * Color-coded states: *Occupied* (green), *Free* (dark grey), *Programming Mode* (pulsing red).
  * Measures round-trip time (RTT in ms), mask version, and manufacturer ID.
* **Address Collision Detection:**
  * Real-time audit cross-checking the project database against live bus scan responses.
  * Displays an interactive warning banner detailing colliding devices with 1-click navigation to the conflict.
* **Optical Device Locator (LED Blinking):**
  * Trigger 5-second LED blinking on the target device via KNX management cEMI directly from the inspector to locate devices in crowded cabinets.
* **Dual-Mode Physical Address Programming:**
  * **Method 1 (Standard):** Programming button detection with automatic broadcast verification and multi-device interlock safety.
  * **Method 2 (Hardware Wizard):** Direct programming by **6-Byte KNX Serial Number** (`A_IndividualAddress_SerialNumber_Write`) — program addresses without pressing physical buttons!
* **Integrated Physical Address Flasher:**
  * Program physical addresses directly from the web interface (`A_IndividualAddress_Write`) followed by clean automatic restart (`A_Restart`).

---

## Project Management, Filesystem & Storage (~/.konfix)

KoNfiX features a native, structured filesystem storage engine and operates completely independent of cloud services.

### Default Directory Structure
By default, all project data is managed locally in the user's home directory under `~/.konfix/`:
```
~/.konfix/
├── projects/              # Complete KNX project files (*.konfix) & ETS asset bundles
│   ├── Residential.konfix
│   └── Residential.assets.zip
├── views/                 # Saved UI view states (*.view.json)
│   └── Residential.view.json
├── catalog.db             # High-performance SQLite hardware catalog
├── backups/               # Rate-limited & auto-pruned project backups (max 10 per project)
└── settings.json          # Global path, online catalog URL & auto-save configuration
```

### Project Actions & Menu
* **Quick Save (`Ctrl + S` / `Cmd + S`) & Non-Blocking Auto-Save:**
  * Dedicated button in the header, standard keyboard shortcut, or continuous background **Auto-Save** (`tokio::spawn`) on canvas and parameter modifications.
  * Writes the current project status deterministically and atomically to `~/.konfix/projects/<ProjectName>.konfix` using high-speed compact JSON serialization.
  * Automatically preserves raw ETS manufacturer catalog payloads and certificates in `<ProjectName>.assets.zip` for lossless `.knxproj` roundtrips and automatic dynamic KO enrichment on startup.
  * **Smart Backup Rotation:** Creates rate-limited backup snapshots (at most once every 15 minutes per project) and automatically prunes older snapshots to retain the 10 most recent `.bak` files.
  * Displays the last saved timestamp in the header with animated success feedback.
* **Open & Switch Projects (`OpenProjectModal`):**
  * Overview of all available `.konfix` projects with rich metadata (device count, group addresses, file size, modification date).
  * 1-click project switching without restarting the backend daemon.
  * Create new projects from scratch or templates.
* **Storage Directory & Settings (`StorageSettingsModal`):**
  * The storage location can be customized at runtime (e.g., pointing to a Nextcloud folder, Git repo, or network NAS share).
  * Optional 1-click migration moving all existing projects and catalogs to the new target folder.
  * Toggle continuous **Auto-Save** on canvas modifications.
* **Persistent View State (`views/`):**
  * Restores your exact workspace (*Canvas*, *Topology*, or *Diagnostics*) and last active room tab when reopening a project.

---

## Additional Core Features

### Professional Bus Monitor & Telegram Recorder (TP Bus Load & ETS Formats)
* **High-Capacity Ring Buffer (50,000 Telegrams):**
  * Persistent in-memory ring buffer with complete session management (**REC**, **PAUSE**, **STOP**) and buffer purge.
  * Real-time WebSocket streaming (`/ws/bus`) with sub-millisecond response latency.
* **Physical TP Frame Bus Load Calculator (`TpFrameLoadCalculator`):**
  * Models the exact timing characteristics of KNX Twisted Pair at **9,600 Baud**:
    $$\text{Bit-Dauer} = \frac{1}{9600} \text{ s} \approx 104.17\,\mu\text{s}$$
  * Accounts for **11 bits per UART character** (1 start bit, 8 data bits, 1 even parity bit, 1 stop bit) plus the mandatory **50-bit inter-frame pause** between successive telegrams.
  * Provides a dynamic sliding-window bus load gauge (% of max theoretical throughput) with peak load monitoring (`peak_bus_load_percent`) and color-coded status badges (Optimal, Normal, High).
* **Multi-Parameter Wildcard Filter Matrix:**
  * Real-time filtering by source address (e.g. `1.1.*`), destination group address (e.g. `4/0/*`), service type (`GroupValue_Write`, `GroupValue_Read`, `GroupValue_Response`), transmission priority (`System`, `Urgent`, `Normal`, `Low`), and Datapoint Type (DPT).
* **Standardized ETS XML & CSV Interoperability:**
  * **ETS `<KNXMonitor>` XML Format:** Export and import traces fully compatible with official ETS 5 & ETS 6 diagnostic monitors.
  * **ETS CSV Format:** Semicolon-delimited spreadsheet export with timestamps, source/destination names, routing counters, DPTs, and formatted payload values.

### Project Comparison & Revision Diff (Project Diff & Selective Merge)
* **4-Tier Hierarchical Difference Engine:**
  * Compares the active project side-by-side against any local project file (`~/.konfix/projects`), uploaded `.knxproj` archive, or historical revision:
    1. *Topology & Devices:* New, deleted, or relocated devices across areas and lines.
    2. *Group Addresses:* Added, removed, or renamed GAs and DPT mismatches.
    3. *Device Parameters:* Value deviations down to single byte and bitfield parameters.
    4. *KO Associations:* Diverging group address links on communication object level.
* **Selective Merge Matrix (`ProjectCompareModal`):**
  * Visual side-by-side inspection with color-coded diff badges (Green: Added, Red: Deleted, Yellow: Modified).
  * Fine-grained checkbox selection allows cherry-picking specific changes or executing a full atomic merge (`merge_all`).
* **Accessible via Header Menu:**
  * Open directly from the primary navigation bar via *"Projekt & ETS"* -> *"Projekt-Diff & Merge"*.

### Differential Programming Engine & KNX Data Secure (TP)
* **Smart Flashing (Partial Flashing):**
  * Instead of re-transmitting all parameters and address tables upon every small modification, the engine retains an exact snapshot (`DeviceFlashedSnapshot`).
  * Differential dirty detection compares GAs, KO associations, and parameter blocks, transferring only the modified memory bytes (`A_GroupAddressTable_Write`, `A_AssociationTable_Write`, `A_Memory_Write`).
  * Result: Device programming finishes in 1–2 seconds instead of slow ETS transfer cycles!
* **KNX Data Secure on Twisted Pair (TP):**
  * Full implementation of the official field-level security standard (AN159 / ISO 22510).
  * Direct entry of the device **FDSK** (Factory Default Setup Key) with automatic hex/dash format validation.
  * Autonomous generation of cryptographic **Tool Keys** (16 bytes / AES-128).
  * **AES-128-CCM Authenticated Encryption** with 4-byte MAC and 48-bit monotonic sequence counter for replay protection.
* **Asynchronous Tokio Job Queue & Live Drawer:**
  * Sequential queue execution (KNX TP allows only one active point-to-point management session at a time).
  * Floating progress drawer with step-by-step verification, live terminal log, and retry logic.
  * Supported job types:
    * `Partial` (Smart Flash: writes only changed GAs & parameters)
    * `Full` (Complete reprogramming of all tables & memory)
    * `PhysicalAddress` (Programs physical individual address into device)
    * `FilterTable` (Flashes 8192-byte filter table into coupler)
    * `Restart` (Sends `A_Restart` telegram)

### Parameter Memory Mapping & LoadedImage Patching
* **Bit-Accurate Memory Offsets:**
  * Parameters are mapped with exact byte offsets, bit offsets (0..7, where bit 0 is MSB `0x80` as defined in KNX XML Schema 23), and bit widths.
  * Dynamically evaluates parent `<Union>` offsets and standalone memory segments from ETS project files and `.knxprod` catalogs.
* **Authentic `LoadedImage` Reverse-Engineering & Patching:**
  * Decompresses the device's raw-deflate base64 ETS memory image (`LoadedImage`).
  * Locates application parameter segment (Segment 4 / LoadStateMachine 4) via dynamic header detection.
  * Directly patches modified parameter bytes at their exact relative segment offsets (e.g. 28s UP / 26s DOWN shutter travel times at offsets 4 and 6 in MDT AKU-B2UP.03).
  * Automatically recompresses for 100% ETS-compatible roundtrips and differential hardware flashing.
* **UI Memory Badges & Dirty-State Indicators:**
  * The parameter inspector and modal table display memory address badges (e.g. `0x0004 [16 Bit]`).
  * Changed parameters are visually highlighted with modified status chips.

### KNX Datapoint Type (DPT) Registry & Input Validation
* **Full DPT Coverage (KNX Standard 03/07/02):**
  * Centralized DPT registry spanning DPT 1 (boolean switch), DPT 2 (forced control), DPT 3 (dimming/blinds), DPT 5 (8-bit scaling/percent), DPT 6 (8-bit signed), DPT 7 (16-bit unsigned integer), DPT 8 (16-bit signed), DPT 9 (16-bit 2-byte float), DPT 10/11 (time/date), DPT 12/13 (32-bit counter/energy), DPT 14 (32-bit IEEE float), DPT 18 (scene control), and DPT 232 (RGB).
* **Strict Integer & Value Range Protection (`ParameterInputField`):**
  * Prevents input of invalid decimal points (`.` and `,`) or scientific notation (`e`/`E`) on integer-only datapoint types (e.g. DPT 7.005 travel times in seconds).
  * Enforces `min`, `max`, and `step` boundaries with visual warning feedback and arrow key steppers.
* **Interactive Tooltips & Live Bus Monitor Formatting:**
  * Communication object tables show interactive DPT badges with data type, engineering units, and format tooltips (`[Integer]` vs `[Float]`).

### KoNfiX KNX Sniffer & Transparent Proxy (knx_sniffer)
A dedicated, standalone CLI diagnostic utility and transparent proxy ([`crates/knx-core/src/bin/knx_sniffer.rs`](crates/knx-core/src/bin/knx_sniffer.rs)):
* **Autonomous Live Bus Monitoring:**
  * Connects over KNXnet/IP Secure (Diffie-Hellman + AES-128-CCM) directly to any target KNX gateway.
  * Real-time color-coded terminal monitor decoding source IA, destination GA/IA, TPCI, APCI (GroupValue_Write, PropertyValue_Read, Memory_Write, etc.), and parameter hex dumps.
  * Synchronous persistent capture logging to `~/.konfix/ets_debug_capture.log`.
* **Zero Hardcoded IPs & Dynamic Network Discovery:**
  * Gateway target is dynamically resolved via positional argument, `--gw <IP[:PORT]>`, environment variable `KONFIX_GATEWAY_IP`, or active KoNfiX project.
  * Automatically detects the local interface IP via kernel UDP routing (`getsockname`), with `--local-ip` override support.
  * Dynamic keyring and password resolution via CLI flags, environment variables, or automatic directory scans (`~/.konfix/`, `/data/`).
* **Transparent ETS6 Proxy (UDP & TCP Port 3671):**
  * Allows ETS 6 to connect through KoNfiX as a transparent tunnel interface (`KoNfiX KNX Tunnel Proxy`, IA `1.1.250`).
  * **Zero Type Crashes:** Correctly handles Device Management (`0x03`) vs Tunneling (`0x04`) CRD responses and full TCP stream handshakes, completely resolving ETS 6 .NET `InvalidCastException` bugs.
  * Supports Core v2 `SEARCH_REQUEST_EXTENDED` (`0x020B`) discovery.
* **Quickstart:**
  ```bash
  # Dynamically connect to gateway (IP or IP:PORT)
  cargo run --bin knx_sniffer -- 192.168.1.120

  # With telegram filter and specific interface/credentials:
  cargo run --bin knx_sniffer -- 192.168.1.120 --filter 1.1.11 --keyring my.knxkeys --pass secret

  # Or configure via environment variables:
  KONFIX_GATEWAY_IP=192.168.1.120 cargo run --bin knx_sniffer

  # View all CLI options:
  cargo run --bin knx_sniffer -- --help
  ```

### Visual Wiring (Blueprint Approach for Hardware Devices)
Instead of manually typing group addresses into abstract tables:
1. Drag a device from the left sidebar onto the canvas (e.g., an 8-fold dimming actuator).
2. Connect the pin *"Channel A - Switch"* to the output pin of a push button or canvas logic block.
3. KoNfiX allocates a compliant group address in the background, links both communication objects, and visualizes the signal flow in real time.

### Native .knxprod Catalog & Dynamic ETS Parameter/KO Engine
* **Drag & Drop Upload & Online Cloud Catalog (`db.konfix.sduni.de`):**
  * Import original manufacturer `.knxprod` files (MDT, Gira, Theben, ABB, Busch-Jaeger, etc.) via drag & drop, or browse and 1-click import devices directly from the online hardware catalog repository (`https://db.konfix.sduni.de`, `catalog_yaml.rs`).
* **Full Bilingual XML Decoding (DE/EN):**
  * Simultaneously extracts German (`de-DE`) and English (`en-US`) translation tables from manufacturer XML files (`M-xxxx_A-xxxx.xml`) for all parameters, enum dropdown options, and communication objects.
* **Hierarchical ETS `<Dynamic>` State Machine (`knxprod.rs`):**
  * Evaluates arbitrarily nested `<choose>` / `<when>` conditions (`test="1"`, `<9`, `!=0`, space-separated value lists) for conditional parameter visibility (`ParameterConditionBranch`), dynamic channels (`Channel`), and parameter pages (`ParameterBlock`).
  * **Automatic `<Assign>` Synchronization (`ParameterAssignRule`):** Automatically updates dependent target parameters when a master parameter changes, mirroring exact ETS parameter behavior.
  * **Dynamic Communication Object Resolution (`ComObjectDynamicVariant` / `resolve_device_dynamic_kos`):** Dynamically switches a communication object's `function_text`, `object_text`, `dpt`, `object_size`, and active visibility based on the currently selected parameter configuration (e.g., an MDT Glass Push Button II Smart seamlessly switching KO `#0` between *Shutter Up/Down*, *Dimming*, *Setpoint Shift* `DPT 9.002`, and *HVAC Operating Mode*).
* **SQLite Catalog Engine (`catalog.db`):** Pre-seeded with thousands of commercial devices for instant offline parameter lookup.

### Autonomous NOAA Astro Engine & Weather Station
* **Solar Computation:** Calculates solar azimuth ($0^\circ–360^\circ$) and elevation for any latitude/longitude in pure Rust — without internet or cloud APIs.
* **Weather Station Integration:** Direct binding to weather telegrams (e.g., Bresser 7-in-1 for wind speed, outdoor temperature, illuminance in Lux, rain sensor).
* **Automatic Storm Protection:** Drives blinds to protective top position when wind limits are exceeded, locking manual move commands until wind calms.

### Studio Lighting Console & DPT 18.001 Scenes
* **DJ/Studio Faders:** Vertical channel faders with VU meters, bulb visualization, and quick toggles (`MUTE`, `FULL`, `All Off`).
* **Cross-Fade Times:** Smooth transition fading (0.5s to 10.0s) between lighting scenes.
* **KNX DPT 18.001 Compliant:** Store and recall scene numbers 1 through 64.

### Complete .knxproj Roundtrip Export (ETS 5 & ETS 6.2 Schema 23)
* **100% ETS Interoperability & Cryptographic `ets.SigningKey` Signatures:**
  * Exports the complete project (building hierarchy, rooms, topology, areas, lines, devices, communication objects, parameters, and group addresses) into a standard `.knxproj` archive complying strictly with **KNX Association XML Schema 23** (ETS 6.2).
  * Computes SHA-256 XML digests across `0.xml`, `project.xml`, `Catalog.xml`, `Hardware.xml`, `M-xxxx_A-...`, and `UserFiles`, and generates an authentic **`RSA-SHA256` digital signature (`P-xxxx.signature`)** using the official `ets.SigningKey` so exported archives import into ETS 6.2 without integrity warnings.
* **Catalog & Metadata Preservation (`M-xxxx` & `.assets.zip`):**
  * Retains original manufacturer catalog payloads (`Hardware.xml`, `Catalog.xml`, `AppProgram.xml`, icons, and baggages) as well as `ets_project_id`, `ets_guid`, and bus monitor traces (`ets_traces`) intact.
* **Optional ETS6 PBKDF2 Encryption:**
  * Selectable export format: Unencrypted (direct 1-click import into any ETS 5 or 6) or password-protected according to official ETS6 encryption (PBKDF2-HMAC-SHA256, 65,536 iterations, AES-256 ZIP encryption).
* **KNX Data Secure Certificates:**
  * Automatically embeds FDSK device certificates and security tool keys into `project.xml` (`<DeviceCertificates>`).

### KNX IP Secure Live Gateway & Session Management
* **Native KNX IP Secure TCP Client:** Diffie-Hellman key exchange, AES-128-CCM authenticated encryption, and automated keep-alive heartbeats.
* **Automated Keyring Import:** Decrypts password-protected `.knxkeys` keyrings to authenticate against secure gateways.
* **Live Bus Monitor:** Streams bus telegrams via WebSockets (`/ws/bus`) in real time, with manual telegram injection and DPT formatting.

### Model Context Protocol (MCP) & AI Integration
* **Native MCP Server (`tools/knx-mcp`):** 9 standardized KNX tools for Claude Desktop, Cursor, Antigravity, and Gemini CLI.
* **Semantic Group Address Resolution:** Control devices with natural language (e.g., *"Turn on the living room ceiling light"*) without looking up numeric addresses.

---

## System Architecture

```mermaid
flowchart TD
    subgraph Frontend["Web Frontend (React 19 + TypeScript + Vite)"]
        Canvas["1. Project & Canvas (React Flow Wiring)"]
        TopoUI["2. Topology & Filter Table Manager"]
        DiagUI["3. ETS Diagnostics & Address Flasher"]
        Mixer["Studio Light Mixer & Scene Editor"]
        Monitor["Live KNX Bus Monitor (WebSocket)"]
    end

    subgraph RustCore["Rust Core Daemon (knx-core :8080)"]
        Router["Axum REST & WebSocket Server"]
        AutoGA["Auto-GA Routing & Multi-Schema Engine"]
        TopoEng["Topology Manager & 8192-Byte Filter Engine"]
        Sim["Simulator & Multi-Hop Wire Propagation"]
        Astro["Autonomous NOAA Solar Engine"]
        KNXProd["Native .knxprod XML Parser & SQLite Catalog"]
        DiagEng["Diagnostics Manager (Management APDUs)"]
        Secure["KNXnet/IP Secure TCP Tunnel (AES-128-CCM)"]
    end

    subgraph KNXNet["Physical KNX Network"]
        GW["KNX IP Secure Gateway (192.168.1.120:3671)"]
        Coupler["Line Coupler / IP Router (1.1.0)"]
        TP1["Line 1.1 TP (Ground Floor)"]
        TP2["Line 1.2 TP (Upper Floor)"]
        Devs["Sensors, Actuators, Switches & Weather Station"]
    end

    Frontend <-->|REST API & /ws/bus| Router
    Router --> AutoGA
    Router --> TopoEng
    Router --> DiagEng
    Router --> KNXProd
    Router --> Sim
    Sim --> Astro
    Sim <--> Secure
    DiagEng <--> Secure
    Secure <-->|AES-CCM TCP Tunnel| GW
    GW <--> Coupler
    Coupler <--> TP1
    Coupler <--> TP2
    TP1 <--> Devs
    TP2 <--> Devs
```

---

## Quickstart Guide

### Prerequisites
* **Linux, macOS, or Windows**
* **Rust** (Version 1.75+): [rustup.rs](https://rustup.rs/)
* **Bun** or **Node.js** (Version 18+): [bun.sh](https://bun.sh/) / [nodejs.org](https://nodejs.org/)

### 1. Launch with One Command

#### A. Native Desktop Application (Empfohlen)
Start KoNfiX as a standalone native desktop application with a single command:
```bash
./start-desktop.sh
# or:
./start.sh --desktop
```
* Runs the embedded Rust core engine in-process and opens the native OS application window.
* No browser tab, no separate terminal processes, and zero orphaned background servers upon window close.

#### B. Headless Web Daemon (Server / Browser)
Run the headless Axum server and open in your web browser:
```bash
./start.sh
```
Open your browser at:
👉 **[http://localhost:8080](http://localhost:8080)**

### 2. Run with Docker & Docker Compose (Zero Setup)
Alternatively, run KoNfiX containerized with persistent storage and auto-seeding:

```bash
# Start Web UI & Core Backend in background with Docker Compose
docker compose up -d
```
* **Persistent storage:** Stored in the `konfix_data` Docker volume at `/data` (projects, views, `catalog.db`).
* **Web UI & API:** Available at `http://localhost:8080`.
* **KNX Multicast Discovery:** On Linux hosts, uncomment `network_mode: host` in `compose.yaml` for automatic multicast discovery of KNX IP routers.

#### Run KNX Sniffer via Docker
The standalone sniffer utility can also be launched directly via Docker Compose using the `sniffer` profile (runs in `network_mode: host` for full KNXnet/IP multicast & ETS proxy support):

```bash
# Run sniffer targeting your KNX Gateway (IP or IP:PORT)
docker compose --profile sniffer run --rm sniffer 192.168.1.120

# Run with address filter and custom keyring mount
docker compose --profile sniffer run --rm sniffer 192.168.1.120 --filter 1.1.11

# Or supply gateway via environment variable
KONFIX_GATEWAY_IP=192.168.1.120 docker compose --profile sniffer run --rm sniffer
```



---

### 3. Typical Workflow

```mermaid
flowchart LR
    Step1["1. Import Project (.knxproj) or Create New"] --> Step2["2. Wire Devices (Visual Wiring on Canvas)"]
    Step2 --> Step3["3. Inspect Filter Tables & Topology"]
    Step3 --> Step4["4. Live Test & ETS Export (.knxproj)"]
```

1. **Open Project:** Click *Project & ETS* in the header to import an existing `.knxproj` or start with a clean template.
2. **Visual Wiring:** Place lights, blinds, or push buttons on the canvas and connect inputs to outputs. Auto-GA routing creates and links group addresses automatically.
3. **Inspect Topology:** Switch to **Topology & Filters**. Verify the calculated 8192-byte filter table and export the `.bin` bitmask.
4. **Commission & Diagnose:** Switch to **ETS Diagnostics** to detect devices in programming mode and flash their physical addresses.
5. **Export:** Export the project as a fully compliant ETS 5 / ETS 6 `.knxproj` project file.

---

## Development Mode & Testing

### Development with Hot Module Replacement (HMR)

**Terminal 1 — Rust Core Backend:**
```bash
cd crates/knx-core
cargo run
```

**Terminal 2 — React Frontend Dev Server:**
```bash
cd apps/web
bun run dev
```
The Vite development server at `http://localhost:5173` reflects all frontend modifications instantly with HMR and proxies API calls to `:8080`.

### Running Automated Test Suites

**Backend Unit & Integration Tests (91 Tests: 88 Unit + 3 Roundtrip Integration Tests):**
```bash
cargo test --workspace
```
*Validates PBKDF2 key derivation, full ETS 6.2 `.knxproj` import/export roundtrips with RSA-SHA256 signature verification, filesystem persistence (~/.konfix), backup rate-limiting & pruning, Auto-GA routing, collision protection, hierarchical ETS `<Dynamic>` parameter & KO resolution, NOAA solar mathematics, 8192-byte filter table bitmasks, line scanning, KNX Data Secure TP encryption, differential dirty-state detection, LoadedImage memory patch verification, KNX DPT formatting, telegram recorder ring buffer, TP bus load modeling, project diff & selective merge, and signal propagation.*

**Frontend Typecheck & Production Build:**
```bash
cd apps/web
bun run build
```

---

## Project Structure

```
.
├── ~/.konfix/                  # User data directory (projects, views, catalogs)
│   ├── projects/               # Saved *.konfix project files & *.assets.zip bundles
│   ├── views/                  # UI view states (*.view.json)
│   ├── catalog.db              # SQLite hardware catalog
│   ├── backups/                # Rate-limited & auto-pruned project backups (max 10)
│   └── settings.json           # Path, online catalog URL & storage settings
├── crates/
│   └── knx-core/               # Rust Core Backend & KNX Daemon
│       ├── src/
│       │   ├── bin/
│       │   │   └── knx_sniffer.rs  # Standalone KNXnet/IP Sniffer & ETS6 Proxy
│       │   ├── model.rs        # Core data structures (Project, Devices, Dynamic KOs, Topology, Blocks)
│       │   ├── storage.rs      # Filesystem manager (~/.konfix), .assets.zip & backup pruning engine
│       │   ├── topology.rs     # Topology manager, 8192-byte filter table engine & coupler health
│       │   ├── auto_ga.rs      # Multi-schema auto-GA routing (Floor/Trade/Function)
│       │   ├── diagnostics.rs  # ETS diagnostics, line scan, collisions & address flasher
│       │   ├── programming.rs  # Differential job manager & smart flashing
│       │   ├── data_secure.rs  # KNX Data Secure on TP (FDSK, Tool Key, AES-128-CCM)
│       │   ├── knxprod.rs      # Native .knxprod XML parser, <Dynamic> engine & SQLite catalog
│       │   ├── catalog_yaml.rs # High-performance YAML catalog parser & online catalog sync
│       │   ├── dpt.rs          # Central KNX Datapoint Type (DPT) definitions & formatters
│       │   ├── recorder.rs     # Telegram ring buffer, TP bus load calculator & ETS XML/CSV export
│       │   ├── project_compare.rs # Hierarchical project compare & selective revision merge
│       │   ├── astro.rs        # Autonomous NOAA solar position & azimuth calculation
│       │   ├── simulator.rs    # Signal propagation (FIFO queue, max 48 hops)
│       │   ├── knx_secure.rs   # KNXnet/IP Secure TCP client (AES-128-CCM)
│       │   ├── knxnet_ip.rs    # cEMI management & telegram protocol stack
│       │   ├── keyring.rs      # .knxkeys XML decryption
│       │   ├── ets_import.rs   # ETS6 .knxproj decryptor (PBKDF2) & XML parser
│       │   ├── ets_export.rs   # 100% Schema 23 .knxproj export, RSA-SHA256 signer & CSV/XML exporters
│       │   ├── server.rs       # Axum REST API, WebSocket (/ws/bus) & static file server
│       │   └── main.rs         # Daemon entry point & auto-connect
│       ├── tests/
│       │   └── test_roundtrip.rs # Full ETS 6.2 .knxproj import/export roundtrip integration tests
│       └── Cargo.toml
├── apps/
│   └── web/                    # React 19 Frontend
│       ├── src/
│       │   ├── i18n/           # Native i18n context (DE/EN) & translations
│       │   ├── utils/          # DPT registry & validation helpers (dptRegistry.ts)
│       │   ├── components/
│       │   │   ├── canvas/     # FlowCanvas & custom blueprint nodes
│       │   │   ├── topology/   # Topology & filter table workspace
│       │   │   ├── diagnostics/# Diagnostics matrix, collisions & line scan workspace
│       │   │   ├── compare/    # Side-by-side project compare & revision merge modal
│       │   │   ├── storage/    # Project & path management modals
│       │   │   ├── programming/# Flashing job drawer
│       │   │   ├── devices/    # .knxprod catalog, KO & parameter modals, ParameterInputField, Data Secure
│       │   │   ├── scenes/     # Studio lighting mixer modal
│       │   │   ├── layout/     # Header with workspace switcher, room tabs & menus
│       │   │   ├── inspector/  # Block, device & auto-GA inspector
│       │   │   └── monitor/    # Live KNX telegram monitor with TP load gauge & filter matrix
│       │   ├── services/       # REST API client & bus monitor hooks
│       │   └── types/          # TypeScript definitions (knx.ts, topology.ts, storage.ts)
│       └── package.json
├── src-tauri/                  # Tauri v2 Native Desktop Application
│   ├── src/                    # Desktop entry, embedded Tokio runtime & lifecycle
│   ├── capabilities/           # Window permissions & desktop security configuration
│   ├── icons/                  # Multi-platform application icons (.icns, .ico, PNGs)
│   ├── tauri.conf.json         # Window framing, bundle metadata & build settings
│   └── Cargo.toml              # Desktop crate dependencies (tauri, wry, tao, knx-core)
├── database/                   # SQLite seed database (catalog.sql)
├── docs/                       # Official ETS 6.2 XML Schema 23 specifications
├── tools/
│   ├── bump-version.sh         # CalVer version bumper and synchronizer
│   └── knx-mcp/                # Model Context Protocol (MCP) server for AI assistants
├── CHANGELOG.md                # Detailed version history
├── LICENSE                     # GNU Affero General Public License v3 (AGPLv3)
├── start.sh                    # Headless server & CLI startup script
├── start-desktop.sh            # 1-click native desktop application launcher
└── konfix.desktop              # Linux application menu launcher entry
```

---

## Documentation & License

* [CHANGELOG.md](CHANGELOG.md): Complete release notes and version history.
* [LICENSE](LICENSE): GNU Affero General Public License v3 (AGPLv3).
* [`docs/Project Schema23 v01.00.00.pdf`](docs/Project%20Schema23%20v01.00.00.pdf): Official KNX Association Schema 23 manual for ETS 6.2.
