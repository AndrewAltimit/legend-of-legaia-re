//! `android_main`, the JNI calls into the activity, and the [`Platform`] the
//! shared windows read.

use crate::input::{self, PadState, Slot, key};
use crate::wire::{self, Device, Line, PickLine, TouchPhase};
use anyhow::{Context, Result};
use jni::objects::{JObject, JString, JValue};
use jni::{JavaVM, jni_sig, jni_str};
use legaia_engine_shell::platform::{self, Controller, Event, Pick, PickState, Platform};
use legaia_engine_touch::{Insets, Phase, TouchEvent};
use std::collections::BTreeMap;
use std::sync::Mutex;
use winit::event_loop::EventLoop;
use winit::keyboard::KeyCode;
use winit::platform::android::EventLoopBuilderExtAndroid;
use winit::platform::android::activity::AndroidApp;

#[unsafe(no_mangle)]
fn android_main(app: AndroidApp) {
    crate_log::install();
    // The event loop, the platform and the launcher's state are one per
    // process, so a second activity on a process that already ran one cannot
    // start the game (winit answers "EventLoop can't be recreated" and the
    // splash screen never clears). The activity ends the process when it is
    // destroyed, and ends it again before a second onCreate reaches the
    // native side, so this is the last fallback: end the process now, and
    // the next launch starts clean, rather than hang.
    static STARTED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
    if STARTED.swap(true, std::sync::atomic::Ordering::SeqCst) {
        log::warn!("a second activity on a process that already ran the game: ending the process");
        std::process::exit(0);
    }
    if let Err(e) = run(app) {
        log::error!("{e:#}");
    }
    // Whatever ended the run, nothing in this process can start it again.
    call("finish", "");
}

fn run(app: AndroidApp) -> Result<()> {
    let data = app
        .internal_data_path()
        .context("the app has no storage of its own")?;
    std::fs::create_dir_all(&data)?;
    std::env::set_current_dir(&data)?;
    crate_log::to_file(&data.join(legaia_engine_shell::launcher::GAME_LOG));
    // SAFETY: before any thread of ours starts; the platform's own threads
    // do not read the environment.
    unsafe {
        std::env::set_var(legaia_engine_shell::launcher::DATA_DIR_ENV, &data);
        std::env::set_var(legaia_engine_shell::launcher::CONFIG_DIR_ENV, &data);
        // An app has no environment of its own to set from outside: the
        // update check's two switches come from system properties.
        for (prop, env) in [
            ("debug.legaia.update_server", legaia_updater::SERVER_ENV),
            ("debug.legaia.no_update_check", legaia_updater::NO_CHECK_ENV),
        ] {
            let v = property(prop);
            if !v.is_empty() {
                log::info!("{prop} = {v}");
                std::env::set_var(env, v);
            }
        }
    }
    log::info!(
        "Legend of Legaia {} starting in {}",
        legaia_release_version::VERSION,
        data.display()
    );
    // A phone's driver compiles each pipeline when it is created and keeps
    // nothing across launches on its own: the pipeline cache does.
    let cache = data.join("pipeline-cache");
    if std::fs::create_dir_all(&cache).is_ok() {
        legaia_engine_render::set_pipeline_cache_dir(cache);
    }
    // The VRAM-mesh pipeline probe (`legaia_engine_render::run_pipeline_probe`)
    // for a driver whose compiler dies on that pipeline: on a build made with
    // `LEGAIA_DIAG_PIPELINE_PROBE` set, or with `debug.legaia.pipeline_probe`
    // set to `1` (`reset` starts its record over).
    let probe = property("debug.legaia.pipeline_probe");
    let probe_dir = data.join("pipeline-probe");
    if probe == "reset" {
        let _ = std::fs::remove_dir_all(&probe_dir);
    }
    if option_env!("LEGAIA_DIAG_PIPELINE_PROBE").is_some() || probe == "1" || probe == "reset" {
        legaia_engine_render::run_pipeline_probe(&probe_dir);
    }
    #[cfg(feature = "test-control")]
    legaia_engine_shell::control::start();
    platform::install(Box::new(AndroidPlatform::new(app.clone())));
    let event_loop = EventLoop::builder().with_android_app(app).build()?;
    platform::provide_event_loop(event_loop);
    legaia_engine_shell::app::run_on_platform()?;
    Ok(())
}

/// Call the activity's `engine(cmd, arg)`, which answers a string.
fn call(cmd: &str, arg: &str) -> String {
    let Some(ctx) = Ctx::get() else {
        return String::new();
    };
    // SAFETY: the pointer is the process's one JavaVM, which lives as long
    // as the process.
    let vm = unsafe { JavaVM::from_raw(ctx.vm.cast()) };
    let r: jni::errors::Result<String> = vm.attach_current_thread(|env| {
        // SAFETY: a global reference android-activity holds for the life of
        // the activity.
        let activity = unsafe { JObject::from_raw(env, ctx.activity.cast()) };
        let cmd = JString::new(env, cmd)?;
        let arg = JString::new(env, arg)?;
        let out = env
            .call_method(
                &activity,
                jni_str!("engine"),
                jni_sig!("(Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;"),
                &[JValue::Object(&cmd), JValue::Object(&arg)],
            )?
            .l()?;
        if out.is_null() {
            return Ok(String::new());
        }
        let out = env.cast_local::<JString>(out)?;
        Ok(out.to_string())
    });
    r.unwrap_or_else(|e| {
        log::warn!("activity {cmd}: {e}");
        String::new()
    })
}

struct Ctx {
    vm: *mut std::ffi::c_void,
    activity: *mut std::ffi::c_void,
}

static CTX: Mutex<Option<(usize, usize)>> = Mutex::new(None);

impl Ctx {
    fn set(app: &AndroidApp) {
        *CTX.lock().unwrap_or_else(|e| e.into_inner()) =
            Some((app.vm_as_ptr() as usize, app.activity_as_ptr() as usize));
    }
    fn get() -> Option<Self> {
        let (vm, activity) = (*CTX.lock().ok()?)?;
        Some(Self {
            vm: vm as _,
            activity: activity as _,
        })
    }
}

#[derive(Default)]
struct State {
    devices: BTreeMap<i32, Device>,
    pads: BTreeMap<i32, PadState>,
    events: Vec<Event>,
    insets: Insets,
    density: f32,
    pick: PickState,
}

pub(crate) struct AndroidPlatform {
    app: AndroidApp,
    state: Mutex<State>,
    /// `debug.legaia.state` as last read, and when: the windows ask every
    /// frame, and a system property read each time was a measurable share
    /// of the engine thread's own work for a switch only a test sets.
    diag: Mutex<Option<(std::time::Instant, bool)>>,
}

/// How long a read of `debug.legaia.state` stands. The state lines it
/// switches come at most every half second.
const DIAG_READ_EVERY: std::time::Duration = std::time::Duration::from_millis(250);

impl AndroidPlatform {
    fn new(app: AndroidApp) -> Self {
        Ctx::set(&app);
        Self {
            app,
            state: Mutex::new(State {
                density: 2.0,
                pick: PickState::Idle,
                ..Default::default()
            }),
            diag: Mutex::new(None),
        }
    }

    fn state(&self) -> std::sync::MutexGuard<'_, State> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }
}

impl State {
    fn take(&mut self, line: Line) {
        match line {
            Line::Touch { phase, id, x, y } => self.events.push(Event::Touch(TouchEvent {
                id,
                phase: match phase {
                    TouchPhase::Down => Phase::Down,
                    TouchPhase::Move => Phase::Move,
                    TouchPhase::Up => Phase::Up,
                    TouchPhase::Cancel => Phase::Cancel,
                },
                x,
                y,
            })),
            Line::Key {
                device,
                code,
                down,
                repeat,
                source,
            } => self.key(device, code, down, repeat, source),
            Line::Axes { device, axes } => {
                let Some(pad) = self.pads.get_mut(&device) else {
                    return;
                };
                let new = pad.set_axes(axes);
                for i in (0..32).filter(|i| new & (1 << i) != 0) {
                    self.events.push(Event::PadPress {
                        controller: device,
                        index: i,
                        raw: false,
                    });
                }
            }
            Line::DeviceAdded(d) => {
                if input::is_controller(&d) {
                    self.adopt(d.clone());
                } else if let Some(p) = self.pads.get_mut(&d.id) {
                    // A device that changed: keep it while it keeps sending
                    // buttons (it became one by pressing one).
                    p.device = d.clone();
                }
                self.devices.insert(d.id, d);
            }
            Line::DeviceRemoved(id) => {
                self.devices.remove(&id);
                if let Some(p) = self.pads.remove(&id) {
                    self.events.push(Event::Disconnected(p.device.name));
                }
            }
            Line::Back => self.events.push(Event::Back),
            Line::Foreground(on) => {
                if !on {
                    self.release();
                }
                self.events.push(Event::Foreground(on));
            }
            Line::Released => self.release(),
            Line::AudioFocus(on) => self.events.push(Event::AudioFocus(on)),
            Line::Insets { edges, density } => {
                self.insets = Insets {
                    left: edges[0],
                    top: edges[1],
                    right: edges[2],
                    bottom: edges[3],
                };
                self.density = density;
            }
            Line::Pick(p) => {
                self.pick = match p {
                    PickLine::Choosing => PickState::Choosing,
                    PickLine::Copying { done, total, name } => {
                        PickState::Copying { name, done, total }
                    }
                    PickLine::Done { kind, path } => PickState::Done(
                        match kind.as_str() {
                            "card" => Pick::MemoryCard,
                            "pack" => Pick::Expansion,
                            _ => Pick::Disc,
                        },
                        path.into(),
                    ),
                    PickLine::Failed(why) => PickState::Failed(why),
                    PickLine::Cancelled => PickState::Cancelled,
                }
            }
        }
    }

    fn release(&mut self) {
        self.pads.values_mut().for_each(PadState::release);
    }

    fn adopt(&mut self, d: Device) {
        if !self.pads.contains_key(&d.id) {
            log::info!(
                "controller: {} ({:04x}:{:04x}, sources {:#x})",
                d.name,
                d.vendor,
                d.product,
                d.sources
            );
            self.events
                .push(Event::Connected(d.name.clone(), input::numbered(&d)));
        }
        let id = d.id;
        self.pads.entry(id).or_default().device = d;
    }

    fn key(&mut self, device: i32, code: i32, down: bool, repeat: bool, source: u32) {
        if code == key::BACK || code == key::MENU {
            log::debug!("back key from device {device}, down {down}");
            if down && !repeat {
                self.events.push(Event::Back);
            }
            return;
        }
        let known = self.devices.get(&device).cloned().unwrap_or(Device {
            id: device,
            name: format!("Input device {device}"),
            sources: source,
            ..Default::default()
        });
        let gamepad_source = source & input::SOURCE_GAMEPAD == input::SOURCE_GAMEPAD;
        let slot = input::button_slot(code, &known).or_else(|| {
            let pad = self.pads.contains_key(&device) || gamepad_source;
            input::dpad_slot(code)
                .or((code == key::DPAD_CENTER).then_some(0))
                .filter(|_| pad)
                .map(Slot::Standard)
        });
        let Some(slot) = slot else {
            if let Some(code) = keycode(code) {
                self.events.push(Event::Key {
                    code,
                    pressed: down,
                });
            }
            return;
        };
        // The system's virtual keyboard (an injected key) presses, but is no
        // controller: it holds nothing and hides nothing.
        if known.is_virtual || device < 0 {
            if down && !repeat {
                let (index, raw) = match slot {
                    Slot::Standard(i) => (i, false),
                    Slot::Raw(i) => (i, true),
                };
                self.events.push(Event::PadPress {
                    controller: device,
                    index,
                    raw,
                });
            }
            return;
        }
        // A device that sends a gamepad button is a controller from now on,
        // whatever it said of itself.
        if !self.pads.contains_key(&device) {
            self.adopt(known);
        }
        let pad = self.pads.get_mut(&device).expect("just adopted");
        let (word, index, raw) = match slot {
            Slot::Standard(i) => (&mut pad.keys, i, false),
            Slot::Raw(i) => (&mut pad.raw, i, true),
        };
        let bit = 1u32 << index;
        if down {
            if *word & bit == 0 && !repeat {
                self.events.push(Event::PadPress {
                    controller: device,
                    index,
                    raw,
                });
            }
            *word |= bit;
        } else {
            *word &= !bit;
        }
    }
}

/// A keyboard key as winit names it: the ones the windows read.
fn keycode(code: i32) -> Option<KeyCode> {
    use KeyCode as K;
    const LETTERS: [KeyCode; 26] = [
        K::KeyA,
        K::KeyB,
        K::KeyC,
        K::KeyD,
        K::KeyE,
        K::KeyF,
        K::KeyG,
        K::KeyH,
        K::KeyI,
        K::KeyJ,
        K::KeyK,
        K::KeyL,
        K::KeyM,
        K::KeyN,
        K::KeyO,
        K::KeyP,
        K::KeyQ,
        K::KeyR,
        K::KeyS,
        K::KeyT,
        K::KeyU,
        K::KeyV,
        K::KeyW,
        K::KeyX,
        K::KeyY,
        K::KeyZ,
    ];
    const DIGITS: [KeyCode; 10] = [
        K::Digit0,
        K::Digit1,
        K::Digit2,
        K::Digit3,
        K::Digit4,
        K::Digit5,
        K::Digit6,
        K::Digit7,
        K::Digit8,
        K::Digit9,
    ];
    const F: [KeyCode; 12] = [
        K::F1,
        K::F2,
        K::F3,
        K::F4,
        K::F5,
        K::F6,
        K::F7,
        K::F8,
        K::F9,
        K::F10,
        K::F11,
        K::F12,
    ];
    Some(match code {
        7..=16 => DIGITS[(code - 7) as usize],
        29..=54 => LETTERS[(code - 29) as usize],
        131..=142 => F[(code - 131) as usize],
        key::DPAD_UP => K::ArrowUp,
        key::DPAD_DOWN => K::ArrowDown,
        key::DPAD_LEFT => K::ArrowLeft,
        key::DPAD_RIGHT => K::ArrowRight,
        key::DPAD_CENTER | 66 => K::Enter,
        57 => K::AltLeft,
        58 => K::AltRight,
        59 => K::ShiftLeft,
        60 => K::ShiftRight,
        61 => K::Tab,
        62 => K::Space,
        67 => K::Backspace,
        68 => K::Backquote,
        73 => K::Backslash,
        92 => K::PageUp,
        93 => K::PageDown,
        111 => K::Escape,
        112 => K::Delete,
        113 => K::ControlLeft,
        114 => K::ControlRight,
        122 => K::Home,
        123 => K::End,
        _ => return None,
    })
}

impl Platform for AndroidPlatform {
    fn poll_events(&self) -> Vec<Event> {
        let text = call("poll", "");
        let mut s = self.state();
        for line in text.lines() {
            match wire::parse(line) {
                Some(l) => s.take(l),
                None if line.is_empty() => {}
                None => log::debug!("activity line not read: {line}"),
            }
        }
        std::mem::take(&mut s.events)
    }

    fn controllers(&self) -> Vec<Controller> {
        self.state()
            .pads
            .iter()
            .map(|(id, p)| Controller {
                id: *id,
                name: p.device.name.clone(),
                glyphs: input::glyphs(&p.device),
                held: p.held(),
                raw: p.raw,
                stick: p.stick,
                guessed: input::numbered(&p.device),
            })
            .collect()
    }

    fn insets(&self) -> Insets {
        self.state().insets
    }

    fn density(&self) -> f32 {
        self.state().density
    }

    fn pick_file(&self, what: Pick) {
        self.state().pick = PickState::Choosing;
        call(
            "pick",
            match what {
                Pick::Disc => "disc",
                Pick::MemoryCard => "card",
                Pick::Expansion => "pack",
            },
        );
    }

    fn pick_state(&self) -> PickState {
        let mut s = self.state();
        let now = s.pick.clone();
        if matches!(
            now,
            PickState::Done(..) | PickState::Failed(_) | PickState::Cancelled
        ) {
            s.pick = PickState::Idle;
        }
        now
    }

    fn cancel_pick(&self) {
        call("cancel", "");
    }

    fn share_text(&self, title: &str, text: &str) {
        call("share", &format!("{title}\n{text}"));
    }

    fn copy_text(&self, text: &str) {
        call("copy", text);
    }

    fn export_file(&self, file: &std::path::Path) {
        if let Ok(abs) = std::path::absolute(file) {
            call("export", &abs.to_string_lossy());
        }
    }

    fn open_url(&self, url: &str) {
        call("url", url);
    }

    fn touch_tick(&self) {
        call("tick", "");
    }

    fn rumble(&self, strong: f32, weak: f32) {
        call("rumble", &format!("{strong} {weak}"));
    }

    fn device_report(&self) -> Vec<String> {
        let mut lines: Vec<String> = call("report", "").lines().map(String::from).collect();
        let s = self.state();
        if s.pads.is_empty() {
            lines.push("Controllers: none in use".into());
        }
        for (id, p) in &s.pads {
            let held: Vec<String> = (0..17)
                .filter(|i| p.held() & (1 << i) != 0)
                .map(|i| input::glyphs(&p.device).standard_label(i).to_string())
                .chain(
                    (0..32)
                        .filter(|i| p.raw & (1 << i) != 0)
                        .map(|i| format!("Raw{i}")),
                )
                .collect();
            lines.push(format!(
                "Controller {id}: {} ({:04x}:{:04x}), {:?} labels",
                p.device.name,
                p.device.vendor,
                p.device.product,
                input::glyphs(&p.device)
            ));
            lines.push(format!(
                "  held: {}  stick: {:+.2} {:+.2}",
                if held.is_empty() {
                    "-".to_string()
                } else {
                    held.join(" ")
                },
                p.stick.0,
                p.stick.1
            ));
        }
        lines
    }

    fn window_ready(&self) -> bool {
        self.app.native_window().is_some()
    }

    fn leave(&self) {
        call("leave", "");
    }

    fn diag(&self) -> bool {
        let mut read = self.diag.lock().unwrap_or_else(|e| e.into_inner());
        match *read {
            Some((at, on)) if at.elapsed() < DIAG_READ_EVERY => on,
            _ => {
                let on = property("debug.legaia.state") == "1";
                *read = Some((std::time::Instant::now(), on));
                on
            }
        }
    }

    fn update_host(&self) -> Option<std::sync::Arc<dyn legaia_updater::Host>> {
        Some(std::sync::Arc::new(UpdateHost))
    }
}

/// The updater's network and installs, through the activity: Android has
/// no `curl`, and an APK installs through the system's package installer
/// (`MainActivity.java`'s `fetch`, `download` and `install`).
struct UpdateHost;

/// An answer of the activity's: `ok` or `err` on the first line, the body or
/// the reason after it.
fn answered(text: String) -> Result<String, String> {
    match text.split_once('\n') {
        Some(("ok", body)) => Ok(body.to_string()),
        Some(("err", why)) => Err(why.to_string()),
        _ if text == "ok" => Ok(String::new()),
        _ if text.is_empty() => Err("the app's activity did not answer".into()),
        _ => Err(text),
    }
}

impl legaia_updater::Host for UpdateHost {
    fn package(&self) -> String {
        call("package", "")
    }

    fn cache_dir(&self) -> std::path::PathBuf {
        std::path::PathBuf::from(call("cache", "")).join("update")
    }

    fn fetch_text(&self, url: &str) -> Result<String, String> {
        answered(call("fetch", url))
    }

    fn download(&self, url: &str, dest: &std::path::Path) -> Result<(), String> {
        answered(call("download", &format!("{url}\n{}", dest.display()))).map(drop)
    }

    fn install_package(
        &self,
        path: &std::path::Path,
    ) -> Result<(), legaia_updater::HostInstallError> {
        use legaia_updater::HostInstallError;
        let text = call("install", &path.to_string_lossy());
        match text.as_str() {
            "cancelled" => Err(HostInstallError::Cancelled),
            _ => answered(text).map(drop).map_err(HostInstallError::Failed),
        }
    }
}

/// A system property, or empty.
fn property(name: &str) -> String {
    unsafe extern "C" {
        fn __system_property_get(
            name: *const std::ffi::c_char,
            value: *mut std::ffi::c_char,
        ) -> i32;
    }
    let Ok(name) = std::ffi::CString::new(name) else {
        return String::new();
    };
    // PROP_VALUE_MAX is 92.
    let mut buf = [0 as std::ffi::c_char; 92];
    // SAFETY: a NUL-terminated name and a buffer of PROP_VALUE_MAX bytes.
    let n = unsafe { __system_property_get(name.as_ptr(), buf.as_mut_ptr()) };
    let bytes: Vec<u8> = buf[..n.clamp(0, 91) as usize]
        .iter()
        .map(|c| c.to_ne_bytes()[0])
        .collect();
    String::from_utf8_lossy(&bytes).into_owned()
}

/// The log: Android's, and the game log the launcher reads after a failure.
mod crate_log {
    use std::ffi::CString;
    use std::io::Write;
    use std::sync::Mutex;

    #[link(name = "log")]
    unsafe extern "C" {
        fn __android_log_write(
            prio: i32,
            tag: *const std::ffi::c_char,
            text: *const std::ffi::c_char,
        ) -> i32;
    }

    static FILE: Mutex<Option<std::fs::File>> = Mutex::new(None);

    struct Logger;

    impl log::Log for Logger {
        fn enabled(&self, m: &log::Metadata) -> bool {
            m.level() <= log::Level::Info || m.target().starts_with("legaia")
        }
        fn log(&self, r: &log::Record) {
            if !self.enabled(r.metadata()) {
                return;
            }
            let prio = match r.level() {
                log::Level::Error => 6,
                log::Level::Warn => 5,
                log::Level::Info => 4,
                _ => 3,
            };
            let text = format!("{}: {}", r.target(), r.args());
            #[cfg(feature = "test-control")]
            legaia_engine_shell::control::note_log(r.level(), &text);
            if let (Ok(tag), Ok(c)) = (
                CString::new("legaia"),
                CString::new(text.replace('\0', " ")),
            ) {
                // SAFETY: two NUL-terminated strings that outlive the call.
                unsafe { __android_log_write(prio, tag.as_ptr(), c.as_ptr()) };
            }
            if let Ok(mut f) = FILE.lock()
                && let Some(f) = f.as_mut()
            {
                let _ = writeln!(f, "[{}] {text}", r.level());
            }
        }
        fn flush(&self) {}
    }

    pub(super) fn install() {
        let _ = log::set_logger(&Logger);
        log::set_max_level(log::LevelFilter::Debug);
        std::panic::set_hook(Box::new(|info| {
            log::error!("panic: {info}");
        }));
    }

    pub(super) fn to_file(path: &std::path::Path) {
        if let Ok(f) = std::fs::File::create(path)
            && let Ok(mut slot) = FILE.lock()
        {
            *slot = Some(f);
        }
    }
}
