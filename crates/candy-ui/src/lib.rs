//! CandyPlayer Unified Cross-Platform Desktop Client (`winit` + `egui`):
//! - Windows 10/11: Native Direct3D 11 + DirectComposition UI + `DualLayerHdrHost` 10-bit HDR video
//! - Windows 7 SP1 / 8 / 8.1 / Compat Mode: Single-window OpenGL + `libmpv` OpenGL Render API
//! - macOS 13.0+ (Apple Silicon & Intel): Native Metal (`CAMetalLayer` + `RGBA16Float` EDR) +
//!   zero-copy `IOSurface` (`GL_RGBA16F` -> `MTLTexture`) + `libmpv` (`vo=libmpv` + `VideoToolbox`)
//! - Linux: Single-window OpenGL + `libmpv` OpenGL Render API

pub mod app;
pub mod audio_view;
pub mod backdrop;
pub mod chrome;
pub mod components;
pub mod overlays;
pub mod renderer;
pub mod shell;
pub mod state;
pub mod theme;
pub mod video_layer;
