use std::path::PathBuf;
use wallpaper_changer::config::*;

#[test]
fn default_roundtrips_through_toml() {
    let cfg = Config::default();
    let text = cfg.to_toml();
    let back = Config::from_toml(&text).unwrap();
    assert_eq!(cfg, back);
}

#[test]
fn empty_file_gives_defaults() {
    let cfg = Config::from_toml("").unwrap();
    assert_eq!(cfg.timing, Timing::default());
    assert_eq!(cfg.modes.len(), 1);
    assert_eq!(cfg.active_mode, cfg.modes[0].name);
}

#[test]
fn partial_file_fills_missing_fields() {
    let cfg = Config::from_toml(
        r#"
active_mode = "Tájkép"

[[modes]]
name = "Filmek"
folder = 'C:\Képek\Filmek'

[[modes]]
name = "Tájkép"
folder = 'C:\Képek\Táj'

[modes.groups."Alpok"]
weight = 2.5

[timing]
interval_secs = 600
"#,
    )
    .unwrap();
    assert_eq!(cfg.active_mode, "Tájkép");
    assert_eq!(cfg.active().folder, PathBuf::from(r"C:\Képek\Táj"));
    assert_eq!(cfg.timing.interval_secs, 600);
    assert!(cfg.timing.change_on_startup);
    let alpok = cfg.active().group_settings("Alpok");
    assert_eq!(alpok.weight, 2.5);
    assert!(alpok.enabled);
    assert_eq!(
        cfg.active().group_settings("unknown"),
        GroupSettings::default()
    );
}

#[test]
fn values_are_clamped() {
    let cfg = Config::from_toml(
        r#"
[timing]
interval_secs = 1
retry_delay_secs = 0

[selection]
group_cooldown = 1000
freshness_bias = 99.0
extensions = [".PNG", " jpg ", ""]

[[modes]]
name = "  X  "
folder = "C:/"
[modes.groups.a]
weight = -3.0
"#,
    )
    .unwrap();
    assert_eq!(cfg.timing.interval_secs, MIN_INTERVAL_SECS);
    assert_eq!(cfg.timing.retry_delay_secs, 5);
    assert_eq!(cfg.selection.group_cooldown, MAX_GROUP_COOLDOWN);
    assert_eq!(cfg.selection.freshness_bias, MAX_FRESHNESS_BIAS);
    assert_eq!(cfg.selection.extensions, ["png", "jpg"]);
    assert_eq!(cfg.modes[0].name, "X");
    assert_eq!(cfg.modes[0].group_settings("a").weight, 0.0);
}

#[test]
fn unknown_active_mode_falls_back_to_first() {
    let cfg = Config::from_toml(
        r#"
active_mode = "nincs ilyen"
[[modes]]
name = "Első"
folder = "C:/"
"#,
    )
    .unwrap();
    assert_eq!(cfg.active_mode, "Első");
}

#[test]
fn enums_use_snake_case() {
    let mut cfg = Config::default();
    cfg.display.fit = FitStyle::Span;
    cfg.selection.group_weighting = GroupWeighting::SqrtImageCount;
    let text = cfg.to_toml();
    assert!(text.contains("fit = \"span\""), "{text}");
    assert!(
        text.contains("group_weighting = \"sqrt_image_count\""),
        "{text}"
    );
}

#[test]
fn default_group_overrides_are_not_written() {
    let mut cfg = Config::default();
    cfg.modes[0]
        .groups
        .insert("Avatar".into(), GroupSettings::default());
    cfg.modes[0].groups.insert(
        "Dűne".into(),
        GroupSettings {
            enabled: false,
            weight: 1.0,
        },
    );
    let text = cfg.to_toml();
    assert!(!text.contains("Avatar"));
    assert!(text.contains("Dűne"));
}

#[test]
fn invalid_toml_is_an_error() {
    assert!(matches!(
        Config::from_toml("timing = 5 = 6"),
        Err(ConfigError::Parse(_))
    ));
}

#[test]
fn validate_catches_duplicate_mode_names() {
    let mut cfg = Config::default();
    cfg.modes.push(Mode::new("alap", "C:/"));
    assert!(cfg.validate().is_err());
    cfg.modes[1].name = "Másik".into();
    assert!(cfg.validate().is_ok());
}

#[test]
fn validate_catches_bad_hotkeys() {
    let mut cfg = Config::default();
    cfg.general.hotkey_next = "Ctrl+Nonsense".into();
    assert!(cfg.validate().is_err());
    cfg.general.hotkey_next = String::new();
    assert!(cfg.validate().is_ok());
}

#[test]
fn save_and_load() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("sub").join("config.toml");
    assert!(Config::load(&path).unwrap().is_none());
    let mut cfg = Config::default();
    cfg.timing.interval_secs = 1234;
    cfg.modes.push(Mode::new("Éhezők", r"C:\Képek\Éhezők"));
    cfg.save(&path).unwrap();
    assert_eq!(Config::load(&path).unwrap().unwrap(), cfg);
}

#[test]
fn format_duration_works() {
    assert_eq!(format_duration(0), "0 mp");
    assert_eq!(format_duration(45), "45 mp");
    assert_eq!(format_duration(90), "1 p 30 mp");
    assert_eq!(format_duration(3600), "1 ó");
    assert_eq!(format_duration(86_400 + 5400), "1 nap 1 ó 30 p");
}
