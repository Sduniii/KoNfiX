use crate::model::Project;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::{Arc, RwLock};
use tracing::{error, info, warn};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct StorageSettings {
    pub data_dir: String,
    pub active_project_name: Option<String>,
    #[serde(default = "default_true")]
    pub auto_save: bool,
    #[serde(default)]
    pub signing_key: Option<String>,
    #[serde(default = "default_online_catalog_url")]
    pub online_catalog_url: String,
}

fn default_true() -> bool {
    true
}

fn default_online_catalog_url() -> String {
    "https://db.konfix.sduni.de".to_string()
}

impl Default for StorageSettings {
    fn default() -> Self {
        Self {
            data_dir: default_data_dir().to_string_lossy().to_string(),
            active_project_name: None,
            auto_save: true,
            signing_key: None,
            online_catalog_url: default_online_catalog_url(),
        }
    }
}

/// Computes the default data directory path (`$KONFIX_DATA_DIR` or `~/.konfix`)
pub fn default_data_dir() -> PathBuf {
    if let Ok(env_dir) = std::env::var("KONFIX_DATA_DIR") {
        if !env_dir.trim().is_empty() {
            return PathBuf::from(env_dir.trim());
        }
    }
    if let Ok(home) = std::env::var("HOME") {
        PathBuf::from(format!("{}/.konfix", home))
    } else {
        PathBuf::from("./.konfix")
    }
}

/// Sanitizes a user-supplied project or view name, preventing path traversal attacks,
/// null bytes, control characters, and limiting length.
pub fn sanitize_project_name(raw: &str) -> Result<String, String> {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return Err("Name darf nicht leer sein".to_string());
    }
    // Disallow path traversal components and path separators
    if trimmed == "." || trimmed == ".." || trimmed.contains("..") || trimmed.contains('/') || trimmed.contains('\\') {
        return Err("Ungültiger Name: Pfadtraversierung und Pfadtrennzeichen sind nicht erlaubt".to_string());
    }
    // Disallow null bytes and control characters
    if trimmed.chars().any(|c| c.is_control() || c == '\0') {
        return Err("Ungültiger Name: Steuerzeichen sind nicht erlaubt".to_string());
    }

    let mut safe = String::with_capacity(trimmed.len());
    for c in trimmed.chars() {
        if c.is_alphanumeric() || c == '_' || c == '-' {
            safe.push(c);
        } else {
            safe.push('_');
        }
    }

    // Collapse multiple consecutive underscores
    let mut collapsed = String::with_capacity(safe.len());
    let mut last_was_underscore = false;
    for c in safe.chars() {
        if c == '_' {
            if !last_was_underscore {
                collapsed.push(c);
                last_was_underscore = true;
            }
        } else {
            collapsed.push(c);
            last_was_underscore = false;
        }
    }

    let cleaned = collapsed.trim_matches('_');
    if cleaned.is_empty() {
        return Err("Name enthält keine gültigen alphanumerischen Zeichen".to_string());
    }

    let mut result = cleaned.to_string();
    if result.chars().count() > 100 {
        result = result.chars().take(100).collect();
    }
    Ok(result)
}

/// Atomically writes `data` to `path` by writing a temporary sibling file and renaming it.
fn atomic_write(path: &Path, data: &[u8]) -> std::io::Result<()> {
    let parent = path.parent().unwrap_or_else(|| Path::new("."));
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("konfix");
    let tmp_path = parent.join(format!(".{}.tmp.{}", file_name, uuid::Uuid::new_v4()));
    fs::write(&tmp_path, data)?;
    if let Err(e) = fs::rename(&tmp_path, path) {
        let _ = fs::remove_file(&tmp_path);
        return Err(e);
    }
    Ok(())
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProjectMetadata {
    pub name: String,
    pub filename: String,
    pub path: String,
    pub modified_at: String,
    pub size_bytes: u64,
    pub ga_count: usize,
    pub device_count: usize,
    pub block_count: usize,
    pub room_count: usize,
}

#[derive(Clone)]
pub struct StorageManager {
    settings: Arc<RwLock<StorageSettings>>,
    bootstrap_settings_path: Option<PathBuf>,
}

impl Default for StorageManager {
    fn default() -> Self {
        Self::new()
    }
}

impl StorageManager {
    /// Initializes StorageManager from a base directory (`<base_dir>/settings.json`)
    /// and sets `bootstrap_settings_path` so `data_dir` changes persist across restarts.
    fn init_from_base_dir(base_dir: PathBuf) -> Self {
        let settings_file = base_dir.join("settings.json");

        let mut settings = if settings_file.exists() {
            match fs::read_to_string(&settings_file) {
                Ok(content) => match serde_json::from_str::<StorageSettings>(&content) {
                    Ok(s) => s,
                    Err(e) => {
                        warn!("Could not parse settings.json: {}. Using defaults.", e);
                        StorageSettings {
                            data_dir: base_dir.to_string_lossy().to_string(),
                            ..StorageSettings::default()
                        }
                    }
                },
                Err(e) => {
                    warn!("Could not read settings.json: {}. Using defaults.", e);
                    StorageSettings {
                        data_dir: base_dir.to_string_lossy().to_string(),
                        ..StorageSettings::default()
                    }
                }
            }
        } else {
            StorageSettings {
                data_dir: base_dir.to_string_lossy().to_string(),
                ..StorageSettings::default()
            }
        };

        let mut needs_persist = false;

        // Ensure settings.data_dir is populated
        if settings.data_dir.trim().is_empty() {
            settings.data_dir = base_dir.to_string_lossy().to_string();
            needs_persist = true;
        }

        // Check environment variable for signing key if not present in settings
        if settings.signing_key.is_none() {
            if let Ok(env_key) = std::env::var("KONFIX_SIGNING_KEY") {
                let trimmed = env_key.trim();
                if !trimmed.is_empty() {
                    settings.signing_key = Some(trimmed.to_string());
                }
            } else if let Ok(key_path) = std::env::var("KONFIX_SIGNING_KEY_PATH") {
                if let Ok(content) = fs::read_to_string(key_path.trim()) {
                    let trimmed = content.trim();
                    if !trimmed.is_empty() {
                        settings.signing_key = Some(trimmed.to_string());
                    }
                }
            }
        }

        // Auto-migrate legacy online catalog URL (https://konfix.sduni.de -> https://db.konfix.sduni.de)
        if settings.online_catalog_url == "https://konfix.sduni.de"
            || settings.online_catalog_url == "http://konfix.sduni.de"
            || settings.online_catalog_url.trim().is_empty()
        {
            settings.online_catalog_url = default_online_catalog_url();
            needs_persist = true;
        }

        // Check environment variable for catalog URL if provided
        if let Ok(env_catalog) = std::env::var("KONFIX_CATALOG_URL") {
            let trimmed = env_catalog.trim();
            if !trimmed.is_empty() {
                settings.online_catalog_url = trimmed.to_string();
            }
        }

        let mgr = Self {
            settings: Arc::new(RwLock::new(settings)),
            bootstrap_settings_path: Some(settings_file.clone()),
        };

        // Ensure directories exist
        if let Err(e) = mgr.ensure_dirs_sync() {
            error!("Failed to create Konfix storage directories: {}", e);
        } else if needs_persist && settings_file.exists() {
            if let Err(e) = mgr.persist_settings_sync() {
                warn!("Konnte migrierte Einstellungen nicht gesammelt speichern: {}", e);
            }
        }

        mgr
    }

    /// Initializes StorageManager, reads settings.json if exists or creates defaults
    pub fn new() -> Self {
        Self::init_from_base_dir(default_data_dir())
    }

    /// Initializes an isolated StorageManager rooted at `dir` without touching
    /// the global bootstrap settings file (`~/.konfix/settings.json`).
    pub fn with_dir(dir: PathBuf) -> Result<Self, String> {
        let dir_str = dir.to_string_lossy().to_string();
        if dir_str.trim().is_empty() {
            return Err("Verzeichnispfad darf nicht leer sein".to_string());
        }
        if dir.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Err("Verzeichnispfad darf keine '..'-Traversal-Segmente enthalten".to_string());
        }

        let settings_file = dir.join("settings.json");
        let mut settings = if settings_file.exists() {
            match fs::read_to_string(&settings_file) {
                Ok(content) => serde_json::from_str::<StorageSettings>(&content).unwrap_or_default(),
                Err(_) => StorageSettings::default(),
            }
        } else {
            StorageSettings::default()
        };
        settings.data_dir = dir_str;

        let mgr = Self {
            settings: Arc::new(RwLock::new(settings)),
            bootstrap_settings_path: None,
        };
        mgr.ensure_dirs_sync()?;
        Ok(mgr)
    }

    /// Synchronously ensures data directories exist
    pub fn ensure_dirs_sync(&self) -> Result<(), String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };

        fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(data_dir.join("projects")).map_err(|e| e.to_string())?;
        fs::create_dir_all(data_dir.join("views")).map_err(|e| e.to_string())?;
        fs::create_dir_all(data_dir.join("backups")).map_err(|e| e.to_string())?;
        fs::create_dir_all(data_dir.join("catalog")).map_err(|e| e.to_string())?;

        // Save current settings.json if not present
        let settings_file = data_dir.join("settings.json");
        if !settings_file.exists() {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            if let Ok(json) = serde_json::to_string_pretty(&*s) {
                let _ = fs::write(&settings_file, json);
            }
        }

        Ok(())
    }

    /// Synchronously gets current storage settings
    pub fn get_settings_sync(&self) -> StorageSettings {
        self.settings.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    /// Asynchronously gets current storage settings
    pub async fn get_settings(&self) -> StorageSettings {
        self.settings.read().unwrap_or_else(|e| e.into_inner()).clone()
    }

    fn write_settings_file(path: &Path, json: &str) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent).map_err(|e| e.to_string())?;
        }
        atomic_write(path, json.as_bytes()).map_err(|e| e.to_string())?;

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if let Ok(metadata) = fs::metadata(path) {
                let mut perms = metadata.permissions();
                perms.set_mode(0o600);
                let _ = fs::set_permissions(path, perms);
            }
        }

        Ok(())
    }

    /// Synchronously persists settings to settings.json (and bootstrap_settings_path when configured)
    pub fn persist_settings_sync(&self) -> Result<(), String> {
        let s = self.settings.read().unwrap_or_else(|e| e.into_inner()).clone();
        let data_dir = PathBuf::from(&s.data_dir);
        let settings_file = data_dir.join("settings.json");
        let json = serde_json::to_string_pretty(&s).map_err(|e| e.to_string())?;

        Self::write_settings_file(&settings_file, &json)?;

        if let Some(ref bootstrap_path) = self.bootstrap_settings_path {
            if bootstrap_path != &settings_file {
                Self::write_settings_file(bootstrap_path, &json)?;
            }
        }

        Ok(())
    }

    /// Persists settings to settings.json (and bootstrap_settings_path when configured) with restrictive permissions
    pub async fn persist_settings(&self) -> Result<(), String> {
        self.persist_settings_sync()
    }

    /// Updates data directory and optionally migrates projects
    pub async fn update_data_dir(&self, new_dir: &str, migrate: bool) -> Result<StorageSettings, String> {
        let trimmed = new_dir.trim();
        if trimmed.is_empty() {
            return Err("Verzeichnispfad darf nicht leer sein".to_string());
        }

        let new_path = PathBuf::from(trimmed);
        if new_path.components().any(|c| matches!(c, std::path::Component::ParentDir)) {
            return Err("Verzeichnispfad darf keine '..'-Traversal-Segmente enthalten".to_string());
        }

        // Security check: Block critical operating system root directories
        let forbidden_roots = [
            "/", "/etc", "/bin", "/sbin", "/usr", "/var", "/boot", "/sys", "/proc", "/dev", "/root",
            "C:\\", "C:\\Windows", "C:\\Program Files", "C:\\Program Files (x86)",
        ];
        let normalized = new_path.to_string_lossy().to_string();
        for forbidden in &forbidden_roots {
            if normalized == *forbidden || (normalized.starts_with(&format!("{}/", forbidden)) && *forbidden != "/") {
                return Err(format!("Verzeichnis '{}' ist ein geschütztes Systemverzeichnis und kann nicht als KoNfiX-Speicherort verwendet werden", trimmed));
            }
        }
        if normalized == "/" {
            return Err("Wurzelverzeichnis '/' kann nicht als KoNfiX-Speicherort verwendet werden".to_string());
        }

        fs::create_dir_all(&new_path).map_err(|e| format!("Kann Verzeichnis nicht erstellen: {}", e))?;
        fs::create_dir_all(new_path.join("projects")).map_err(|e| e.to_string())?;
        fs::create_dir_all(new_path.join("views")).map_err(|e| e.to_string())?;
        fs::create_dir_all(new_path.join("backups")).map_err(|e| e.to_string())?;
        fs::create_dir_all(new_path.join("catalog")).map_err(|e| e.to_string())?;

        let old_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };

        if migrate && old_dir.exists() && old_dir != new_path {
            // Copy projects
            let old_projects = old_dir.join("projects");
            if old_projects.exists() {
                if let Ok(entries) = fs::read_dir(old_projects) {
                    for entry in entries.flatten() {
                        let target = new_path.join("projects").join(entry.file_name());
                        let _ = fs::copy(entry.path(), target);
                    }
                }
            }
            // Copy views
            let old_views = old_dir.join("views");
            if old_views.exists() {
                if let Ok(entries) = fs::read_dir(old_views) {
                    for entry in entries.flatten() {
                        let target = new_path.join("views").join(entry.file_name());
                        let _ = fs::copy(entry.path(), target);
                    }
                }
            }
        }

        {
            let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
            s.data_dir = new_path.to_string_lossy().to_string();
        }

        self.persist_settings().await?;

        Ok(self.get_settings().await)
    }

    /// Updates signing key in settings and persists to disk
    pub async fn update_signing_key(&self, key: Option<String>) -> Result<StorageSettings, String> {
        let clean = key.and_then(|k| {
            let t = k.trim().to_string();
            if t.is_empty() {
                None
            } else {
                Some(t)
            }
        });
        {
            let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
            s.signing_key = clean;
        }
        self.persist_settings().await?;
        Ok(self.get_settings().await)
    }

    /// Updates the online catalog base URL (e.g. "https://db.konfix.sduni.de")
    pub async fn update_online_catalog_url(&self, url: &str) -> Result<StorageSettings, String> {
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return Err("Online-Katalog URL darf nicht leer sein".to_string());
        }
        {
            let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
            s.online_catalog_url = trimmed.to_string();
        }
        self.persist_settings().await?;
        Ok(self.get_settings().await)
    }

    /// Updates data directory, signing key, and/or online catalog URL if provided
    pub async fn update_storage_settings(
        &self,
        new_dir: Option<&str>,
        migrate: bool,
        signing_key: Option<Option<String>>,
        online_catalog_url: Option<String>,
    ) -> Result<StorageSettings, String> {
        if let Some(dir) = new_dir {
            if !dir.trim().is_empty() {
                self.update_data_dir(dir, migrate).await?;
            }
        }
        if let Some(key_opt) = signing_key {
            self.update_signing_key(key_opt).await?;
        }
        if let Some(url) = online_catalog_url {
            self.update_online_catalog_url(&url).await?;
        }
        Ok(self.get_settings().await)
    }

    /// Lists all `.konfix` (and `.json`) projects in `<data_dir>/projects`
    pub async fn list_projects(&self) -> Result<Vec<ProjectMetadata>, String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let projects_dir = data_dir.join("projects");
        if !projects_dir.exists() {
            return Ok(Vec::new());
        }

        let mut list = Vec::new();
        let entries = fs::read_dir(projects_dir).map_err(|e| e.to_string())?;

        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_file() {
                let ext = path.extension().and_then(|s| s.to_str()).unwrap_or("").to_lowercase();
                if ext == "konfix" || ext == "json" {
                    let filename = path.file_name().and_then(|s| s.to_str()).unwrap_or("").to_string();
                    let name = path.file_stem().and_then(|s| s.to_str()).unwrap_or("").to_string();

                    let metadata = entry.metadata().ok();
                    let size_bytes = metadata.as_ref().map(|m| m.len()).unwrap_or(0);
                    let modified_at = metadata
                        .and_then(|m| m.modified().ok())
                        .map(|t| {
                            let dt: DateTime<Utc> = t.into();
                            dt.to_rfc3339()
                        })
                        .unwrap_or_else(|| Utc::now().to_rfc3339());

                    // Quick read to extract counts
                    let (ga_count, device_count, block_count, room_count) = match fs::read_to_string(&path) {
                        Ok(content) => match serde_json::from_str::<Project>(&content) {
                            Ok(p) => (
                                p.group_addresses.len(),
                                p.devices.len(),
                                p.blocks.len(),
                                p.rooms.len(),
                            ),
                            Err(_) => (0, 0, 0, 0),
                        },
                        Err(_) => (0, 0, 0, 0),
                    };

                    list.push(ProjectMetadata {
                        name,
                        filename,
                        path: path.to_string_lossy().to_string(),
                        modified_at,
                        size_bytes,
                        ga_count,
                        device_count,
                        block_count,
                        room_count,
                    });
                }
            }
        }

        // Sort latest modified first
        list.sort_by(|a, b| b.modified_at.cmp(&a.modified_at));

        Ok(list)
    }

    /// Determines if a new backup should be created based on a minimum time interval (in seconds)
    fn should_create_backup(backups_dir: &Path, name: &str, min_interval_secs: u64) -> bool {
        if let Ok(entries) = fs::read_dir(backups_dir) {
            let prefix = format!("{}_", name);
            let mut latest_mtime: Option<std::time::SystemTime> = None;
            for entry in entries.flatten() {
                let fname = entry.file_name();
                let fname_str = fname.to_string_lossy();
                if fname_str.starts_with(&prefix) && fname_str.ends_with(".bak") {
                    if let Ok(meta) = entry.metadata() {
                        if let Ok(modified) = meta.modified() {
                            if latest_mtime.is_none() || Some(modified) > latest_mtime {
                                latest_mtime = Some(modified);
                            }
                        }
                    }
                }
            }
            if let Some(t) = latest_mtime {
                if let Ok(elapsed) = t.elapsed() {
                    return elapsed.as_secs() >= min_interval_secs;
                }
            }
        }
        true
    }

    /// Keeps at most `max_keep` backups for a given project, deleting older ones
    fn prune_backups(backups_dir: &Path, name: &str, max_keep: usize) {
        if let Ok(entries) = fs::read_dir(backups_dir) {
            let prefix = format!("{}_", name);
            let mut backups: Vec<(PathBuf, std::time::SystemTime)> = Vec::new();
            for entry in entries.flatten() {
                let p = entry.path();
                let fname = entry.file_name();
                let fname_str = fname.to_string_lossy();
                if fname_str.starts_with(&prefix) && fname_str.ends_with(".bak") {
                    let mtime = entry.metadata().and_then(|m| m.modified()).unwrap_or(std::time::UNIX_EPOCH);
                    backups.push((p, mtime));
                }
            }
            // Sort ascending by modification time (oldest first)
            backups.sort_by_key(|b| b.1);
            if backups.len() > max_keep {
                let to_remove = backups.len() - max_keep;
                for (path, _) in backups.into_iter().take(to_remove) {
                    let _ = fs::remove_file(path);
                }
            }
        }
    }

    /// Saves the project to `<data_dir>/projects/<name>.konfix`
    pub async fn save_project(&self, project: &Project, custom_name: Option<&str>) -> Result<ProjectMetadata, String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let projects_dir = data_dir.join("projects");
        let backups_dir = data_dir.join("backups");
        fs::create_dir_all(&projects_dir).map_err(|e| e.to_string())?;
        fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;

        let raw_name = custom_name.unwrap_or(&project.name).trim();
        let name = sanitize_project_name(raw_name).unwrap_or_else(|_| "default".to_string());

        let file_path = projects_dir.join(format!("{}.konfix", name));
        let target_asset_path = projects_dir.join(format!("{}.assets.zip", name));
        let fallback_assets = if !target_asset_path.exists() {
            self.load_project_assets_sync(&project.name)
        } else {
            None
        };

        let ga_count = project.group_addresses.len();
        let device_count = project.devices.len();
        let block_count = project.blocks.len();
        let room_count = project.rooms.len();

        let mut proj_to_save = project.clone();
        if let Some(cn) = custom_name {
            proj_to_save.name = cn.to_string();
        }

        let name_for_blocking = name.clone();
        let (file_path_str, modified_at, size_bytes) = tokio::task::spawn_blocking(move || -> Result<(String, String, u64), String> {
            fs::create_dir_all(&projects_dir).map_err(|e| e.to_string())?;
            fs::create_dir_all(&backups_dir).map_err(|e| e.to_string())?;

            // Create backup if previous file existed and at least 15 minutes have passed since the last backup
            if file_path.exists() && Self::should_create_backup(&backups_dir, &name_for_blocking, 900) {
                let timestamp = Utc::now().format("%Y%m%d_%H%M%S");
                let backup_path = backups_dir.join(format!("{}_{}.bak", name_for_blocking, timestamp));
                let _ = fs::copy(&file_path, backup_path);
                Self::prune_backups(&backups_dir, &name_for_blocking, 10);
            }

            // Serialize project (compact JSON for fast I/O and minimal storage footprint)
            let json_bytes = serde_json::to_vec(&proj_to_save).map_err(|e| e.to_string())?;
            atomic_write(&file_path, &json_bytes)
                .map_err(|e| format!("Fehler beim Schreiben von {}: {}", file_path.display(), e))?;

            if let Some(source_assets) = fallback_assets {
                if !target_asset_path.exists() {
                    let _ = fs::write(&target_asset_path, source_assets);
                }
            }

            let meta = fs::metadata(&file_path).map_err(|e| e.to_string())?;
            let modified_at = meta
                .modified()
                .ok()
                .map(|t| {
                    let dt: DateTime<Utc> = t.into();
                    dt.to_rfc3339()
                })
                .unwrap_or_else(|| Utc::now().to_rfc3339());

            Ok((file_path.to_string_lossy().to_string(), modified_at, meta.len()))
        })
        .await
        .map_err(|e| format!("Save task panicked: {}", e))??;

        // Update active project name
        {
            let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
            s.active_project_name = Some(name.clone());
        }
        let _ = self.persist_settings().await;

        info!("Saved project to {}", file_path_str);

        let filename = format!("{}.konfix", name);
        Ok(ProjectMetadata {
            name,
            filename,
            path: file_path_str,
            modified_at,
            size_bytes,
            ga_count,
            device_count,
            block_count,
            room_count,
        })
    }

    /// Loads a project by name from `<data_dir>/projects/<name>.konfix`
    pub async fn load_project(&self, name: &str) -> Result<Project, String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let projects_dir = data_dir.join("projects");

        let safe_name = sanitize_project_name(name)?;
        let konfix_path = projects_dir.join(format!("{}.konfix", safe_name));
        let json_path = projects_dir.join(format!("{}.json", safe_name));

        let file_path = if konfix_path.exists() {
            konfix_path
        } else if json_path.exists() {
            json_path
        } else {
            return Err(format!("Projekt '{}' wurde nicht in {} gefunden", name, projects_dir.display()));
        };

        let content = fs::read_to_string(&file_path)
            .map_err(|e| format!("Fehler beim Lesen der Datei {}: {}", file_path.display(), e))?;

        let mut project: Project = serde_json::from_str(&content)
            .map_err(|e| format!("Fehler beim Parsen der Projektdatei {}: {}", file_path.display(), e))?;

        // Check if any device has missing parameter offsets, missing loaded_image, missing serial number, missing assign_rules, or missing product_ref_id
        let needs_enrichment = project.devices.iter().any(|d| {
            d.parameters.iter().any(|p| p.offset.is_none())
                || (d.loaded_image.is_none() && !d.parameters.is_empty())
                || d.get_serial_number().is_none()
                || (d.assign_rules.is_empty() && !d.parameters.is_empty())
                || d.product_ref_id.is_none()
        });

        if needs_enrichment {
            let mut knxproj_candidates: Vec<PathBuf> = Vec::new();
            if let Ok(path) = std::env::var("KONFIX_PROJECT_PATH") {
                knxproj_candidates.push(PathBuf::from(path));
            }
            knxproj_candidates.push(data_dir.join("project.knxproj"));
            knxproj_candidates.push(PathBuf::from("project.knxproj"));

            // Check any .knxproj in data_dir
            if let Ok(entries) = std::fs::read_dir(&data_dir) {
                for entry in entries.flatten() {
                    let p = entry.path();
                    if p.extension().is_some_and(|ext| ext == "knxproj") {
                        knxproj_candidates.push(p);
                    }
                }
            }

            let project_pass = std::env::var("KONFIX_PROJECT_PASSWORD").ok();

            for cand in knxproj_candidates {
                if let Ok(bytes) = std::fs::read(&cand) {
                    if let Ok(count) = crate::ets_import::enrich_project_from_knxproj(&mut project, &bytes, project_pass.as_deref()) {
                        if count > 0 {
                            info!("Auto-enriched project '{}' (offsets, images, serial numbers, assign rules: {} updates) from {}", project.name, count, cand.display());
                            // Auto-save the enriched project to persist offsets
                            let _ = self.save_project(&project, Some(&safe_name)).await;
                            break;
                        }
                    }
                }
            }
        }

        // Auto-resolve missing ProductRefId and Hardware2ProgramRefId from project assets
        if project.devices.iter().any(|d| d.product_ref_id.is_none() || d.hardware2program_ref_id.is_none()) {
            if let Some(assets_bytes) = self.load_project_assets_sync(&project.name) {
                let cat = crate::ets_export::HardwareCatalogIndex::from_assets(&assets_bytes);
                let mut updated_refs = 0;
                for dev in &mut project.devices {
                    if dev.product_ref_id.is_none() || dev.hardware2program_ref_id.is_none() {
                        let (p, h) = cat.resolve_device_refs(dev);
                        if dev.product_ref_id.is_none() && p.is_some() {
                            dev.product_ref_id = p;
                            updated_refs += 1;
                        }
                        if dev.hardware2program_ref_id.is_none() && h.is_some() {
                            dev.hardware2program_ref_id = h;
                            updated_refs += 1;
                        }
                    }
                }
                if updated_refs > 0 {
                    info!("Auto-resolved {} catalog product/hardware references for project '{}'", updated_refs, project.name);
                    let _ = self.save_project(&project, Some(&safe_name)).await;
                }
            }
        }

        // Auto-normalize and synchronize device parameters according to ETS assign rules & dependent parameters
        let mut params_synced = 0;
        for dev in &mut project.devices {
            params_synced += crate::programming::synchronize_device_parameters(dev);
        }
        if params_synced > 0 {
            info!("Auto-synchronized {} parameters across project devices for '{}'", params_synced, project.name);
            let _ = self.save_project(&project, Some(&safe_name)).await;
        }

        // Auto-enrich dynamic KO variants and modular channel KOs from project assets if missing or collapsed
        let needs_dynamic_ko_enrichment = project.devices.iter().any(|d| {
            (!d.communication_objects.is_empty()
                && d.communication_objects.iter().all(|k| k.dynamic_variants.is_empty()))
                || (d.channels.len() >= 4
                    && d.communication_objects.iter().any(|k| k.number <= 40 && k.group_addresses.len() >= 4))
                || (d.channels.len() >= 2
                    && d.channels.iter().all(|c| c.room_id == d.room_id)
                    && d.channels.iter().any(|c| c.name.starts_with("HK")))
                || d.communication_objects.iter().any(|k| k.object_text == "Kanal" || k.function_text == "Eingang Stellwert")
        });
        if needs_dynamic_ko_enrichment {
            if let Some(assets_bytes) = self.load_project_assets_sync(&project.name) {
                let enriched = crate::ets_import::enrich_project_from_assets_zip(&mut project, &assets_bytes);
                if enriched > 0 {
                    info!("Auto-enriched {} dynamic KO variants from assets for '{}'", enriched, project.name);
                    let _ = self.save_project(&project, Some(&safe_name)).await;
                }
            }
        }

        // Always resolve dynamic KO texts and DPTs according to current device parameters
        for dev in &mut project.devices {
            crate::model::resolve_device_dynamic_kos(dev);
        }

        // Update active project
        {
            let mut s = self.settings.write().unwrap_or_else(|e| e.into_inner());
            s.active_project_name = Some(safe_name);
        }
        let _ = self.persist_settings().await;

        info!("Loaded project '{}' from {}", project.name, file_path.display());

        Ok(project)
    }

    /// Saves the raw asset archive (M-* manufacturer catalogs, signatures, knx_master.xml)
    /// to `<data_dir>/projects/<name>.assets.zip`
    pub fn save_project_assets_sync(&self, project_name: &str, assets_zip_bytes: &[u8]) -> Result<(), String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let projects_dir = data_dir.join("projects");
        let _ = fs::create_dir_all(&projects_dir);
        let safe_name = sanitize_project_name(project_name).unwrap_or_else(|_| "default".to_string());
        let path = projects_dir.join(format!("{}.assets.zip", safe_name));
        fs::write(&path, assets_zip_bytes)
            .map_err(|e| format!("Fehler beim Schreiben von Assets {}: {}", path.display(), e))?;
        Ok(())
    }

    /// Loads project asset archive if exists (with case-insensitive and normalized fallback)
    pub fn load_project_assets_sync(&self, project_name: &str) -> Option<Vec<u8>> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let projects_dir = data_dir.join("projects");
        let safe_name = sanitize_project_name(project_name).ok()?;

        // 1. Direct match: <safe_name>.assets.zip
        let path = projects_dir.join(format!("{}.assets.zip", safe_name));
        if path.exists() {
            if let Ok(bytes) = fs::read(&path) {
                return Some(bytes);
            }
        }

        // 2. Lowercase match: <safe_name.to_lowercase()>.assets.zip
        let lower_path = projects_dir.join(format!("{}.assets.zip", safe_name.to_lowercase()));
        if lower_path.exists() {
            if let Ok(bytes) = fs::read(&lower_path) {
                return Some(bytes);
            }
        }

        // 3. Scan projects directory for case-insensitive match on *.assets.zip
        if let Ok(entries) = fs::read_dir(&projects_dir) {
            let target_lower = format!("{}.assets.zip", safe_name.to_lowercase());
            for entry in entries.flatten() {
                let name = entry.file_name().to_string_lossy().to_string();
                if name.to_lowercase() == target_lower {
                    if let Ok(bytes) = fs::read(entry.path()) {
                        return Some(bytes);
                    }
                }
            }
        }

        // 4. Fallback: Search all available *.assets.zip files in projects directory
        if let Ok(entries) = fs::read_dir(&projects_dir) {
            let mut candidates: Vec<PathBuf> = Vec::new();
            for entry in entries.flatten() {
                let p = entry.path();
                if p.is_file() && p.extension().map(|e| e == "zip").unwrap_or(false) {
                    let file_name = p.file_name().unwrap_or_default().to_string_lossy();
                    if file_name.ends_with(".assets.zip") {
                        candidates.push(p);
                    }
                }
            }

            // Sort candidates by size (prefer largest catalog bundle)
            candidates.sort_by(|a, b| {
                let a_size = a.metadata().map(|m| m.len()).unwrap_or(0);
                let b_size = b.metadata().map(|m| m.len()).unwrap_or(0);
                b_size.cmp(&a_size)
            });

            for candidate in candidates {
                if let Ok(bytes) = fs::read(&candidate) {
                    if bytes.len() > 100_000 {
                        tracing::info!("Verwende Fallback-Asset-Paket von '{}' für Projekt '{}'", candidate.display(), safe_name);
                        return Some(bytes);
                    }
                }
            }
        }

        None
    }

    pub async fn save_project_assets(&self, project_name: &str, assets_zip_bytes: &[u8]) -> Result<(), String> {
        self.save_project_assets_sync(project_name, assets_zip_bytes)
    }

    pub async fn load_project_assets(&self, project_name: &str) -> Option<Vec<u8>> {
        self.load_project_assets_sync(project_name)
    }

    /// Saves view state (active workspace, zoom, pan, active room)
    pub async fn save_view(&self, project_name: &str, view_data: serde_json::Value) -> Result<(), String> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let views_dir = data_dir.join("views");
        fs::create_dir_all(&views_dir).map_err(|e| e.to_string())?;

        let safe_name = sanitize_project_name(project_name).unwrap_or_else(|_| "default".to_string());
        let view_path = views_dir.join(format!("{}.view.json", safe_name));

        let json = serde_json::to_string_pretty(&view_data).map_err(|e| e.to_string())?;
        atomic_write(&view_path, json.as_bytes()).map_err(|e| e.to_string())?;
        Ok(())
    }

    /// Loads view state for a project
    pub async fn load_view(&self, project_name: &str) -> Option<serde_json::Value> {
        let data_dir = {
            let s = self.settings.read().unwrap_or_else(|e| e.into_inner());
            PathBuf::from(&s.data_dir)
        };
        let views_dir = data_dir.join("views");
        let safe_name = sanitize_project_name(project_name).ok()?;
        let view_path = views_dir.join(format!("{}.view.json", safe_name));

        if view_path.exists() {
            if let Ok(content) = fs::read_to_string(&view_path) {
                return serde_json::from_str(&content).ok();
            }
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sample_data::create_demo_project;

    #[tokio::test]
    async fn test_storage_lifecycle_save_load_list() {
        let tmp_path = std::env::temp_dir().join(format!("konfix_test_{}", uuid::Uuid::new_v4()));
        let storage = StorageManager::with_dir(tmp_path.clone()).expect("with_dir");

        let demo = create_demo_project();
        let meta = storage.save_project(&demo, Some("TestVilla")).await.expect("save project");
        assert_eq!(meta.name, "TestVilla");
        assert!(meta.ga_count > 0);

        // List
        let list = storage.list_projects().await.expect("list projects");
        assert_eq!(list.len(), 1);
        assert_eq!(list[0].name, "TestVilla");

        // Load
        let loaded = storage.load_project("TestVilla").await.expect("load project");
        assert_eq!(loaded.name, "TestVilla");
        assert_eq!(loaded.group_addresses.len(), demo.group_addresses.len());

        // View
        let view_val = serde_json::json!({
            "active_workspace": "topology",
            "zoom": 1.25,
            "pan_x": 100.0,
            "pan_y": 200.0
        });
        storage.save_view("TestVilla", view_val.clone()).await.expect("save view");
        let loaded_view = storage.load_view("TestVilla").await.expect("load view");
        assert_eq!(loaded_view["active_workspace"], "topology");
        assert_eq!(loaded_view["zoom"], 1.25);
    }

    #[tokio::test]
    async fn test_auto_enrich_parameter_offsets_from_knxproj() {
        let knxproj_path = std::env::var("KONFIX_TEST_KNXPROJ").unwrap_or_else(|_| "test.knxproj".to_string());
        if !std::path::Path::new(&knxproj_path).exists() {
            return;
        }

        let tmp_path = std::env::temp_dir().join(format!("konfix_enrich_test_{}", uuid::Uuid::new_v4()));
        let storage = StorageManager::with_dir(tmp_path.clone()).expect("with_dir");

        // Create a dummy device 1.1.11 without offsets
        let mut proj = create_demo_project();
        proj.name = "EnrichTest".to_string();
        proj.devices.push(crate::model::KnxDevice {
            id: uuid::Uuid::new_v4(),
            name: "Rolladensteuerung Fenster Links".to_string(),
            individual_address: "1.1.11".to_string(),
            application_program: Some("M-0083_A-00C6-41-59D6".to_string()),
            parameters: vec![
                crate::model::DeviceParameter {
                    id: "M-0083_A-00C6-41-59D6_P-27".to_string(),
                    name: "shutter_mudt_0".to_string(),
                    text: "Verfahrzeit".to_string(),
                    param_type: "number".to_string(),
                    value: "28".to_string(),
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    ..Default::default()
                },
                crate::model::DeviceParameter {
                    id: "M-0083_A-00C6-41-59D6_P-28".to_string(),
                    name: "shutter_mdt_0".to_string(),
                    text: "Verfahrzeit Fahrtrichtung Ab".to_string(),
                    param_type: "number".to_string(),
                    value: "26".to_string(),
                    offset: None,
                    bit_offset: None,
                    size_in_bit: None,
                    ..Default::default()
                },
            ],
            loaded_image: None,
            ..Default::default()
        });

        // Save project with offset: None
        storage.save_project(&proj, Some("EnrichTest")).await.expect("save project");

        // Load project -> auto-enrich from knxproj archive if present
        let loaded = storage.load_project("EnrichTest").await.expect("load project");
        let dev11 = loaded.devices.iter().find(|d| d.individual_address == "1.1.11").expect("1.1.11 must exist");
        let mudt = dev11.parameters.iter().find(|p| p.name == "shutter_mudt_0").expect("mudt must exist");
        let mdt = dev11.parameters.iter().find(|p| p.name == "shutter_mdt_0").expect("mdt must exist");

        assert_eq!(mudt.offset, Some(4));
        assert_eq!(mudt.size_in_bit, Some(16));
        assert_eq!(mudt.value, "28"); // Preserved user value!

        assert_eq!(mdt.offset, Some(6));
        assert_eq!(mdt.size_in_bit, Some(16));
        assert_eq!(mdt.value, "28"); // Auto-synchronized to mudt because P-26 default is 0 (gleich)!

        assert!(dev11.loaded_image.is_some()); // LoadedImage auto-populated!
        assert_eq!(dev11.get_serial_number(), Some("00:83:76:8A:0C:65")); // SerialNumber auto-populated!
    }

    #[test]
    fn test_sanitize_project_name() {
        assert_eq!(sanitize_project_name("Villa Musterhaus").unwrap(), "Villa_Musterhaus");
        assert_eq!(sanitize_project_name("Mein-Projekt_2026").unwrap(), "Mein-Projekt_2026");
        assert_eq!(sanitize_project_name("Haus_äöü_EG").unwrap(), "Haus_äöü_EG");

        // Path traversal attempts must be rejected
        assert!(sanitize_project_name("..").is_err());
        assert!(sanitize_project_name("../evil").is_err());
        assert!(sanitize_project_name("../../etc/passwd").is_err());
        assert!(sanitize_project_name("sub/dir").is_err());
        assert!(sanitize_project_name("sub\\dir").is_err());
        assert!(sanitize_project_name("").is_err());
        assert!(sanitize_project_name("   ").is_err());
        assert!(sanitize_project_name("\0malicious").is_err());
    }

    #[tokio::test]
    async fn test_update_data_dir_blocks_system_roots() {
        let tmp_path = std::env::temp_dir().join(format!("konfix_test_roots_{}", uuid::Uuid::new_v4()));
        let storage = StorageManager::with_dir(tmp_path.clone()).expect("with_dir");
        assert!(storage.update_data_dir("/", false).await.is_err());
        assert!(storage.update_data_dir("/etc", false).await.is_err());
        assert!(storage.update_data_dir("/bin", false).await.is_err());
        assert!(storage.update_data_dir("/usr", false).await.is_err());
        assert!(storage.update_data_dir("", false).await.is_err());
        let _ = fs::remove_dir_all(tmp_path);
    }

    #[tokio::test]
    async fn test_storage_settings_with_signing_key() {
        let temp_dir = std::env::temp_dir().join(format!("konfix_test_settings_{}", uuid::Uuid::new_v4()));
        let settings = StorageSettings {
            data_dir: temp_dir.to_string_lossy().to_string(),
            signing_key: Some("TEST_SIGNING_KEY_12345".to_string()),
            ..Default::default()
        };

        let mgr = StorageManager {
            settings: std::sync::Arc::new(std::sync::RwLock::new(settings)),
            bootstrap_settings_path: None,
        };
        mgr.ensure_dirs_sync().expect("ensure dirs");
        mgr.persist_settings().await.expect("persist settings");

        // Verify loaded settings
        let loaded = mgr.get_settings().await;
        assert_eq!(loaded.signing_key.as_deref(), Some("TEST_SIGNING_KEY_12345"));

        // Update signing key
        let updated = mgr.update_signing_key(Some("NEW_KEY_ABC".to_string())).await.expect("update key");
        assert_eq!(updated.signing_key.as_deref(), Some("NEW_KEY_ABC"));

        // Clear signing key with empty string
        let cleared = mgr.update_signing_key(Some("   ".to_string())).await.expect("clear key");
        assert_eq!(cleared.signing_key, None);

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let settings_file = temp_dir.join("settings.json");
            let mode = std::fs::metadata(&settings_file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "settings.json must have 0600 permissions on Unix");
        }

        // Clean up
        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[tokio::test]
    async fn test_online_catalog_url_default_and_migration() {
        let default_settings = StorageSettings::default();
        assert_eq!(default_settings.online_catalog_url, "https://db.konfix.sduni.de");

        let temp_dir = std::env::temp_dir().join(format!("konfix_test_cat_{}", uuid::Uuid::new_v4()));
        std::fs::create_dir_all(&temp_dir).unwrap();
        let settings_file = temp_dir.join("settings.json");
        std::fs::write(&settings_file, r#"{"data_dir":"/tmp","online_catalog_url":"https://konfix.sduni.de"}"#).unwrap();

        let content = std::fs::read_to_string(&settings_file).unwrap();
        let mut loaded: StorageSettings = serde_json::from_str(&content).unwrap();
        if loaded.online_catalog_url == "https://konfix.sduni.de"
            || loaded.online_catalog_url == "http://konfix.sduni.de"
            || loaded.online_catalog_url.trim().is_empty()
        {
            loaded.online_catalog_url = default_online_catalog_url();
        }
        assert_eq!(loaded.online_catalog_url, "https://db.konfix.sduni.de");

        let _ = std::fs::remove_dir_all(temp_dir);
    }

    #[tokio::test]
    async fn test_local_project_dynamic_ko_resolution() {
        let Ok(proj_name) = std::env::var("KONFIX_TEST_PROJECT_NAME") else {
            return;
        };
        let home = std::env::var("HOME").unwrap_or_default();
        let proj_path = std::path::PathBuf::from(home)
            .join(".konfix/projects")
            .join(format!("{}.konfix", proj_name));
        if !proj_path.exists() {
            return;
        }

        let storage = StorageManager::new();
        let proj = storage.load_project(&proj_name).await.expect("load local project");
        let dev = proj.devices.iter().find(|d| d.individual_address == "1.1.12").expect("1.1.12 must exist");
        let ko0 = dev.communication_objects.iter().find(|k| k.number == 0).expect("KO 0 must exist");
        println!("Loaded 1.1.12 KO 0 function_text: {}", ko0.function_text);
        println!("Loaded 1.1.12 KO 0 dpt: {}", ko0.dpt);
        assert_eq!(ko0.function_text, "Sollwertverschiebung");
        assert_eq!(ko0.dpt, "9.002");
        assert_eq!(ko0.object_size, "2 Bytes");

        let ko10 = dev.communication_objects.iter().find(|k| k.number == 10).expect("KO 10 must exist");
        println!("Loaded 1.1.12 KO 10 function_text: {}", ko10.function_text);
        println!("Loaded 1.1.12 KO 10 dpt: {}", ko10.dpt);
        assert_eq!(ko10.function_text, "Betriebsartvorwahl (HVAC-Mode)");
        assert_eq!(ko10.dpt, "20.102");

        // Verify 1.1.2 AKH-0800.03 Heizungsaktor 8-fach modular channel expansion & migration
        let dev2 = proj.devices.iter().find(|d| d.individual_address == "1.1.2").expect("1.1.2 must exist");
        let ko1 = dev2.communication_objects.iter().find(|k| k.number == 1).expect("KO 1 must exist");
        assert_eq!(ko1.group_addresses, vec!["3/0/12".to_string()], "KO #1 must only hold Kanal A GA 3/0/12");
        assert_eq!(ko1.dpt, "9.001");
        assert!(ko1.object_text.starts_with("Kanal A:"), "KO #1 object_text must start with Kanal A: (got {})", ko1.object_text);

        let ko41 = dev2.communication_objects.iter().find(|k| k.number == 41).expect("KO 41 (Kanal B) must exist");
        assert_eq!(ko41.group_addresses, vec!["3/0/0".to_string()], "KO #41 must hold Kanal B GA 3/0/0");
        assert_eq!(ko41.function_text, "Temperaturwert empfangen");
        assert_eq!(ko41.dpt, "9.001");

        let ko241 = dev2.communication_objects.iter().find(|k| k.number == 241).expect("KO 241 (Kanal G) must exist");
        assert!(ko241.group_addresses.is_empty(), "KO #241 must have 3/0/72 unlinked because wire was deleted");

        let ko108 = dev.communication_objects.iter().find(|k| k.number == 108).expect("1.1.12 KO 108 must exist");
        assert!(ko108.group_addresses.is_empty(), "1.1.12 KO #108 must have 3/0/72 unlinked");
    }

    #[tokio::test]
    async fn test_backup_rate_limiting_and_pruning() {
        let temp_dir = std::env::temp_dir().join(format!("konfix_test_backups_{}", uuid::Uuid::new_v4()));
        let backups_dir = temp_dir.join("backups");
        fs::create_dir_all(&backups_dir).unwrap();

        let proj_name = "test_proj";

        // Initial check: should create backup because none exists
        assert!(StorageManager::should_create_backup(&backups_dir, proj_name, 60));

        // Create 15 dummy backup files
        for i in 0..15 {
            let p = backups_dir.join(format!("{}_{:02}.bak", proj_name, i));
            fs::write(&p, b"dummy").unwrap();
        }

        // Verify pruning keeps at most 10
        StorageManager::prune_backups(&backups_dir, proj_name, 10);

        let remaining = fs::read_dir(&backups_dir)
            .unwrap()
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(proj_name))
            .count();
        assert_eq!(remaining, 10);

        // Immediate check with 60s minimum interval: should be false
        assert!(!StorageManager::should_create_backup(&backups_dir, proj_name, 60));

        let _ = fs::remove_dir_all(temp_dir);
    }

    #[test]
    fn test_sanitize_project_name_multibyte_utf8_no_panic() {
        let long_german = "ä".repeat(120);
        let sanitized = sanitize_project_name(&long_german).expect("Must sanitize UTF-8 cleanly");
        assert_eq!(sanitized.chars().count(), 100);
        assert!(sanitized.chars().all(|c| c == 'ä'));
    }

    #[tokio::test]
    async fn test_data_dir_change_persists_to_bootstrap_settings_across_reload() {
        let id = uuid::Uuid::new_v4();
        let bootstrap_dir = std::env::temp_dir().join(format!("konfix_bootstrap_home_{}", id));
        let new_data_dir = std::env::temp_dir().join(format!("konfix_custom_data_{}", id));

        // Simulate StorageManager::new() rooted at isolated bootstrap_dir (never touching ~/.konfix)
        let mgr = StorageManager::init_from_base_dir(bootstrap_dir.clone());
        assert_eq!(mgr.get_settings().await.data_dir, bootstrap_dir.to_string_lossy());

        // Change data_dir to new_data_dir
        let updated = mgr
            .update_data_dir(&new_data_dir.to_string_lossy(), false)
            .await
            .expect("update_data_dir should succeed");
        assert_eq!(updated.data_dir, new_data_dir.to_string_lossy());

        // Verify both bootstrap_dir/settings.json and new_data_dir/settings.json were updated
        let bootstrap_settings_file = bootstrap_dir.join("settings.json");
        let new_settings_file = new_data_dir.join("settings.json");
        assert!(bootstrap_settings_file.exists());
        assert!(new_settings_file.exists());

        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = fs::metadata(&bootstrap_settings_file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600, "bootstrap settings.json must have 0600 permissions");
        }

        // Reload from bootstrap_dir (simulating process restart)
        let reloaded = StorageManager::init_from_base_dir(bootstrap_dir.clone());
        assert_eq!(reloaded.get_settings().await.data_dir, new_data_dir.to_string_lossy());

        let _ = fs::remove_dir_all(bootstrap_dir);
        let _ = fs::remove_dir_all(new_data_dir);
    }

    #[tokio::test]
    async fn test_poisoned_settings_lock_does_not_panic() {
        let tmp_dir = std::env::temp_dir().join(format!("konfix_poison_test_{}", uuid::Uuid::new_v4()));
        let mgr = StorageManager::with_dir(tmp_dir.clone()).expect("with_dir");

        // Poison the RwLock intentionally in a panicking thread
        let settings_arc = mgr.settings.clone();
        let handle = std::thread::spawn(move || {
            let _guard = settings_arc.write().unwrap();
            panic!("intentional panic to poison lock");
        });
        assert!(handle.join().is_err());

        // Subsequent sync/async reads and persist must recover cleanly instead of panicking
        let sync_s = mgr.get_settings_sync();
        assert_eq!(sync_s.data_dir, tmp_dir.to_string_lossy());
        let async_s = mgr.get_settings().await;
        assert_eq!(async_s.data_dir, tmp_dir.to_string_lossy());
        mgr.persist_settings().await.expect("persist_settings recovers from poisoned lock");

        let _ = fs::remove_dir_all(tmp_dir);
    }

    #[tokio::test]
    async fn test_synthetic_storage_migration_and_assets_isolated() {
        let tmp_dir = std::env::temp_dir().join(format!("konfix_synth_storage_{}", uuid::Uuid::new_v4()));
        fs::create_dir_all(&tmp_dir).unwrap();
        let settings_file = tmp_dir.join("settings.json");
        fs::write(
            &settings_file,
            r#"{"data_dir":"","online_catalog_url":"https://konfix.sduni.de"}"#,
        )
        .unwrap();

        // init_from_base_dir must batch-migrate empty data_dir + legacy catalog URL and persist once
        let mgr = StorageManager::init_from_base_dir(tmp_dir.clone());
        let s = mgr.get_settings().await;
        assert_eq!(s.data_dir, tmp_dir.to_string_lossy());
        assert_eq!(s.online_catalog_url, "https://db.konfix.sduni.de");

        // Reload from disk to confirm batched migration was persisted
        let reloaded_text = fs::read_to_string(&settings_file).unwrap();
        let reloaded_json: StorageSettings = serde_json::from_str(&reloaded_text).unwrap();
        assert_eq!(reloaded_json.online_catalog_url, "https://db.konfix.sduni.de");
        assert_eq!(reloaded_json.data_dir, tmp_dir.to_string_lossy());

        // Save & reload synthetic project + assets in isolated directory
        let mut proj = create_demo_project();
        proj.name = "SynthStorageTest".to_string();
        mgr.save_project(&proj, Some("SynthStorageTest")).await.unwrap();
        mgr.save_project_assets_sync("SynthStorageTest", b"PK\x03\x04dummy-assets").unwrap();
        let loaded = mgr.load_project("SynthStorageTest").await.unwrap();
        assert_eq!(loaded.name, "SynthStorageTest");
        assert!(tmp_dir.join("projects/SynthStorageTest.assets.zip").is_file());

        let _ = fs::remove_dir_all(tmp_dir);
    }
}

