# KoNfiX — The Visual KNX Configurator

[![Rust](https://img.shields.io/badge/Rust-1.75+-orange.svg?logo=rust)](https://www.rust-lang.org/)
[![React](https://img.shields.io/badge/React-19.0-blue.svg?logo=react)](https://react.dev/)
[![TypeScript](https://img.shields.io/badge/TypeScript-5.7-blue.svg?logo=typescript)](https://www.typescriptlang.org/)
[![Vite](https://img.shields.io/badge/Vite-8.3+-purple.svg?logo=vite)](https://vitejs.dev/)
[![Tauri](https://img.shields.io/badge/Tauri-v2-blue?logo=tauri)](https://tauri.app/)
[![Tests](https://img.shields.io/badge/Tests-96%20passed-brightgreen.svg)](crates/knx-core/tests/test_roundtrip.rs)
[![Platform](https://img.shields.io/badge/Platform-Linux%20|%20Windows%20|%20macOS-lightgrey.svg)](https://github.com/Sduniii/KoNfiX/releases)
[![KNX IP Secure](https://img.shields.io/badge/KNX-IP%20Secure%20(TCP)-green.svg)](https://www.knx.org/)
[![KNX Data Secure](https://img.shields.io/badge/KNX-Data%20Secure%20(TP)-emerald.svg)](https://www.knx.org/)
[![Storage ~/.konfix](https://img.shields.io/badge/Storage-~%2F.konfix-cyan.svg)](docs/storage-and-projects.md)
[![License](https://img.shields.io/badge/License-AGPLv3-blue.svg)](LICENSE)

A modern, cross-platform, open-source alternative to classical ETS (Engineering Tool Software).

Instead of typing thousands of group addresses into abstract tabular matrices, **KoNfiX** lets you wire your KNX installation visually with function blocks and physical device pins, plan rooms in an interactive 2D-CAD floorplan, manage coupler filter tables, flash devices differentially with **KNX Data Secure**, and export 100% compliant ETS 5 / ETS 6.2 `.knxproj` projects — stored locally in `~/.konfix/`.

<p align="center">
  <img src="docs/screenshots/hero_canvas.png" alt="KoNfiX — Visual KNX Configurator Blueprint Canvas, Room Portals & Live Bus Monitor" width="100%" />
</p>

---

## Workspace Showcase

| 🎨 **1. Visual Blueprint Canvas** | 📐 **2. 2D-CAD Architectural Floorplan** |
|:---:|:---:|
| [![Logic & Blueprint Canvas](docs/screenshots/hero_canvas.png)](docs/screenshots/hero_canvas.png) | [![2D-CAD Floorplan](docs/screenshots/cad_floorplan.png)](docs/screenshots/cad_floorplan.png) |
| *Visual function blocks, device pins, room portals, live wire telemetry & 24/7 bus monitor.* | *Orthogonal wall snapping, DIN doors/windows, area calculation & live KNX control widgets.* |
| 🌐 **3. Topology & Coupler Filters** | 🔍 **4. ETS Diagnostics & Addressing** |
| [![KNX Topology & Filter Tables](docs/screenshots/topology_workspace.png)](docs/screenshots/topology_workspace.png) | [![ETS Diagnostics](docs/screenshots/ets_diagnostics.png)](docs/screenshots/ets_diagnostics.png) |
| *Areas & lines, 8192-byte filter bitmasks, bus load modeling & topology health score.* | *16×16 line scanner, collision audit, optical LED locator & serial-number address flasher.* |

---

## Key Highlights

* **Visual Wiring & Auto-GA Routing:** Connect push buttons, actuators, and logic blocks directly on the canvas — KoNfiX allocates compliant group addresses and links communication objects automatically. → [Workspaces & Visual Wiring](docs/workspaces.md)
* **Live Wire Telemetry & Bus Monitor:** Track real-time telegram values, arrival light pulses, and the last 5 telegrams directly on canvas wires alongside a 50k-entry WebSocket bus monitor. → [Features](docs/features.md)
* **ETS `.knxproj` & `.knxprod` Interoperability:** Import manufacturer `.knxprod` catalogs and encrypted ETS6 projects, edit dynamic ETS parameters (`LoadedImage` bit-accurate patching), and export signed ETS 6.2 Schema 23 archives. → [Features](docs/features.md)
* **KNX IP Secure & Data Secure (TP):** Built-in AES-128-CCM secure IP tunneling (`.knxkeys` keyring import) and differential flashing with FDSK / Tool Key management. → [Features](docs/features.md)
* **Local-First Persistence (`~/.konfix/`):** Human-readable `.konfix` projects, SQLite catalog cache, persistent workspace view states, and automatic backup rotation. → [Storage & Projects](docs/storage-and-projects.md)
* **Autonomous Control & AI Ready:** Cloud-free NOAA solar shading engine, studio lighting mixer (DPT 18.001), standalone `knx_sniffer` ETS proxy, and MCP server for AI assistants. → [Tools & Integrations](docs/tools-and-integrations.md)

---

## Quickstart

### Prerequisites
* **Linux, macOS, or Windows**
* **Rust** 1.75+ ([rustup.rs](https://rustup.rs/)) & **Bun** or **Node.js** 18+ ([bun.sh](https://bun.sh/) / [nodejs.org](https://nodejs.org/))

### Option A — Native Desktop Application (Recommended)

```bash
./start-desktop.sh
# or:
./start.sh --desktop
```

Runs the embedded Rust core in-process inside a standalone Tauri v2 desktop window.

### Option B — Headless Web Daemon

```bash
./start.sh
```

Open **[http://localhost:8080](http://localhost:8080)** in your browser.

### Option C — Docker Compose (Zero Setup)

```bash
docker compose up -d
```

Starts the web UI and core daemon at `http://localhost:8080` with persistent storage in the `konfix_data` volume (`/data`). For multicast gateway discovery on Linux hosts, enable `network_mode: host` in `compose.yaml`.

---

## Typical Workflow

```mermaid
flowchart LR
    Step1["1. Import .knxproj or Create Project"] --> Step2["2. Wire Devices Visually on Canvas"]
    Step2 --> Step3["3. Review Topology & Filter Tables"]
    Step3 --> Step4["4. Flash & Export (.knxproj)"]
```

1. **Open or Import:** Open *Project & ETS* in the header to create a project or import an existing `.knxproj` archive.
2. **Wire Visually:** Drag KNX devices or logic blocks onto the room canvas and connect pins (Auto-GA handles addressing).
3. **Check Topology:** Review line allocations and download the computed 8192-byte `.bin` coupler filter table.
4. **Commission & Flash:** Scan lines, program individual addresses via **ETS Diagnostics**, and differential-flash changed devices.
5. **Export:** Export an ETS 5 / ETS 6 compatible `.knxproj` file at any time.

---

## Documentation & License

| Guide / Resource | Description |
| :--- | :--- |
| [Workspaces & Visual Wiring](docs/workspaces.md) | Canvas, 2D-CAD Floorplan, Topology & Filters, and ETS Diagnostics in detail |
| [Core KNX Engines & Features](docs/features.md) | Bus Monitor, Differential Flashing, KNX Data/IP Secure, `.knxprod` & `.knxproj` Roundtrip |
| [Storage & Project Management](docs/storage-and-projects.md) | `~/.konfix/` layout, non-blocking Auto-Save, backups, views & runtime settings |
| [CLI Tools & AI Integrations](docs/tools-and-integrations.md) | `knx_sniffer` / ETS6 Tunnel Proxy, Docker Sniffer & Model Context Protocol (`knx-mcp`) |
| [Architecture, Dev Mode & Testing](docs/architecture-and-development.md) | System diagram, HMR dev workflow, test suites (`cargo test`, `test:ui`) & repo tree |
| [CHANGELOG.md](CHANGELOG.md) | Release notes and version history (CalVer `YYYY.M.PATCH`) |
| [KNX Schema 23 Manual](docs/Project%20Schema23%20v01.00.00.pdf) | Official KNX Association ETS 6.2 XML Schema 23 specification & [XSD](docs/knx_project_schema_23_ets_6_2.xsd) |

Licensed under the **GNU Affero General Public License v3 ([LICENSE](LICENSE))**.
