//! Windows Credential Manager storage for NAS / WebDAV credentials (never stored plaintext on disk).

use anyhow::{Context, Result};
use std::ptr;
use windows::Win32::Security::Credentials::{
    CRED_PERSIST_LOCAL_MACHINE, CRED_TYPE_GENERIC, CREDENTIALW, CredFree, CredReadW, CredWriteW,
};
use windows::core::{PCWSTR, PWSTR};

fn service_target(target: &str) -> Vec<u16> {
    let full = if target.starts_with("CandyPlayer/") {
        target.to_string()
    } else {
        format!("CandyPlayer/{target}")
    };
    full.encode_utf16().chain(std::iter::once(0)).collect()
}

pub fn save_win_credential(target: &str, username: &str, secret: &str) -> Result<()> {
    if secret.len() > 512 {
        anyhow::bail!("Windows Credential Manager secret exceeds 512-byte limit");
    }
    let mut target_w = service_target(target);
    let mut user_w: Vec<u16> = username.encode_utf16().chain(std::iter::once(0)).collect();
    let mut blob: Vec<u8> = secret.as_bytes().to_vec();

    let cred = CREDENTIALW {
        Flags: Default::default(),
        Type: CRED_TYPE_GENERIC,
        TargetName: PWSTR(target_w.as_mut_ptr()),
        Comment: PWSTR::null(),
        LastWritten: Default::default(),
        CredentialBlobSize: blob.len() as u32,
        CredentialBlob: blob.as_mut_ptr(),
        Persist: CRED_PERSIST_LOCAL_MACHINE,
        AttributeCount: 0,
        Attributes: ptr::null_mut(),
        TargetAlias: PWSTR::null(),
        UserName: PWSTR(user_w.as_mut_ptr()),
    };

    unsafe { CredWriteW(&cred, 0) }.context("CredWriteW failed")
}

pub fn read_win_credential(target: &str) -> Result<Option<(String, String)>> {
    let target_w = service_target(target);
    let mut pcred: *mut CREDENTIALW = ptr::null_mut();
    let res = unsafe {
        CredReadW(
            PCWSTR(target_w.as_ptr()),
            CRED_TYPE_GENERIC,
            Some(0),
            &mut pcred,
        )
    };
    if res.is_err() || pcred.is_null() {
        return Ok(None);
    }

    let out = unsafe {
        let cred = &*pcred;
        let user = if cred.UserName.is_null() {
            String::new()
        } else {
            cred.UserName.to_string().unwrap_or_default()
        };
        let secret = if cred.CredentialBlob.is_null() || cred.CredentialBlobSize == 0 {
            String::new()
        } else {
            let slice =
                std::slice::from_raw_parts(cred.CredentialBlob, cred.CredentialBlobSize as usize);
            String::from_utf8_lossy(slice).into_owned()
        };
        CredFree(pcred.cast());
        (user, secret)
    };

    Ok(Some(out))
}
