# Project Management, Filesystem & Storage (`~/.konfix/`)

[← Back to README](../README.md)

KoNfiX uses a native, local filesystem storage engine without any cloud dependency.

## Default Directory Structure

By default, project files, UI states, catalogs, and rolling backups live under `~/.konfix/`:

```text
~/.konfix/
├── projects/              # Complete KNX project files (*.konfix) & ETS asset bundles
│   ├── MyProject.konfix
│   └── MyProject.assets.zip
├── views/                 # Saved UI view states (*.view.json)
│   └── MyProject.view.json
├── catalog.db             # High-performance SQLite hardware catalog
├── backups/               # Rate-limited & auto-pruned project backups (max 10 per project)
└── settings.json          # Global storage path, online catalog URL & auto-save config
```

---

## Persistence, Backups & Project Switching

* **Quick Save (`Ctrl + S` / `Cmd + S`) & Non-Blocking Auto-Save:**
  * Coalesced background saves (`tokio::task::spawn_blocking`) write atomic JSON snapshots to `~/.konfix/projects/<ProjectName>.konfix` without blocking the UI.
  * Raw ETS manufacturer catalog payloads and assets are preserved side-by-side in `<ProjectName>.assets.zip` for lossless `.knxproj` roundtrips and dynamic KO enrichment at startup.
  * **Smart Backup Rotation:** Creates rate-limited backup snapshots (at most once every 15 minutes per project) and automatically prunes older files to retain the 10 most recent `.bak` snapshots.
* **Open & Switch Projects (`OpenProjectModal`):** Lists available `.konfix` projects with device count, group address count, file size, and modification date for instant switching without restarting the backend.
* **Custom Storage Directory & Migration (`StorageSettingsModal`):** Change the data directory at runtime (e.g., Nextcloud folder, Git checkout, or NAS mount) with optional 1-click data migration and configurable `Auto-Save` / `ets.SigningKey` settings.
* **Persistent View State (`views/`):** Restores active workspace (*Canvas*, *Floorplan*, *Topology*, or *Diagnostics*), room selection, and per-room viewport coordinates when reopening a project.
