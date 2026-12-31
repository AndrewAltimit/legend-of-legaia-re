//! The open library: its events, its faults and its reopening.

use crate::fault::{self, Fault};
use crate::reopen::{Device, Reclass, Retry};
use crate::watch::{ControllerStatus, Layout, PadState, PadWatch, glyphs_of, shown_name};
use gilrs::{Event, EventType, GamepadId, Gilrs};
use legaia_engine_system::gamepad::{ButtonSpace, GamepadMapping, GlyphSet};
use std::time::{Duration, Instant};

/// What happened since the last poll.
#[derive(Debug, Clone, PartialEq)]
pub enum PadEvent {
    /// A button went down, held by now or not.
    Pressed {
        space: ButtonSpace,
        index: usize,
        glyphs: GlyphSet,
        layout: Layout,
    },
    /// A controller came or left, by the name to show.
    Connected(String, Layout),
    Disconnected(String),
    /// The library failed and is opened again in a moment.
    Failed,
    /// It was opened again and has worked for [`PROVEN`].
    Recovered,
    /// It failed too often and stays closed.
    GaveUp,
}

impl PadEvent {
    /// The line that tells the player, for the events a player has to know.
    pub fn trouble(&self) -> Option<&'static str> {
        match self {
            Self::Failed => Some("Controllers stopped working. Trying again..."),
            Self::Recovered => Some("Controllers work again."),
            Self::GaveUp => Some("Controllers stopped working until a restart."),
            _ => None,
        }
    }
}

enum Library {
    Open(Box<Gilrs>),
    Closed { until: Instant },
    GivenUp,
}

/// How long a controller may take to come back after the library was opened
/// again before it counts as disconnected.
const COMES_BACK: Duration = Duration::from_secs(5);
/// How long a library opened again after a fault runs before the player is
/// told that it works: one that fails each time does so at once.
const PROVEN: Duration = Duration::from_secs(5);
/// The longest [`Reader::wait`] waits in one piece: a library whose thread
/// has died never answers.
const LONGEST_WAIT: Duration = Duration::from_secs(1);

/// The program's reader of every connected controller.
pub struct Reader {
    library: Library,
    watch: PadWatch,
    now: Vec<(GamepadId, PadState)>,
    /// [`fault::thread_panics`] before the library was opened.
    panics: u32,
    retry: Retry,
    reclass: Reclass,
    /// The controllers from before the library was opened again, not seen
    /// since: `(pad, shown name)`.
    away: Vec<(Device, String)>,
    away_until: Option<Instant>,
    /// Those that came back, whose connect event is no news.
    back: Vec<GamepadId>,
    pads_changed: bool,
    /// The player has been told of a fault and not yet of its end.
    after_fault: bool,
    /// When the library opened again after a fault counts as working.
    proven_at: Option<Instant>,
    /// An event [`Self::wait`] took out.
    first: Option<Event>,
    inject: Inject,
}

/// The library just opened, or why not, and [`fault::thread_panics`] from
/// before: its thread is at work, and can fail, ahead of this call's return.
type Opened = (Result<Result<Box<Gilrs>, Box<gilrs::Error>>, Fault>, u32);

fn open(inject: &mut Inject) -> Opened {
    let panics = fault::thread_panics();
    inject.start();
    // Its force feedback off: it writes to idle controllers 20 times a second.
    let library = fault::call(|| {
        gilrs::GilrsBuilder::new()
            .with_force_feedback(false)
            .build()
            .map(Box::new)
            .map_err(Box::new)
    });
    (library, panics)
}

fn device(gp: &gilrs::Gamepad<'_>) -> Device {
    Device {
        name: gp.os_name().to_string(),
        vendor: gp.vendor_id(),
        product: gp.product_id(),
    }
}

impl Reader {
    /// Open the library. `None` (logged) when the system has no controllers
    /// to read this way; a library that fails here is tried again later.
    pub fn open() -> Option<Self> {
        fault::watch();
        let now = Instant::now();
        let mut reader = Self {
            library: Library::GivenUp,
            watch: PadWatch::default(),
            now: Vec::new(),
            panics: fault::thread_panics(),
            retry: Retry::default(),
            reclass: Reclass::default(),
            away: Vec::new(),
            away_until: None,
            back: Vec::new(),
            pads_changed: false,
            after_fault: false,
            proven_at: None,
            first: None,
            inject: Inject::from_env(),
        };
        let (library, panics) = open(&mut reader.inject);
        match library {
            Ok(Ok(g)) => reader.opened(g, panics, now),
            Ok(Err(e)) => {
                log::warn!("gamepad: controller backend unavailable ({e}); keyboard only");
                return None;
            }
            Err(Fault) => {
                reader.close(now);
            }
        }
        Some(reader)
    }

    fn opened(&mut self, g: Box<Gilrs>, panics: u32, now: Instant) {
        self.library = Library::Open(g);
        self.watch = PadWatch::default();
        self.panics = panics;
        self.retry.opened(now);
        self.reclass.reopened();
        self.back.clear();
        self.first = None;
        self.away_until = (!self.away.is_empty()).then(|| now + COMES_BACK);
        self.inject.opened(now);
    }

    /// Remember the controllers there are, to know them when they are back.
    fn remember(&mut self) {
        let Library::Open(g) = &self.library else {
            return;
        };
        for (id, _) in &self.now {
            let gp = g.gamepad(*id);
            self.away.push((device(&gp), shown_name(gp.name())));
        }
    }

    /// After a fault: the library is not used again. The next one comes later
    /// or not at all; `false` for the latter.
    fn close(&mut self, now: Instant) -> bool {
        self.now.clear();
        self.after_fault = true;
        self.proven_at = None;
        self.away_until = None;
        match self.retry.failed(now) {
            Some(until) => {
                log::warn!(
                    "gamepad: opening the controller library again in {} s",
                    until.duration_since(now).as_secs()
                );
                self.library = Library::Closed { until };
                true
            }
            None => {
                log::error!("gamepad: the controller library failed too often; it stays closed");
                self.library = Library::GivenUp;
                self.away.clear();
                false
            }
        }
    }

    fn fail(&mut self, thread_died: bool, now: Instant, out: &mut Vec<PadEvent>) {
        self.remember();
        if let Library::Open(g) = std::mem::replace(&mut self.library, Library::GivenUp) {
            if thread_died {
                // Never dropped: on Windows its thread is what takes back the
                // system's hot-plug callbacks, and one that finds nobody to
                // send to panics where a panic ends the process.
                std::mem::forget(g);
            } else {
                let _ = fault::call(move || drop(g));
            }
        }
        out.push(if self.close(now) {
            PadEvent::Failed
        } else {
            PadEvent::GaveUp
        });
    }

    fn try_open(&mut self, now: Instant, out: &mut Vec<PadEvent>) {
        let (library, panics) = open(&mut self.inject);
        match library {
            Ok(Ok(g)) => {
                self.opened(g, panics, now);
                log::info!("gamepad: the controller library is open again");
                self.proven_at = self.after_fault.then(|| now + PROVEN);
            }
            other => {
                if let Ok(Err(e)) = other {
                    log::warn!("gamepad: controller backend unavailable ({e})");
                }
                if !self.close(now) {
                    out.push(PadEvent::GaveUp);
                }
            }
        }
    }

    /// A controller of the library just opened: whether it was there before.
    fn came_back(&mut self, pad: &Device) -> bool {
        let at = self.away.iter().position(|(d, _)| d == pad);
        at.is_some_and(|i| {
            self.away.remove(i);
            true
        })
    }

    /// Take in what happened, and read what every controller holds.
    pub fn poll(&mut self) -> Vec<PadEvent> {
        self.poll_at(Instant::now())
    }

    fn poll_at(&mut self, now: Instant) -> Vec<PadEvent> {
        let mut out = Vec::new();
        if let Library::Closed { until } = self.library
            && now >= until
        {
            self.try_open(now, &mut out);
        }
        self.inject.thread(now);
        if matches!(self.library, Library::Open(_)) {
            if fault::thread_panics() != self.panics {
                self.fail(true, now, &mut out);
            } else if self.read(now, &mut out).is_err() {
                self.fail(false, now, &mut out);
            }
        }
        // A fault just above took it away.
        if self.proven_at.is_some_and(|at| now >= at) {
            self.proven_at = None;
            self.after_fault = false;
            out.push(PadEvent::Recovered);
        }
        if self.away_until.is_some_and(|at| now >= at) {
            self.away_until = None;
            for (pad, name) in std::mem::take(&mut self.away) {
                log::info!("gamepad: \"{}\" did not come back", pad.name);
                self.reclass.left(&pad);
                out.push(PadEvent::Disconnected(name));
            }
        }
        let held = self.now.iter().any(|(_, s)| !s.held().is_empty());
        if matches!(self.library, Library::Open(_)) && self.reclass.due(now, held) {
            log::info!("gamepad: opening the controller library again to class a controller anew");
            self.remember();
            self.now.clear();
            if let Library::Open(g) = std::mem::replace(&mut self.library, Library::GivenUp) {
                let _ = fault::call(move || drop(g));
            }
            self.try_open(now, &mut out);
        }
        out
    }

    /// One poll of the open library.
    fn read(&mut self, now: Instant, out: &mut Vec<PadEvent>) -> Result<(), Fault> {
        self.known_pads(now)?;
        loop {
            let ev = match self.first.take() {
                Some(ev) => Some(ev),
                None => {
                    let fail = self.inject.call(now);
                    let Library::Open(g) = &mut self.library else {
                        return Ok(());
                    };
                    fault::call(|| {
                        assert!(!fail, "a fault asked for by {FAULT_ENV}");
                        g.next_event()
                    })?
                }
            };
            let Some(ev) = ev else { break };
            // The library passes on an event of a controller it has not
            // listed, and every look at that one panics.
            if let Library::Open(g) = &self.library {
                fault::call(|| {
                    g.gamepad(ev.id);
                })?;
            }
            self.event(ev, now, out);
        }
        self.watch.tell_silence();
        let ids = self.known_pads(now)?;
        let Library::Open(g) = &self.library else {
            return Ok(());
        };
        self.now.clear();
        for id in ids {
            let gp = g.gamepad(id);
            let state = self.watch.read(id, &gp);
            if let Some(index) = self.watch.quiet_press(id, &state) {
                out.push(PadEvent::Pressed {
                    space: ButtonSpace::Standard,
                    index,
                    glyphs: state.glyphs,
                    layout: self.watch.layout(id),
                });
            }
            self.now.push((id, state));
        }
        Ok(())
    }

    /// The connected controllers, after taking in those that are there
    /// without having said so.
    fn known_pads(&mut self, now: Instant) -> Result<Vec<GamepadId>, Fault> {
        let Library::Open(g) = &self.library else {
            return Ok(Vec::new());
        };
        let ids: Vec<GamepadId> = fault::call(|| g.gamepads().map(|(id, _)| id).collect())?;
        for id in &ids {
            if !self.watch.knows(*id) {
                self.arrived(*id, now);
            }
        }
        Ok(ids)
    }

    /// Work out what a controller is. `true` when it was there before the
    /// library was opened again.
    fn arrived(&mut self, id: GamepadId, now: Instant) -> bool {
        let Library::Open(g) = &self.library else {
            return false;
        };
        let gp = g.gamepad(id);
        self.watch.connected(id, &gp);
        self.pads_changed = true;
        let pad = device(&gp);
        let misread = PadWatch::misread(&gp) || self.inject.misread();
        let back = self.came_back(&pad);
        if misread {
            self.reclass.misread(pad, now);
        }
        if back {
            self.back.push(id);
        }
        back
    }

    fn event(&mut self, ev: Event, now: Instant, out: &mut Vec<PadEvent>) {
        self.watch.note(ev.id, &ev.event);
        match ev.event {
            EventType::ButtonPressed(button, code) => {
                let Some((space, index)) = self.watch.press(ev.id, button, code) else {
                    return;
                };
                let Library::Open(g) = &self.library else {
                    return;
                };
                out.push(PadEvent::Pressed {
                    space,
                    index,
                    glyphs: glyphs_of(&g.gamepad(ev.id)),
                    layout: self.watch.layout(ev.id),
                });
            }
            EventType::Connected => {
                // The system can announce a controller that was in its list
                // when the library was opened.
                let known = self.back.contains(&ev.id);
                if self.arrived(ev.id, now) || known {
                    return;
                }
                if let Some(name) = self.name(ev.id) {
                    out.push(PadEvent::Connected(name, self.watch.layout(ev.id)));
                }
            }
            EventType::Disconnected => {
                self.watch.disconnected(ev.id);
                self.back.retain(|id| *id != ev.id);
                self.pads_changed = true;
                if let Library::Open(g) = &self.library {
                    self.reclass.left(&device(&g.gamepad(ev.id)));
                }
                if let Some(name) = self.name(ev.id) {
                    out.push(PadEvent::Disconnected(name));
                }
            }
            _ => {}
        }
    }

    fn name(&self, id: GamepadId) -> Option<String> {
        match &self.library {
            Library::Open(g) => Some(shown_name(g.gamepad(id).name())),
            _ => None,
        }
    }

    /// Sleep until a controller sends something or `timeout` is over (a
    /// second at the longest), then [`Self::poll`].
    pub fn wait(&mut self, timeout: Option<Duration>) -> Vec<PadEvent> {
        let timeout = timeout.map_or(LONGEST_WAIT, |t| t.min(LONGEST_WAIT));
        match &mut self.library {
            Library::Open(g) => {
                if let Ok(ev) = fault::call(|| g.next_event_blocking(Some(timeout))) {
                    self.first = ev;
                } else {
                    let mut out = Vec::new();
                    self.fail(false, Instant::now(), &mut out);
                    return out;
                }
            }
            _ => std::thread::sleep(timeout),
        }
        self.poll()
    }

    /// What each connected controller held at the last poll.
    pub fn pads(&self) -> impl Iterator<Item = &PadState> {
        self.now.iter().map(|(_, state)| state)
    }

    /// The buttons every controller held at the last poll, through `mapping`
    /// and without the sticks.
    pub fn held_word(&self, mapping: &GamepadMapping) -> u16 {
        (self.pads())
            .flat_map(PadState::held)
            .filter_map(|(space, i)| mapping.button_for(space, i))
            .fold(0, |word, b| word | b.mask())
    }

    /// The connected controllers, for a page that lists them.
    pub fn statuses(&self, dead_zone: f32) -> Vec<ControllerStatus> {
        let Library::Open(g) = &self.library else {
            return Vec::new();
        };
        (self.now.iter())
            .map(|(id, now)| self.watch.status(*id, &g.gamepad(*id), now, dead_zone))
            .collect()
    }

    /// The connected controllers that can rumble.
    pub fn rumble_pads(&self) -> Vec<Device> {
        let Library::Open(g) = &self.library else {
            return Vec::new();
        };
        (self.now.iter())
            .map(|(id, _)| g.gamepad(*id))
            .filter(gilrs::Gamepad::is_ff_supported)
            .map(|gp| device(&gp))
            .collect()
    }

    /// Whether the connected controllers changed since the last call.
    pub fn take_pads_changed(&mut self) -> bool {
        std::mem::take(&mut self.pads_changed)
    }
}

/// Test switch: make the library fail as it is opened (`start`) or a few
/// seconds after (`thread`, `call`), or a controller look misread (`class`),
/// and `:N` for how many times (once without it).
const FAULT_ENV: &str = "LEGAIA_DIAG_PAD_FAULT";
const FAULT_AFTER: Duration = Duration::from_secs(8);

/// Panic on a thread named as the library names its own.
fn fail_on_library_thread() {
    let _ = std::thread::Builder::new()
        .name(fault::LIBRARY_THREAD.into())
        .spawn(|| panic!("a fault asked for by {FAULT_ENV}"))
        .map(std::thread::JoinHandle::join);
}

#[derive(Default)]
struct Inject {
    kind: String,
    left: u32,
    at: Option<Instant>,
}

impl Inject {
    fn from_env() -> Self {
        let Ok(text) = std::env::var(FAULT_ENV) else {
            return Self::default();
        };
        let (kind, times) = text.split_once(':').unwrap_or((&text, "1"));
        Self {
            kind: kind.into(),
            left: times.parse().unwrap_or(1),
            at: None,
        }
    }

    fn opened(&mut self, now: Instant) {
        self.at = Some(now + FAULT_AFTER);
    }

    fn fires(&mut self, kind: &str, now: Instant) -> bool {
        let fires = self.left > 0 && self.kind == kind && self.at.is_some_and(|at| now >= at);
        if fires {
            self.left -= 1;
            self.at = None;
        }
        fires
    }

    /// Whether the next call into the library fails.
    fn call(&mut self, now: Instant) -> bool {
        self.fires("call", now)
    }

    fn thread(&mut self, now: Instant) {
        if self.fires("thread", now) {
            fail_on_library_thread();
        }
    }

    /// The library's thread fails before the call that starts it returns.
    fn start(&mut self) {
        if self.kind == "start" && self.left > 0 {
            self.left -= 1;
            fail_on_library_thread();
        }
    }

    fn misread(&mut self) -> bool {
        let misread = self.kind == "class" && self.left > 0;
        self.left -= u32::from(misread);
        misread
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The library's thread runs before the call that starts it returns, and
    /// on Windows asks the system about each controller at once.
    #[test]
    fn a_thread_that_dies_while_the_library_opens_is_noticed() {
        let _alone = fault::PANICS_IN_TESTS.lock();
        // No controllers to read this way here (no udev): nothing to test.
        let Some(mut reader) = Reader::open() else {
            return;
        };
        reader.inject = Inject {
            kind: "start".into(),
            left: 2,
            at: None,
        };
        let mut out = Vec::new();
        reader.try_open(Instant::now(), &mut out);
        assert_eq!(out, []);
        assert_eq!(reader.poll(), [PadEvent::Failed]);
        let Library::Closed { until } = reader.library else {
            panic!("not to be opened again");
        };
        // It fails again at once: nobody is told that it works.
        reader.try_open(until, &mut out);
        assert_eq!(out, []);
        assert_eq!(reader.poll_at(until), [PadEvent::Failed]);
        let Library::Closed { until } = reader.library else {
            panic!("not to be opened again");
        };
        assert!(!reader.poll_at(until).contains(&PadEvent::Recovered));
        assert!(matches!(reader.library, Library::Open(_)));
        let early = until + PROVEN - Duration::from_millis(1);
        assert!(!reader.poll_at(early).contains(&PadEvent::Recovered));
        let told = |events: &[PadEvent]| events.contains(&PadEvent::Recovered);
        assert!(told(&reader.poll_at(until + PROVEN)));
        assert!(!told(&reader.poll_at(until + PROVEN * 2)));
    }
}
