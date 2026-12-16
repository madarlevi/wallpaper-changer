//! User configuration (`config.toml`).
//!
//! Every field has a sensible default, so a partial or older config file still loads.

use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::fmt;
use std::path::{Path, PathBuf};

/// Shortest allowed interval between two automatic changes.
pub const MIN_INTERVAL_SECS: u64 = 5;
/// Longest allowed interval (7 days).
pub const MAX_INTERVAL_SECS: u64 = 7 * 24 * 3600;
/// Upper bound for the "don't repeat the last N groups" setting.
pub const MAX_GROUP_COOLDOWN: usize = 50;
/// Upper bound for the per-group weight.
pub const MAX_GROUP_WEIGHT: f64 = 100.0;
/// Upper bound for the freshness bias exponent.
pub const MAX_FRESHNESS_BIAS: f64 = 5.0;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    /// Name of the mode that is currently used.
    pub active_mode: String,
    pub modes: Vec<Mode>,
    pub timing: Timing,
    pub selection: Selection,
    pub display: Display,
    pub general: General,
}

impl Default for Config {
    fn default() -> Self {
        let mode = Mode::new("Alap", default_pictures_dir());
        Self {
            active_mode: mode.name.clone(),
            modes: vec![mode],
            timing: Timing::default(),
            selection: Selection::default(),
            display: Display::default(),
            general: General::default(),
        }
    }
}

/// A mode is a root folder; every subfolder of it is one group.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Mode {
    pub name: String,
    pub folder: PathBuf,
    /// Per-group overrides, keyed by group key (subfolder name).
    /// Groups without an entry use [`GroupSettings::default`].
    pub groups: BTreeMap<String, GroupSettings>,
}

impl Default for Mode {
    fn default() -> Self {
        Self::new("Új mód", PathBuf::new())
    }
}

impl Mode {
    pub fn new(name: impl Into<String>, folder: impl Into<PathBuf>) -> Self {
        Self {
            name: name.into(),
            folder: folder.into(),
            groups: BTreeMap::new(),
        }
    }

    pub fn group_settings(&self, key: &str) -> GroupSettings {
        self.groups.get(key).copied().unwrap_or_default()
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct GroupSettings {
    pub enabled: bool,
    /// Relative weight; 1.0 is normal, 2.0 twice as likely, 0.5 half as likely.
    pub weight: f64,
}

impl Default for GroupSettings {
    fn default() -> Self {
        Self {
            enabled: true,
            weight: 1.0,
        }
    }
}

impl GroupSettings {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Timing {
    /// Seconds between two automatic changes.
    pub interval_secs: u64,
    /// Pick a new wallpaper as soon as the app starts.
    pub change_on_startup: bool,
    /// A manual "next" restarts the countdown.
    pub reset_timer_on_manual_change: bool,
    /// Don't change automatically while running on battery.
    pub pause_on_battery: bool,
    /// Don't change automatically while a fullscreen app (game, video, presentation) runs.
    pub pause_when_fullscreen: bool,
    /// When a change was postponed (battery/fullscreen), check again after this many seconds.
    pub retry_delay_secs: u64,
}

impl Default for Timing {
    fn default() -> Self {
        Self {
            interval_secs: 30 * 60,
            change_on_startup: true,
            reset_timer_on_manual_change: true,
            pause_on_battery: false,
            pause_when_fullscreen: true,
            retry_delay_secs: 60,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Selection {
    /// The last N groups can't be chosen again (automatically capped at group count - 1).
    pub group_cooldown: usize,
    pub group_weighting: GroupWeighting,
    /// How strongly groups that weren't shown for a long time are preferred. 0 = not at all.
    pub freshness_bias: f64,
    pub image_order: ImageOrder,
    pub loose_images: LooseImages,
    /// Include images in nested folders inside a group folder.
    pub recursive: bool,
    /// Allowed file extensions (lowercase, without dot).
    pub extensions: Vec<String>,
}

impl Default for Selection {
    fn default() -> Self {
        Self {
            group_cooldown: 2,
            group_weighting: GroupWeighting::Equal,
            freshness_bias: 1.0,
            image_order: ImageOrder::Shuffle,
            loose_images: LooseImages::SingleGroup,
            recursive: true,
            extensions: default_extensions(),
        }
    }
}

pub fn default_extensions() -> Vec<String> {
    [
        "jpg", "jpeg", "png", "bmp", "webp", "jfif", "gif", "tif", "tiff",
    ]
    .iter()
    .map(|s| s.to_string())
    .collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum GroupWeighting {
    /// Every group has the same chance.
    Equal,
    /// Bigger groups come up proportionally more often.
    ImageCount,
    /// Bigger groups come up more often, but less than proportionally.
    SqrtImageCount,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ImageOrder {
    /// Every image of the group is shown once before any repeats (shuffle bag).
    Shuffle,
    /// Fully random, only an immediate repeat is avoided.
    Random,
    /// Alphabetical order by path.
    Sequential,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LooseImages {
    /// Images directly in the mode folder form one group together.
    SingleGroup,
    /// Every image directly in the mode folder is its own group.
    EachOwnGroup,
    /// Images directly in the mode folder are ignored.
    Ignore,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Display {
    pub fit: FitStyle,
    pub multi_monitor: MultiMonitor,
}

impl Default for Display {
    fn default() -> Self {
        Self {
            fit: FitStyle::Fill,
            multi_monitor: MultiMonitor::Same,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FitStyle {
    Fill,
    Fit,
    Stretch,
    Tile,
    Center,
    Span,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MultiMonitor {
    /// The same image on every monitor.
    Same,
    /// A different image on every monitor.
    PerMonitor,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct General {
    pub start_with_windows: bool,
    pub left_click: TrayClick,
    pub show_notification: bool,
    /// Global hotkey for "next wallpaper", e.g. `Ctrl+Alt+Right`. Empty = disabled.
    pub hotkey_next: String,
    /// Global hotkey for "previous wallpaper". Empty = disabled.
    pub hotkey_previous: String,
    /// Global hotkey for pause/resume. Empty = disabled.
    pub hotkey_pause: String,
}

impl Default for General {
    fn default() -> Self {
        Self {
            start_with_windows: true,
            left_click: TrayClick::NextWallpaper,
            show_notification: false,
            hotkey_next: "Ctrl+Alt+Right".into(),
            hotkey_previous: "Ctrl+Alt+Left".into(),
            hotkey_pause: String::new(),
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TrayClick {
    NextWallpaper,
    OpenSettings,
    Nothing,
}

#[derive(Debug)]
pub enum ConfigError {
    Io(std::io::Error),
    Parse(String),
    Invalid(String),
}

impl fmt::Display for ConfigError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            ConfigError::Io(e) => write!(f, "fájlhiba: {e}"),
            ConfigError::Parse(e) => write!(f, "hibás config.toml: {e}"),
            ConfigError::Invalid(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for ConfigError {}

impl From<std::io::Error> for ConfigError {
    fn from(e: std::io::Error) -> Self {
        ConfigError::Io(e)
    }
}

impl Config {
    /// Loads the config. A missing file yields `Ok(None)`.
    pub fn load(path: &Path) -> Result<Option<Config>, ConfigError> {
        match std::fs::read_to_string(path) {
            Ok(text) => Ok(Some(Self::from_toml(&text)?)),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
            Err(e) => Err(e.into()),
        }
    }

    pub fn from_toml(text: &str) -> Result<Config, ConfigError> {
        let mut cfg: Config =
            toml::from_str(text).map_err(|e| ConfigError::Parse(e.to_string()))?;
        cfg.normalize();
        Ok(cfg)
    }

    pub fn to_toml(&self) -> String {
        let mut cfg = self.clone();
        // Don't clutter the file with overrides that equal the defaults.
        for mode in &mut cfg.modes {
            mode.groups.retain(|_, g| !g.is_default());
        }
        toml::to_string_pretty(&cfg).expect("config is always serializable")
    }

    pub fn save(&self, path: &Path) -> Result<(), ConfigError> {
        crate::fsutil::write_atomic(path, self.to_toml().as_bytes())?;
        Ok(())
    }

    /// Clamps every value into its valid range and repairs dangling references.
    pub fn normalize(&mut self) {
        let t = &mut self.timing;
        t.interval_secs = t.interval_secs.clamp(MIN_INTERVAL_SECS, MAX_INTERVAL_SECS);
        t.retry_delay_secs = t.retry_delay_secs.clamp(5, 3600);

        let s = &mut self.selection;
        s.group_cooldown = s.group_cooldown.min(MAX_GROUP_COOLDOWN);
        s.freshness_bias = finite_or(s.freshness_bias, 1.0).clamp(0.0, MAX_FRESHNESS_BIAS);
        s.extensions = s
            .extensions
            .iter()
            .map(|e| e.trim().trim_start_matches('.').to_ascii_lowercase())
            .filter(|e| !e.is_empty())
            .collect();
        s.extensions.dedup();
        if s.extensions.is_empty() {
            s.extensions = default_extensions();
        }

        for mode in &mut self.modes {
            mode.name = mode.name.trim().to_string();
            for g in mode.groups.values_mut() {
                g.weight = finite_or(g.weight, 1.0).clamp(0.0, MAX_GROUP_WEIGHT);
            }
        }

        if self.modes.is_empty() {
            self.modes.push(Mode::new("Alap", default_pictures_dir()));
        }
        if self.mode(&self.active_mode).is_none() {
            self.active_mode = self.modes[0].name.clone();
        }
    }

    /// Checks things that can't be repaired automatically (shown to the user in the settings window).
    pub fn validate(&self) -> Result<(), ConfigError> {
        let mut seen = std::collections::HashSet::new();
        for mode in &self.modes {
            if mode.name.trim().is_empty() {
                return Err(ConfigError::Invalid("Egy módnak nincs neve.".into()));
            }
            if !seen.insert(mode.name.trim().to_lowercase()) {
                return Err(ConfigError::Invalid(format!(
                    "A „{}” mód neve többször szerepel.",
                    mode.name
                )));
            }
        }
        for (label, hk) in [
            ("következő háttér", &self.general.hotkey_next),
            ("előző háttér", &self.general.hotkey_previous),
            ("szüneteltetés", &self.general.hotkey_pause),
        ] {
            if !hk.trim().is_empty() {
                crate::hotkey::Hotkey::parse(hk).map_err(|e| {
                    ConfigError::Invalid(format!("Hibás gyorsbillentyű ({label}): {e}"))
                })?;
            }
        }
        Ok(())
    }

    pub fn mode(&self, name: &str) -> Option<&Mode> {
        self.modes.iter().find(|m| m.name == name)
    }

    pub fn active(&self) -> &Mode {
        self.mode(&self.active_mode).unwrap_or(&self.modes[0])
    }
}

fn finite_or(v: f64, fallback: f64) -> f64 {
    if v.is_finite() { v } else { fallback }
}

fn default_pictures_dir() -> PathBuf {
    std::env::var_os("USERPROFILE")
        .map(|p| PathBuf::from(p).join("Pictures"))
        .unwrap_or_default()
}

// ---- Human readable (Hungarian) labels, used by the UI. ----

impl GroupWeighting {
    pub const ALL: [Self; 3] = [Self::Equal, Self::ImageCount, Self::SqrtImageCount];
    pub fn label(self) -> &'static str {
        match self {
            Self::Equal => "Egyenlő esély minden csoportnak",
            Self::ImageCount => "Képszám szerint (nagyobb csoport gyakrabban)",
            Self::SqrtImageCount => "Kiegyensúlyozott (képszám gyöke szerint)",
        }
    }
}

impl ImageOrder {
    pub const ALL: [Self; 3] = [Self::Shuffle, Self::Random, Self::Sequential];
    pub fn label(self) -> &'static str {
        match self {
            Self::Shuffle => "Keverés – mind sorra kerül, mielőtt ismétlődne",
            Self::Random => "Teljesen véletlen",
            Self::Sequential => "Ábécérendben",
        }
    }
}

impl LooseImages {
    pub const ALL: [Self; 3] = [Self::SingleGroup, Self::EachOwnGroup, Self::Ignore];
    pub fn label(self) -> &'static str {
        match self {
            Self::SingleGroup => "Egy közös csoportot alkotnak",
            Self::EachOwnGroup => "Mindegyik külön csoport",
            Self::Ignore => "Figyelmen kívül hagyás",
        }
    }
}

impl FitStyle {
    pub const ALL: [Self; 6] = [
        Self::Fill,
        Self::Fit,
        Self::Stretch,
        Self::Tile,
        Self::Center,
        Self::Span,
    ];
    pub fn label(self) -> &'static str {
        match self {
            Self::Fill => "Kitöltés",
            Self::Fit => "Igazítás (teljes kép látszik)",
            Self::Stretch => "Nyújtás",
            Self::Tile => "Mozaik",
            Self::Center => "Középre",
            Self::Span => "Kiterjesztés (több monitoron át)",
        }
    }
}

impl MultiMonitor {
    pub const ALL: [Self; 2] = [Self::Same, Self::PerMonitor];
    pub fn label(self) -> &'static str {
        match self {
            Self::Same => "Ugyanaz a kép minden monitoron",
            Self::PerMonitor => "Különböző kép monitoronként",
        }
    }
}

impl TrayClick {
    pub const ALL: [Self; 3] = [Self::NextWallpaper, Self::OpenSettings, Self::Nothing];
    pub fn label(self) -> &'static str {
        match self {
            Self::NextWallpaper => "Következő háttér",
            Self::OpenSettings => "Beállítások megnyitása",
            Self::Nothing => "Semmi",
        }
    }
}

/// Formats a duration like `1 ó 30 p` / `45 mp`.
pub fn format_duration(secs: u64) -> String {
    let d = secs / 86_400;
    let h = (secs % 86_400) / 3600;
    let m = (secs % 3600) / 60;
    let s = secs % 60;
    let mut parts = Vec::new();
    if d > 0 {
        parts.push(format!("{d} nap"));
    }
    if h > 0 {
        parts.push(format!("{h} ó"));
    }
    if m > 0 {
        parts.push(format!("{m} p"));
    }
    if s > 0 || parts.is_empty() {
        parts.push(format!("{s} mp"));
    }
    parts.join(" ")
}
