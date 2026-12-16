//! Runtime state that survives restarts (`state.json`). Owned by the tray process only.

use crate::history::History;
use crate::selector::ModeState;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::Path;

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppState {
    /// Rotation state per mode name.
    pub modes: HashMap<String, ModeState>,
    pub history: History,
    pub paused: bool,
    /// Unix time (seconds) of the next automatic change.
    pub next_change_unix: Option<u64>,
}

impl AppState {
    /// Loads the state; a missing or corrupt file gives a fresh state.
    pub fn load(path: &Path) -> AppState {
        std::fs::read_to_string(path)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let json = serde_json::to_vec(self).expect("state is always serializable");
        crate::fsutil::write_atomic(path, &json)
    }

    pub fn mode_mut(&mut self, name: &str) -> &mut ModeState {
        self.modes.entry(name.to_string()).or_default()
    }

    /// Forgets the rotation of every mode (the history stays).
    pub fn reset_rotation(&mut self) {
        self.modes.clear();
    }
}
