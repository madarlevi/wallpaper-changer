//! Core of the wallpaper changer. Platform independent parts live here so they can be tested;
//! the Windows specific tray, wallpaper and settings code builds on top.

pub mod config;
pub mod fsutil;
pub mod history;
pub mod hotkey;
pub mod log;
pub mod paths;
pub mod scan;
pub mod selector;
pub mod state;

#[cfg(windows)]
pub mod win;
