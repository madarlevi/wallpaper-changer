//! Where config, state and log files live.
//!
//! Lookup order:
//! 1. `WALLPAPER_CHANGER_HOME` environment variable (everything in that folder),
//! 2. portable mode: a `config.toml` next to the executable,
//! 3. `%APPDATA%\wallpaper-changer\config.toml` and `%LOCALAPPDATA%\wallpaper-changer\{state.json,log.txt}`.

use std::path::{Path, PathBuf};

pub const APP_DIR: &str = "wallpaper-changer";
pub const CONFIG_FILE: &str = "config.toml";
pub const STATE_FILE: &str = "state.json";
pub const LOG_FILE: &str = "log.txt";

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Paths {
    pub config_file: PathBuf,
    pub state_file: PathBuf,
    pub log_file: PathBuf,
}

impl Paths {
    /// All files inside one directory.
    pub fn in_dir(dir: &Path) -> Self {
        Self {
            config_file: dir.join(CONFIG_FILE),
            state_file: dir.join(STATE_FILE),
            log_file: dir.join(LOG_FILE),
        }
    }

    pub fn resolve() -> Self {
        Self::resolve_with(
            std::env::var_os("WALLPAPER_CHANGER_HOME").map(PathBuf::from),
            std::env::current_exe()
                .ok()
                .and_then(|p| p.parent().map(Path::to_path_buf)),
            std::env::var_os("APPDATA").map(PathBuf::from),
            std::env::var_os("LOCALAPPDATA").map(PathBuf::from),
        )
    }

    pub fn resolve_with(
        home: Option<PathBuf>,
        exe_dir: Option<PathBuf>,
        appdata: Option<PathBuf>,
        local_appdata: Option<PathBuf>,
    ) -> Self {
        if let Some(home) = home.filter(|h| !h.as_os_str().is_empty()) {
            return Self::in_dir(&home);
        }
        if let Some(exe_dir) = exe_dir.filter(|d| d.join(CONFIG_FILE).is_file()) {
            return Self::in_dir(&exe_dir);
        }
        let roaming = appdata
            .or_else(|| local_appdata.clone())
            .unwrap_or_else(|| PathBuf::from("."))
            .join(APP_DIR);
        let local = local_appdata
            .map(|p| p.join(APP_DIR))
            .unwrap_or_else(|| roaming.clone());
        Self {
            config_file: roaming.join(CONFIG_FILE),
            state_file: local.join(STATE_FILE),
            log_file: local.join(LOG_FILE),
        }
    }

    pub fn config_dir(&self) -> &Path {
        self.config_file.parent().unwrap_or(Path::new("."))
    }
}
