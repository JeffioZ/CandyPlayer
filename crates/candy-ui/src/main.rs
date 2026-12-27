#![cfg_attr(not(test), windows_subsystem = "windows")]

use candy_core::{
    config::{DataPaths, keymaps::KeymapTable, settings::Settings},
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
    let logger = LogController::init(&paths.root, settings.advanced.debug_logging)
        .expect("failed to initialize LogController");
    let db = LibraryDb::open(&paths.library_db).expect("failed to initialize SQLite library.db");
    let platform = create_platform_services();
    if settings.associations.keep_on_startup {
        let _ = platform.apply_file_associations(&settings.associations.selected_extensions);
    }
    let cli_media: Option<PathBuf> = std::env::args_os().nth(1).map(PathBuf::from);

    let (init_w, init_h) = (
        settings.general.saved_window_size.0.clamp(640, 2400) as f32,
        settings.general.saved_window_size.1.clamp(380, 1400) as f32,
    );
    gpui_platform::application().run(move |cx: &mut App| {
        cx.set_app_identity("com.candyfamily.candyplayer", "CandyPlayer");
        cx.on_window_closed(|cx, _| if cx.windows().is_empty() { cx.quit(); }).detach();
        let bounds = if let Some((sx, sy)) = settings.general.saved_window_pos {
            let monitors = platform.enumerate_monitors();
            let on_any_monitor = monitors.iter().any(|m| {
                sx >= m.work_area.left - 80
                    && sx <= m.work_area.right - 160
                    && sy >= m.work_area.top - 40
                    && sy <= m.work_area.bottom - 120
            });
            if on_any_monitor {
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
                title: Some("CandyPlayer".into()), appears_transparent: true, traffic_light_position: None,
            }),
            app_owns_titlebar_drag: true,
            window_background: WindowBackgroundAppearance::Transparent,
            window_min_size: Some(size(px(480.0), px(270.0))),
            focus: true,
            show: false, // Pre-draw Frame 1 & upload D3D11 textures before mapping onto DWM
            ..Default::default()
        };

        let (p, s, k, d, l, pl, m) = (
            paths.clone(), settings.clone(), keymaps.clone(), db.clone(),
            logger.clone(), platform.clone(), cli_media.clone(),
        );
        cx.open_window(options, move |window, cx| {
            #[cfg(target_os = "windows")]
            let hdr_host = extract_win32_hwnd(window).and_then(|ui| {
                candy_platform::windows::video_host::DualLayerHdrHost::bind_overlay(ui, s.general.edge_snap).ok()
            });
            #[cfg(target_os = "windows")]
            let wid = hdr_host.map(|h| h.video_hwnd as i64);
            #[cfg(not(target_os = "windows"))]
            let wid: Option<i64> = None;

            let engine = DeferredPlaybackEngine::spawn(wid, Some(p.engine_conf.clone()));
            let mut ctrl = AppController::new(p, s, k, d, l, engine, pl);
            #[cfg(target_os = "windows")]
            let cursor_in = hdr_host.is_none_or(|h| h.is_cursor_inside_window());
            #[cfg(not(target_os = "windows"))]
            let cursor_in = true;
            ctrl.pointer_inside_window = cursor_in;
            if let Some(initial_file) = m {
                ctrl.open_path(initial_file, true);
                // File-association launch: enter clean immersive cinema directly if cursor sits outside over Explorer!
                if ctrl.snapshot.media_kind == candy_core::state::MediaKind::Video {
                    ctrl.chrome_visible = cursor_in || ctrl.settings.general.chrome_always_visible;
                }
            }
            window.defer(cx, |win, _| win.activate_window());
            cx.new(|cx| PlayerShell::new(ctrl, #[cfg(target_os = "windows")] hdr_host, cx))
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
