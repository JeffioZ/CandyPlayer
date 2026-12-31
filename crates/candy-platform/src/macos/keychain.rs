//! macOS Keychain credential storage via `/usr/bin/security` (generic password items).

use anyhow::{Result, bail};
use std::io::Write;
use std::process::{Command, Stdio};

fn namespaced_service(target: &str) -> String {
    if target.starts_with("CandyPlayer/") {
        target.to_string()
    } else {
        format!("CandyPlayer/{target}")
    }
}

fn quote_security_arg(s: &str) -> Result<String> {
    if s.bytes().any(|b| b == b'\r' || b == b'\n' || b == 0) {
        bail!("macOS Keychain argument cannot contain NUL or newline bytes");
    }
    let escaped = s.replace('\\', "\\\\").replace('"', "\\\"");
    Ok(format!("\"{escaped}\""))
}

pub fn store_keychain_credential(target: &str, username: &str, secret: &str) -> Result<()> {
    let service = namespaced_service(target);
    // Feed command via `/usr/bin/security -i` stdin so plaintext `secret` never appears in process `argv`.
    let line = format!(
        "add-generic-password -U -s {} -a {} -w {}\n",
        quote_security_arg(&service)?,
        quote_security_arg(username)?,
        quote_security_arg(secret)?,
    );
    let mut child = Command::new("/usr/bin/security")
        .arg("-i")
        .stdin(Stdio::piped())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .spawn()?;
    if let Some(mut stdin) = child.stdin.take() {
        stdin.write_all(line.as_bytes())?;
    }
    let status = child.wait()?;
    if !status.success() {
        bail!("macOS Keychain add-generic-password failed with status {status}");
    }
    Ok(())
}

pub fn load_keychain_credential(target: &str) -> Result<Option<(String, String)>> {
    let service = namespaced_service(target);
    for candidate in [service.as_str(), target] {
        let out = Command::new("/usr/bin/security")
            .args(["find-generic-password", "-s", candidate, "-g"])
            .output()?;
        if out.status.success() {
            let stdout = String::from_utf8_lossy(&out.stdout);
            let stderr = String::from_utf8_lossy(&out.stderr);
            if let Some(pair) = parse_security_generic_password(&stdout, &stderr) {
                return Ok(Some(pair));
            }
        }
        if candidate == target {
            break;
        }
    }
    Ok(None)
}

/// Pure-Rust parser for `security find-generic-password -g` stdout + stderr output.
pub fn parse_security_generic_password(stdout: &str, stderr: &str) -> Option<(String, String)> {
    let mut username: Option<String> = None;
    for line in stdout.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("\"acct\"<blob>=") {
            let val = rest.trim();
            if let Some(hex_and_rest) = val.strip_prefix("0x") {
                let hex_str = hex_and_rest.split_whitespace().next().unwrap_or("");
                if let Some(decoded) = decode_hex_utf8(hex_str) {
                    username = Some(decoded);
                    break;
                }
            }
            username = Some(val.trim_matches('"').to_string());
            break;
        }
    }

    let mut secret: Option<String> = None;
    for line in stderr.lines() {
        let trimmed = line.trim();
        if let Some(rest) = trimmed.strip_prefix("password:") {
            let val = rest.trim();
            if let Some(hex_and_rest) = val.strip_prefix("0x") {
                let hex_str = hex_and_rest.split_whitespace().next().unwrap_or("");
                if let Some(decoded) = decode_hex_utf8(hex_str) {
                    secret = Some(decoded);
                    break;
                }
            }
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

fn decode_hex_utf8(hex: &str) -> Option<String> {
    let bytes = hex.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let mut out = Vec::with_capacity(bytes.len() / 2);
    for pair in bytes.as_chunks::<2>().0 {
        let hi = hex_nibble(pair[0])?;
        let lo = hex_nibble(pair[1])?;
        out.push((hi << 4) | lo);
    }
    String::from_utf8(out).ok()
}

fn hex_nibble(b: u8) -> Option<u8> {
    match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        b'A'..=b'F' => Some(b - b'A' + 10),
        _ => None,
    }
}
