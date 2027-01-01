#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! CandyPlayer Desktop Entrypoint (Windows 7 SP1–11 / macOS 13+ arm64 & x86_64 / Linux).

#[cfg(target_family = "windows")]
mod combase_compat;

#[cfg(all(target_family = "windows", target_vendor = "win7"))]
use oldwin_targets as _;

fn main() {
    let initial_targets: Vec<String> = std::env::args_os()
        .skip(1)
        .filter_map(|arg| arg.into_string().ok())
        .filter(|s| !s.is_empty() && !s.starts_with('-'))
        .collect();

    if let Err(err) = candy_ui::shell::run_shell(initial_targets) {
        eprintln!("CandyPlayer fatal error: {err:#}");
        std::process::exit(1);
    }
}
