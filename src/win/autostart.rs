//! "Start with Windows" via `HKCU\Software\Microsoft\Windows\CurrentVersion\Run`.

use windows::Win32::Foundation::ERROR_SUCCESS;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_SET_VALUE, REG_OPTION_NON_VOLATILE, REG_SZ, RRF_RT_REG_SZ,
    RegCloseKey, RegCreateKeyExW, RegDeleteKeyValueW, RegGetValueW, RegSetValueExW,
};
use windows::core::{PCWSTR, w};

const RUN_KEY: PCWSTR = w!("Software\\Microsoft\\Windows\\CurrentVersion\\Run");
const VALUE_NAME: PCWSTR = w!("WallpaperChanger");

fn command_line() -> Result<String, String> {
    let exe = std::env::current_exe().map_err(|e| e.to_string())?;
    Ok(format!("\"{}\"", exe.display()))
}

fn read() -> Option<String> {
    unsafe {
        let mut len: u32 = 0;
        if RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            None,
            Some(&mut len),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let mut buf = vec![0u16; (len as usize).div_ceil(2)];
        if RegGetValueW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            VALUE_NAME,
            RRF_RT_REG_SZ,
            None,
            Some(buf.as_mut_ptr().cast()),
            Some(&mut len),
        ) != ERROR_SUCCESS
        {
            return None;
        }
        let end = buf.iter().position(|&c| c == 0).unwrap_or(buf.len());
        Some(String::from_utf16_lossy(&buf[..end]))
    }
}

pub fn is_enabled() -> bool {
    match (read(), command_line()) {
        (Some(current), Ok(want)) => current.eq_ignore_ascii_case(&want),
        _ => false,
    }
}

/// Makes the registry match `enable`, touching it only when something differs.
pub fn set_enabled(enable: bool) -> Result<(), String> {
    let current = read();
    if !enable {
        if current.is_some() {
            let err = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, RUN_KEY, VALUE_NAME) };
            if err != ERROR_SUCCESS {
                return Err(format!(
                    "nem sikerült törölni az automatikus indítást ({})",
                    err.0
                ));
            }
        }
        return Ok(());
    }
    let want = command_line()?;
    if current.is_some_and(|c| c.eq_ignore_ascii_case(&want)) {
        return Ok(());
    }
    let data: Vec<u8> = want
        .encode_utf16()
        .chain(std::iter::once(0))
        .flat_map(u16::to_le_bytes)
        .collect();
    unsafe {
        let mut key = HKEY::default();
        let err = RegCreateKeyExW(
            HKEY_CURRENT_USER,
            RUN_KEY,
            None,
            PCWSTR::null(),
            REG_OPTION_NON_VOLATILE,
            KEY_SET_VALUE,
            None,
            &mut key,
            None,
        );
        if err != ERROR_SUCCESS {
            return Err(format!("nem nyitható meg a Run kulcs ({})", err.0));
        }
        let err = RegSetValueExW(key, VALUE_NAME, None, REG_SZ, Some(&data));
        let _ = RegCloseKey(key);
        if err != ERROR_SUCCESS {
            return Err(format!(
                "nem sikerült beállítani az automatikus indítást ({})",
                err.0
            ));
        }
    }
    Ok(())
}
