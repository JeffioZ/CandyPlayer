//! User-scope (`HKCU\Software\Classes`) file associations + Win11 UCPD compliant Settings & HDR Calibration deep links.

use anyhow::{Context, Result};
use std::env;
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

const PROG_ID: &str = "CandyPlayer.Media";

/// Register selected extensions under `HKCU\Software\Classes` (no admin UAC prompt, never runs unless explicitly requested).
pub fn register_hkcu_associations(extensions: &[String]) -> Result<usize> {
    let exe = env::current_exe().context("failed to resolve executable path")?;
    let open_cmd = format!("\"{}\" \"%1\"", exe.display());

    write_hkcu_str(&format!("Software\\Classes\\{PROG_ID}"), None, "CandyPlayer Media File")?;
    write_hkcu_str(
        &format!("Software\\Classes\\{PROG_ID}\\shell\\open\\command"),
        None,
        &open_cmd,
    )?;

    let mut applied = 0usize;
    for ext in extensions {
        let clean = ext.trim().trim_start_matches('.');
        if clean.is_empty() {
            continue;
        }
        let key_path = format!("Software\\Classes\\.{clean}\\OpenWithProgids");
        if write_hkcu_str(&key_path, Some(PROG_ID), "").is_ok() {
            applied += 1;
        }
    }

    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(applied)
}

pub fn launch_win11_default_apps() -> Result<()> {
    shell_open_uri("ms-settings:defaultapps")
}

pub fn launch_win11_hdr_calibration() -> Result<()> {
    // Official Microsoft Windows HDR Calibration Store / URI
    shell_open_uri("ms-windows-store://pdp/?ProductId=9N7F2SM5D1LR")
}

fn shell_open_uri(uri: &str) -> Result<()> {
    let op: Vec<u16> = "open\0".encode_utf16().collect();
    let target: Vec<u16> = format!("{uri}\0").encode_utf16().collect();
    unsafe {
        let _ = ShellExecuteW(
            None,
            PCWSTR(op.as_ptr()),
            PCWSTR(target.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        );
    }
    Ok(())
}

fn write_hkcu_str(subkey: &str, value_name: Option<&str>, data: &str) -> Result<()> {
    let sub_w: Vec<u16> = format!("{subkey}\0").encode_utf16().collect();
    let mut hkey = HKEY::default();
    unsafe {
        RegCreateKeyExW(
            HKEY_CURRENT_USER,
            PCWSTR(sub_w.as_ptr()),
            Some(0),
            None,
            REG_OPTION_NON_VOLATILE,
            KEY_WRITE,
            None,
            &mut hkey,
            None,
        )
        .ok()
        .context("RegCreateKeyExW failed")?;

        let name_w: Option<Vec<u16>> =
            value_name.map(|n| format!("{n}\0").encode_utf16().collect());
        let data_w: Vec<u16> = format!("{data}\0").encode_utf16().collect();
        let byte_slice =
            std::slice::from_raw_parts(data_w.as_ptr().cast::<u8>(), data_w.len() * 2);

        let res = RegSetValueExW(
            hkey,
            name_w
                .as_ref()
                .map_or(PCWSTR::null(), |v| PCWSTR(v.as_ptr())),
            Some(0),
            REG_SZ,
            Some(byte_slice),
        )
        .ok()
        .context("RegSetValueExW failed");
        let _ = RegCloseKey(hkey);
        res
    }
}
