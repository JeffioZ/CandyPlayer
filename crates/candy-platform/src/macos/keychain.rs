//! macOS Keychain credential storage via `/usr/bin/security` (generic password items).

use anyhow::{Result, bail};
use std::process::Command;

pub fn store_keychain_credential(target: &str, username: &str, secret: &str) -> Result<()> {
    let status = Command::new("/usr/bin/security")
        .args([
            "add-generic-password",
            "-U",
            "-s",
            target,
            "-a",
            username,
            "-w",
            secret,
        ])
        .status()?;
    if !status.success() {
        bail!("macOS Keychain add-generic-password failed with status {status}");
    }
    Ok(())
}

pub fn load_keychain_credential(target: &str) -> Result<Option<(String, String)>> {
    let out = Command::new("/usr/bin/security")
        .args(["find-generic-password", "-s", target, "-g"])
        .output()?;
    if !out.status.success() {
        return Ok(None);
    }
    let stdout = String::from_utf8_lossy(&out.stdout);
    let stderr = String::from_utf8_lossy(&out.stderr);
    Ok(parse_security_generic_password(&stdout, &stderr))
}

/// Pure-Rust parser for `security find-generic-password -g` stdout + stderr output.
pub fn parse_security_generic_password(stdout: &str, stderr: &str) -> Option<(String, String)> {
    let mut username: Option<String> = None;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"acct\"<blob>=") {
            username = Some(rest.trim_matches('"').to_string());
            break;
        }
    }

    let mut secret: Option<String> = None;
    for line in stderr.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("password:") {
            let val = rest.trim();
            let stripped = val
                .strip_prefix('"')
                .and_then(|s| s.strip_suffix('"'))
                .unwrap_or(val);
            secret = Some(stripped.to_string());
            break;
        }
    }

    match (username, secret) {
        (Some(u), Some(s)) => Some((u, s)),
        _ => None,
    }
}
