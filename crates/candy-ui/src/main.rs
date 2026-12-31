#![cfg_attr(not(test), windows_subsystem = "windows")]

use candy_core::{
    config::{
        DataPaths,
        keymaps::KeymapTable,
        settings::{LogicalWorkArea, Settings, resolve_restored_window_geometry},
    },
    logging::LogController, storage::db::LibraryDb,
};
use candy_engine::deferred::DeferredPlaybackEngine;
use candy_platform::create_platform_services;
use candy_ui::{app_shell::PlayerShell, controller::{AppController, CadenceAuraState}};
use gpui::{
    App, AppContext as _, Bounds, TitlebarOptions, WindowBackgroundAppearance, WindowBounds,
    WindowOptions, px, size,
};
use std::path::PathBuf;

fn main() {
    let _ = std::thread::Builder::new()
        .name("candy-logo-prewarm".into())
        .spawn(CadenceAuraState::prewarm_static_frame);

    let paths = DataPaths::resolve();
    let mut settings = Settings::load_or_default(&paths.config_toml);
    if !settings.general.allow_multi_instance && !candy_platform::acquire_single_instance_lock() {
        return;
    }
    let keymaps = KeymapTable::load_or_default(&paths.keymaps_toml);
    let logger = match LogController::init(&paths.root, settings.advanced.debug_logging) {
        Ok(l) => l,
        Err(err) => {
            eprintln!("CandyPlayer: failed to initialize logger: {err}");
            std::process::exit(1);
        }
    };
    let db = match LibraryDb::open(&paths.library_db) {
        Ok(d) => d,
        Err(err) => {
            eprintln!("CandyPlayer: failed to open SQLite library.db: {err}");
            std::process::exit(1);
        }
    };
    let platform = create_platform_services();
    if settings.associations.keep_on_startup {
        let _ = platform.apply_file_associations(&settings.associations.selected_extensions);
    }
    let cli_media: Option<PathBuf> = std::env::args_os().nth(1).map(PathBuf::from);
    let fallback_monitors = platform.enumerate_monitors();

    let app = gpui_platform::application();
    app.on_open_urls(|urls| {
        candy_ui::app_shell::push_pending_open_urls(urls);
    });
    app.on_reopen(|cx| {
        cx.activate(true);
    });
    app.run(move |cx: &mut App| {
        cx.set_app_identity("com.candyfamily.candyplayer", "CandyPlayer");
        let main_window_id = std::rc::Rc::new(std::cell::Cell::new(None));
        let main_id_for_close = main_window_id.clone();
        cx.on_window_closed(move |cx, closed_id| {
            if cx.windows().is_empty() || main_id_for_close.get() == Some(closed_id) {
                cx.quit();
            }
        })
        .detach();

        // Prefer GPUI's own display work areas so restored coordinates and `display_id` match
        // `gpui_platform_windows` / `gpui_platform_macos` DPI scaling 1:1.
        let gpui_displays = cx.displays();
        let primary_display_id = cx.primary_display().map(|d| d.id());
        let work_areas: Vec<LogicalWorkArea> = if !gpui_displays.is_empty() {
            gpui_displays
                .iter()
                .enumerate()
                .map(|(idx, d)| {
                    let vb = d.visible_bounds();
                    LogicalWorkArea {
                        left: f32::from(vb.origin.x),
                        top: f32::from(vb.origin.y),
                        width: f32::from(vb.size.width),
                        height: f32::from(vb.size.height),
                        is_primary: primary_display_id
                            .map(|pid| pid == d.id())
                            .unwrap_or(idx == 0),
                    }
                })
                .collect()
        } else {
            fallback_monitors
                .iter()
                .map(|m| {
                    let s = m.scale_factor.clamp(1.0, 4.0);
                    LogicalWorkArea {
                        left: m.work_area.left as f32 / s,
                        top: m.work_area.top as f32 / s,
                        width: (m.work_area.right - m.work_area.left) as f32 / s,
                        height: (m.work_area.bottom - m.work_area.top) as f32 / s,
                        is_primary: m.is_primary,
                    }
                })
                .collect()
        };

        let restored = resolve_restored_window_geometry(&settings.general, &work_areas);
        let target_display_id = restored
            .monitor_index
            .and_then(|idx| gpui_displays.get(idx).map(|d| d.id()))
            .or(primary_display_id);

        // Self-heal persisted off-screen/oversized bounds immediately so stale unplugged-display
        // coordinates cannot survive even if the user immediately maximizes or exits.
        if settings.general.remember_window_geometry && restored.clamped {
            settings.general.saved_window_pos = Some((
                restored.left.round() as i32,
                restored.top.round() as i32,
            ));
            settings.general.saved_window_size = (
                restored.width.round().max(480.0) as u32,
                restored.height.round().max(270.0) as u32,
            );
            let _ = settings.save_atomic(&paths.config_toml);
        }

        let bounds = if restored.centered && gpui_displays.is_empty() {
            Bounds::centered(target_display_id, size(px(restored.width), px(restored.height)), cx)
        } else {
            Bounds::new(
                gpui::point(px(restored.left), px(restored.top)),
                size(px(restored.width), px(restored.height)),
            )
        };
        let restore_maximized = restored.restore_maximized;
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
            display_id: target_display_id,
            titlebar: Some(TitlebarOptions {
                title: Some("CandyPlayer".into()),
                appears_transparent: true,
                traffic_light_position: if cfg!(target_os = "macos") {
                    Some(gpui::point(px(12.0), px(12.0)))
                } else {
                    None
                },
            }),
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Transparent,
            window_min_size: Some(size(px(480.0), px(270.0))),
            focus: true,
            show: !cfg!(target_os = "windows"), // On Windows, pre-draw Frame 1 before mapping onto DWM
            ..Default::default()
        };

        let (p, s, k, d, l, pl, m) = (
            paths.clone(), settings.clone(), keymaps.clone(), db.clone(),
            logger.clone(), platform.clone(), cli_media.clone(),
        );
        let main_id_for_open = main_window_id.clone();
        cx.open_window(options, move |window, cx| {
            main_id_for_open.set(Some(window.window_handle().window_id()));
            #[cfg(target_os = "windows")]
            let main_hwnd = extract_win32_hwnd(window);
            #[cfg(target_os = "macos")]
            let main_hwnd = extract_macos_ns_view(window);
            #[cfg(not(any(target_os = "windows", target_os = "macos")))]
            let main_hwnd: Option<isize> = None;

            let video_host = main_hwnd.and_then(|raw| {
                candy_platform::video_host::bind_video_host(raw, s.general.edge_snap).ok()
            });
            let wid = video_host.as_ref().and_then(|h| h.video_wid());

            let engine = DeferredPlaybackEngine::spawn(wid, Some(p.engine_conf.clone()));
            let mut ctrl = AppController::new(p, s, k, d, l, engine, pl);
            let cursor_in = video_host
                .as_ref()
                .is_none_or(|h| h.is_cursor_inside_window());
            ctrl.pointer_inside_window = cursor_in;
            if let Some(initial_file) = m {
                ctrl.open_path(initial_file, true);
                // File-association launch: enter clean immersive cinema directly if cursor sits outside over Explorer/Finder!
                if ctrl.snapshot.media_kind == candy_core::state::MediaKind::Video {
                    ctrl.chrome_visible = cursor_in || ctrl.settings.general.chrome_always_visible;
                }
            }
            let host_for_max = restore_maximized.then(|| video_host.clone()).flatten();
            window.defer(cx, move |win, cx| {
                win.activate_window();
                if let Some(host) = host_for_max {
                    // `activate_window()` on Windows enqueues `set_window_placement()` onto GPUI's
                    // FIFO foreground executor; spawning `toggle_maximize()` onto the same executor
                    // guarantees `SetWindowPlacement` completes before `WM_CANDY_TOGGLE_MAXIMIZE` fires.
                    cx.foreground_executor()
                        .spawn(async move {
                            host.toggle_maximize();
                        })
                        .detach();
                }
            });
            let shell = cx.new(|cx| PlayerShell::new(ctrl, video_host, main_hwnd, cx));
            let shell_for_close = shell.clone();
            window.on_window_should_close(cx, move |_win, cx| {
                shell_for_close.update(cx, |s, _| {
                    if !s.ctrl.close_fade_pump_started {
                        s.capture_window_geometry_for_exit();
                    }
                    let _ = s.ctrl.engine.set_volume(0);
                    let _ = s.ctrl.engine.set_paused(true);
                    s.ctrl.on_app_shutdown();
                });
                true
            });
            shell
        })
        .detach();
    });
}

#[cfg(target_os = "windows")]
fn extract_win32_hwnd(window: &gpui::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::Win32(h) => Some(h.hwnd.get()),
        _ => None,
    }
}

#[cfg(target_os = "macos")]
fn extract_macos_ns_view(window: &gpui::Window) -> Option<isize> {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    match HasWindowHandle::window_handle(window).ok()?.as_raw() {
        RawWindowHandle::AppKit(h) => Some(h.ns_view.as_ptr() as isize),
        _ => None,
    }
}
