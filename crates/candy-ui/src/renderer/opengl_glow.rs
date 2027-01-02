//! Cross-platform OpenGL (`glutin` + `egui_glow`) renderer for Windows 7 SP1, compatibility mode,
//! macOS, and Linux — hosts single-window `libmpv` OpenGL Render API video compositing.

use crate::renderer::{RendererDiagnostics, RendererKind, UiRenderer, current_os_label};
use anyhow::{Context, Result, anyhow};
use candy_engine::mpv::opengl_render::GlProcAddressLoader;
use egui::{ClippedPrimitive, TexturesDelta};
use glow::HasContext as _;
use glutin::config::ConfigTemplateBuilder;
use glutin::context::{
    ContextApi, ContextAttributesBuilder, NotCurrentGlContext, PossiblyCurrentContext, Version,
};
use glutin::display::{GetGlDisplay, GlDisplay};
use glutin::surface::{GlSurface, Surface, SurfaceAttributesBuilder, SwapInterval, WindowSurface};
use glutin_winit::{DisplayBuilder, GlWindow};
use raw_window_handle::HasWindowHandle;
use std::ffi::{CStr, c_void};
use std::num::NonZeroU32;
use std::sync::Arc;
use winit::event_loop::ActiveEventLoop;
use winit::window::{Window, WindowAttributes};

pub struct OpenGlGlowRenderer {
    _gl: Arc<glow::Context>,
    painter: egui_glow::Painter,
    gl_context: PossiblyCurrentContext,
    gl_surface: Surface<WindowSurface>,
    width: u32,
    height: u32,
    diag: RendererDiagnostics,
    proc_loader: GlProcAddressLoader,
}

impl OpenGlGlowRenderer {
    /// Create both the `winit::Window` (bound to a matching GL pixel format) and the `OpenGlGlowRenderer`.
    pub fn create_with_window(
        event_loop: &ActiveEventLoop,
        window_attrs: WindowAttributes,
    ) -> Result<(Arc<Window>, Self)> {
        let template = ConfigTemplateBuilder::new()
            .with_depth_size(0)
            .with_stencil_size(0);

        let display_builder = DisplayBuilder::new().with_window_attributes(Some(window_attrs));
        let build_res = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            display_builder.build(event_loop, template, |configs| {
                configs
                    .reduce(|accum, config| {
                        let a_samples = glutin::config::GlConfig::num_samples(&accum);
                        let b_samples = glutin::config::GlConfig::num_samples(&config);
                        if b_samples < a_samples { config } else { accum }
                    })
                    .expect("no compatible OpenGL pixel format found")
            })
        }))
        .map_err(|_| anyhow!("no compatible OpenGL pixel format found"))?;
        let (window, gl_config) =
            build_res.map_err(|e| anyhow!("OpenGL DisplayBuilder failed: {e}"))?;

        let window = Arc::new(window.context("DisplayBuilder did not create a window")?);
        let raw_window_handle = window
            .window_handle()
            .map_err(|e| anyhow!("window_handle failed: {e}"))?
            .as_raw();
        let gl_display = gl_config.display();

        // On macOS, CGL only exposes Core Profile 4.1 / 3.2 (never 3.0; default falls back to 2.1).
        // On Windows/Linux, try OpenGL 3.3 -> 3.0 -> default (2.1+) for Win7 legacy GPU support.
        #[cfg(target_os = "macos")]
        let candidates = [
            ContextAttributesBuilder::new()
                .with_context_api(ContextApi::OpenGl(Some(Version::new(4, 1))))
                .build(Some(raw_window_handle)),
            ContextAttributesBuilder::new()
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 2))))
                .build(Some(raw_window_handle)),
        ];
        #[cfg(not(target_os = "macos"))]
        let candidates = [
            ContextAttributesBuilder::new()
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 3))))
                .build(Some(raw_window_handle)),
            ContextAttributesBuilder::new()
                .with_context_api(ContextApi::OpenGl(Some(Version::new(3, 0))))
                .build(Some(raw_window_handle)),
            ContextAttributesBuilder::new().build(Some(raw_window_handle)),
        ];

        let mut not_current = None;
        let mut last_err = None;
        for attrs in candidates {
            match unsafe { gl_display.create_context(&gl_config, &attrs) } {
                Ok(ctx) => {
                    not_current = Some(ctx);
                    break;
                }
                Err(e) => last_err = Some(e),
            }
        }
        let not_current = not_current
            .ok_or_else(|| anyhow!("Failed to create OpenGL context: {last_err:?}"))?;

        let size = window.inner_size();
        let w = size.width.max(1);
        let h = size.height.max(1);
        let attrs = window
            .build_surface_attributes(SurfaceAttributesBuilder::<WindowSurface>::new())
            .map_err(|e| anyhow!("build_surface_attributes failed: {e}"))?;
        let gl_surface = unsafe { gl_display.create_window_surface(&gl_config, &attrs) }
            .map_err(|e| anyhow!("create_window_surface failed: {e}"))?;
        let gl_context = not_current
            .make_current(&gl_surface)
            .map_err(|e| anyhow!("make_current failed: {e}"))?;

        let _ = gl_surface.set_swap_interval(&gl_context, SwapInterval::Wait(NonZeroU32::MIN));

        let display_for_loader = gl_display.clone();
        let proc_loader: GlProcAddressLoader = Arc::new(move |name: &CStr| {
            display_for_loader.get_proc_address(name) as *mut c_void
        });

        let gl = Arc::new(unsafe {
            glow::Context::from_loader_function_cstr(|name| gl_display.get_proc_address(name))
        });

        let (vendor, renderer, version) = unsafe {
            (
                gl.get_parameter_string(glow::VENDOR),
                gl.get_parameter_string(glow::RENDERER),
                gl.get_parameter_string(glow::VERSION),
            )
        };
        let painter = egui_glow::Painter::new(Arc::clone(&gl), "", None, true)
            .map_err(|e| anyhow!("egui_glow::Painter::new failed: {e}"))?;

        let diag = RendererDiagnostics {
            kind: RendererKind::OpenGlGlow,
            backend_label: if cfg!(target_os = "macos") {
                "OpenGL 单窗口兼容合成 (vo=libmpv · CGL Core)".into()
            } else {
                "OpenGL 单窗口合成 (vo=libmpv · 兼容模式)".into()
            },
            vendor,
            renderer,
            version,
            os_label: current_os_label(),
            hdr_passthrough_active: false,
        };

        Ok((
            window,
            Self {
                _gl: gl,
                painter,
                gl_context,
                gl_surface,
                width: w,
                height: h,
                diag,
                proc_loader,
            },
        ))
    }
}

impl UiRenderer for OpenGlGlowRenderer {
    fn kind(&self) -> RendererKind {
        RendererKind::OpenGlGlow
    }

    fn diagnostics(&self) -> RendererDiagnostics {
        self.diag.clone()
    }

    fn max_texture_side(&self) -> usize {
        self.painter.max_texture_side().clamp(1024, 4096)
    }

    fn resize(&mut self, width_px: u32, height_px: u32) {
        let w = width_px.max(1);
        let h = height_px.max(1);
        self.width = w;
        self.height = h;
        if let (Some(nw), Some(nh)) = (NonZeroU32::new(w), NonZeroU32::new(h)) {
            self.gl_surface.resize(&self.gl_context, nw, nh);
        }
    }

    fn paint(
        &mut self,
        clear_rgba: [f32; 4],
        pixels_per_point: f32,
        clipped_primitives: &[ClippedPrimitive],
        textures_delta: &mut TexturesDelta,
    ) -> Result<()> {
        let dims = [self.width.max(1), self.height.max(1)];
        self.painter.clear(dims, clear_rgba);
        self.painter
            .paint_and_update_textures(dims, pixels_per_point, clipped_primitives, textures_delta);
        self.gl_surface
            .swap_buffers(&self.gl_context)
            .map_err(|e| anyhow!("OpenGL swap_buffers failed: {e}"))?;
        Ok(())
    }

    fn mpv_gl_proc_loader(&self) -> Option<GlProcAddressLoader> {
        Some(Arc::clone(&self.proc_loader))
    }

    fn destroy(&mut self) {
        self.painter.destroy();
    }
}
