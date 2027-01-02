//! Unified `winit 0.30` + `egui-winit 0.38` native desktop shell orchestrating:
//! - Windows 10/11: Native `D3D11 + DirectComposition` (`WS_EX_NOREDIRECTIONBITMAP`) +
//!   `DualLayerHdrHost` (`vo=gpu-next` D3D11 Flip 10-bit HDR passthrough)
//! - macOS 13.0+ (Apple Silicon & Intel): Native `Metal` (`CAMetalLayer` RGBA16Float 1600-nit EDR) +
//!   zero-copy `IOSurface` (`GL_RGBA16F` -> `MTLTexture`) + `libmpv` (`vo=libmpv` + `VideoToolbox`)
//! - Windows 7 SP1 / 8 / 8.1 / Compat Mode / Linux: Single-window `glutin + egui_glow` OpenGL +
//!   `libmpv` OpenGL Render API (`vo=libmpv`)
//! - Native window geometry persistence, single-instance lock, sleep prevention, cursor auto-hide,
//!   session-lock pause, macOS AppleEvent open-URLs, and Win7+ `ITaskbarList3` progress sync.

use crate::app::{CandyApp, load_settings_with_migration};
use crate::components::icons::build_winit_window_icon;
#[cfg(target_family = "windows")]
use crate::renderer::d3d11_dcomp::D3d11DcompRenderer;
#[cfg(target_os = "macos")]
use crate::renderer::macos_metal::{MacosMetalRenderer, install_open_url_handler};
use crate::renderer::opengl_glow::OpenGlGlowRenderer;
#[cfg(target_family = "windows")]
use crate::renderer::write_d3d11_probe;
#[cfg(target_os = "macos")]
use crate::renderer::{clear_metal_probe, should_try_macos_metal, write_metal_probe};
use crate::renderer::{
    RendererKind, RendererPreference, UiRenderer, clear_d3d11_probe, should_try_d3d11_dcomp,
};
use anyhow::{Result, anyhow};
use candy_core::config::DataPaths;
use candy_core::config::settings::Settings;
use candy_engine::backend::{MockPlaybackEngine, PlaybackEngine};
use candy_engine::mpv::client::MpvPlaybackEngine;
#[cfg(target_os = "macos")]
use candy_platform::VideoHost;
#[cfg(target_os = "macos")]
use candy_platform::macos::video_host::{MacVideoHost, query_edr_headroom};
#[cfg(target_family = "windows")]
use candy_platform::TaskbarPlaybackState;
#[cfg(target_family = "windows")]
use candy_platform::windows::audio_endpoints::AudioEndpointWatchdog;
#[cfg(target_family = "windows")]
use candy_platform::windows::display_gpu::enumerate_win32_monitors;
#[cfg(target_family = "windows")]
use candy_platform::windows::media_keys::poll_pressed_media_key;
#[cfg(target_family = "windows")]
use candy_platform::windows::taskbar::{
    TaskbarCommand, drain_taskbar_commands, update_taskbar_state,
};
#[cfg(target_family = "windows")]
use candy_platform::windows::video_host::{
    DualLayerHdrHost, apply_dark_rounded_chrome, install_single_layer_hook,
};
use egui::{ViewportCommand, ViewportId, ViewportInfo};
#[cfg(any(target_family = "windows", target_os = "macos"))]
use raw_window_handle::HasWindowHandle;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};
use winit::application::ApplicationHandler;
#[cfg(not(target_family = "windows"))]
use winit::dpi::LogicalPosition;
use winit::dpi::{LogicalSize, PhysicalPosition, PhysicalSize};
use winit::event::WindowEvent;
use winit::event_loop::{ActiveEventLoop, ControlFlow, EventLoop, EventLoopProxy};
use winit::window::{Theme, Window, WindowAttributes, WindowId};

#[cfg(target_os = "macos")]
mod macos_open_urls {
    use super::UserEvent;
    use parking_lot::Mutex;
    use std::collections::VecDeque;
    use std::ffi::{CStr, c_char};
    use std::sync::OnceLock;
    use winit::event_loop::EventLoopProxy;

    static PENDING: OnceLock<Mutex<VecDeque<String>>> = OnceLock::new();
    static PROXY: OnceLock<Mutex<Option<EventLoopProxy<UserEvent>>>> = OnceLock::new();

    pub fn init(proxy: EventLoopProxy<UserEvent>) {
        let slot = PROXY.get_or_init(|| Mutex::new(None));
        *slot.lock() = Some(proxy);
        super::install_open_url_handler(on_apple_event_url);
    }

    extern "C" fn on_apple_event_url(raw: *const c_char) {
        if raw.is_null() {
            return;
        }
        let Ok(url) = unsafe { CStr::from_ptr(raw) }.to_str() else {
            return;
        };
        let trimmed = url.trim();
        if trimmed.is_empty() {
            return;
        }
        PENDING
            .get_or_init(|| Mutex::new(VecDeque::new()))
            .lock()
            .push_back(trimmed.to_string());
        if let Some(slot) = PROXY.get()
            && let Some(proxy) = slot.lock().as_ref()
        {
            let _ = proxy.send_event(UserEvent::OpenUrls);
        }
    }

    pub fn drain() -> Vec<String> {
        let Some(q) = PENDING.get() else {
            return Vec::new();
        };
        q.lock().drain(..).collect()
    }
}

#[derive(Debug, Clone, Copy)]
pub enum UserEvent {
    RequestRepaint(Instant),
    #[cfg(target_os = "macos")]
    OpenUrls,
}

pub fn run_shell(initial_targets: Vec<String>) -> Result<()> {
    let data_paths = DataPaths::resolve();
    let _ = std::fs::create_dir_all(&data_paths.root);
    let pre_settings = load_settings_with_migration(&data_paths);
    if !pre_settings.general.allow_multi_instance && !candy_platform::acquire_single_instance_lock()
    {
        tracing::info!("Another CandyPlayer instance is already running; exiting cleanly");
        return Ok(());
    }

    let event_loop = EventLoop::<UserEvent>::with_user_event()
        .build()
        .map_err(|e| anyhow!("EventLoop::build failed: {e}"))?;
    let proxy = event_loop.create_proxy();
    #[cfg(target_os = "macos")]
    macos_open_urls::init(proxy.clone());

    let mut runner = CandyShellRunner {
        initial_targets,
        proxy,
        runtime: None,
    };
    event_loop
        .run_app(&mut runner)
        .map_err(|e| anyhow!("EventLoop::run_app failed: {e}"))?;
    Ok(())
}

/// Active desktop shell runtime.
///
/// Field declaration order is **load-bearing** for safe teardown:
/// 1. `app` drops first (shuts down `libmpv` while `video_hwnd` / CGL / OpenGL context are still valid).
/// 2. `renderer` drops second (releases D3D11/DComp, Metal/IOSurface, or OpenGL context while `window` is alive).
/// 3. `hdr_host` / `mac_host` drop next.
/// 4. `egui_state` & `egui_ctx` drop next.
/// 5. `window` drops LAST.
struct ActiveRuntime {
    app: CandyApp,
    renderer: Box<dyn UiRenderer>,
    #[cfg(target_family = "windows")]
    hdr_host: Option<DualLayerHdrHost>,
    #[cfg(target_os = "macos")]
    mac_host: Option<MacVideoHost>,
    #[cfg(target_os = "macos")]
    ns_view_raw: isize,
    egui_state: egui_winit::State,
    egui_ctx: egui::Context,
    window: Arc<Window>,
    viewport_info: ViewportInfo,
    data_dir: PathBuf,
    first_present_done: bool,
    was_minimized: bool,
    last_screen_awake: bool,
    last_cursor_hidden: bool,
    was_session_locked: bool,
    last_os_poll: Instant,
    #[cfg(target_family = "windows")]
    hwnd_raw: isize,
    #[cfg(target_family = "windows")]
    last_taskbar_sync: Instant,
    #[cfg(target_family = "windows")]
    last_media_key_poll: Instant,
    #[cfg(target_family = "windows")]
    audio_watchdog: AudioEndpointWatchdog,
    os_drag_in_progress: bool,
    clear_primary_button_next_frame: bool,
    last_pointer_pos: egui::Pos2,
    last_mini_min_size: Option<bool>,
    last_mini_desired_size: Option<egui::Vec2>,
    last_mini_lyrics_open: bool,
    last_audio_min_size: bool,
    saved_normal_pos_px: Option<(i32, i32)>,
    saved_normal_monitor_id: Option<String>,
    saved_mini_pos_px: Option<(i32, i32)>,
    next_repaint_at: Option<Instant>,
}

struct CandyShellRunner {
    initial_targets: Vec<String>,
    proxy: EventLoopProxy<UserEvent>,
    runtime: Option<ActiveRuntime>,
}

struct InitialGeometry {
    logical_w: u32,
    logical_h: u32,
    #[cfg(target_family = "windows")]
    physical_size: Option<(u32, u32)>,
    #[cfg(target_family = "windows")]
    physical_pos: Option<(i32, i32)>,
    #[cfg(not(target_family = "windows"))]
    logical_pos: Option<(i32, i32)>,
    start_maximized: bool,
}

impl CandyShellRunner {
    fn bootstrap(&mut self, event_loop: &ActiveEventLoop) -> Result<()> {
        let data_paths = DataPaths::resolve();
        let data_dir = data_paths.root.clone();
        let _ = std::fs::create_dir_all(&data_dir);
        let settings = load_settings_with_migration(&data_paths);

        let geom = compute_safe_initial_geometry(&settings, event_loop);
        let mut base_attrs = WindowAttributes::default()
            .with_title("CandyPlayer")
            .with_min_inner_size(LogicalSize::new(480.0, 270.0))
            .with_visible(false);

        #[cfg(target_os = "macos")]
        {
            use winit::platform::macos::WindowAttributesExtMacOS as _;
            base_attrs = base_attrs
                .with_decorations(true)
                .with_titlebar_transparent(true)
                .with_fullsize_content_view(true)
                .with_title_hidden(true);
        }
        #[cfg(not(target_os = "macos"))]
        {
            base_attrs = base_attrs.with_decorations(false);
        }

        #[cfg(target_family = "windows")]
        {
            if let Some((pw, ph)) = geom.physical_size {
                base_attrs = base_attrs.with_inner_size(PhysicalSize::new(pw, ph));
            } else {
                base_attrs = base_attrs.with_inner_size(LogicalSize::new(
                    f64::from(geom.logical_w),
                    f64::from(geom.logical_h),
                ));
            }
            if let Some((px, py)) = geom.physical_pos {
                base_attrs = base_attrs.with_position(PhysicalPosition::new(px, py));
            }
        }
        #[cfg(not(target_family = "windows"))]
        {
            base_attrs = base_attrs.with_inner_size(LogicalSize::new(
                f64::from(geom.logical_w),
                f64::from(geom.logical_h),
            ));
            if let Some((lx, ly)) = geom.logical_pos {
                base_attrs =
                    base_attrs.with_position(LogicalPosition::new(f64::from(lx), f64::from(ly)));
            }
        }
        #[cfg(not(target_os = "macos"))]
        if let Some(icon) = build_winit_window_icon() {
            base_attrs = base_attrs.with_window_icon(Some(icon));
        }
        #[cfg(target_os = "macos")]
        let _ = build_winit_window_icon;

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
                            match DualLayerHdrHost::bind_overlay_ex(
                                hwnd_raw,
                                settings.general.edge_snap,
                                false,
                            ) {
                                Ok(host) => {
                                    hdr_host = Some(host);
                                    window_and_renderer = Some((win, Box::new(d3d)));
                                }
                                Err(err) => {
                                    tracing::warn!(
                                        "DualLayerHdrHost bind failed ({err:#}); falling back to OpenGL"
                                    );
                                    clear_d3d11_probe(&data_dir);
                                }
                            }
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

        #[cfg(target_os = "macos")]
        if window_and_renderer.is_none() && should_try_macos_metal(pref, &data_dir) {
            write_metal_probe(&data_dir);
            match MacosMetalRenderer::create_with_window(event_loop, base_attrs.clone()) {
                Ok((win, metal)) => {
                    window_and_renderer = Some((win, Box::new(metal)));
                }
                Err(err) => {
                    tracing::warn!(
                        "macOS Metal EDR renderer unavailable ({err:#}); falling back to OpenGL"
                    );
                    clear_metal_probe(&data_dir);
                }
            }
        }

        let (window, renderer): (Arc<Window>, Box<dyn UiRenderer>) = match window_and_renderer {
            Some(pair) => pair,
            None => {
                let (win, gl) = OpenGlGlowRenderer::create_with_window(event_loop, base_attrs)?;
                #[cfg(target_family = "windows")]
                {
                    let hwnd_raw = extract_hwnd(&win);
                    apply_dark_rounded_chrome(hwnd_raw, false);
                    install_single_layer_hook(hwnd_raw, settings.general.edge_snap);
                }
                (win, Box::new(gl))
            }
        };

        #[cfg(target_family = "windows")]
        let hwnd_raw = extract_hwnd(&window);
        #[cfg(target_os = "macos")]
        let ns_view_raw = extract_ns_view(&window);
        #[cfg(target_os = "macos")]
        let mac_host = MacVideoHost::bind_ns_view(ns_view_raw).ok();

        let egui_ctx = egui::Context::default();
        let repaint_proxy = self.proxy.clone();
        egui_ctx.set_request_repaint_callback(move |info| {
            let at = if info.delay.is_zero() {
                Instant::now()
            } else {
                Instant::now() + info.delay.min(Duration::from_secs(60))
            };
            let _ = repaint_proxy.send_event(UserEvent::RequestRepaint(at));
        });

        let initial_scale = window.scale_factor() as f32;
        let egui_state = egui_winit::State::new(
            egui_ctx.clone(),
            ViewportId::ROOT,
            event_loop,
            Some(initial_scale),
            Some(Theme::Dark),
            Some(renderer.max_texture_side()),
        );

        let renderer_diag = renderer.diagnostics();
        #[cfg(target_family = "windows")]
        let d3d11_wid = hdr_host.map(|h| h.video_hwnd as i64);
        #[cfg(not(target_family = "windows"))]
        let d3d11_wid: Option<i64> = None;

        let (engine, mpv_opengl, has_d3d11_video, mpv_init_error) =
            init_mpv_engine(renderer.as_ref(), d3d11_wid, &egui_ctx, &data_dir, None);

        #[cfg_attr(not(target_os = "macos"), allow(unused_mut))]
        let mut targets = std::mem::take(&mut self.initial_targets);
        #[cfg(target_os = "macos")]
        targets.extend(macos_open_urls::drain());

        let mut app = CandyApp::new(
            &egui_ctx,
            data_paths,
            settings,
            engine,
            mpv_opengl,
            has_d3d11_video,
            mpv_init_error,
            renderer_diag,
            targets,
            initial_scale,
        );
        app.set_initial_window_state(geom.logical_w, geom.logical_h, geom.start_maximized);
        #[cfg(target_family = "windows")]
        app.set_native_window_raw(&egui_ctx, (hwnd_raw != 0).then_some(hwnd_raw));
        #[cfg(target_os = "macos")]
        app.set_native_window_raw(&egui_ctx, (ns_view_raw != 0).then_some(ns_view_raw));
        #[cfg(not(any(target_family = "windows", target_os = "macos")))]
        app.set_native_window_raw(&egui_ctx, None);

        #[cfg(target_os = "macos")]
        {
            let center_px = mac_host
                .as_ref()
                .and_then(VideoHost::query_window_center_px);
            let headroom = query_edr_headroom(ns_view_raw);
            app.update_monitor_context(center_px, headroom);
        }

        window.set_visible(true);
        if geom.start_maximized {
            #[cfg(target_family = "windows")]
            if let Some(host) = &hdr_host {
                host.toggle_maximize();
            } else {
                window.set_maximized(true);
            }
            #[cfg(not(target_family = "windows"))]
            window.set_maximized(true);
        }
        window.request_redraw();

        self.runtime = Some(ActiveRuntime {
            app,
            renderer,
            #[cfg(target_family = "windows")]
            hdr_host,
            #[cfg(target_os = "macos")]
            mac_host,
            #[cfg(target_os = "macos")]
            ns_view_raw,
            egui_state,
            egui_ctx,
            window,
            viewport_info: ViewportInfo::default(),
            data_dir,
            first_present_done: false,
            was_minimized: false,
            last_screen_awake: false,
            last_cursor_hidden: false,
            was_session_locked: false,
            last_os_poll: Instant::now(),
            #[cfg(target_family = "windows")]
            hwnd_raw,
            #[cfg(target_family = "windows")]
            last_taskbar_sync: Instant::now(),
            #[cfg(target_family = "windows")]
            last_media_key_poll: Instant::now(),
            #[cfg(target_family = "windows")]
            audio_watchdog: AudioEndpointWatchdog::new(),
            os_drag_in_progress: false,
            clear_primary_button_next_frame: false,
            last_pointer_pos: egui::Pos2::ZERO,
            last_mini_min_size: Some(false),
            last_mini_desired_size: None,
            last_mini_lyrics_open: false,
            last_audio_min_size: false,
            saved_normal_pos_px: None,
            saved_normal_monitor_id: None,
            saved_mini_pos_px: None,
            next_repaint_at: None,
        });
        Ok(())
    }

    fn save_geometry_and_exit(&mut self, event_loop: &ActiveEventLoop) {
        if let Some(rt) = &mut self.runtime {
            // Silence & pause audio immediately so joining the DB worker / flushing SQLite has zero audio tail.
            rt.app.silence_before_exit();
            persist_window_geometry(rt);
            if rt.last_cursor_hidden {
                rt.window.set_cursor_visible(true);
                rt.app.platform().set_cursor_visible(true);
                rt.last_cursor_hidden = false;
            }
            if rt.last_screen_awake {
                rt.app.platform().set_keep_screen_awake(false);
                rt.last_screen_awake = false;
            }
            #[cfg(target_os = "macos")]
            if let Some(host) = &rt.mac_host {
                host.request_graceful_close();
            }
            // Hide UI window BEFORE hiding the Win32 video underlay to prevent a 1-frame DWM ghost.
            rt.window.set_visible(false);
            #[cfg(target_family = "windows")]
            if let Some(host) = &rt.hdr_host {
                host.set_video_layer_active(false);
            }
            let _ = rt.renderer.make_mpv_gl_context_current();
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
            UserEvent::RequestRepaint(at) => {
                if let Some(rt) = &mut self.runtime {
                    let inner = rt.window.inner_size();
                    let is_iconic = rt.window.is_minimized().unwrap_or(false)
                        || inner.width == 0
                        || inner.height == 0;
                    if is_iconic {
                        let floor = Instant::now() + Duration::from_millis(200);
                        let target = at.max(floor);
                        rt.next_repaint_at = Some(match rt.next_repaint_at {
                            Some(cur) => cur.min(target),
                            None => target,
                        });
                        return;
                    }
                    let now = Instant::now();
                    if at <= now {
                        rt.next_repaint_at = None;
                        rt.window.request_redraw();
                    } else {
                        rt.next_repaint_at = Some(match rt.next_repaint_at {
                            Some(cur) => cur.min(at),
                            None => at,
                        });
                    }
                }
            }
            #[cfg(target_os = "macos")]
            UserEvent::OpenUrls => {
                let urls = macos_open_urls::drain();
                if !urls.is_empty() {
                    if let Some(rt) = &mut self.runtime {
                        rt.app.open_external_targets(&rt.egui_ctx, &urls);
                        rt.window.focus_window();
                        rt.window.request_redraw();
                    } else {
                        self.initial_targets.extend(urls);
                    }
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
                    rt.was_minimized = false;
                    let scale = rt.window.scale_factor() as f32;
                    rt.renderer
                        .update_scale_factor(size.width, size.height, scale);
                    sync_window_chrome_state(rt);
                    refresh_active_monitor_context(rt);
                } else {
                    if !rt.was_minimized {
                        rt.was_minimized = true;
                        rt.app.on_window_minimized();
                    }
                    rt.next_repaint_at = Some(Instant::now() + Duration::from_millis(200));
                }
            }
            WindowEvent::HoveredFile(_) => {
                let pos = query_drag_cursor_pos(rt).or(Some(rt.last_pointer_pos));
                rt.app.set_drag_state(true, pos);
                rt.window.request_redraw();
            }
            WindowEvent::DroppedFile(_) => {
                let pos = query_drag_cursor_pos(rt).or(Some(rt.last_pointer_pos));
                rt.app.set_drag_state(false, pos);
                rt.window.request_redraw();
            }
            WindowEvent::HoveredFileCancelled => {
                rt.app.set_drag_state(false, None);
                rt.window.request_redraw();
            }
            WindowEvent::CursorMoved { position, .. } => {
                let scale = rt.window.scale_factor().max(0.5);
                rt.last_pointer_pos =
                    egui::Pos2::new((position.x / scale) as f32, (position.y / scale) as f32);
                if rt.os_drag_in_progress {
                    rt.os_drag_in_progress = false;
                    rt.clear_primary_button_next_frame = true;
                    rt.window.request_redraw();
                }
            }
            WindowEvent::CursorEntered { .. } => {
                rt.app.on_cursor_entered();
                rt.window.request_redraw();
            }
            WindowEvent::CursorLeft { .. } => {
                if rt.os_drag_in_progress {
                    rt.os_drag_in_progress = false;
                    rt.clear_primary_button_next_frame = true;
                }
                rt.app.on_cursor_left();
                rt.window.request_redraw();
            }
            WindowEvent::Focused(focused) => {
                rt.app.on_window_focused(*focused);
                if !focused && rt.os_drag_in_progress {
                    rt.os_drag_in_progress = false;
                    rt.clear_primary_button_next_frame = true;
                }
                rt.window.request_redraw();
            }
            WindowEvent::MouseInput {
                state: winit::event::ElementState::Pressed | winit::event::ElementState::Released,
                ..
            } => {
                rt.os_drag_in_progress = false;
            }
            WindowEvent::Moved(_) => {
                sync_window_chrome_state(rt);
                refresh_active_monitor_context(rt);
            }
            WindowEvent::ScaleFactorChanged { .. } => {
                let sz = rt.window.inner_size();
                if sz.width > 0 && sz.height > 0 {
                    let scale = rt.window.scale_factor() as f32;
                    rt.renderer.update_scale_factor(sz.width, sz.height, scale);
                    refresh_active_monitor_context(rt);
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
        let inner = rt.window.inner_size();
        let is_iconic =
            rt.window.is_minimized().unwrap_or(false) || inner.width == 0 || inner.height == 0;
        if is_iconic && !rt.was_minimized {
            rt.was_minimized = true;
            rt.app.on_window_minimized();
        } else if !is_iconic {
            rt.was_minimized = false;
        }

        // Poll cursor bounds at ~12Hz while stealth-cloaked (Win D3D11, Win OpenGL, & macOS).
        #[cfg_attr(
            not(any(target_family = "windows", target_os = "macos")),
            allow(unused_mut)
        )]
        let mut stealth_poll_at: Option<Instant> = None;
        if !is_iconic && rt.app.is_stealth_cloaked() {
            #[cfg(target_family = "windows")]
            {
                let inside = rt.hdr_host.as_ref().map_or_else(
                    || candy_platform::video_host::is_cursor_inside_window_raw(rt.hwnd_raw),
                    DualLayerHdrHost::is_cursor_inside_window,
                );
                if inside {
                    rt.app.on_cursor_entered();
                    if !rt.app.is_stealth_cloaked() {
                        if let Some(host) = &rt.hdr_host {
                            host.set_stealth_cloaked(false);
                        } else {
                            candy_platform::video_host::set_stealth_cloaked_raw(rt.hwnd_raw, false);
                        }
                        rt.next_repaint_at = None;
                        rt.window.request_redraw();
                        return;
                    }
                }
                stealth_poll_at = Some(Instant::now() + Duration::from_millis(80));
            }
            #[cfg(target_os = "macos")]
            if let Some(host) = &rt.mac_host {
                if host.is_cursor_inside_window() {
                    rt.app.on_cursor_entered();
                    if !rt.app.is_stealth_cloaked() {
                        host.set_stealth_cloaked(false);
                        rt.next_repaint_at = None;
                        rt.window.request_redraw();
                        return;
                    }
                }
                stealth_poll_at = Some(Instant::now() + Duration::from_millis(80));
            }
        }

        // Lightweight idle poll on Windows (120ms, zero GPU redraw unless a command actually arrives)
        // so hardware/Bluetooth media keys & Win32 Taskbar thumbnail buttons wake playback while paused!
        #[cfg(target_family = "windows")]
        let idle_os_wake: Option<Instant> = if !is_iconic {
            if rt.last_media_key_poll.elapsed() >= Duration::from_millis(120) {
                rt.last_media_key_poll = Instant::now();
                let mut woke = drain_and_apply_taskbar_commands(rt);
                if let Some(mk) = poll_pressed_media_key() {
                    rt.app.handle_system_media_key(&rt.egui_ctx, mk);
                    woke = true;
                }
                if rt.audio_watchdog.check_headphone_unplugged() {
                    rt.app.on_audio_endpoint_disconnected();
                    woke = true;
                }
                if woke {
                    rt.next_repaint_at = None;
                    rt.window.request_redraw();
                    return;
                }
            }
            Some(rt.last_media_key_poll + Duration::from_millis(120))
        } else {
            None
        };
        #[cfg(not(target_family = "windows"))]
        let idle_os_wake: Option<Instant> = None;

        if let Some(at) = rt.next_repaint_at {
            let now = Instant::now();
            if now >= at {
                if is_iconic {
                    #[cfg(target_family = "windows")]
                    let _ = drain_and_apply_taskbar_commands(rt);
                    poll_os_services_throttled(rt);
                    rt.app.tick_while_minimized(&rt.egui_ctx);
                    #[cfg(target_family = "windows")]
                    sync_taskbar_throttled(rt);
                    if rt.app.close_requested() {
                        self.save_geometry_and_exit(event_loop);
                        return;
                    }
                    let next = Instant::now() + Duration::from_millis(200);
                    rt.next_repaint_at = Some(next);
                    event_loop.set_control_flow(ControlFlow::WaitUntil(next));
                } else {
                    rt.next_repaint_at = None;
                    rt.window.request_redraw();
                }
            } else {
                let mut wake = at;
                if let Some(sp) = stealth_poll_at {
                    wake = wake.min(sp);
                }
                if let Some(osw) = idle_os_wake {
                    wake = wake.min(osw);
                }
                event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
            }
        } else if is_iconic {
            let next = Instant::now() + Duration::from_millis(200);
            rt.next_repaint_at = Some(next);
            event_loop.set_control_flow(ControlFlow::WaitUntil(next));
        } else if let Some(wake) = match (stealth_poll_at, idle_os_wake) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (Some(a), None) => Some(a),
            (None, Some(b)) => Some(b),
            (None, None) => None,
        } {
            event_loop.set_control_flow(ControlFlow::WaitUntil(wake));
        } else {
            event_loop.set_control_flow(ControlFlow::Wait);
        }
    }
}

fn query_drag_cursor_pos(rt: &ActiveRuntime) -> Option<egui::Pos2> {
    #[cfg(target_family = "windows")]
    let raw = rt.hwnd_raw;
    #[cfg(target_os = "macos")]
    let raw = rt.ns_view_raw;
    #[cfg(not(any(target_family = "windows", target_os = "macos")))]
    let raw = 0isize;
    let _ = rt;
    candy_platform::video_host::query_client_cursor_pos_raw(raw).map(|(x, y)| egui::Pos2::new(x, y))
}

fn sync_window_chrome_state(rt: &mut ActiveRuntime) {
    #[cfg(target_family = "windows")]
    let is_max = rt
        .hdr_host
        .as_ref()
        .map_or_else(|| rt.window.is_maximized(), DualLayerHdrHost::is_maximized);
    #[cfg(not(target_family = "windows"))]
    let is_max = rt.window.is_maximized();
    rt.app.sync_window_maximized(is_max);
    rt.app
        .sync_window_fullscreen(&rt.egui_ctx, rt.window.fullscreen().is_some());
}

fn refresh_active_monitor_context(rt: &mut ActiveRuntime) {
    #[cfg(target_os = "macos")]
    {
        let center_px = rt
            .mac_host
            .as_ref()
            .and_then(VideoHost::query_window_center_px);
        let headroom = query_edr_headroom(rt.ns_view_raw);
        rt.app.update_monitor_context(center_px, headroom);
    }
    #[cfg(not(target_os = "macos"))]
    {
        let sz = rt.window.inner_size();
        let center_px = rt
            .window
            .outer_position()
            .ok()
            .map(|p| (p.x + (sz.width as i32) / 2, p.y + (sz.height as i32) / 2));
        rt.app.update_monitor_context(center_px, 1.0);
    }
}

fn sync_cursor_visibility(rt: &mut ActiveRuntime) {
    let want_hide_cursor = rt.app.wants_cursor_hidden();
    if want_hide_cursor != rt.last_cursor_hidden {
        rt.window.set_cursor_visible(!want_hide_cursor);
        rt.app.platform().set_cursor_visible(!want_hide_cursor);
        rt.last_cursor_hidden = want_hide_cursor;
    } else if want_hide_cursor {
        // Re-assert hidden after `egui_state.handle_platform_output` so egui-winit never unhides it.
        rt.window.set_cursor_visible(false);
    }
}

fn poll_os_services_throttled(rt: &mut ActiveRuntime) {
    let want_awake = rt.app.wants_screen_awake();
    if want_awake != rt.last_screen_awake {
        rt.app.platform().set_keep_screen_awake(want_awake);
        rt.last_screen_awake = want_awake;
    }

    if rt.last_os_poll.elapsed() < Duration::from_millis(500) {
        return;
    }
    rt.last_os_poll = Instant::now();

    let locked = rt.app.platform().is_session_locked();
    if locked && !rt.was_session_locked {
        rt.app.on_session_locked();
    }
    rt.was_session_locked = locked;

    #[cfg(target_family = "windows")]
    {
        if rt.audio_watchdog.check_headphone_unplugged() {
            rt.app.on_audio_endpoint_disconnected();
        }
        if let Some(mk) = poll_pressed_media_key() {
            rt.app.handle_system_media_key(&rt.egui_ctx, mk);
        }
    }

    #[cfg(target_os = "macos")]
    refresh_active_monitor_context(rt);
}

#[cfg(target_family = "windows")]
fn drain_and_apply_taskbar_commands(rt: &mut ActiveRuntime) -> bool {
    let mut handled = false;
    for cmd in drain_taskbar_commands() {
        handled = true;
        match cmd {
            TaskbarCommand::Prev => rt.app.taskbar_prev(&rt.egui_ctx),
            TaskbarCommand::TogglePlayPause => rt.app.taskbar_toggle_play_pause(),
            TaskbarCommand::Next => rt.app.taskbar_next(&rt.egui_ctx),
        }
    }
    handled
}

fn init_mpv_engine(
    renderer: &dyn UiRenderer,
    d3d11_wid: Option<i64>,
    egui_ctx: &egui::Context,
    data_dir: &std::path::Path,
    custom_lib: Option<&std::path::Path>,
) -> (
    Arc<dyn PlaybackEngine>,
    Option<Arc<MpvPlaybackEngine>>,
    bool,
    Option<String>,
) {
    let engine_conf = data_dir.join("engine.conf");
    let conf_opt = engine_conf.is_file().then_some(engine_conf.as_path());

    let mut mpv_opengl: Option<Arc<MpvPlaybackEngine>> = None;
    let mut has_d3d11_video = false;
    let mut mpv_init_error: Option<String> = None;

    let engine: Arc<dyn PlaybackEngine> = match renderer.kind() {
        RendererKind::D3d11Dcomp => {
            match MpvPlaybackEngine::try_new_with_lib(d3d11_wid, conf_opt, custom_lib) {
                Ok(mpv) => {
                    has_d3d11_video = d3d11_wid.is_some();
                    Arc::new(mpv)
                }
                Err(err) => {
                    mpv_init_error = Some(format!("{err:#}"));
                    Arc::new(MockPlaybackEngine::new())
                }
            }
        }
        RendererKind::MacosMetal | RendererKind::OpenGlGlow => {
            match MpvPlaybackEngine::try_new_libmpv_opengl_with_lib(conf_opt, custom_lib) {
                Ok(mpv) => {
                    let mpv = Arc::new(mpv);
                    if renderer.make_mpv_gl_context_current()
                        && let Some(loader) = renderer.mpv_gl_proc_loader()
                    {
                        let wake_ctx = egui_ctx.clone();
                        let wake_cb: Arc<dyn Fn() + Send + Sync> = Arc::new(move || {
                            wake_ctx.request_repaint();
                        });
                        // SAFETY: GL context (winit/glutin on OpenGL or offscreen CGL 3.2 Core on macOS Metal) is current.
                        match unsafe { mpv.attach_opengl_render_context(loader, wake_cb) } {
                            Ok(()) => {
                                mpv_opengl = Some(Arc::clone(&mpv));
                                mpv
                            }
                            Err(err) => {
                                mpv_init_error =
                                    Some(format!("libmpv OpenGL render context failed: {err:#}"));
                                Arc::new(MockPlaybackEngine::new())
                            }
                        }
                    } else {
                        mpv_init_error =
                            Some("OpenGL ProcAddress loader unavailable".to_string());
                        Arc::new(MockPlaybackEngine::new())
                    }
                }
                Err(err) => {
                    mpv_init_error = Some(format!("{err:#}"));
                    Arc::new(MockPlaybackEngine::new())
                }
            }
        }
    };

    (engine, mpv_opengl, has_d3d11_video, mpv_init_error)
}

fn render_frame(rt: &mut ActiveRuntime, _event_loop: &ActiveEventLoop) {
    #[cfg(target_family = "windows")]
    let _ = drain_and_apply_taskbar_commands(rt);

    #[cfg(target_os = "macos")]
    {
        let pending = macos_open_urls::drain();
        if !pending.is_empty() {
            rt.app.open_external_targets(&rt.egui_ctx, &pending);
        }
    }

    let inner = rt.window.inner_size();
    if rt.window.is_minimized().unwrap_or(false) || inner.width == 0 || inner.height == 0 {
        poll_os_services_throttled(rt);
        rt.app.tick_while_minimized(&rt.egui_ctx);
        #[cfg(target_family = "windows")]
        sync_taskbar_throttled(rt);
        rt.next_repaint_at = Some(Instant::now() + Duration::from_millis(200));
        return;
    }

    // Keep live OS cursor position updated during external file drags (70% Play / 30% Queue split).
    if rt.app.is_drag_hovered() {
        if let Some(pos) = query_drag_cursor_pos(rt) {
            rt.app.set_drag_state(true, Some(pos));
        }
        rt.egui_ctx.request_repaint_after(Duration::from_millis(33));
    }

    #[cfg(target_family = "windows")]
    {
        let resized = candy_platform::windows::window_anim::take_user_manual_resized().is_some();
        let moved = candy_platform::windows::window_anim::take_user_manual_moved().is_some();
        if resized {
            rt.app.on_manual_window_resized();
            persist_window_geometry(rt);
        } else if moved {
            persist_window_geometry(rt);
        }
    }

    sync_window_chrome_state(rt);
    poll_os_services_throttled(rt);

    let mut raw_input = rt.egui_state.take_egui_input(&rt.window);
    if rt.clear_primary_button_next_frame {
        rt.clear_primary_button_next_frame = false;
        raw_input.events.push(egui::Event::PointerButton {
            pos: rt.last_pointer_pos,
            button: egui::PointerButton::Primary,
            pressed: false,
            modifiers: egui::Modifiers::NONE,
        });
        raw_input
            .events
            .push(egui::Event::PointerMoved(rt.last_pointer_pos));
    }
    let full_output = rt.egui_ctx.run_ui(raw_input, |ui| {
        rt.app.ui(ui);
    });

    if let Some(custom_lib) = rt.app.take_pending_mpv_reload() {
        #[cfg(target_family = "windows")]
        let d3d11_wid = rt.hdr_host.map(|h| h.video_hwnd as i64);
        #[cfg(not(target_family = "windows"))]
        let d3d11_wid: Option<i64> = None;

        let (engine, mpv_opengl, has_d3d11_video, mpv_init_error) = init_mpv_engine(
            rt.renderer.as_ref(),
            d3d11_wid,
            &rt.egui_ctx,
            &rt.data_dir,
            custom_lib.as_deref(),
        );
        rt.app.apply_reloaded_engine(
            &rt.egui_ctx,
            engine,
            mpv_opengl,
            has_d3d11_video,
            mpv_init_error,
        );
        rt.window.request_redraw();
    }

    rt.egui_state
        .handle_platform_output(&rt.window, full_output.platform_output);
    // Sync cursor auto-hide AFTER `handle_platform_output` so egui-winit never unhides a hidden cursor.
    sync_cursor_visibility(rt);

    if rt.app.take_pending_video_surface_reset() {
        rt.renderer.reset_video_surface();
    }

    let snap = rt.app.frame_snapshot();
    let is_mini_now = rt.app.is_mini_mode();
    let mut skip_stale_size_present = false;

    // Atomic Normal <-> Mini Mode transition with window position memory & work-area clamping.
    if rt.last_mini_min_size != Some(is_mini_now) {
        rt.last_mini_min_size = Some(is_mini_now);
        skip_stale_size_present = true;
        let monitors = rt.app.platform().enumerate_monitors();
        let cur_pos = rt
            .window
            .outer_position()
            .ok()
            .map(|p| (p.x, p.y))
            .unwrap_or((0, 0));
        let cur_sz = rt.window.inner_size();
        let cur_rect = (cur_pos.0, cur_pos.1, cur_sz.width, cur_sz.height);

        if is_mini_now {
            #[cfg(target_family = "windows")]
            let was_max = rt
                .hdr_host
                .as_ref()
                .map_or_else(|| rt.window.is_maximized(), DualLayerHdrHost::is_maximized);
            #[cfg(not(target_family = "windows"))]
            let was_max = rt.window.is_maximized();

            if !was_max && !snap.is_fullscreen {
                rt.saved_normal_pos_px = Some(cur_pos);
                let center_px = (
                    cur_pos.0 + (cur_sz.width as i32) / 2,
                    cur_pos.1 + (cur_sz.height as i32) / 2,
                );
                rt.saved_normal_monitor_id =
                    crate::state::resolve_active_monitor(&monitors, Some(center_px))
                        .map(|m| m.id.clone());
            }

            #[cfg(target_family = "windows")]
            if let Some(host) = &rt.hdr_host {
                if host.is_maximized() {
                    host.clear_maximized_for_mini();
                }
            } else if rt.window.is_maximized() {
                rt.window.set_maximized(false);
            }
            #[cfg(not(target_family = "windows"))]
            if rt.window.is_maximized() {
                rt.window.set_maximized(false);
            }

            rt.window
                .set_min_inner_size(Some(LogicalSize::new(364.0, 58.0)));
            let desired_mini = rt.app.desired_mini_size();
            rt.last_mini_desired_size = Some(desired_mini);
            if let Some((tx, ty, tw, th)) =
                resolve_mini_enter_rect(&monitors, cur_rect, rt.saved_mini_pos_px, desired_mini)
            {
                rt.window.set_outer_position(PhysicalPosition::new(tx, ty));
                let _ = rt.window.request_inner_size(PhysicalSize::new(tw, th));
            } else {
                let _ = rt.window.request_inner_size(LogicalSize::new(
                    f64::from(desired_mini.x),
                    f64::from(desired_mini.y),
                ));
            }
            rt.renderer
                .set_mini_transparent(rt.app.is_transparent_mini_mode());
            #[cfg(target_family = "windows")]
            if let Some(host) = &rt.hdr_host {
                host.set_video_layer_active(false);
                host.set_fullscreen_chrome(false);
                host.set_mini_transparent_chrome(true);
            }
        } else {
            rt.saved_mini_pos_px = Some(cur_pos);
            rt.last_mini_desired_size = None;
            rt.window
                .set_min_inner_size(Some(LogicalSize::new(480.0, 270.0)));
            rt.renderer.set_mini_transparent(false);
            #[cfg(target_family = "windows")]
            if let Some(host) = &rt.hdr_host {
                host.set_mini_transparent_chrome(false);
            }

            let restore_max = rt.app.take_saved_was_maximized();
            let saved_size = rt.app.saved_normal_size();
            if let Some((tx, ty, tw, th, clamped_logical)) = resolve_mini_exit_rect(
                &monitors,
                cur_rect,
                rt.saved_normal_pos_px,
                rt.saved_normal_monitor_id.as_deref(),
                saved_size,
            ) {
                rt.window.set_outer_position(PhysicalPosition::new(tx, ty));
                rt.app.set_saved_normal_size(clamped_logical);
                if restore_max {
                    rt.app.sync_window_maximized(true);
                    #[cfg(target_family = "windows")]
                    if let Some(host) = &rt.hdr_host {
                        if !host.is_maximized() {
                            host.toggle_maximize();
                        }
                    } else {
                        rt.window.set_maximized(true);
                    }
                    #[cfg(not(target_family = "windows"))]
                    rt.window.set_maximized(true);
                } else {
                    let _ = rt.window.request_inner_size(PhysicalSize::new(tw, th));
                }
            } else if restore_max {
                rt.app.sync_window_maximized(true);
                #[cfg(target_family = "windows")]
                if let Some(host) = &rt.hdr_host {
                    if !host.is_maximized() {
                        host.toggle_maximize();
                    }
                } else {
                    rt.window.set_maximized(true);
                }
                #[cfg(not(target_family = "windows"))]
                rt.window.set_maximized(true);
            } else {
                let _ = rt.window.request_inner_size(LogicalSize::new(
                    f64::from(saved_size.x.max(480.0)),
                    f64::from(saved_size.y.max(270.0)),
                ));
            }
        }
        rt.last_mini_lyrics_open = rt.app.is_mini_lyrics_open();
        rt.window.request_redraw();
    } else if is_mini_now {
        // Mini Mode dock height changed (Lyrics / Tracklist opened or closed):
        // When Lyrics Dock toggles above the Main Capsule, shift window `y` up/down by the 50dp
        // Lyrics slot height BEFORE clamping so the Main Capsule stays rock-steady under the pointer!
        let desired_mini = rt.app.desired_mini_size();
        let lyrics_open_now = rt.app.is_mini_lyrics_open();
        if rt.last_mini_desired_size != Some(desired_mini) {
            let lyrics_changed = lyrics_open_now != rt.last_mini_lyrics_open;
            rt.last_mini_lyrics_open = lyrics_open_now;
            rt.last_mini_desired_size = Some(desired_mini);
            let monitors = rt.app.platform().enumerate_monitors();
            let cur_pos = rt
                .window
                .outer_position()
                .ok()
                .map(|p| (p.x, p.y))
                .unwrap_or((0, 0));
            let cur_sz = rt.window.inner_size();
            let scale = rt.window.scale_factor().max(0.5) as f32;
            let anchored_pos = if lyrics_changed {
                let delta_y = (50.0 * scale).round() as i32;
                let next_y = if lyrics_open_now {
                    cur_pos.1 - delta_y
                } else {
                    cur_pos.1 + delta_y
                };
                (cur_pos.0, next_y)
            } else {
                cur_pos
            };
            if let Some((tx, ty, tw, th)) = clamp_mini_dock_rect(
                &monitors,
                anchored_pos,
                (cur_sz.width, cur_sz.height),
                desired_mini,
            ) {
                if (tx, ty) != cur_pos {
                    rt.window.set_outer_position(PhysicalPosition::new(tx, ty));
                }
                let _ = rt.window.request_inner_size(PhysicalSize::new(tw, th));
            } else {
                if anchored_pos != cur_pos {
                    rt.window
                        .set_outer_position(PhysicalPosition::new(anchored_pos.0, anchored_pos.1));
                }
                let _ = rt.window.request_inner_size(LogicalSize::new(
                    f64::from(desired_mini.x),
                    f64::from(desired_mini.y),
                ));
            }
            skip_stale_size_present = true;
            rt.window.request_redraw();
        }
    }

    // Sync global audio/mini minimum window size mode on Windows & macOS.
    let want_audio_min = rt.app.is_audio_min_size_mode();
    if want_audio_min != rt.last_audio_min_size {
        rt.last_audio_min_size = want_audio_min;
        candy_platform::video_host::set_global_audio_min_size_mode(want_audio_min);
    }

    // Execute queued Smart Window Sizing (`OpenWindowBehavior::FitVideo`/`FitAspect`) or
    // manual scale presets (`0.5x/1.0x/1.5x/2.0x`) centered inside live monitor work area.
    if let Some(req) = rt.app.take_pending_smart_resize() {
        apply_smart_resize(rt, req);
    }

    if !skip_stale_size_present {
        rt.renderer
            .set_mini_transparent(snap.is_transparent_mini_mode);
        #[cfg(target_family = "windows")]
        if let Some(host) = &rt.hdr_host {
            host.set_video_layer_active(snap.is_active_d3d11_video);
            host.set_fullscreen_chrome(snap.is_fullscreen);
            host.set_mini_transparent_chrome(snap.is_mini_mode);
            host.set_stealth_cloaked(snap.is_stealth_cloaked);
        } else {
            candy_platform::video_host::set_fullscreen_chrome_raw(rt.hwnd_raw, snap.is_fullscreen);
            candy_platform::video_host::set_stealth_cloaked_raw(
                rt.hwnd_raw,
                snap.is_stealth_cloaked,
            );
        }
        #[cfg(target_os = "macos")]
        if let Some(host) = &rt.mac_host {
            host.set_stealth_cloaked(snap.is_stealth_cloaked);
        }
    }

    let mut actions = Vec::new();
    let mut started_os_drag = false;
    if let Some(vp_out) = full_output.viewport_output.get(&ViewportId::ROOT) {
        #[cfg(target_family = "windows")]
        let has_inner_size_cmd = vp_out
            .commands
            .iter()
            .any(|c| matches!(c, ViewportCommand::InnerSize(_)));
        let mut forward_cmds = Vec::with_capacity(vp_out.commands.len());
        for cmd in &vp_out.commands {
            match cmd {
                ViewportCommand::Close => {
                    rt.app.mark_close_requested();
                }
                #[cfg(target_family = "windows")]
                ViewportCommand::Maximized(want_max) if rt.hdr_host.is_some() => {
                    if let Some(host) = &rt.hdr_host
                        && host.is_maximized() != *want_max
                    {
                        if !*want_max && (rt.app.is_mini_mode() || has_inner_size_cmd) {
                            host.clear_maximized_for_mini();
                        } else {
                            host.toggle_maximize();
                        }
                    }
                }
                #[cfg(target_family = "windows")]
                ViewportCommand::WindowLevel(level) if rt.hdr_host.is_some() => {
                    if let Some(host) = &rt.hdr_host {
                        host.set_always_on_top(*level == egui::WindowLevel::AlwaysOnTop);
                    }
                    forward_cmds.push(cmd.clone());
                }
                #[cfg(target_family = "windows")]
                ViewportCommand::StartDrag if rt.hdr_host.is_some() => {
                    if let Some(host) = &rt.hdr_host {
                        started_os_drag = true;
                        host.begin_synchronized_drag();
                    }
                }
                ViewportCommand::StartDrag | ViewportCommand::BeginResize(_) => {
                    started_os_drag = true;
                    forward_cmds.push(cmd.clone());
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
        if started_os_drag {
            rt.os_drag_in_progress = true;
            rt.clear_primary_button_next_frame = true;
            rt.window.request_redraw();
        }
        rt.next_repaint_at = if vp_out.repaint_delay.is_zero() {
            Some(Instant::now())
        } else if vp_out.repaint_delay < Duration::from_secs(3600) {
            Some(Instant::now() + vp_out.repaint_delay)
        } else {
            None
        };
    }

    let ppp = full_output.pixels_per_point;
    let clipped = if skip_stale_size_present {
        Vec::new()
    } else {
        rt.egui_ctx.tessellate(full_output.shapes, ppp)
    };
    let mut textures_delta = full_output.textures_delta;
    let clear_rgba = if skip_stale_size_present {
        rt.app.frame_clear_rgba()
    } else {
        snap.frame_clear_rgba
    };

    // On macOS Metal EDR, render latest libmpv frame into the zero-copy RGBA16F IOSurface first.
    if rt.renderer.kind() == RendererKind::MacosMetal {
        let (draw_video, video_is_hdr_pq, edr_headroom, ui_scale) = if skip_stale_size_present {
            (false, false, snap.metal_video_params.2, 1.0)
        } else {
            snap.metal_video_params
        };
        rt.renderer.prepare_video_pass(
            rt.app.mpv_opengl_engine(),
            draw_video,
            video_is_hdr_pq,
            edr_headroom,
            ui_scale,
        );
    }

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
        #[cfg(target_os = "macos")]
        if rt.renderer.kind() == RendererKind::MacosMetal {
            clear_metal_probe(&rt.data_dir);
        }
    }

    if rt.renderer.take_needs_texture_reload() {
        rt.app.invalidate_gpu_textures(&rt.egui_ctx);
        rt.window.request_redraw();
    }

    #[cfg(target_family = "windows")]
    sync_taskbar_throttled(rt);
}

#[cfg(target_family = "windows")]
fn sync_taskbar_throttled(rt: &mut ActiveRuntime) {
    if rt.last_taskbar_sync.elapsed() >= Duration::from_millis(250) {
        rt.last_taskbar_sync = Instant::now();
        let (state, pos, dur) = rt.app.taskbar_progress_state();
        let tb_state = match state {
            0 => TaskbarPlaybackState::NoProgress,
            1 => TaskbarPlaybackState::NormalPlaying,
            _ => TaskbarPlaybackState::PausedAmber,
        };
        update_taskbar_state(rt.hwnd_raw, tb_state, pos, dur, rt.app.has_prev_next());
    }
}

fn persist_window_geometry(rt: &mut ActiveRuntime) {
    if !rt.app.settings().general.remember_window_geometry || rt.app.is_mini_or_fullscreen() {
        return;
    }

    if rt.window.is_minimized().unwrap_or(false) {
        return;
    }

    #[cfg(target_family = "windows")]
    if let Some(host) = &rt.hdr_host {
        let maximized = host.is_maximized();
        if let Some((lx, ly, px, py, w, h)) = host.query_window_geometry_with_physical() {
            rt.app
                .update_saved_geometry(Some((lx, ly)), Some((px, py)), (w, h), maximized);
        } else if maximized {
            rt.app.update_saved_maximized(true);
        }
        return;
    }

    let sz = rt.window.inner_size();
    if sz.width == 0 || sz.height == 0 {
        return;
    }
    let scale = rt.window.scale_factor().max(0.5);
    let maximized = rt.window.is_maximized();
    let lw = (f64::from(sz.width) / scale).round().max(480.0) as u32;
    let lh = (f64::from(sz.height) / scale).round().max(270.0) as u32;
    let outer_px = rt
        .window
        .outer_position()
        .ok()
        .map(|p: PhysicalPosition<i32>| (p.x, p.y));
    let pos = outer_px.map(|(px, py)| {
        (
            (f64::from(px) / scale).round() as i32,
            (f64::from(py) / scale).round() as i32,
        )
    });
    if !maximized {
        rt.app.update_saved_geometry(pos, outer_px, (lw, lh), false);
    } else {
        rt.app.update_saved_maximized(true);
    }
}

/// Compute safe startup geometry clamped strictly inside a currently connected monitor's work area
/// so unplugging an external screen never leaves the player off-screen, and mixed-DPI monitors
/// receive exact physical placement instead of primary-DPI scaling.
fn compute_safe_initial_geometry(
    settings: &Settings,
    #[cfg_attr(target_family = "windows", allow(unused_variables))] event_loop: &ActiveEventLoop,
) -> InitialGeometry {
    let default_w = 1120u32;
    let default_h = 680u32;
    if !settings.general.remember_window_geometry {
        return InitialGeometry {
            logical_w: default_w,
            logical_h: default_h,
            #[cfg(target_family = "windows")]
            physical_size: None,
            #[cfg(target_family = "windows")]
            physical_pos: None,
            #[cfg(not(target_family = "windows"))]
            logical_pos: None,
            start_maximized: false,
        };
    }
    let (sw, sh) = settings.general.saved_window_size;
    let mut w = if sw >= 480 { sw } else { default_w };
    let mut h = if sh >= 270 { sh } else { default_h };
    let max_flag = settings.general.saved_window_maximized;

    #[cfg(target_family = "windows")]
    {
        let monitors = enumerate_win32_monitors();
        if !monitors.is_empty()
            && (settings.general.saved_window_pos_px.is_some()
                || settings.general.saved_window_pos.is_some())
        {
            // Prefer exact physical virtual-desktop coordinates (`saved_window_pos_px`) so
            // mixed-DPI multi-monitor layouts never suffer logical-space overlap ambiguity.
            let target = if let Some((px, py)) = settings.general.saved_window_pos_px {
                monitors
                    .iter()
                    .find(|m| {
                        let s = m.scale_factor.max(0.5);
                        let est_pw = ((w as f32) * s).round() as i32;
                        let est_ph = ((h as f32) * s).round() as i32;
                        let cx = px + est_pw / 2;
                        let cy = py + est_ph / 2;
                        cx >= m.work_area.left
                            && cx < m.work_area.right
                            && cy >= m.work_area.top
                            && cy < m.work_area.bottom
                    })
                    .or_else(|| monitors.iter().find(|m| m.is_primary))
                    .or_else(|| monitors.first())
            } else if let Some(pos) = settings.general.saved_window_pos {
                monitors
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
                    .or_else(|| monitors.first())
            } else {
                None
            };

            if let Some(mon) = target {
                let s = mon.scale_factor.max(0.5);
                let work_w_px = mon.work_area.width().max(480);
                let work_h_px = mon.work_area.height().max(270);
                let pw = ((w as f32) * s).round().clamp(480.0, work_w_px as f32) as u32;
                let ph = ((h as f32) * s).round().clamp(270.0, work_h_px as f32) as u32;
                w = (pw as f32 / s).round().max(480.0) as u32;
                h = (ph as f32 / s).round().max(270.0) as u32;
                let (raw_px, raw_py) = if let Some((px, py)) = settings.general.saved_window_pos_px {
                    (px, py)
                } else {
                    let pos = settings.general.saved_window_pos.unwrap_or((0, 0));
                    ((pos.0 as f32 * s).round() as i32, (pos.1 as f32 * s).round() as i32)
                };
                let max_x = mon.work_area.left + (work_w_px - pw as i32).max(0);
                let max_y = mon.work_area.top + (work_h_px - ph as i32).max(0);
                let clamped_x = raw_px.clamp(mon.work_area.left, max_x);
                let clamped_y = raw_py.clamp(mon.work_area.top, max_y);
                return InitialGeometry {
                    logical_w: w,
                    logical_h: h,
                    physical_size: Some((pw, ph)),
                    physical_pos: Some((clamped_x, clamped_y)),
                    start_maximized: max_flag,
                };
            }
        }
        InitialGeometry {
            logical_w: w,
            logical_h: h,
            physical_size: None,
            physical_pos: None,
            start_maximized: max_flag,
        }
    }

    #[cfg(not(target_family = "windows"))]
    {
        let monitors: Vec<_> = event_loop.available_monitors().collect();
        let clamped_pos = if let Some((lx, ly)) = settings.general.saved_window_pos
            && !monitors.is_empty()
        {
            let target = monitors
                .iter()
                .find(|m| {
                    let s = m.scale_factor().max(0.5);
                    let pos = m.position();
                    let sz = m.size();
                    let ml = (f64::from(pos.x) / s).round() as i32;
                    let mt = (f64::from(pos.y) / s).round() as i32;
                    let mw = (f64::from(sz.width) / s).round() as i32;
                    let mh = (f64::from(sz.height) / s).round() as i32;
                    let cx = lx + (w as i32) / 2;
                    let cy = ly + (h as i32) / 2;
                    cx >= ml && cx < ml + mw && cy >= mt && cy < mt + mh
                })
                .or_else(|| event_loop.primary_monitor().as_ref().and_then(|pm| monitors.iter().find(|m| m.name() == pm.name())))
                .or_else(|| monitors.first());
            target.map(|m| {
                let s = m.scale_factor().max(0.5);
                let pos = m.position();
                let sz = m.size();
                let ml = (f64::from(pos.x) / s).round() as i32;
                let mt = (f64::from(pos.y) / s).round() as i32;
                let mw = ((f64::from(sz.width) / s).round() as i32).max(480);
                let mh = ((f64::from(sz.height) / s).round() as i32).max(270);
                w = w.min(mw as u32).max(480);
                h = h.min(mh as u32).max(270);
                (
                    lx.clamp(ml, ml + (mw - w as i32).max(0)),
                    ly.clamp(mt, mt + (mh - h as i32).max(0)),
                )
            })
        } else {
            settings.general.saved_window_pos
        };
        InitialGeometry {
            logical_w: w,
            logical_h: h,
            logical_pos: clamped_pos,
            start_maximized: max_flag,
        }
    }
}

#[cfg(target_family = "windows")]
fn extract_hwnd(window: &Window) -> isize {
    use raw_window_handle::RawWindowHandle;
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::Win32(h)) => h.hwnd.get(),
        _ => 0,
    }
}

#[cfg(target_os = "macos")]
fn extract_ns_view(window: &Window) -> isize {
    use raw_window_handle::RawWindowHandle;
    match window.window_handle().map(|h| h.as_raw()) {
        Ok(RawWindowHandle::AppKit(h)) => h.ns_view.as_ptr() as isize,
        _ => 0,
    }
}

fn clamp_origin_in_work_area(
    raw_x: i32,
    raw_y: i32,
    w_px: i32,
    h_px: i32,
    work: &candy_platform::RectPx,
    pad_px: i32,
) -> (i32, i32) {
    let eff_pad_x = pad_px.min(((work.width() - w_px) / 2).max(0));
    let eff_pad_y = pad_px.min(((work.height() - h_px) / 2).max(0));
    let min_x = work.left + eff_pad_x;
    let max_x = (work.right - w_px - eff_pad_x).max(min_x);
    let min_y = work.top + eff_pad_y;
    let max_y = (work.bottom - h_px - eff_pad_y).max(min_y);
    (raw_x.clamp(min_x, max_x), raw_y.clamp(min_y, max_y))
}

/// Compute target physical `(x, y, w, h)` when entering Mini Mode (`Normal -> Mini`).
///
/// Restores `saved_mini_pos_px` if it lies inside a currently connected monitor's work area;
/// otherwise centers the Mini bar over the current normal window and clamps inside the active
/// monitor's `work_area` with an `8px` logical margin.
fn resolve_mini_enter_rect(
    monitors: &[candy_platform::MonitorDescriptor],
    current_normal_rect_px: (i32, i32, u32, u32),
    saved_mini_pos_px: Option<(i32, i32)>,
    mini_logical_size: egui::Vec2,
) -> Option<(i32, i32, u32, u32)> {
    if monitors.is_empty() {
        return None;
    }
    if let Some((mx, my)) = saved_mini_pos_px
        && let Some(mon) = monitors.iter().find(|m| {
            let s = m.scale_factor.max(0.5);
            let pw = (mini_logical_size.x * s).round().max(1.0) as i32;
            let ph = (mini_logical_size.y * s).round().max(1.0) as i32;
            let cx = mx + pw / 2;
            let cy = my + ph / 2;
            cx >= m.work_area.left
                && cx < m.work_area.right
                && cy >= m.work_area.top
                && cy < m.work_area.bottom
        })
    {
        let s = mon.scale_factor.max(0.5);
        let pw = (mini_logical_size.x * s).round().max(1.0) as i32;
        let ph = (mini_logical_size.y * s).round().max(1.0) as i32;
        let pad = (8.0 * s).round() as i32;
        let (x, y) = clamp_origin_in_work_area(mx, my, pw, ph, &mon.work_area, pad);
        return Some((x, y, pw as u32, ph as u32));
    }

    let (nx, ny, nw, nh) = current_normal_rect_px;
    let center = (nx + (nw as i32) / 2, ny + (nh as i32) / 2);
    let mon = crate::state::resolve_active_monitor(monitors, Some(center))?;
    let s = mon.scale_factor.max(0.5);
    let pw = (mini_logical_size.x * s).round().max(1.0) as i32;
    let ph = (mini_logical_size.y * s).round().max(1.0) as i32;
    let pad = (8.0 * s).round() as i32;
    let raw_x = center.0 - pw / 2;
    let raw_y = center.1 - ph / 2;
    let (x, y) = clamp_origin_in_work_area(raw_x, raw_y, pw, ph, &mon.work_area, pad);
    Some((x, y, pw as u32, ph as u32))
}

/// Compute target physical `(x, y, w, h)` and clamped logical size when exiting Mini Mode (`Mini -> Normal`).
///
/// - If Mini Mode remained on the same monitor as before entering, restores `saved_normal_pos_px`
///   clamped to that monitor's live `work_area`.
/// - If the user dragged the Mini bar onto another monitor (or the original monitor was unplugged),
///   centers the restored window around the Mini bar on its current monitor, shrinks if the target
///   monitor is smaller than `saved_normal_logical_size`, and clamps strictly inside `work_area`.
fn resolve_mini_exit_rect(
    monitors: &[candy_platform::MonitorDescriptor],
    current_mini_rect_px: (i32, i32, u32, u32),
    saved_normal_pos_px: Option<(i32, i32)>,
    saved_normal_monitor_id: Option<&str>,
    saved_normal_logical_size: egui::Vec2,
) -> Option<(i32, i32, u32, u32, egui::Vec2)> {
    if monitors.is_empty() {
        return None;
    }
    let (mx, my, mw, mh) = current_mini_rect_px;
    let mini_center = (mx + (mw as i32) / 2, my + (mh as i32) / 2);
    let cur_mon = crate::state::resolve_active_monitor(monitors, Some(mini_center))?;
    let s = cur_mon.scale_factor.max(0.5);
    let work_w = cur_mon.work_area.width().max(1);
    let work_h = cur_mon.work_area.height().max(1);
    let min_pw = (480.0 * s).round().min(work_w as f32).max(1.0);
    let min_ph = (270.0 * s).round().min(work_h as f32).max(1.0);
    let pw = (saved_normal_logical_size.x.max(480.0) * s)
        .round()
        .clamp(min_pw, work_w as f32) as i32;
    let ph = (saved_normal_logical_size.y.max(270.0) * s)
        .round()
        .clamp(min_ph, work_h as f32) as i32;

    let same_monitor = saved_normal_monitor_id.is_some_and(|id| id == cur_mon.id);
    let (raw_x, raw_y) = if same_monitor
        && let Some((nx, ny)) = saved_normal_pos_px
    {
        (nx, ny)
    } else {
        (mini_center.0 - pw / 2, mini_center.1 - ph / 2)
    };
    let (x, y) = clamp_origin_in_work_area(raw_x, raw_y, pw, ph, &cur_mon.work_area, 0);
    let clamped_logical = egui::Vec2::new(
        (pw as f32 / s).round().max(480.0),
        (ph as f32 / s).round().max(270.0),
    );
    Some((x, y, pw as u32, ph as u32, clamped_logical))
}

/// Clamp a Mini Mode dock expansion/collapse (`Lyrics` / `Tracklist` toggled) strictly inside
/// the current monitor's `work_area` so expanding near the bottom taskbar grows cleanly upward.
fn clamp_mini_dock_rect(
    monitors: &[candy_platform::MonitorDescriptor],
    current_mini_pos_px: (i32, i32),
    current_mini_size_px: (u32, u32),
    new_mini_logical_size: egui::Vec2,
) -> Option<(i32, i32, u32, u32)> {
    if monitors.is_empty() {
        return None;
    }
    let center = (
        current_mini_pos_px.0 + (current_mini_size_px.0 as i32) / 2,
        current_mini_pos_px.1 + (current_mini_size_px.1 as i32) / 2,
    );
    let mon = crate::state::resolve_active_monitor(monitors, Some(center))?;
    let s = mon.scale_factor.max(0.5);
    let pw = (new_mini_logical_size.x * s)
        .round()
        .min(mon.work_area.width().max(1) as f32)
        .max(1.0) as i32;
    let ph = (new_mini_logical_size.y * s)
        .round()
        .min(mon.work_area.height().max(1) as f32)
        .max(1.0) as i32;
    let (x, y) = clamp_origin_in_work_area(
        current_mini_pos_px.0,
        current_mini_pos_px.1,
        pw,
        ph,
        &mon.work_area,
        0,
    );
    Some((x, y, pw as u32, ph as u32))
}

fn apply_smart_resize(rt: &mut ActiveRuntime, req: crate::state::SmartResizeRequest) {
    use candy_core::config::settings::{
        compute_auto_video_client_px, compute_manual_scaled_client_px,
    };
    use crate::state::SmartResizeRequest;

    let metrics: Option<(i32, i32, i32, i32, f32)> = {
        #[cfg(target_family = "windows")]
        {
            rt.hdr_host.as_ref().map_or_else(
                || DualLayerHdrHost::query_client_and_work_metrics_raw(rt.hwnd_raw),
                DualLayerHdrHost::query_client_and_work_metrics,
            )
        }
        #[cfg(target_os = "macos")]
        {
            rt.mac_host
                .as_ref()
                .and_then(VideoHost::query_client_and_work_metrics)
        }
        #[cfg(not(any(target_family = "windows", target_os = "macos")))]
        {
            let cur_sz = rt.window.inner_size();
            let scale = rt.window.scale_factor().max(0.5) as f32;
            let monitors = rt.app.platform().enumerate_monitors();
            let cur_pos = rt
                .window
                .outer_position()
                .ok()
                .map(|p| (p.x, p.y))
                .unwrap_or((0, 0));
            let center = (
                cur_pos.0 + (cur_sz.width as i32) / 2,
                cur_pos.1 + (cur_sz.height as i32) / 2,
            );
            crate::state::resolve_active_monitor(&monitors, Some(center)).map(|m| {
                (
                    cur_sz.width as i32,
                    cur_sz.height as i32,
                    m.work_area.width().max(480),
                    m.work_area.height().max(270),
                    scale,
                )
            })
        }
    };

    let Some((cur_cw, cur_ch, max_cw, max_ch, dpi_scale)) = metrics else {
        return;
    };

    let (target_cw, target_ch, restore_if_zoomed) = match req {
        SmartResizeRequest::AutoFit {
            mode,
            video_w,
            video_h,
        } => {
            let Some((tw, th)) = compute_auto_video_client_px(
                mode, video_w, video_h, cur_cw, max_cw, max_ch, dpi_scale,
            ) else {
                return;
            };
            if (tw - cur_cw).abs() <= 2 && (th - cur_ch).abs() <= 2 {
                return;
            }
            (tw, th, false)
        }
        SmartResizeRequest::ManualScale {
            factor,
            video_w,
            video_h,
        } => {
            let (tw, th, clamped) = compute_manual_scaled_client_px(
                factor, video_w, video_h, max_cw, max_ch, dpi_scale,
            );
            rt.app.notify_manual_scale_applied(factor, clamped);
            (tw, th, true)
        }
    };

    #[cfg(target_family = "windows")]
    {
        if let Some(host) = &rt.hdr_host {
            host.resize_client_centered(target_cw, target_ch, restore_if_zoomed);
        } else {
            DualLayerHdrHost::resize_client_centered_raw(
                rt.hwnd_raw,
                target_cw,
                target_ch,
                restore_if_zoomed,
            );
        }
    }
    #[cfg(target_os = "macos")]
    {
        if let Some(host) = &rt.mac_host {
            host.resize_client_centered(target_cw, target_ch, restore_if_zoomed);
        }
    }
    #[cfg(not(any(target_family = "windows", target_os = "macos")))]
    {
        if restore_if_zoomed && rt.window.is_maximized() {
            rt.window.set_maximized(false);
        }
        if let Ok(pos) = rt.window.outer_position() {
            let cur_sz = rt.window.inner_size();
            let cx = pos.x + (cur_sz.width as i32) / 2;
            let cy = pos.y + (cur_sz.height as i32) / 2;
            let monitors = rt.app.platform().enumerate_monitors();
            if let Some(m) = crate::state::resolve_active_monitor(&monitors, Some((cx, cy))) {
                let (nx, ny) = clamp_origin_in_work_area(
                    cx - target_cw / 2,
                    cy - target_ch / 2,
                    target_cw,
                    target_ch,
                    &m.work_area,
                    0,
                );
                rt.window.set_outer_position(PhysicalPosition::new(nx, ny));
            }
        }
        let _ = rt
            .window
            .request_inner_size(PhysicalSize::new(target_cw as u32, target_ch as u32));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use candy_platform::{MonitorDescriptor, RectPx};

    #[allow(clippy::too_many_arguments)]
    fn make_monitor(
        id: &str,
        left: i32,
        top: i32,
        w: i32,
        h: i32,
        taskbar_h: i32,
        scale: f32,
        is_primary: bool,
    ) -> MonitorDescriptor {
        MonitorDescriptor {
            id: id.into(),
            name: id.into(),
            bounds: RectPx {
                left,
                top,
                right: left + w,
                bottom: top + h,
            },
            work_area: RectPx {
                left,
                top,
                right: left + w,
                bottom: top + h - taskbar_h,
            },
            scale_factor: scale,
            hdr_active: false,
            max_luminance_nits: None,
            sdr_white_level_nits: None,
            is_primary,
        }
    }

    #[test]
    fn mini_exit_same_monitor_restores_saved_normal_pos_after_dragging_mini_to_corner() {
        let primary = make_monitor("mon-1", 0, 0, 1920, 1080, 40, 1.0, true);
        let monitors = vec![primary];
        // User dragged Mini bar to bottom-right corner `(1550, 980)`.
        let (x, y, w, h, logical) = resolve_mini_exit_rect(
            &monitors,
            (1550, 980, 364, 58),
            Some((200, 140)),
            Some("mon-1"),
            egui::Vec2::new(1120.0, 680.0),
        )
        .expect("exit rect");
        assert_eq!((x, y, w, h), (200, 140, 1120, 680));
        assert_eq!(logical, egui::Vec2::new(1120.0, 680.0));
    }

    #[test]
    fn mini_exit_cross_monitor_centers_and_clamps_inside_smaller_screen_work_area() {
        let primary = make_monitor("mon-1", 0, 0, 2560, 1440, 48, 1.0, true);
        let laptop = make_monitor("mon-2", 2560, 0, 1366, 768, 40, 1.0, false);
        let monitors = vec![primary, laptop];
        // User dragged Mini bar near bottom-right of laptop screen `(3550, 660)`.
        let (x, y, w, h, _) = resolve_mini_exit_rect(
            &monitors,
            (3550, 660, 364, 58),
            Some((300, 200)),
            Some("mon-1"),
            egui::Vec2::new(1500.0, 900.0),
        )
        .expect("cross-monitor exit rect");
        // Shrunk to laptop work area (1366 x 728) and clamped strictly inside [2560..3926, 0..728].
        assert_eq!((w, h), (1366, 728));
        assert_eq!((x, y), (2560, 0));
    }

    #[test]
    fn mini_exit_after_unplugging_external_monitor_clamps_to_primary_work_area() {
        let primary = make_monitor("mon-1", 0, 0, 1920, 1080, 40, 1.0, true);
        let monitors = vec![primary];
        // Mini bar was on an unplugged right monitor `(2400, 800)`; saved normal was also off-screen.
        let (x, y, w, h, _) = resolve_mini_exit_rect(
            &monitors,
            (2400, 800, 364, 58),
            Some((2200, 120)),
            Some("mon-unplugged"),
            egui::Vec2::new(1120.0, 680.0),
        )
        .expect("fallback exit rect");
        assert!(x >= 0 && x + w as i32 <= 1920);
        assert!(y >= 0 && y + h as i32 <= 1040);
    }

    #[test]
    fn mini_enter_restores_valid_saved_mini_pos_or_centers_with_padding() {
        let primary = make_monitor("mon-1", 0, 0, 1920, 1080, 40, 1.0, true);
        let monitors = vec![primary];
        // First enter: centers over normal window (400, 200, 1120, 680) -> center (960, 540).
        let (x1, y1, w1, h1) = resolve_mini_enter_rect(
            &monitors,
            (400, 200, 1120, 680),
            None,
            egui::Vec2::new(364.0, 58.0),
        )
        .expect("first enter");
        assert_eq!((x1, y1, w1, h1), (960 - 182, 540 - 29, 364, 58));

        // Re-enter with saved position near edge -> clamps with 8px margin.
        let (x2, y2, _, _) = resolve_mini_enter_rect(
            &monitors,
            (400, 200, 1120, 680),
            Some((1554, 980)),
            egui::Vec2::new(364.0, 58.0),
        )
        .expect("restored enter");
        assert_eq!((x2, y2), (1920 - 364 - 8, 1040 - 58 - 8));
    }

    #[test]
    fn mini_dock_expansion_near_bottom_taskbar_shifts_upward_into_work_area() {
        let primary = make_monitor("mon-1", 0, 0, 1920, 1080, 40, 1.0, true);
        let monitors = vec![primary];
        // Mini bar sits right above taskbar at y = 980 (58px tall -> bottom 1038 <= 1040).
        // Opening lyrics + tracklist expands height to 286px -> y must shift up to 1040 - 286 = 754!
        let (x, y, w, h) = clamp_mini_dock_rect(
            &monitors,
            (1500, 980),
            (364, 58),
            egui::Vec2::new(364.0, 286.0),
        )
        .expect("clamped dock");
        assert_eq!((x, y, w, h), (1500, 754, 364, 286));
    }
}

