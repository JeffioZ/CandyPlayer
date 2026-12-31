//! Unified `winit 0.30` + `egui-winit 0.38` native desktop shell orchestrating:
//! - Windows 10/11: Native `D3D11 + DirectComposition` (`WS_EX_NOREDIRECTIONBITMAP`) +
//!   `DualLayerHdrHost` (`vo=gpu-next` D3D11 Flip 10-bit HDR passthrough)
//! - Windows 7 SP1 / Compat Mode / macOS / Linux: Single-window `glutin + egui_glow` OpenGL +
//!   `libmpv` OpenGL Render API (`vo=libmpv`)
//! - Native window geometry persistence with multi-monitor work-area clamp (unplugged monitor safe)
//! - Zero-CPU-idle `ControlFlow::WaitUntil` scheduling and Windows 7+ `ITaskbarList3` progress sync.

use crate::app::{CandyWin7App, resolve_portable_data_dir};
use crate::components::icons::build_winit_window_icon;
#[cfg(target_family = "windows")]
use crate::renderer::d3d11_dcomp::D3d11DcompRenderer;
use crate::renderer::opengl_glow::OpenGlGlowRenderer;
#[cfg(target_family = "windows")]
use crate::renderer::write_d3d11_probe;
use crate::renderer::{
    RendererKind, RendererPreference, UiRenderer, clear_d3d11_probe, should_try_d3d11_dcomp,
};
use anyhow::{Result, anyhow};
use candy_core::config::settings::Settings;
use candy_engine::backend::{MockPlaybackEngine, PlaybackEngine};
use candy_engine::mpv::client::MpvPlaybackEngine;
#[cfg(target_family = "windows")]
use candy_platform::windows::display_gpu::enumerate_win32_monitors;
#[cfg(target_family = "windows")]
use candy_platform::TaskbarPlaybackState;
#[cfg(target_family = "windows")]
use candy_platform::windows::taskbar::update_taskbar_progress;
#[cfg(target_family = "windows")]
use candy_platform::windows::video_host::{DualLayerHdrHost, apply_dark_rounded_chrome};
use egui::{ViewportCommand, ViewportId, ViewportInfo};
#[cfg(target_family = "windows")]
use raw_window_handle::HasWindowHandle;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
use winit::dpi::{LogicalPosition, LogicalSize, PhysicalPosition};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Window, WindowAttributes, WindowId};

#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    Repaint,
}

pub fn run_shell(initial_files: Vec<PathBuf>) -> Result<()> {
    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| anyhow!("EventLoop::build failed: {e}"))?;
    let proxy = event_loop.create_proxy();
    let mut runner = CandyShellRunner {
        initial_files,
        proxy,
        runtime: None,
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|e| anyhow!("EventLoop::run_app failed: {e}"))?;
    Ok(())
}

struct ActiveRuntime {
    window: Arc<Window>,
    egui_ctx: egui::Context,
    egui_state: egui_winit::State,
    renderer: Box<dyn UiRenderer>,
    app: CandyWin7App,
    viewport_info: ViewportInfo,
    data_dir: PathBuf,
    first_present_done: bool,
    #[cfg(target_family = "windows")]
    hdr_host: Option<DualLayerHdrHost>,
    #[cfg(target_family = "windows")]
    hwnd_raw: isize,
    #[cfg(target_family = "windows")]
    last_taskbar_sync: Instant,
    next_repaint_at: Option<Instant>,
}

struct CandyShellRunner {
    initial_files: Vec<PathBuf>,
    proxy: EventLoopProxy<UserEvent>,
    runtime: Option<ActiveRuntime>,
}

impl CandyShellRunner {
    fn bootstrap(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let data_dir = resolve_portable_data_dir();
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = Settings::load_or_default(&data_dir.join("settings.toml"));

        let (init_w, init_h, init_pos, start_maximized) = compute_safe_initial_geometry(&settings);
        let mut base_attrs = WindowAttributes::default()
            .with_title("CandyPlayer")
            .with_decorations(false)
            .with_inner_size(LogicalSize::new(f64::from(init_w), f64::from(init_h)))
            .with_min_inner_size(LogicalSize::new(364.0, 88.0))
            .with_visible(false);
        if let Some(icon) = build_winit_window_icon() {
            base_attrs = base_attrs.with_window_icon(Some(icon));
        }
        if let Some((px, py)) = init_pos {
            base_attrs = base_attrs.with_position(LogicalPosition::new(f64::from(px), f64::from(py)));
        }

        let pref = RendererPreference::from_env_or_str(None);
        let try_d3d11 = should_try_d3d11_dcomp(pref, &data_dir);

        #[allow(unused_mut)]
        let mut window_and_renderer: Option<(Arc<Window>, Box<dyn UiRenderer>)> = None;
        #[cfg(target_family = "windows")]
        let mut hdr_host: Option<DualLayerHdrHost> = None;

        #[cfg(target_family = "windows")]
        if try_d3d11 {
            use winit::platform::windows::WindowAttributesExtWindows as _;
            write_d3d11_probe(&data_dir);
            let d3d_attrs = base_attrs
                .clone()
                .with_transparent(false)
                .with_no_redirection_bitmap(true);
            match event_loop.create_window(d3d_attrs) {
                Ok(win) => {
                    let win = Arc::new(win);
                    let hwnd_raw = extract_hwnd(&win);
                    let sz = win.inner_size();
                    match D3d11DcompRenderer::new(hwnd_raw, sz.width.max(1), sz.height.max(1)) {
                        Ok(d3d) => {
                            apply_dark_rounded_chrome(hwnd_raw, false);
                            match DualLayerHdrHost::bind_overlay(hwnd_raw, settings.general.edge_snap) {
                                Ok(host) => hdr_host = Some(host),
                                Err(err) => {
                                    tracing::warn!("DualLayerHdrHost bind failed: {err:#}");
                                }
                            }
                            window_and_renderer = Some((win, Box::new(d3d)));
                        }
                        Err(err) => {
                            tracing::warn!(
                                "D3D11 + DirectComposition unavailable ({err:#}); falling back to OpenGL"
                            );
                            clear_d3d11_probe(&data_dir);
                        }
                    }
                }
                Err(err) => {
                    tracing::warn!("D3D11 window creation failed ({err}); falling back to OpenGL");
                    clear_d3d11_probe(&data_dir);
                }
            }
        }
        #[cfg(not(target_family = "windows"))]
        let _ = try_d3d11;

        let (window, renderer): (Arc<Window>, Box<dyn UiRenderer>) = match window_and_renderer {
            Some(pair) => pair,
            None => {
                let (win, gl) = OpenGlGlowRenderer::create_with_window(event_loop, base_attrs)?;
                #[cfg(target_family = "windows")]
                {
                    let hwnd_raw = extract_hwnd(&win);
                    apply_dark_rounded_chrome(hwnd_raw, false);
                }
                (win, Box::new(gl))
            }
        };

        #[cfg(target_family = "windows")]
        let hwnd_raw = extract_hwnd(&window);

        let egui_ctx = egui::Context::default();
        let repaint_proxy = self.proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            if info.delay <= Duration::from_millis(2) {
                let _ = repaint_proxy.send_event(UserEvent::Repaint);
            }
        });

        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(window.scale_factor() as f32),
            None,
            None,
        );

        let renderer_diag = renderer.diagnostics();
        let engine_conf = data_dir.join("engine.conf");
        let conf_opt = engine_conf.is_file().then_some(engine_conf.as_path());

        let mut mpv_opengl: Option<Arc<MpvPlaybackEngine>> = None;
        let mut has_d3d11_video = false;
        let mut mpv_init_error: Option<String> = None;

        let engine: Arc<dyn PlaybackEngine> = match renderer.kind() {
            RendererKind::D3d11Dcomp => {
                #[cfg(target_family = "windows")]
                let wid = hdr_host.map(|h| h.video_hwnd as i64);
                #[cfg(not(target_family = "windows"))]
                let wid: Option<i64> = None;

                match MpvPlaybackEngine::try_new(wid, conf_opt) {
                    Ok(mpv) => {
                        has_d3d11_video = wid.is_some();
                        Arc::new(mpv)
                    }
                    Err(err) => {
                        mpv_init_error = Some(format!("{err:#}"));
                        Arc::new(MockPlaybackEngine::new())
                    }
                }
            }
            RendererKind::OpenGlGlow => match MpvPlaybackEngine::try_new_libmpv_opengl(conf_opt) {
                Ok(mpv) => {
                    let mpv = Arc::new(mpv);
                    if let Some(loader) = renderer.mpv_gl_proc_loader() {
                        let wake_proxy = self.proxy.clone();
                        let wake_ctx = egui_ctx.clone();
                        let wake_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                            wake_ctx.request_repaint();
                            let _ = wake_proxy.send_event(UserEvent::Repaint);
                        });
                        // SAFETY: OpenGL context is current immediately after `OpenGlGlowRenderer::create_with_window`.
                        match unsafe { mpv.attach_opengl_render_context(loader, wake_cb) } {
                            Ok(()) => mpv_opengl = Some(Arc::clone(&mpv)),
                            Err(err) => {
                                mpv_init_error =
                                    Some(format!("libmpv OpenGL 渲染上下文挂载失败: {err:#}"));
                            }
                        }
                    }
                    mpv
                }
                Err(err) => {
                    mpv_init_error = Some(format!("{err:#}"));
                    Arc::new(MockPlaybackEngine::new())
                }
            },
        };

        let files = std::mem::take(&mut self.initial_files);
        let mut app = CandyWin7App::new(
            &egui_ctx,
            data_dir.clone(),
            settings,
            engine,
            mpv_opengl,
            has_d3d11_video,
            mpv_init_error,
            renderer_diag,
            files,
        );
        app.set_initial_window_state(init_w, init_h, start_maximized);

        if start_maximized {
            window.set_maximized(true);
        }
        window.set_visible(true);
        window.request_redraw();

        self.runtime = Some(ActiveRuntime {
            window,
            egui_ctx,
            egui_state,
            renderer,
            app,
            viewport_info: ViewportInfo::default(),
            data_dir,
            first_present_done: false,
            #[cfg(target_family = "windows")]
            hdr_host,
            #[cfg(target_family = "windows")]
            hwnd_raw,
            #[cfg(target_family = "windows")]
            last_taskbar_sync: Instant::now(),
            next_repaint_at: None,
        });
        Ok(())
    }

    fn save_geometry_and_exit(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(rt) = &mut self.runtime {
            persist_window_geometry(rt);
            rt.app.on_exit();
            rt.renderer.destroy();
        }
        self.runtime = None;
        event_loop.exit();
    }
}

impl ApplicationHandler<UserEvent> for CandyShellRunner {
    fn resumed(&mut self, event_loop: &ActiveEventLoop) {
        if self.runtime.is_some() {
            return;
        }
        if let Err(err) = self.bootstrap(event_loop) {
            tracing::error!("CandyPlayer startup failed: {err:#}");
            event_loop.exit();
        }
    }

    fn user_event(&mut self, _event_loop: &ActiveEventLoop, event: UserEvent) {
        match event {
            UserEvent::Repaint => {
                if let Some(rt) = &self.runtime {
                    rt.window.request_redraw();
                }
            }
        }
    }

    fn window_event(
        &mut self,
        event_loop: &ActiveEventLoop,
        _window_id: WindowId,
        event: WindowEvent,
    ) {
        let Some(rt) = &mut self.runtime else {
            return;
        };

        match &event {
            WindowEvent::CloseRequested => {
                self.save_geometry_and_exit(event_loop);
                return;
            }
            WindowEvent::Resized(size) => {
                if size.width > 0 && size.height > 0 {
                    rt.renderer.resize(size.width, size.height);
                    rt.app.sync_window_maximized(rt.window.is_maximized());
                }
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let sz = rt.window.inner_size();
                if sz.width > 0 && sz.height > 0 {
                    rt.renderer.resize(sz.width, sz.height);
                }
            }
            WindowEvent::RedrawRequested => {
                render_frame(rt, event_loop);
                if rt.app.close_requested() {
                    self.save_geometry_and_exit(event_loop);
                }
                return;
            }
            _ => {}
        }

        let resp = rt.egui_state.on_window_event(&rt.window, &event);
        if resp.repaint {
            rt.window.request_redraw();
        }
    }

    fn about_to_wait(&mut self, event_loop: &ActiveEventLoop) {
        let Some(rt) = &mut self.runtime else {
            return;
        };
        if let Some(at) = rt.next_repaint_at {
            let now = Instant::now();
            if now >= at {
                rt.next_repaint_at = None;
                rt.window.request_redraw();
            } else {
                event_loop.set_control_flow(ControlFlow::WaitUntil(at));
            }
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

fn render_frame(rt: &mut ActiveRuntime, _event_loop: &ActiveEventLoop) {
    #[cfg(target_family = "windows")]
    if let Some(host) = &rt.hdr_host {
        let video_active = rt.app.is_active_d3d11_video();
        host.set_video_layer_active(video_active);
        host.set_fullscreen_chrome(rt.app.is_fullscreen());
    }

    let raw_input = rt.egui_state.take_egui_input(&rt.window);
    let full_output = rt.egui_ctx.run_ui(raw_input, |ui| {
        rt.app.ui(ui);
    });

    rt.egui_state
        .handle_platform_output(&rt.window, full_output.platform_output);

    let mut actions = Vec::new();
    if let Some(vp_out) = full_output.viewport_output.get(&ViewportId::ROOT) {
        let mut forward_cmds = Vec::with_capacity(vp_out.commands.len());
        for cmd in &vp_out.commands {
            match cmd {
                ViewportCommand::Close => {
                    rt.app.mark_close_requested();
                }
                #[cfg(target_family = "windows")]
                ViewportCommand::Maximized(_) if rt.hdr_host.is_some() => {
                    if let Some(host) = &rt.hdr_host {
                        host.toggle_maximize();
                    }
                }
                other => forward_cmds.push(other.clone()),
            }
        }
        egui_winit::process_viewport_commands(
            &rt.egui_ctx,
            &mut rt.viewport_info,
            forward_cmds,
            &rt.window,
            &mut actions,
        );
        rt.next_repaint_at = if vp_out.repaint_delay.is_zero() {
            Some(Instant::now())
        } else if vp_out.repaint_delay < Duration::from_secs(3600) {
            Some(Instant::now() + vp_out.repaint_delay)
        } else {
            None
        };
    }

    let ppp = full_output.pixels_per_point;
    let clipped = rt.egui_ctx.tessellate(full_output.shapes, ppp);
    let mut textures_delta = full_output.textures_delta;
    let clear_rgba = rt.app.frame_clear_rgba();

    if let Err(err) = rt
        .renderer
        .paint(clear_rgba, ppp, &clipped, &mut textures_delta)
    {
        tracing::warn!("Renderer paint error: {err:#}");
    } else if !rt.first_present_done {
        rt.first_present_done = true;
        if rt.renderer.kind() == RendererKind::D3d11Dcomp {
            clear_d3d11_probe(&rt.data_dir);
        }
    }

    if rt.renderer.take_needs_texture_reload() {
        rt.app.invalidate_gpu_textures(&rt.egui_ctx);
        rt.window.request_redraw();
    }

    #[cfg(target_family = "windows")]
    if rt.last_taskbar_sync.elapsed() >= Duration::from_millis(250) {
        rt.last_taskbar_sync = Instant::now();
        let (state, pos, dur) = rt.app.taskbar_progress_state();
        let tb_state = match state {
            0 => TaskbarPlaybackState::NoProgress,
            1 => TaskbarPlaybackState::NormalPlaying,
            _ => TaskbarPlaybackState::PausedAmber,
        };
        update_taskbar_progress(rt.hwnd_raw, tb_state, pos, dur);
    }
}

fn persist_window_geometry(rt: &mut ActiveRuntime) {
    if !rt.app.settings().general.remember_window_geometry || rt.app.is_mini_or_fullscreen() {
        return;
    }

    #[cfg(target_family = "windows")]
    if let Some(host) = &rt.hdr_host {
        let maximized = host.is_maximized();
        if let Some((x, y, w, h)) = host.query_window_geometry() {
            rt.app.update_saved_geometry(Some((x, y)), (w, h), maximized);
            return;
        }
    }

    let scale = rt.window.scale_factor().max(0.5);
    let maximized = rt.window.is_maximized();
    let sz = rt.window.inner_size();
    let lw = (f64::from(sz.width) / scale).round().max(480.0) as u32;
    let lh = (f64::from(sz.height) / scale).round().max(270.0) as u32;
    let pos = rt.window.outer_position().ok().map(|p: PhysicalPosition<i32>| {
        (
            (f64::from(p.x) / scale).round() as i32,
            (f64::from(p.y) / scale).round() as i32,
        )
    });
    if !maximized {
        rt.app.update_saved_geometry(pos, (lw, lh), false);
    } else {
        rt.app.update_saved_maximized(true);
    }
}

/// Compute safe startup `(width, height, pos, maximized)` clamped strictly inside a currently
/// connected monitor's work area so unplugging an external screen never leaves the player off-screen.
fn compute_safe_initial_geometry(settings: &Settings) -> (u32, u32, Option<(i32, i32)>, bool) {
    let default_w = 1120u32;
    let default_h = 680u32;
    if !settings.general.remember_window_geometry {
        return (default_w, default_h, None, false);
    }
    let (sw, sh) = settings.general.saved_window_size;
    #[cfg_attr(not(target_family = "windows"), allow(unused_mut))]
    let mut w = if sw >= 480 { sw } else { default_w };
    #[cfg_attr(not(target_family = "windows"), allow(unused_mut))]
    let mut h = if sh >= 270 { sh } else { default_h };
    let max_flag = settings.general.saved_window_maximized;

    #[cfg(target_family = "windows")]
    {
        let monitors = enumerate_win32_monitors();
        if let Some(pos) = settings.general.saved_window_pos
            && !monitors.is_empty()
        {
            // Find monitor containing saved center, otherwise clamp onto the primary monitor.
            let target = monitors
                .iter()
                .find(|m| {
                    let s = m.scale_factor.max(0.5);
                    let wl = (m.work_area.left as f32 / s).round() as i32;
                    let wt = (m.work_area.top as f32 / s).round() as i32;
                    let wr = (m.work_area.right as f32 / s).round() as i32;
                    let wb = (m.work_area.bottom as f32 / s).round() as i32;
                    let cx = pos.0 + (w as i32) / 2;
                    let cy = pos.1 + (h as i32) / 2;
                    cx >= wl && cx < wr && cy >= wt && cy < wb
                })
                .or_else(|| monitors.iter().find(|m| m.is_primary))
                .or_else(|| monitors.first());

            if let Some(mon) = target {
                let s = mon.scale_factor.max(0.5);
                let wl = (mon.work_area.left as f32 / s).round() as i32;
                let wt = (mon.work_area.top as f32 / s).round() as i32;
                let ww = ((mon.work_area.width() as f32) / s).round().max(480.0) as u32;
                let wh = ((mon.work_area.height() as f32) / s).round().max(270.0) as u32;
                w = w.min(ww);
                h = h.min(wh);
                let cx = pos.0.clamp(wl, wl + (ww.saturating_sub(w)) as i32);
                let cy = pos.1.clamp(wt, wt + (wh.saturating_sub(h)) as i32);
                return (w, h, Some((cx, cy)), max_flag);
            }
        }
    }

    (w, h, settings.general.saved_window_pos, max_flag)
}

#[cfg(target_family = "windows")]
fn extract_hwnd(window: &Window) -> isize {
    use raw_window_handle::RawWindowHandle;
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

#[allow(dead_code)]
fn _ensure_path_ref(_p: &Path) {}
