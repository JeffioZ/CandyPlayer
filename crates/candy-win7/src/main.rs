#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

//! CandyPlayer Windows 7 SP1+ Technical Demo (`eframe` OpenGL 2.1+ + `libmpv` Render API + `oldwin`).

#[cfg(target_family = "windows")]
use oldwin_targets as _;

mod app;
mod backdrop;
#[cfg(target_family = "windows")]
mod combase_compat;
mod demo_tracks;
mod theme;
mod video_layer;

use app::CandyWin7App;
use egui::{Vec2, ViewportBuilder};
use std::path::PathBuf;

fn main() -> eframe::Result<()> {
    let initial_files: Vec<PathBuf> = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .filter(|p| p.exists())
        .collect();

    let native_options = eframe::NativeOptions {
        renderer: eframe::Renderer::Glow,
        viewport: ViewportBuilder::default()
            .with_title("CandyPlayer (Win7 Demo)")
            .with_inner_size(Vec2::new(1120.0, 680.0))
            .with_min_inner_size(Vec2::new(420.0, 88.0))
            .with_decorations(false)
            .with_drag_and_drop(true),
        ..Default::default()
    };

    eframe::run_native(
        "CandyPlayer (Win7 Demo)",
        native_options,
        Box::new(move |cc| Ok(Box::new(CandyWin7App::new(cc, initial_files)))),
    )
}
