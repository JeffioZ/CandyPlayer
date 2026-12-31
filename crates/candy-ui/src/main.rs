#![cfg_attr(not(test), windows_subsystem = "windows")]

use candy_core::{
    config::{
        DataPaths,
        keymaps::KeymapTable,
        settings::{Settings, compute_default_window_logical_size},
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
    let settings = Settings::load_or_default(&paths.config_toml);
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

    let monitors = platform.enumerate_monitors();
    let default_size = monitors
        .iter()
        .find(|m| m.is_primary)
        .or_else(|| monitors.first())
        .map(|m| {
            let s = m.scale_factor.clamp(1.0, 4.0);
            let ww = (m.work_area.right - m.work_area.left) as f32 / s;
            let wh = (m.work_area.bottom - m.work_area.top) as f32 / s;
            compute_default_window_logical_size(ww, wh)
        })
        .unwrap_or((1152.0, 648.0));

    let has_saved_size = settings.general.saved_window_size.0 >= 640
        && settings.general.saved_window_size.1 >= 380;
    let (init_w, init_h) = if settings.general.remember_window_geometry && has_saved_size {
        (
            settings.general.saved_window_size.0.clamp(640, 2800) as f32,
            settings.general.saved_window_size.1.clamp(380, 1600) as f32,
        )
    } else {
        default_size
    };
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
        let bounds = if settings.general.remember_window_geometry
            && let Some((sx, sy)) = settings.general.saved_window_pos
        {
            // Require meaningful visible intersection (>= 200x120 px) with a currently connected monitor's work area;
            // if the previously saved monitor was unplugged, fall back cleanly to centered primary monitor.
            let iw = init_w as i32;
            let ih = init_h as i32;
            let visible_on_connected = monitors.iter().any(|m| {
                let s = m.scale_factor.clamp(1.0, 4.0);
                let wl = (m.work_area.left as f32 / s).round() as i32;
                let wt = (m.work_area.top as f32 / s).round() as i32;
                let wr = (m.work_area.right as f32 / s).round() as i32;
                let wb = (m.work_area.bottom as f32 / s).round() as i32;
                let ov_w = (sx + iw).min(wr) - sx.max(wl);
                let ov_h = (sy + ih).min(wb) - sy.max(wt);
                ov_w >= 200 && ov_h >= 120
            });
            if visible_on_connected {
                Bounds::new(gpui::point(px(sx as f32), px(sy as f32)), size(px(init_w), px(init_h)))
            } else {
                Bounds::centered(None, size(px(init_w), px(init_h)), cx)
            }
        } else {
            Bounds::centered(None, size(px(init_w), px(init_h)), cx)
        };
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(bounds)),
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
            window.defer(cx, |win, _| win.activate_window());
            let shell = cx.new(|cx| PlayerShell::new(ctrl, video_host, main_hwnd, cx));
            let shell_for_close = shell.clone();
            window.on_window_should_close(cx, move |_win, cx| {
                shell_for_close.update(cx, |s, _| {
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
