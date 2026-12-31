#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! CandyPlayer Unified Cross-OS Desktop Client (`winit` + `egui`):
//! - Windows 10/11: Native Direct3D 11 + DirectComposition UI + `DualLayerHdrHost` 10-bit HDR video
//! - Windows 7 SP1 / Compat Mode / macOS / Linux: Single-window OpenGL + `libmpv` OpenGL Render API

#[cfg(target_family = "windows")]
use oldwin_targets as _;

mod app;
mod audio_view;
mod backdrop;
mod chrome;
#[cfg(target_family = "windows")]
mod combase_compat;
mod components;
mod demo_tracks;
mod overlays;
mod renderer;
mod shell;
mod state;
mod theme;
mod video_layer;

use std::path::PathBuf;

fn main() {
    let initial_files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    if let Err(err) = shell::run_shell(initial_files) {
        eprintln!("CandyPlayer fatal error: {err:#}");
        std::process::exit(1);
    }
}
