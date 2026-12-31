//! What a host that is not a desktop supplies to the shared windows.
//!
//! The launcher and the play window are written against winit, a file
//! dialog, a clipboard and gilrs. A phone or handheld has none of the last
//! three and only half of the first (winit's Android backend reports a
//! joystick's axes as touches and drops which device a key came from), so the
//! Android crate installs a [`Platform`] before it runs them. Every place the
//! windows behave differently asks [`get`]; on a desktop nothing is installed
//! and each of those places keeps its ordinary path.

use anyhow::{Context, Result};
use legaia_engine_touch::{Insets, TouchEvent};
use std::cell::RefCell;
use std::path::PathBuf;
use std::sync::OnceLock;
use winit::application::ApplicationHandler;
use winit::event::{StartCause, WindowEvent};
use winit::event_loop::{ActiveEventLoop, EventLoop};
use winit::window::WindowId;

/// One controller as the platform reports it, its buttons already named by
/// the W3C standard index (`legaia_engine_system::gamepad`).
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Controller {
    /// The platform's id, stable while the controller stays connected.
    pub id: i32,
    pub name: String,
    /// The labels on its buttons.
    pub glyphs: legaia_engine_system::gamepad::GlyphSet,
    /// Buttons held now: standard indices in `held`, and the driver's own
    /// order in `raw` for buttons the standard layout has no place for.
    pub held: u32,
    pub raw: u32,
    /// The left stick, right- and down-positive.
    pub stick: (f32, f32),
    /// Nobody names its buttons: they are numbers, all in `raw`.
    pub guessed: bool,
}

/// What happened since the last [`Platform::poll_events`].
#[derive(Debug, Clone, PartialEq)]
pub enum Event {
    Touch(TouchEvent),
    /// A controller button went down: a standard index, or `raw`.
    PadPress {
        controller: i32,
        index: usize,
        raw: bool,
    },
    /// A controller came: its name, and [`Controller::guessed`].
    Connected(String, bool),
    Disconnected(String),
    /// A key of a real keyboard.
    Key {
        code: winit::keyboard::KeyCode,
        pressed: bool,
    },
    /// The system's Back button or gesture.
    Back,
    /// The app left the screen (`false`) or is in front again.
    Foreground(bool),
    /// Another app took the sound (`false`), or gave it back.
    AudioFocus(bool),
}

/// What [`Platform::pick_file`] asks the player for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pick {
    Disc,
    MemoryCard,
    Expansion,
}

/// How a [`Platform::pick_file`] stands. The file is copied into the app's
/// own storage, since a picked document has no path the engine can open.
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PickState {
    #[default]
    Idle,
    /// The system's picker is up.
    Choosing,
    /// `done` of `total` bytes are in (`total` 0: unknown).
    Copying {
        name: String,
        done: u64,
        total: u64,
    },
    Done(Pick, PathBuf),
    Failed(String),
    Cancelled,
}

/// The services. Every call is made from the event-loop thread.
pub trait Platform: Send + Sync {
    /// Drain what happened since the last call, in order.
    fn poll_events(&self) -> Vec<Event>;
    /// Every connected controller's state now.
    fn controllers(&self) -> Vec<Controller>;
    /// The parts of the window a cut-out or a rounded corner covers.
    fn insets(&self) -> Insets;
    /// Physical pixels per density-independent pixel (1/160 inch).
    fn density(&self) -> f32;
    /// Open the system's file picker.
    fn pick_file(&self, what: Pick);
    /// Where the pick stands; a finished one is reported once.
    fn pick_state(&self) -> PickState;
    /// Give up a running copy.
    fn cancel_pick(&self);
    /// Offer `text` to the system's share sheet.
    fn share_text(&self, title: &str, text: &str);
    fn copy_text(&self, text: &str);
    /// Hand a copy of `file` to the player's choice of folder.
    fn export_file(&self, file: &std::path::Path);
    fn open_url(&self, url: &str);
    /// A short tick under a touched button.
    fn touch_tick(&self);
    /// The controllers' motors, `0..=1`.
    fn rumble(&self, strong: f32, weak: f32);
    /// Lines for the device page: the app, the system, every input device.
    fn device_report(&self) -> Vec<String>;
    /// The window is ready although no `resumed` announced it to the app
    /// about to run ([`run_app`]).
    fn window_ready(&self) -> bool;
    /// Leave the app, as its Home button does.
    fn leave(&self);
    /// Whether the windows log a state line now and then for a test to read
    /// (`debug.legaia.state` on Android).
    fn diag(&self) -> bool {
        false
    }
    /// What fetches and installs the launcher's updates on a platform that
    /// installs the app as one package ([`legaia_updater::Checker::start_on`]);
    /// `None` keeps the update check off.
    fn update_host(&self) -> Option<std::sync::Arc<dyn legaia_updater::Host>> {
        None
    }
}

/// Log `line` as a `state:` line for the emulator tests, at most every
/// half second per `last`.
pub(crate) fn diag_line(last: &mut Option<std::time::Instant>, line: impl FnOnce() -> String) {
    if !get().is_some_and(|p| p.diag()) {
        return;
    }
    if last.is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(500)) {
        return;
    }
    *last = Some(std::time::Instant::now());
    log::info!("state: {}", line());
}

static PLATFORM: OnceLock<Box<dyn Platform>> = OnceLock::new();

/// Install the platform. The first call wins.
pub fn install(p: Box<dyn Platform>) {
    let _ = PLATFORM.set(p);
}

/// The installed platform; `None` on a desktop.
pub fn get() -> Option<&'static dyn Platform> {
    PLATFORM.get().map(|b| &**b)
}

thread_local! {
    static LOOP: RefCell<Option<EventLoop<()>>> = const { RefCell::new(None) };
}

/// Hand over the process's one event loop, for the windows to take in turn.
pub fn provide_event_loop(l: EventLoop<()>) {
    LOOP.with(|s| *s.borrow_mut() = Some(l));
}

static WINDOW_OPENED: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Note that this process is opening a window, so a GPU driver is loaded.
pub(crate) fn note_window_opened() {
    WINDOW_OPENED.store(true, std::sync::atomic::Ordering::Relaxed);
}

/// Whether this process has opened a window ([`crate::window::exit_process`]
/// is then the way out).
pub fn window_opened() -> bool {
    WINDOW_OPENED.load(std::sync::atomic::Ordering::Relaxed)
}

/// The event loop a window runs on: a new one on a desktop, where the game is
/// a process of its own, and otherwise the provided one, which goes back when
/// this is dropped so the next window can have it.
pub(crate) struct LoopLease(Option<EventLoop<()>>);

impl LoopLease {
    pub(crate) fn take() -> Result<Self> {
        note_window_opened();
        let l = if get().is_some() {
            LOOP.with(|s| s.borrow_mut().take())
                .context("the event loop is in use")?
        } else {
            legaia_app_theme::startup_guard::guarded(EventLoop::new).context("create event loop")?
        };
        Ok(Self(Some(l)))
    }
}

impl std::ops::Deref for LoopLease {
    type Target = EventLoop<()>;
    fn deref(&self) -> &EventLoop<()> {
        self.0.as_ref().expect("held until drop")
    }
}

impl std::ops::DerefMut for LoopLease {
    fn deref_mut(&mut self) -> &mut EventLoop<()> {
        self.0.as_mut().expect("held until drop")
    }
}

impl Drop for LoopLease {
    fn drop(&mut self) {
        if get().is_some() {
            LOOP.with(|s| *s.borrow_mut() = self.0.take());
        }
    }
}

/// Run `app` on `l` until it exits. The second window of a process never
/// hears `resumed`: the native window was announced to the first. So where a
/// platform is installed and its window already stands, the new app is told
/// at its first turn.
pub(crate) fn run_app<A: ApplicationHandler>(l: &mut EventLoop<()>, app: &mut A) -> Result<()> {
    use winit::platform::run_on_demand::EventLoopExtRunOnDemand;
    if get().is_none() {
        return l.run_app_on_demand(app).context("event loop");
    }
    l.run_app_on_demand(&mut Reannounced(app))
        .context("event loop")
}

struct Reannounced<'a, A>(&'a mut A);

impl<A: ApplicationHandler> ApplicationHandler for Reannounced<'_, A> {
    fn new_events(&mut self, evl: &ActiveEventLoop, cause: StartCause) {
        self.0.new_events(evl, cause);
        if matches!(cause, StartCause::Init) && get().is_some_and(|p| p.window_ready()) {
            self.0.resumed(evl);
        }
    }
    fn resumed(&mut self, evl: &ActiveEventLoop) {
        legaia_engine_render::note_app_suspended(false);
        self.0.resumed(evl);
    }
    fn suspended(&mut self, evl: &ActiveEventLoop) {
        // An app sent to the background may be ended there: the pipeline
        // builds under way are not a driver crash (`gpu_guard`).
        legaia_engine_render::note_app_suspended(true);
        self.0.suspended(evl);
    }
    fn window_event(&mut self, evl: &ActiveEventLoop, id: WindowId, event: WindowEvent) {
        self.0.window_event(evl, id, event);
    }
    fn about_to_wait(&mut self, evl: &ActiveEventLoop) {
        self.0.about_to_wait(evl);
    }
    fn exiting(&mut self, evl: &ActiveEventLoop) {
        self.0.exiting(evl);
    }
    fn memory_warning(&mut self, evl: &ActiveEventLoop) {
        self.0.memory_warning(evl);
    }
}
