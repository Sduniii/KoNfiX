# Workspaces & Visual Wiring

[← Back to README](../README.md)

The KoNfiX header uses a three-zone layout (Left: branding, key metrics, quick-save & central **Project & ETS** menu; Center: workspace switcher; Right: contextual tools, language switcher & combined Gateway/Core status):

```text
┌────────────────────────────────────────────────────────────────────────────────────────────────────────┐
│ [K] KoNfiX (KNX)                │ [ Canvas │ Hausplan │ Topologie │ Diagnose ] │ [⚡ Auto-GA] [Live]   │
│     Residential • 436 GAs       │                                              │ [🇬🇧 EN ▾]             │
│     [💾 Save] [Project & ETS ▾] │                                              │ [● KNX: 192.168.1.50] │
└────────────────────────────────────────────────────────────────────────────────────────────────────────┘
```

---

## 1. Project & Canvas (Visual Logic & Blueprint Wiring)

![Logic & Blueprint Canvas](screenshots/hero_canvas.png)

* **Visual Function Blocks (React Flow):**
  * *Lighting Control:* Dimmers, switches, staircase timers, master-off.
  * *Automatic Blinds / Shutters:* Travel time calibration, slat positioning, solar elevation tracking.
  * *Astro Solar Shading:* Autonomous facade shading tracking sun azimuth & elevation without cloud dependence.
  * *Light Scenes:* 8 ambient moods per room with DPT 18.001 multi-signal distribution.
  * *Universal Logic Gates:* `AND`, `OR`, `XOR`, `NOT`, `NAND`, `NOR`, `RS-Flip-Flop` with live status LEDs.
  * *Weekly Timers:* Schedules for Mon–Sun with minute precision.
  * *Threshold Switches:* Configurable switching hysteresis for illuminance, wind, or temperature.
* **Blueprint Hardware Blocks (`KnxDeviceBlockNode`):**
  * Place physical KNX devices (e.g., Push Button Sensors, Dimming Actuators) directly onto the canvas.
  * Every communication object (KO) can be toggled via the `+ Pin` picker popover right next to the button (Inputs on the left, Outputs on the right in deterministic order).
  * Draw a wire from a push button pin to an actuator pin — the system automatically generates and assigns the proper group address in the background.
* **Room Portals for Cross-Room Connections (`RoomPortalNode`):**
  * Cross-room connections (e.g., push button in living room controlling an actuator in the distribution board, or an outdoor weather station broadcasting to bedroom blinds) appear on both canvases as interactive **Portal Pills**.
  * Displays target room badge, device name, channel label, and group address with 1-click jump navigation to the destination room.
* **n8n-Style Ergonomics, Focus Highlighting & Multi-Select:**
  * Smooth zoom & pan with **Select / Hand (Pan)** tool toggle, `Alt`/`Space` shortcuts, optional `16px` grid snapping, and an organic **Bezier / Orthogonal** wire routing switch.
  * Selecting a node highlights incoming wires (sky) and outgoing wires (amber) while dimming unrelated paths; labels and live badges remain cleanly layered above focused lines.
  * **Multi-Select & Group Drag:** Marquee box selection or `Ctrl`/`Shift`+Click with synchronized multi-node dragging and batched delta position persistence (`PATCH /api/project/positions`).
* **Live Bus Telemetry on Wires:**
  * Toggleable **`Live`** indicator in the canvas toolbar (`konfix_wire_live_telegrams`) displays the current formatted value directly inside each GA badge, triggers a short light pulse along the wire on arrival, and shows a mini-history of the last 5 telegrams on hover or selection.
* **Intelligent Signal Flow Auto-Layout:**
  * **Barycentric Row Alignment (Swimlanes):** Connected partners (Inputs/Sensors left → Function blocks center → Actuators/Portals right) align dynamically with connected terminal pins for crossing-free horizontal wire routes.
  * **Zero-Latency Wire Deletion (`/api/wiring/disconnect-batch`):** Single and multi-wire disconnection via corner-pin delete badges (`×`), `Delete` / `Backspace`, or the KO management modal.
* **Room & Floor Navigation & Responsive Mobile UI:** Floor hierarchy (Ground Floor, Upper Floor, Basement, Outdoor), slide-over drawers, and bottom navigation bar (`MobileBottomNav`).

### Visual Wiring (3-Step Blueprint Workflow)

Instead of manually typing group addresses into abstract tables:
1. Drag a device or channel from the left sidebar onto the canvas (e.g., a multi-channel dimming actuator).
2. Connect a push button or logic output pin to the actuator input pin.
3. KoNfiX allocates a compliant group address via Auto-GA in the background, links both communication objects, and visualizes the live signal flow immediately.

---

## 2. 2D-CAD Architectural Floorplan (Walls, Openings & Live Widgets)

![2D-CAD Floorplan](screenshots/cad_floorplan.png)

* **Architectural Blueprint CAD Construction (`CadCanvas`):**
  * **Interactive Vector Drawing:** Draw exterior walls (24 cm / 36 cm) and interior partition walls (12 cm / 17.5 cm) with 5 cm grid snapping.
  * **90° Orthogonal & Vertex Snapping:** Walls align to horizontal/vertical axes and magnetize to existing wall endpoints for watertight polygons.
  * **DIN Openings:** Doors with DIN swing arc graphics (flippable left/right) and windows with multi-pane styling.
  * **Tracing Template Overlay:** Import architectural drawings (PNG, JPEG, SVG) with adjustable opacity and scale calibration.
* **Autonomous Room Area Calculation:** Automatically computes room area in square meters ($\text{m}^2$) from room boundary polygons using the Shoelace formula.
* **Interactive Live KNX Floorplan Widgets:**
  * Place Lights, Blinds, HVAC Thermostats, and Sockets directly inside room plans.
  * Clicking widgets dispatches real-time `GroupValue_Write` telegrams; icons update dynamically via WebSocket cEMI telemetry.
* **Dual Interaction Modes:** *CAD Editor Mode* for drafting and *Live Operation Mode* for wall-mounted tablets and daily control.

---

## 3. Topology & Filters (Areas, Lines, Filter Tables & Coupler Health)

![KNX Topology & Filter Tables](screenshots/topology_workspace.png)

* **Hierarchical KNX Topology:**
  * Manage areas (`0..15`) and lines (`x.0..x.15`) across **TP** (Twisted Pair), **IP** (KNXnet/IP Routing), and **RF** (Radio Frequency).
  * Automatic topology detection and reconstruction during `.knxproj` imports.
* **Deterministic 8192-Byte Filter Table Calculation:**
  * **Forward (`Bit = 1`):** Group addresses required externally across lines or consumed by server-side canvas blocks.
  * **Filter / Block (`Bit = 0`):** Purely line-internal telegrams blocked at the coupler boundary, reducing main-line bus load.
* **Topology Integrity & Coupler Health Dashboard:**
  * **0–100% Topology Health Score:** Evaluates line consistency, isolated devices, and routing issues.
  * **Cross-Line Filter Validation:** Proactively flags group addresses erroneously blocked across coupler boundaries (`blocked_cross_line_gas`).
  * **Line Bandwidth & Bus Load Modeling:** Displays medium, device density, communication object counts, and estimated relative bus load.
* **Selectable Coupler Modes & `.bin` Export:**
  * Switch couplers between *Filter (Normal)*, *Route / Forward (Diagnostics)*, and *Block*; set per-GA manual overrides; download the real **8192-byte** `.bin` filter bitmap (`0/0/0` to `31/7/255`).
* **1-Click Device Migration:** Move devices to another line with automatic allocation of the next free individual address (e.g., `1.2.1`).

---

## 4. ETS Diagnostics & Addressing (Line Scanner, Wizard & Flasher)

![ETS Diagnostics](screenshots/ets_diagnostics.png)

* **255-Address Matrix (16×16 Line Scan):**
  * Scan all individual addresses on a line (`x.y.1` to `x.y.255`) with color-coded status: *Occupied* (green), *Free* (slate), *Programming Mode* (pulsing red).
  * Reports round-trip time (RTT in ms), mask version, and manufacturer ID.
* **Address Collision Detection:** Cross-checks the project database against live bus scan responses with direct navigation to conflicting devices.
* **Optical Device Locator:** Trigger 5-second LED blinking on target devices via KNX management cEMI.
* **Dual-Mode Individual Address Programming & Restart:**
  * **Method 1 (Standard):** Programming button detection with broadcast verification and multi-device interlock safety.
  * **Method 2 (Serial Number Wizard):** Direct programming via 6-byte KNX serial number (`A_IndividualAddress_SerialNumber_Write`) without pressing physical buttons, followed by `A_Restart`.
