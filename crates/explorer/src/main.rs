//! `legaia-explorer`: the desktop asset browser / extractor.
//!
//! A GUI program with no command-line contract, so on Windows it is a
//! `windows`-subsystem binary: double-clicking it opens no console window.
//! An optional first argument (what "Open with" passes) is a disc image or
//! extracted folder to open; the `LEGAIA_EXPLORER_*` variables documented on
//! [`legaia_explorer::app::Automation`] script a run for screenshots and tests.

#![cfg_attr(windows, windows_subsystem = "windows")]

use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use legaia_app_theme::{crash_report, placement};
use legaia_explorer::Explorer;
use legaia_explorer::app::{App, Automation};
use legaia_explorer::settings::{FIRST_WINDOW, MIN_WINDOW, Settings};
use winit::application::ApplicationHandler;
use winit::event::{DeviceEvent, DeviceId, StartCause, WindowEvent};
use winit::event_loop::ActiveEventLoop;
use winit::window::WindowId;

const HELP: &str = "\
legaia-explorer - browse, preview and extract the assets on your Legend of Legaia disc

Usage: legaia-explorer [--randomize] [DISC.bin | DISC.cue | EXTRACTED_FOLDER]

Starts the desktop app. The optional path is opened at start; otherwise the
last disc or folder is reopened. No game data is included: the app reads only
the disc image you choose. --randomize opens the Randomize view.
";

fn main() -> eframe::Result {
    legaia_app_theme::portable::keep_driver_caches();
    // The two flags every binary in the release answers. On Windows this is
    // a GUI-subsystem program, so they print only when a console is attached.
    match std::env::args().nth(1).as_deref() {
        Some("--version" | "-V") => {
            println!("legaia-explorer {}", legaia_release_version::VERSION);
            return Ok(());
        }
        Some("--help" | "-h") => {
            print!("{HELP}");
            return Ok(());
        }
        _ => {}
    }
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("info")).init();
    // Portable, in a folder nothing can be written to: say so and stop, as
    // the game's launcher does.
    if let Some(why) = legaia_app_theme::portable::trouble() {
        eprintln!("{why}");
        rfd::MessageDialog::new()
            .set_level(rfd::MessageLevel::Error)
            .set_title("Legaia Explorer")
            .set_description(&why)
            .show();
        std::process::exit(1);
    }
    let own_dir = Settings::default_path().and_then(|p| p.parent().map(PathBuf::from));
    if let Some(dir) = &own_dir {
        crash_report::install(
            legaia_explorer::CRASH_PROGRAM,
            legaia_release_version::VERSION,
            dir,
        );
    }
    // What an earlier update set aside, no longer in use.
    if let Ok(exe) = std::env::current_exe() {
        legaia_updater::cleanup(&exe);
    }
    let initial = std::env::args_os()
        .skip(1)
        .map(PathBuf::from)
        .find(|p| !p.as_os_str().is_empty() && !p.to_string_lossy().starts_with('-'))
        .or_else(|| std::env::var_os("LEGAIA_EXPLORER_OPEN").map(PathBuf::from));
    let mut explorer = Explorer::new(Settings::default_path());
    let mut auto = Automation::from_env();
    // How the game's launcher opens this program from its Mods page.
    if std::env::args_os().skip(1).any(|a| a == "--randomize") {
        auto.tab = Some("randomize".into());
    }
    // A scripted capture reads the player's settings but writes none back:
    // its `LEGAIA_EXPLORER_TAB` / `_SELECT` picks would otherwise be the
    // view the next real start opens on.
    if auto.screenshot.is_some() {
        explorer.keep_settings_read_only();
    }
    // The size the window had when it last closed (the settings file); held
    // to the monitor in the builder hook below.
    let size = explorer
        .settings
        .window_size
        .filter(|[w, h]| w.is_finite() && h.is_finite())
        .map(|[w, h]| [w.max(MIN_WINDOW[0]), h.max(MIN_WINDOW[1])])
        .unwrap_or(FIRST_WINDOW);
    let mut viewport = eframe::egui::ViewportBuilder::default()
        .with_title("Legaia Explorer")
        .with_app_id("legaia-explorer")
        .with_inner_size(size)
        .with_min_inner_size(MIN_WINDOW)
        .with_drag_and_drop(true);
    // The title bar / task switcher icon (Windows, X11); macOS shows the app
    // bundle's, Wayland the desktop entry's.
    match eframe::icon_data::from_png_bytes(legaia_app_theme::icons::EXPLORER_PNG) {
        Ok(icon) => viewport = viewport.with_icon(icon),
        Err(e) => log::warn!("window icon: {e}"),
    }
    if auto.screenshot.is_some() {
        // A scripted screenshot reads the window's own pixels back; on a
        // shared desktop another window on top would end up in the capture.
        viewport = viewport.with_window_level(eframe::egui::WindowLevel::AlwaysOnTop);
    }
    // The last window position, put back only onto a monitor that is still
    // connected; otherwise eframe centres the window (`placement`). The
    // monitors are only known once the event loop runs, so the probe below
    // reads them just before eframe creates the window, and the builder hook
    // (called during that creation) applies the result.
    let monitors: Arc<Mutex<Vec<placement::Monitor>>> = Arc::default();
    let saved_pos = explorer.settings.window_pos;
    let zoom = legaia_explorer::settings::sane_zoom(explorer.settings.zoom);
    // A first start (no window size remembered, no zoom chosen) on a large
    // monitor the desktop leaves at 100% opens zoomed, in a window to match
    // (`settings::first_start_view`); the app takes the zoom as if chosen.
    let first_start = explorer.settings.window_size.is_none() && explorer.settings.zoom.is_none();
    let first_zoom: Arc<Mutex<Option<f32>>> = Arc::default();
    let first_zoom_out = first_zoom.clone();
    let seen = monitors.clone();
    let options = eframe::NativeOptions {
        viewport,
        centered: true,
        window_builder: Some(Box::new(move |b| {
            let monitors = seen.lock().map(|m| m.clone()).unwrap_or_default();
            let b = match first_start
                .then(|| placement::primary(&monitors))
                .flatten()
                .and_then(legaia_explorer::settings::first_start_view)
            {
                Some((z, size)) => {
                    if let Ok(mut slot) = first_zoom_out.lock() {
                        *slot = Some(z);
                    }
                    b.with_inner_size(size)
                }
                // A window taller than the screen (the default on a
                // 1366x768 laptop) had its last rows below the edge.
                None => match placement::restore_size(
                    Some(size.map(|v| v as u32)),
                    saved_pos,
                    &monitors,
                    MIN_WINDOW.map(|v| v as u32),
                ) {
                    Some(fit) => b.with_inner_size(fit.map(|v| v as f32)),
                    None => b,
                },
            };
            match placement::restore(saved_pos, zoom, &monitors) {
                Some(pos) => b.with_position(pos),
                None => b,
            }
        })),
        ..Default::default()
    };
    // winit 0.30 has no drag-and-drop on Wayland, so a disc dropped on a
    // native Wayland window never arrives; with XWayland on offer Explorer
    // opens as an X11 client, as the launcher does
    // (`legaia_app_theme::drop_backend`). `LEGAIA_EXPLORER_WAYLAND=1` keeps
    // it native.
    let mut builder = winit::event_loop::EventLoop::<eframe::UserEvent>::with_user_event();
    #[cfg(all(unix, not(target_os = "macos")))]
    if legaia_app_theme::drop_backend::prefer_x11_for_drop_from_env(
        legaia_app_theme::drop_backend::EXPLORER_KEEP_WAYLAND,
    ) {
        use winit::platform::x11::EventLoopBuilderExtX11;
        log::info!("Wayland session - opening through XWayland so dropped files arrive");
        builder.with_x11();
    }
    // Under the X11 start-up crash guard: a fault inside libXi's first use
    // starts the program over (`legaia_app_theme::startup_guard`).
    let event_loop = legaia_app_theme::startup_guard::guarded(|| builder.build())
        .map_err(eframe::Error::WinitEventLoop)?;
    let app = eframe::create_native(
        "Legaia Explorer",
        options,
        Box::new(move |cc| {
            // A scripted run's input is its script; a controller stays out.
            let pad = auto
                .screenshot
                .is_none()
                .then(|| legaia_explorer::gamepad::spawn(cc.egui_ctx.clone()))
                .flatten();
            if let Some(gl) = &cc.gl {
                use eframe::glow::{self, HasContext};
                // SAFETY: the context eframe has just made current.
                let [name, driver] =
                    unsafe { [glow::RENDERER, glow::VERSION].map(|p| gl.get_parameter_string(p)) };
                crash_report::set_gpu(&format!("{name} (OpenGL {driver})"));
            }
            let zoom = first_zoom.lock().ok().and_then(|z| *z);
            Ok(Box::new(
                App::new(explorer, initial, auto)
                    .with_gamepad(pad)
                    .with_last_crash(own_dir.as_deref())
                    .with_first_start_zoom(zoom),
            ))
        }),
        &event_loop,
    );
    let mut probe = MonitorProbe { app, monitors };
    event_loop
        .run_app(&mut probe)
        .map_err(eframe::Error::WinitEventLoop)
}

/// The eframe application, with the connected monitors recorded at each
/// `resumed` before eframe sees it (it creates the window there).
struct MonitorProbe<'a> {
    app: eframe::EframeWinitApplication<'a>,
    monitors: Arc<Mutex<Vec<placement::Monitor>>>,
}

impl ApplicationHandler<eframe::UserEvent> for MonitorProbe<'_> {
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        let found: Vec<placement::Monitor> = evl
            .available_monitors()
            .map(|m| placement::Monitor {
                x: m.position().x,
                y: m.position().y,
                width: m.size().width,
                height: m.size().height,
                scale: m.scale_factor(),
            })
            .collect();
        if let Ok(mut m) = self.monitors.lock() {
            *m = found;
        }
        self.app.resumed(evl);
    }
    fn window_event(&mut self, evl: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.app.window_event(evl, id, event);
    }
    fn new_events(&mut self, evl: &ActiveEventLoop, cause: StartCause) {
        self.app.new_events(evl, cause);
    }
    fn user_event(&mut self, evl: &ActiveEventLoop, event: eframe::UserEvent) {
        self.app.user_event(evl, event);
    }
    fn device_event(&mut self, evl: &ActiveEventLoop, id: DeviceId, event: DeviceEvent) {
        self.app.device_event(evl, id, event);
    }
    fn about_to_wait(&mut self, evl: &ActiveEventLoop) {
        self.app.about_to_wait(evl);
    }
    fn suspended(&mut self, evl: &ActiveEventLoop) {
        self.app.suspended(evl);
    }
    fn exiting(&mut self, evl: &ActiveEventLoop) {
        self.app.exiting(evl);
    }
    fn memory_warning(&mut self, evl: &ActiveEventLoop) {
        self.app.memory_warning(evl);
    }
}
