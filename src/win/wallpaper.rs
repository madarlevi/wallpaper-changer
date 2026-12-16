//! Setting the desktop wallpaper through `IDesktopWallpaper` (supports per-monitor images).

use crate::config::{FitStyle, MultiMonitor};
use std::path::{Path, PathBuf};
use windows::Win32::System::Com::{CLSCTX_ALL, CoCreateInstance, CoTaskMemFree};
use windows::Win32::UI::Shell::{
    DESKTOP_WALLPAPER_POSITION, DWPOS_CENTER, DWPOS_FILL, DWPOS_FIT, DWPOS_SPAN, DWPOS_STRETCH,
    DWPOS_TILE, DesktopWallpaper, IDesktopWallpaper,
};
use windows::Win32::UI::WindowsAndMessaging::{
    SPI_SETDESKWALLPAPER, SPIF_SENDCHANGE, SPIF_UPDATEINIFILE, SystemParametersInfoW,
};
use windows::core::{HSTRING, PCWSTR, PWSTR};

fn position(fit: FitStyle) -> DESKTOP_WALLPAPER_POSITION {
    match fit {
        FitStyle::Fill => DWPOS_FILL,
        FitStyle::Fit => DWPOS_FIT,
        FitStyle::Stretch => DWPOS_STRETCH,
        FitStyle::Tile => DWPOS_TILE,
        FitStyle::Center => DWPOS_CENTER,
        FitStyle::Span => DWPOS_SPAN,
    }
}

fn desktop_wallpaper() -> windows::core::Result<IDesktopWallpaper> {
    unsafe { CoCreateInstance(&DesktopWallpaper, None, CLSCTX_ALL) }
}

/// Device paths of the monitors that are currently attached.
fn monitors(dw: &IDesktopWallpaper) -> windows::core::Result<Vec<HSTRING>> {
    let mut out = Vec::new();
    unsafe {
        for i in 0..dw.GetMonitorDevicePathCount()? {
            let Ok(id) = dw.GetMonitorDevicePathAt(i) else {
                continue;
            };
            let path = take_pwstr(id);
            // Detached monitors are still listed, but have no rectangle.
            if dw.GetMonitorRECT(&path).is_ok() {
                out.push(path);
            }
        }
    }
    Ok(out)
}

unsafe fn take_pwstr(p: PWSTR) -> HSTRING {
    let s = unsafe { HSTRING::from_wide(p.as_wide()) };
    unsafe { CoTaskMemFree(Some(p.0 as *const _)) };
    s
}

/// How many images are needed for one change with the given monitor setting.
pub fn images_needed(multi: MultiMonitor, fit: FitStyle) -> usize {
    if multi == MultiMonitor::Same || fit == FitStyle::Span {
        return 1;
    }
    desktop_wallpaper()
        .and_then(|dw| monitors(&dw))
        .map_or(1, |m| m.len().max(1))
}

/// Sets the wallpaper. With several images and per-monitor mode, image `i` goes to monitor `i`.
pub fn apply(images: &[PathBuf], fit: FitStyle) -> Result<(), String> {
    let first = images.first().ok_or("nincs kép")?;
    for img in images {
        if !img.is_file() {
            return Err(format!("a kép nem található: {}", img.display()));
        }
    }
    // Diagnostics: do everything except actually touching the desktop.
    if let Some(log) = std::env::var_os("WALLPAPER_CHANGER_DRY_RUN") {
        let list: Vec<String> = images.iter().map(|p| p.display().to_string()).collect();
        crate::log::write(
            Path::new(&log),
            &format!("dry-run {fit:?}: {}", list.join(" | ")),
        );
        return Ok(());
    }
    match apply_com(images, fit) {
        Ok(()) => Ok(()),
        Err(com_err) => apply_legacy(first).map_err(|e| format!("{com_err}; {e}")),
    }
}

fn apply_com(images: &[PathBuf], fit: FitStyle) -> Result<(), String> {
    let dw = desktop_wallpaper().map_err(|e| format!("IDesktopWallpaper: {e}"))?;
    unsafe {
        dw.SetPosition(position(fit))
            .map_err(|e| format!("pozíció beállítása: {e}"))?;
        if images.len() > 1 && fit != FitStyle::Span {
            let ids = monitors(&dw).map_err(|e| format!("monitorok lekérdezése: {e}"))?;
            for (i, id) in ids.iter().enumerate() {
                let img = absolute(&images[i % images.len()]);
                dw.SetWallpaper(id, &HSTRING::from(img.as_os_str()))
                    .map_err(|e| format!("háttér beállítása: {e}"))?;
            }
        } else {
            let img = absolute(&images[0]);
            dw.SetWallpaper(PCWSTR::null(), &HSTRING::from(img.as_os_str()))
                .map_err(|e| format!("háttér beállítása: {e}"))?;
        }
    }
    Ok(())
}

fn apply_legacy(image: &Path) -> Result<(), String> {
    let mut wide: Vec<u16> = absolute(image)
        .as_os_str()
        .to_string_lossy()
        .encode_utf16()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        SystemParametersInfoW(
            SPI_SETDESKWALLPAPER,
            0,
            Some(wide.as_mut_ptr().cast()),
            SPIF_UPDATEINIFILE | SPIF_SENDCHANGE,
        )
    }
    .map_err(|e| format!("SystemParametersInfo: {e}"))
}

fn absolute(p: &Path) -> PathBuf {
    std::path::absolute(p).unwrap_or_else(|_| p.to_path_buf())
}
