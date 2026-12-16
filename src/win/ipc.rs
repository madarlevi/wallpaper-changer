//! Messages between the settings window / command line and the running tray process.
//! The tray owns a hidden window of class [`TRAY_CLASS`]; other processes post messages to it.

use windows::Win32::Foundation::{LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, PostMessageW, WM_APP};
use windows::core::{PCWSTR, w};

pub const TRAY_CLASS: PCWSTR = w!("WallpaperChanger.Tray");
pub const TRAY_MUTEX: &str = "Local\\WallpaperChanger.Tray";
pub const SETTINGS_MUTEX: &str = "Local\\WallpaperChanger.Settings";
pub const SETTINGS_TITLE: &str = "Háttérkép váltó – Beállítások";

/// Notification icon callback message.
pub const WM_TRAY: u32 = WM_APP + 1;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[repr(u32)]
pub enum Command {
    ReloadConfig = WM_APP + 10,
    Next = WM_APP + 11,
    Previous = WM_APP + 12,
    TogglePause = WM_APP + 13,
    OpenSettings = WM_APP + 14,
    ResetRotation = WM_APP + 15,
    Exit = WM_APP + 16,
}

impl Command {
    pub fn from_msg(msg: u32) -> Option<Command> {
        [
            Command::ReloadConfig,
            Command::Next,
            Command::Previous,
            Command::TogglePause,
            Command::OpenSettings,
            Command::ResetRotation,
            Command::Exit,
        ]
        .into_iter()
        .find(|c| *c as u32 == msg)
    }
}

pub fn tray_running() -> bool {
    unsafe { FindWindowW(TRAY_CLASS, PCWSTR::null()).is_ok() }
}

/// Posts a command to the running tray. Returns `false` if it isn't running.
pub fn send(cmd: Command) -> bool {
    unsafe {
        match FindWindowW(TRAY_CLASS, PCWSTR::null()) {
            Ok(hwnd) => PostMessageW(Some(hwnd), cmd as u32, WPARAM(0), LPARAM(0)).is_ok(),
            Err(_) => false,
        }
    }
}
