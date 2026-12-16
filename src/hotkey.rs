//! Parsing of hotkey strings such as `Ctrl+Alt+Right` into Win32 `RegisterHotKey` values.

use std::fmt;

pub const MOD_ALT: u32 = 0x0001;
pub const MOD_CONTROL: u32 = 0x0002;
pub const MOD_SHIFT: u32 = 0x0004;
pub const MOD_WIN: u32 = 0x0008;
/// Don't fire repeatedly while the key is held down.
pub const MOD_NOREPEAT: u32 = 0x4000;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Hotkey {
    /// `MOD_*` flags (without `MOD_NOREPEAT`).
    pub modifiers: u32,
    /// Virtual-key code.
    pub vk: u32,
}

impl Hotkey {
    pub fn parse(text: &str) -> Result<Hotkey, String> {
        let mut modifiers = 0;
        let mut key = None;
        for part in text.split('+').map(str::trim) {
            if part.is_empty() {
                return Err("üres elem a kombinációban".into());
            }
            let flag = match part.to_ascii_lowercase().as_str() {
                "ctrl" | "control" => Some(MOD_CONTROL),
                "alt" => Some(MOD_ALT),
                "shift" => Some(MOD_SHIFT),
                "win" | "windows" | "super" => Some(MOD_WIN),
                _ => None,
            };
            match flag {
                Some(f) => modifiers |= f,
                None if key.is_some() => {
                    return Err(format!("két billentyű is meg van adva: {part}"));
                }
                None => {
                    key = Some(
                        vk_from_name(part)
                            .ok_or_else(|| format!("ismeretlen billentyű: {part}"))?,
                    )
                }
            }
        }
        let vk = key.ok_or("hiányzik a billentyű (pl. Ctrl+Alt+N)")?;
        if modifiers == 0 && !(0x70..=0x87).contains(&vk) {
            return Err("legalább egy módosító kell (Ctrl, Alt, Shift, Win)".into());
        }
        Ok(Hotkey { modifiers, vk })
    }
}

impl fmt::Display for Hotkey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        let mut parts: Vec<String> = Vec::new();
        for (flag, name) in [
            (MOD_CONTROL, "Ctrl"),
            (MOD_ALT, "Alt"),
            (MOD_SHIFT, "Shift"),
            (MOD_WIN, "Win"),
        ] {
            if self.modifiers & flag != 0 {
                parts.push(name.into());
            }
        }
        parts.push(vk_name(self.vk));
        write!(f, "{}", parts.join("+"))
    }
}

const NAMED: &[(&str, u32)] = &[
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("Space", 0x20),
    ("Enter", 0x0D),
    ("Tab", 0x09),
    ("Backspace", 0x08),
    ("Escape", 0x1B),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Pause", 0x13),
    ("NumPlus", 0x6B),
    ("NumMinus", 0x6D),
];

fn vk_from_name(name: &str) -> Option<u32> {
    let lower = name.to_ascii_lowercase();
    if let Some(&(_, vk)) = NAMED.iter().find(|(n, _)| n.eq_ignore_ascii_case(name)) {
        return Some(vk);
    }
    match lower.as_str() {
        "esc" => return Some(0x1B),
        "del" => return Some(0x2E),
        "ins" => return Some(0x2D),
        "pgup" => return Some(0x21),
        "pgdn" => return Some(0x22),
        "return" => return Some(0x0D),
        _ => {}
    }
    let mut chars = lower.chars();
    if let (Some(c), None) = (chars.next(), chars.next()) {
        if c.is_ascii_alphanumeric() {
            return Some(c.to_ascii_uppercase() as u32);
        }
    }
    if let Some(num) = lower.strip_prefix('f').and_then(|n| n.parse::<u32>().ok()) {
        if (1..=24).contains(&num) {
            return Some(0x70 + num - 1);
        }
    }
    if let Some(num) = lower
        .strip_prefix("num")
        .and_then(|n| n.parse::<u32>().ok())
    {
        if num <= 9 {
            return Some(0x60 + num);
        }
    }
    None
}

fn vk_name(vk: u32) -> String {
    if let Some((name, _)) = NAMED.iter().find(|(_, v)| *v == vk) {
        return (*name).into();
    }
    match vk {
        0x30..=0x39 | 0x41..=0x5A => char::from_u32(vk).map(String::from).unwrap_or_default(),
        0x70..=0x87 => format!("F{}", vk - 0x70 + 1),
        0x60..=0x69 => format!("Num{}", vk - 0x60),
        _ => format!("0x{vk:02X}"),
    }
}
