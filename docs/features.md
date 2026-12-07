# Core KNX Engines & Advanced Features

[← Back to README](../README.md)

## Professional Bus Monitor & Telegram Recorder

* **High-Capacity Ring Buffer (50,000 Telegrams):** Persistent in-memory ring buffer with **REC**, **PAUSE**, **STOP**, and buffer purge backed by real-time WebSocket streaming (`/ws/bus`).
* **Physical TP Frame Bus Load Calculator (`TpFrameLoadCalculator`):**
  * Models KNX Twisted Pair timing at **9,600 Baud** ($\text{Bit Duration} = \frac{1}{9600}\text{ s} \approx 104.17\,\mu\text{s}$), accounting for **11 bits per UART character** (start, 8 data, even parity, stop) plus the **50-bit inter-frame pause**.
  * Provides dynamic sliding-window load percentage, peak load (`peak_bus_load_percent`), and status indicators (`Optimal`, `Normal`, `High`).
* **Multi-Parameter Wildcard Filter Matrix:** Real-time filtering by source IA (e.g., `1.1.*`), destination GA (e.g., `4/0/*`), service type (`GroupValue_Write`, `GroupValue_Read`, `GroupValue_Response`), priority, and Datapoint Type (DPT).
* **ETS XML & CSV Interoperability:** Import and export traces using standard ETS 5 / ETS 6 `<KNXMonitor>` XML and semicolon-delimited CSV formats.

---

## Project Comparison & Revision Diff (`ProjectCompareModal`)

* **4-Tier Hierarchical Difference Engine:** Compares the active project side-by-side against any local `.konfix` project, uploaded `.json` project export, or historical revision across:
  1. *Topology & Devices:* Added, removed, or relocated devices.
  2. *Group Addresses:* Added, removed, renamed GAs, and DPT mismatches.
  3. *Device Parameters:* Deviations down to byte and bitfield parameters.
  4. *KO Associations:* Diverging group address links per communication object.
* **Selective Merge Matrix:** Color-coded diff view (Added / Deleted / Modified) supporting cherry-picking individual items or atomic full merge (`merge_all`), accessible via **Project & ETS → Project Diff & Merge**.

---

## Differential Programming Engine & KNX Data Secure (TP)

* **Smart Flashing (Partial Flashing):** Maintains a flashed state snapshot (`DeviceFlashedSnapshot`) per device. Differential dirty detection compares GAs, KO links, and parameter memory blocks so only changed memory ranges (`A_GroupAddressTable_Write`, `A_AssociationTable_Write`, `A_Memory_Write`) are transferred in 1–2 seconds.
* **KNX Data Secure on Twisted Pair (AN159 / ISO 22510):**
  * **FDSK** entry and QR certificate scanning (`KnxQrScanner`), autonomous cryptographic **Tool Key** generation (AES-128), and **AES-128-CCM** authenticated encryption with 4-byte MAC and 48-bit replay-protection sequence counter.
* **Asynchronous Tokio Job Queue & Live Drawer (`ProgrammingJobDrawer`):**
  * Sequential execution (respecting KNX TP's single active point-to-point management session limit) supporting `Verify` (read-only dry run), `Partial`, `Full`, `PhysicalAddress`, `FilterTable`, and `Restart` jobs with live terminal logging and retry support.

---

## Parameter Memory Mapping & `LoadedImage` Patching

* **Bit-Accurate Memory Offsets:** Evaluates byte offsets, MSB-based bit offsets (`0..7`), bit widths, `<Union>` layouts, and standalone memory segments from ETS projects and `.knxprod` catalogs.
* **Authentic `LoadedImage` Patching:** Decompresses raw-deflate base64 ETS memory images, locates the application parameter segment (Segment 4 / LoadStateMachine 4) via dynamic header scanning, patches modified bytes at their exact relative offsets, and recompresses cleanly for `.knxproj` roundtrips and differential flashing.
* **UI Memory Badges:** The parameter editor displays memory addresses (e.g., `0x0004 [16 Bit]`) and highlights modified values.

---

## KNX Datapoint Type (DPT) Registry & Input Validation

* **Centralized DPT Registry (`KNX 03/07/02`):** Covers DPT 1 (switch), DPT 2 (forced control), DPT 3 (dimming/blinds), DPT 5 (8-bit scaling/%), DPT 6 (8-bit signed), DPT 7/8 (16-bit unsigned/signed), DPT 9 (2-byte float), DPT 10/11 (time/date), DPT 12/13 (32-bit counter/energy), DPT 14 (32-bit IEEE float), DPT 18 (scene control), and DPT 232 (RGB). See also [03_07_02 Datapoint Types v02.02.01 AS.pdf](03_07_02%20Datapoint%20Types%20v02.02.01%20AS.pdf).
* **Strict Field Protection (`ParameterInputField`):** Blocks decimal separators and scientific notation on integer-only DPTs and enforces `min`/`max`/`step` bounds with inline feedback.

---

## Native `.knxprod` Catalog & Dynamic ETS Parameter/KO Engine

* **Drag & Drop Upload & Online Catalog (`db.konfix.sduni.de`):** Import manufacturer `.knxprod` archives (or `.yaml` templates) via drag & drop, or browse and download devices from the online catalog repository.
* **Bilingual XML Decoding (`DE` / `EN`):** Extracts German (`de-DE`) and English (`en-US`) labels, dropdown enums, and communication objects simultaneously.
* **Hierarchical ETS `<Dynamic>` State Machine (`knxprod.rs`):** Evaluates nested `<choose>` / `<when>` rules, `<Assign>` synchronization (`ParameterAssignRule`), and dynamic communication object variants (`ComObjectDynamicVariant` / `resolve_device_dynamic_kos`), updating KO texts, DPTs, sizes, and visibility on parameter changes.
* **SQLite Catalog (`catalog.db`):** Fast offline search across imported and seeded commercial products.

---

## Autonomous NOAA Astro Engine & Studio Lighting Console

* **NOAA Solar Computation (`astro.rs`):** Computes solar azimuth ($0^\circ–360^\circ$) and elevation locally in pure Rust without cloud APIs. Binds directly to weather telegrams (wind speed, outdoor temperature, illuminance in Lux, rain) and drives blinds to safety positions during wind alarms.
* **Studio Lighting Console (`SceneMixerModal`):** Vertical channel faders with visual feedback, `MUTE` / `FULL` / `All Off` toggles, configurable cross-fade times (`0.5s–10.0s`), and **DPT 18.001** scene recall/storage (scenes 1–64).

---

## Complete `.knxproj` Roundtrip Export (ETS 5 & ETS 6.2 Schema 23)

* **ETS 6.2 XML Schema 23 Compliance:** Exports building hierarchy, rooms, topology, devices, communication objects, parameters, Data Secure `<DeviceCertificates>`, and group addresses into standard `.knxproj` archives (see [Project Schema23 v01.00.00.pdf](Project%20Schema23%20v01.00.00.pdf) and [knx_project_schema_23_ets_6_2.xsd](knx_project_schema_23_ets_6_2.xsd)).
* **Cryptographic `ets.SigningKey` RSA-SHA256 Signatures:** Computes SHA-256 XML digests across project and catalog payloads and signs the container manifest (`P-xxxx.signature`) for clean ETS 6.2 import without integrity warnings.
* **Optional ETS6 PBKDF2 Encryption:** Export unencrypted for direct 1-click import or password-protected (PBKDF2-HMAC-SHA256, 65,536 iterations, AES-256 ZIP encryption), preserving original `M-xxxx` manufacturer files via `.assets.zip`.

---

## KNX IP Secure Live Gateway & Session Management

* **Native KNXnet/IP Secure Client (`knx_secure.rs`):** Diffie-Hellman key exchange, AES-128-CCM authenticated encryption, UDP multicast / manual IP discovery, tunnel selection, and automated keep-alive heartbeats.
* **Keyring Import:** Decrypts password-protected ETS `.knxkeys` files via `GatewayModal` to populate secure tunnel credentials automatically.
