use std::path::PathBuf;
use wallpaper_changer::history::{HISTORY_CAP, History};
use wallpaper_changer::hotkey::*;
use wallpaper_changer::paths::Paths;
use wallpaper_changer::state::AppState;

fn round(name: &str) -> Vec<PathBuf> {
    vec![PathBuf::from(name)]
}

#[test]
fn history_back_and_forward() {
    let mut h = History::default();
    assert!(h.current().is_none());
    assert!(h.back().is_none());
    h.push(round("a"));
    h.push(round("b"));
    h.push(round("c"));
    assert_eq!(h.current(), Some(&round("c")));
    assert_eq!(h.back(), Some(&round("b")));
    assert_eq!(h.back(), Some(&round("a")));
    assert!(h.back().is_none());
    assert_eq!(h.forward(), Some(&round("b")));
    // Pushing in the middle drops the forward part.
    h.push(round("d"));
    assert!(h.forward().is_none());
    assert_eq!(h.back(), Some(&round("b")));
}

#[test]
fn history_is_capped() {
    let mut h = History::default();
    for i in 0..HISTORY_CAP + 10 {
        h.push(round(&i.to_string()));
    }
    assert_eq!(h.rounds.len(), HISTORY_CAP);
    assert_eq!(h.current(), Some(&round(&(HISTORY_CAP + 9).to_string())));
    assert_eq!(h.rounds[0], round("10"));
}

#[test]
fn hotkey_parsing() {
    let hk = Hotkey::parse("Ctrl+Alt+Right").unwrap();
    assert_eq!(hk.modifiers, MOD_CONTROL | MOD_ALT);
    assert_eq!(hk.vk, 0x27);
    assert_eq!(hk.to_string(), "Ctrl+Alt+Right");

    let hk = Hotkey::parse(" shift + win + n ").unwrap();
    assert_eq!(hk.modifiers, MOD_SHIFT | MOD_WIN);
    assert_eq!(hk.vk, b'N' as u32);
    assert_eq!(hk.to_string(), "Shift+Win+N");

    assert_eq!(Hotkey::parse("Ctrl+F12").unwrap().vk, 0x7B);
    assert_eq!(Hotkey::parse("F9").unwrap().modifiers, 0);
    assert_eq!(Hotkey::parse("Alt+Num5").unwrap().vk, 0x65);
    assert_eq!(Hotkey::parse("Ctrl+7").unwrap().to_string(), "Ctrl+7");
}

#[test]
fn hotkey_errors() {
    for bad in ["", "Ctrl", "Ctrl+", "N", "Ctrl+A+B", "Ctrl+Blah", "Alt+F25"] {
        assert!(Hotkey::parse(bad).is_err(), "{bad:?} should fail");
    }
}

#[test]
fn paths_env_override() {
    let p = Paths::resolve_with(
        Some(PathBuf::from("D:/wc")),
        None,
        Some("C:/roam".into()),
        Some("C:/local".into()),
    );
    assert_eq!(p.config_file, PathBuf::from("D:/wc/config.toml"));
    assert_eq!(p.state_file, PathBuf::from("D:/wc/state.json"));
}

#[test]
fn paths_portable_mode() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("config.toml"), "").unwrap();
    let p = Paths::resolve_with(None, Some(dir.path().into()), Some("C:/roam".into()), None);
    assert_eq!(p.config_file, dir.path().join("config.toml"));
}

#[test]
fn paths_default_locations() {
    let dir = tempfile::tempdir().unwrap();
    let p = Paths::resolve_with(
        None,
        Some(dir.path().into()),
        Some("C:/roam".into()),
        Some("C:/local".into()),
    );
    assert_eq!(
        p.config_file,
        PathBuf::from("C:/roam/wallpaper-changer/config.toml")
    );
    assert_eq!(
        p.state_file,
        PathBuf::from("C:/local/wallpaper-changer/state.json")
    );
    assert_eq!(
        p.log_file,
        PathBuf::from("C:/local/wallpaper-changer/log.txt")
    );
}

#[test]
fn state_roundtrip_and_corruption() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("state.json");
    assert_eq!(AppState::load(&path), AppState::default());

    let mut s = AppState {
        paused: true,
        next_change_unix: Some(123),
        ..AppState::default()
    };
    s.history.push(round("x"));
    s.mode_mut("Filmek").tick = 5;
    s.save(&path).unwrap();
    assert_eq!(AppState::load(&path), s);

    std::fs::write(&path, "{not json").unwrap();
    assert_eq!(AppState::load(&path), AppState::default());
}

#[test]
fn image_label_shows_group_and_file() {
    use wallpaper_changer::scan::image_label;
    assert_eq!(
        image_label(std::path::Path::new("C:/Képek/Avatar/1.png")),
        "Avatar / 1.png"
    );
    assert_eq!(image_label(std::path::Path::new("1.png")), "1.png");
}

#[test]
fn log_timestamp_is_utc() {
    use std::time::{Duration, UNIX_EPOCH};
    use wallpaper_changer::log::utc_timestamp;
    assert_eq!(utc_timestamp(UNIX_EPOCH), "1970-01-01 00:00:00Z");
    let t = UNIX_EPOCH + Duration::from_secs(1_797_379_200 + 3_723);
    assert_eq!(utc_timestamp(t), "2026-12-16 01:02:03Z");
}

#[test]
fn log_file_is_written_and_capped() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("log.txt");
    for i in 0..3_000 {
        wallpaper_changer::log::write(&path, &format!("hiba ő ű {} {i}", "x".repeat(100)));
    }
    let len = std::fs::metadata(&path).unwrap().len();
    assert!(len < 300 * 1024, "log too big: {len}");
    let text = std::fs::read_to_string(&path).unwrap();
    assert!(text.ends_with(" 2999\n"));
}
