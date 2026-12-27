//! User-scope (`HKCU\Software\Classes`) file associations with 5 embedded category `DefaultIcon` resources
//! (`ID 101..=105` inside `CandyPlayer.exe`) + Win11 UCPD compliant Settings & HDR Calibration deep links.

use anyhow::{Context, Result};
use std::env;
use std::path::Path;
use windows::Win32::System::Com::{COINIT_APARTMENTTHREADED, CoInitializeEx, CoUninitialize};
use windows::Win32::System::Registry::{
    HKEY, HKEY_CURRENT_USER, KEY_WRITE, REG_OPTION_NON_VOLATILE, REG_SZ, RegCloseKey,
    RegCreateKeyExW, RegDeleteTreeW, RegSetValueExW,
};
use windows::Win32::UI::Shell::{SHCNE_ASSOCCHANGED, SHCNF_IDLIST, SHChangeNotify, ShellExecuteW};
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;
use windows::core::PCWSTR;

/// Semantic category icon embedded as a Win32 `ICON` resource in `CandyPlayer.exe` (`build.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum AssocIconKind {
    Video = 101,
    Audio = 102,
    Disc = 103,
    Playlist = 104,
    Subtitle = 105,
}

impl AssocIconKind {
    pub const ALL: [Self; 5] = [
        Self::Video,
        Self::Audio,
        Self::Disc,
        Self::Playlist,
        Self::Subtitle,
    ];

    pub const fn prog_id(self) -> &'static str {
        match self {
            Self::Video => "CandyPlayer.Video",
            Self::Audio => "CandyPlayer.Audio",
            Self::Disc => "CandyPlayer.Disc",
            Self::Playlist => "CandyPlayer.Playlist",
            Self::Subtitle => "CandyPlayer.Subtitle",
        }
    }

    pub const fn friendly_name(self) -> &'static str {
        match self {
            Self::Video => "CandyPlayer Video File",
            Self::Audio => "CandyPlayer Audio File",
            Self::Disc => "CandyPlayer Disc Image",
            Self::Playlist => "CandyPlayer Playlist",
            Self::Subtitle => "CandyPlayer Subtitle / Lyrics",
        }
    }

    pub const fn icon_resource_id(self) -> u16 {
        self as u16
    }
}

/// Map a file extension (with or without leading dot) to its semantic category icon resource.
pub fn classify_extension_icon_kind(ext: &str) -> AssocIconKind {
    let clean = ext.trim().trim_start_matches('.').to_ascii_lowercase();
    match clean.as_str() {
        "iso" | "bdmv" | "mpls" | "ifo" | "vob" | "bup" | "nrg" | "mds" | "mdf" => {
            AssocIconKind::Disc
        }
        "m3u" | "m3u8" | "dpl" | "pls" | "xspf" | "cue" | "wpl" | "asx" => {
            AssocIconKind::Playlist
        }
        "srt" | "ass" | "ssa" | "vtt" | "sup" | "sub" | "idx" | "smi" | "sami" | "lrc"
        | "elrc" | "ttml" | "yrc" | "qrc" | "trc" | "krc" => AssocIconKind::Subtitle,
        "flac" | "alac" | "ape" | "wav" | "aiff" | "aif" | "wv" | "dsf" | "dff" | "mka"
        | "tta" | "tak" | "mlp" | "thd" | "dts" | "dtshd" | "ac3" | "eac3" | "mp3" | "aac"
        | "m4a" | "ogg" | "oga" | "opus" | "wma" | "m4b" | "mp2" | "amr" | "mid" | "midi"
        | "ra" | "weba" => AssocIconKind::Audio,
        _ => AssocIconKind::Video,
    }
}

/// Format Windows `DefaultIcon` registry value (`"<exe>",-<res_id>` or a custom `.ico` override path).
pub fn resolve_default_icon_spec(
    exe_path: &Path,
    kind: AssocIconKind,
    custom_override: Option<&Path>,
) -> String {
    if let Some(custom) = custom_override
        && custom.is_file()
    {
        return format!("\"{}\",0", custom.display());
    }
    format!("\"{}\",-{}", exe_path.display(), kind.icon_resource_id())
}

/// Register selected extensions under `HKCU\Software\Classes` with per-category `ProgID` & embedded `DefaultIcon`
/// (no admin UAC prompt, never runs unless explicitly requested).
pub fn register_hkcu_associations(extensions: &[String]) -> Result<usize> {
    let exe = env::current_exe().context("failed to resolve executable path")?;
    let open_cmd = format!("\"{}\" \"%1\"", exe.display());

    for kind in AssocIconKind::ALL {
        let prog_id = kind.prog_id();
        let icon_spec = resolve_default_icon_spec(&exe, kind, None);
        write_hkcu_str(&format!("Software\\Classes\\{prog_id}"), None, kind.friendly_name())?;
        write_hkcu_str(
            &format!("Software\\Classes\\{prog_id}\\DefaultIcon"),
            None,
            &icon_spec,
        )?;
        write_hkcu_str(
            &format!("Software\\Classes\\{prog_id}\\shell\\open\\command"),
            None,
            &open_cmd,
        )?;
    }

    let mut applied = 0usize;
    for ext in extensions {
        let clean = ext.trim().trim_start_matches('.');
        if clean.is_empty() || !clean.bytes().all(|b| b.is_ascii_alphanumeric()) {
            continue;
        }
        let prog_id = classify_extension_icon_kind(clean).prog_id();
        let key_path = format!("Software\\Classes\\.{clean}\\OpenWithProgids");
        if write_hkcu_str(&key_path, Some(prog_id), "").is_ok() {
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

/// Register or remove "使用 CandyPlayer 播放" in Windows Explorer right-click menu (HKCU, zero UAC).
pub fn set_hkcu_explorer_context_menu(enabled: bool) -> Result<()> {
    let targets = [
        "Software\\Classes\\*\\shell\\CandyPlayer",
        "Software\\Classes\\Directory\\shell\\CandyPlayer",
    ];
    if enabled {
        let exe = env::current_exe().context("failed to resolve executable path")?;
        let icon = format!("\"{}\",0", exe.display());
        let cmd = format!("\"{}\" \"%1\"", exe.display());
        for root in targets {
            write_hkcu_str(root, None, "使用 CandyPlayer 播放")?;
            write_hkcu_str(root, Some("Icon"), &icon)?;
            write_hkcu_str(&format!("{root}\\command"), None, &cmd)?;
        }
    } else {
        for root in targets {
            let sub_w: Vec<u16> = format!("{root}\0").encode_utf16().collect();
            unsafe {
                let _ = RegDeleteTreeW(HKEY_CURRENT_USER, PCWSTR(sub_w.as_ptr()));
            }
        }
    }
    unsafe {
        SHChangeNotify(SHCNE_ASSOCCHANGED, SHCNF_IDLIST, None, None);
    }
    Ok(())
}

/// Launch a Windows protocol URI (`ms-settings:`, `ms-windows-store:`) on a detached STA thread.
/// Calling `ShellExecuteW` synchronously on the GPUI UI thread for UWP/modern protocol URIs pumps
/// COM/RPC messages re-entrantly into GPUI's `wnd_proc` while `App` is mutably borrowed, causing an
/// immediate freeze + `RefCell` abort crash.
fn shell_open_uri(uri: &str) -> Result<()> {
    let uri_owned = uri.to_string();
    std::thread::Builder::new()
        .name("candy-shell-open".into())
        .spawn(move || {
            let op: Vec<u16> = "open\0".encode_utf16().collect();
            let target: Vec<u16> = format!("{uri_owned}\0").encode_utf16().collect();
            unsafe {
                let hr = CoInitializeEx(None, COINIT_APARTMENTTHREADED);
                let _ = ShellExecuteW(
                    None,
                    PCWSTR(op.as_ptr()),
                    PCWSTR(target.as_ptr()),
                    None,
                    None,
                    SW_SHOWNORMAL,
                );
                if hr.is_ok() {
                    CoUninitialize();
                }
            }
        })
        .context("failed to spawn shell-open thread")?;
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
