# System Architecture, Development & Testing

[← Back to README](../README.md)

## System Architecture

```mermaid
flowchart TD
    subgraph Frontend["Web Frontend (React 19 + TypeScript + Vite)"]
        Canvas["1. Project & Canvas (React Flow Wiring)"]
        Floorplan["2. 2D-CAD Floorplan & Live Widgets"]
        TopoUI["3. Topology & Filter Table Manager"]
        DiagUI["4. ETS Diagnostics & Address Flasher"]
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

## Development Mode & Hot Module Replacement (HMR)

**Terminal 1 — Rust Core Backend:**

```bash
cargo run --manifest-path crates/knx-core/Cargo.toml
```

**Terminal 2 — React Frontend Dev Server:**

```bash
bun run dev
```

Vite serves the frontend at `http://localhost:5173` with instant HMR and proxies API/WebSocket requests to the Rust backend on `:8080`.

---

## Automated Test Suites

**Backend Unit & Roundtrip Integration Tests (93 Unit + 3 Integration Tests):**

```bash
cargo test --workspace
```

Covers PBKDF2 key derivation, full ETS 6.2 `.knxproj` import/export roundtrips with RSA-SHA256 signatures, `~/.konfix/` storage & backup rotation, Auto-GA routing, dynamic `<Dynamic>` parameter/KO resolution, NOAA solar tracking, 8192-byte filter tables, line scanning, KNX Data Secure TP encryption, `LoadedImage` patching, DPT formatting, bus load calculation, and project diff/merge.

**Frontend Typecheck, Lint & Production Build:**

```bash
bunx tsc -p apps/web/tsconfig.app.json --noEmit
bun run --cwd apps/web lint
bun run --cwd apps/web build
```

**Automated UI Performance & Graph E2E Suite (`puppeteer-core`):**

```bash
bun run test:ui
```

Validates initial canvas load & zoom, 60 FPS node drag & delta persistence, interactive pin-to-pin wiring + Auto-GA, zero-overlap auto-layout, 40-telegram bus bursts while panning, and workspace switching (`Floorplan`, `Topology`, `Diagnostics`).

---

## Project Structure

```text
.
├── apps/
│   └── web/                    # React 19 + TypeScript + Tailwind v4 Frontend
│       ├── src/
│       │   ├── i18n/           # Native DE/EN translation context & locales
│       │   ├── utils/          # DPT registry, block factory & helpers
│       │   ├── components/
│       │   │   ├── canvas/     # FlowCanvas, custom blueprint/function nodes & KnxWireEdge
│       │   │   ├── floorplan/  # CadCanvas & FloorplanWorkspace
│       │   │   ├── topology/   # Topology & 8192-byte filter table workspace
│       │   │   ├── diagnostics/# Line scan matrix, collision audit & addressing workspace
│       │   │   ├── compare/    # Side-by-side project diff & merge modal
│       │   │   ├── storage/    # Project & path management modals
│       │   │   ├── programming/# Differential flashing job drawer
│       │   │   ├── devices/    # Catalog browser, KO/param editor, QR scanner & Data Secure
│       │   │   ├── scenes/     # Studio lighting mixer modal
│       │   │   ├── layout/     # 3-zone header, room tabs & mobile bottom navigation
│       │   │   ├── inspector/  # Block, device & auto-GA right inspector
│       │   │   └── monitor/    # Live bus monitor with TP load gauge & filter matrix
│       │   ├── services/       # REST API client & useBusMonitor WebSocket store
│       │   └── types/          # TypeScript definitions
│       └── package.json
├── crates/
│   └── knx-core/               # Rust Core Backend & KNX Daemon
│       ├── src/
│       │   ├── bin/knx_sniffer.rs # Standalone KNXnet/IP sniffer & transparent ETS6 proxy
│       │   ├── model.rs        # Core models (Project, Devices, Dynamic KOs, Topology, Blocks)
│       │   ├── storage.rs      # ~/.konfix manager, .assets.zip & backup rotation
│       │   ├── topology.rs     # Area/line hierarchy, 8192-byte filter engine & health checks
│       │   ├── auto_ga.rs      # Multi-schema auto-GA router
│       │   ├── diagnostics.rs  # Line scan, collision audit & individual address flasher
│       │   ├── programming.rs  # Differential dirty-state & sequential flashing engine
│       │   ├── data_secure.rs  # KNX Data Secure (FDSK, Tool Keys, AES-128-CCM)
│       │   ├── knxprod.rs      # .knxprod XML parser, <Dynamic> engine & SQLite catalog
│       │   ├── catalog_yaml.rs # YAML catalog parser & online catalog sync
│       │   ├── dpt.rs          # KNX DPT registry & value formatters
│       │   ├── recorder.rs     # 50k telegram recorder, TP bus load & ETS XML/CSV export
│       │   ├── project_compare.rs # Project diff & selective merge
│       │   ├── astro.rs        # Autonomous NOAA solar calculation
│       │   ├── simulator.rs    # FIFO signal propagation engine (max 48 hops)
│       │   ├── knx_secure.rs   # KNXnet/IP Secure TCP tunnel client
│       │   ├── knxnet_ip.rs    # cEMI frame & management protocol stack
│       │   ├── keyring.rs      # .knxkeys XML decryption
│       │   ├── ets_import.rs   # ETS6 .knxproj decryptor & XML parser
│       │   ├── ets_export.rs   # Schema 23 .knxproj exporter & RSA-SHA256 signer
│       │   ├── server.rs       # Axum REST API, /ws/bus WebSocket & static asset server
│       │   └── main.rs         # Daemon entry point & gateway auto-connect
│       └── tests/test_roundtrip.rs # ETS 6.2 import/export roundtrip tests
├── src-tauri/                  # Tauri v2 Native Desktop Application
├── database/                   # SQLite seed database (catalog.sql)
├── docs/                       # User guides, screenshots & ETS 6.2 Schema 23 specifications
├── tools/
│   ├── bump-version.sh         # CalVer version bumper & monorepo synchronizer
│   ├── test_ui_graph_perf.ts   # Automated Puppeteer UI & graph E2E suite
│   └── knx-mcp/                # Model Context Protocol (MCP) server
├── CHANGELOG.md                # Release notes & version history
├── LICENSE                     # GNU Affero General Public License v3 (AGPLv3)
├── start.sh                    # Headless server launcher
├── start-desktop.sh            # Native Tauri desktop launcher
└── konfix.desktop              # Linux desktop entry
```
