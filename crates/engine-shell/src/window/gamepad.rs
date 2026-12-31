//! Controller input for the play window (and the launcher's screen, which
//! moves its focus with the same folded word).
//!
//! gilrs reports every connected gamepad; this module renames its buttons to
//! the W3C standard-mapping indices and folds them through the player's
//! controller table ([`legaia_engine_system::gamepad::GamepadMapping`], the
//! `[gamepad]` half of `legaia-input.toml`, [`GamepadHost::set_mapping`]) at
//! the player's stick dead zone ([`GamepadHost::set_dead_zone`]) - the fold
//! the browser pages run the Gamepad API through. Every connected controller
//! drives the one player: their words are ORed, so a second pad picked up
//! mid-game works at once, and a pad that leaves takes only its own buttons
//! with it. Each poll also reports which controllers came and went (the
//! window's notice line names them) and the first standard index pressed,
//! as a Key Config capture name. The window keeps the folded word beside its keyboard
//! word and ORs the two into each tick's pad (`run_sim_ticks`), so a
//! controller reaches every arm a bound key reaches - the boot title, the
//! pause menu, a shop, the field, a battle, a minigame - with no arm of its
//! own.
//!
//! Polled once per display frame, ahead of the frame's ticks, as the pages
//! poll `navigator.getGamepads()` once per animation frame. A press that
//! starts and ends between two polls still reaches a tick through the
//! window's tap latch (`PadTapLatch`, the keyboard's sub-frame rule).
//!
//! Scripted and headless runs open no controller: the pad word there belongs
//! to the script.

pub use super::pad_watch::ControllerStatus;
#[cfg(gilrs)]
use super::pad_watch::Layout;
use legaia_engine_system::gamepad::{
    ButtonSpace, GamepadEdges, GamepadMapping, GlyphSet, STICK_DEAD_ZONE, StandardGamepad,
    capture_name, parse_capture_name,
};

/// The W3C standard-mapping index of a gilrs button, or `None` for one the
/// standard layout has no slot for (`Mode`, `C`, `Z`, `Unknown`).
#[cfg(gilrs)]
pub(crate) fn standard_index(button: gilrs::Button) -> Option<usize> {
    use gilrs::Button::*;
    Some(match button {
        South => 0,
        East => 1,
        West => 2,
        North => 3,
        LeftTrigger => 4,
        RightTrigger => 5,
        LeftTrigger2 => 6,
        RightTrigger2 => 7,
        Select => 8,
        Start => 9,
        LeftThumb => 10,
        RightThumb => 11,
        DPadUp => 12,
        DPadDown => 13,
        DPadLeft => 14,
        DPadRight => 15,
        _ => return None,
    })
}

/// Every gilrs button with a standard-mapping slot, for the per-poll fold.
#[cfg(gilrs)]
pub(super) const MAPPED_BUTTONS: [gilrs::Button; 16] = {
    use gilrs::Button::*;
    [
        South,
        East,
        West,
        North,
        LeftTrigger,
        RightTrigger,
        LeftTrigger2,
        RightTrigger2,
        Select,
        Start,
        LeftThumb,
        RightThumb,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
    ]
};

/// One poll's result: the edges against the last poll, plus every button
/// pressed since it (including one already released again).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GamepadPoll {
    pub edges: GamepadEdges,
    pub taps: u16,
    /// The first physical button pressed since the last poll, as a Key
    /// Config capture name (`"Pad3"`), and the maker's labels of the pad it
    /// was on.
    pub capture: Option<(&'static str, GlyphSet)>,
    /// How [`Self::capture`]'s controller is labelled: by number when its
    /// buttons are guessed, though its hat presses are standard ones.
    pub labels: ButtonSpace,
    /// Controllers that appeared / left since the last poll, by name.
    pub connected: Vec<String>,
    pub disconnected: Vec<String>,
    /// An on-screen button was pressed since the last poll.
    pub touched: bool,
}

/// What one backend poll read, before the edge tracker.
#[derive(Default)]
struct RawPoll {
    word: u16,
    /// Standard indices held now, on any controller.
    phys: u32,
    taps: u16,
    capture: Option<(&'static str, GlyphSet)>,
    /// The captured controller's buttons are guessed.
    guessed: bool,
    connected: Vec<String>,
    disconnected: Vec<String>,
    touched: bool,
}

/// What [`crate::touch_host::TouchHost`] read since the last poll, for a
/// host with a [`crate::platform::Platform`].
#[derive(Debug, Default)]
pub(crate) struct PlatformInput {
    /// The PSX buttons the on-screen controls hold, and those pressed since
    /// the last poll: PSX buttons by name, so no table maps them.
    pub(crate) touch_held: u16,
    pub(crate) touch_taps: u16,
    /// Controller presses since the last poll.
    pub(crate) presses: Vec<(ButtonSpace, usize, GlyphSet)>,
    pub(crate) connected: Vec<String>,
    pub(crate) disconnected: Vec<String>,
}

/// A controller's name as the notices and the Controls page show it: without
/// the maker's company name, and short enough for a line.
#[cfg_attr(not(gilrs), allow(dead_code))]
pub(super) fn shown_name(name: &str) -> String {
    const MAKERS: [&str; 3] = [
        "Sony Interactive Entertainment ",
        "Sony Computer Entertainment ",
        "Microsoft Corporation ",
    ];
    const LONGEST: usize = 30;
    let short = (MAKERS.iter())
        .find_map(|m| name.strip_prefix(m))
        .unwrap_or(name)
        .trim();
    if short.chars().count() <= LONGEST {
        return short.to_string();
    }
    let cut: String = short.chars().take(LONGEST - 3).collect();
    format!("{}...", cut.trim_end())
}

/// The maker's labels of a controller.
#[cfg(gilrs)]
pub(super) fn glyphs_of(pad: &gilrs::Gamepad<'_>) -> GlyphSet {
    legaia_engine_system::pad_identity::identify(pad.vendor_id(), pad.product_id(), pad.name())
}

/// Where a [`GamepadHost`] reads its controllers from.
enum Source {
    /// The platform backend.
    #[cfg(gilrs)]
    Gilrs(Box<gilrs::Gilrs>),
    /// A folded word the caller sets (the headless window's controller,
    /// `HeadlessPlayWindow::set_controller`): the poll, the edges and the
    /// tick composition all run as for a real controller.
    Scripted(u16),
    /// Physical buttons the caller holds, as a bit per standard index, and a
    /// left stick: folded through the live table like a real controller's,
    /// so a rebind and the dead zone reach it.
    ScriptedButtons {
        held: u32,
        stick: (f32, f32),
        prev: u32,
        /// Buttons that reported a press since the last poll, held by its
        /// end or not (a backend's `ButtonPressed` events).
        pressed: u32,
    },
    /// The installed platform's controllers, and the on-screen controls.
    Platform(Box<PlatformInput>),
}

/// The window's controller reader.
pub struct GamepadHost {
    source: Source,
    tracker: StandardGamepad,
    /// The table the poll folds through, and the stick's dead zone.
    mapping: GamepadMapping,
    dead_zone: f32,
    /// Standard indices held at the last poll, and those a rebind swallowed
    /// until they are let go ([`Self::swallow_held`]).
    phys_held: u32,
    swallow: u32,
    /// The two force-feedback effects (`[strong, weak]`) playing at full
    /// magnitude on every rumble-capable controller, their gains the motors'
    /// levels (`Self::set_rumble`). Built on the first rumble.
    #[cfg(gilrs)]
    rumble: Option<[gilrs::ff::Effect; 2]>,
    /// What each controller is and how its buttons are read.
    #[cfg(gilrs)]
    watch: super::pad_watch::PadWatch,
    /// The levels last handed to the effects.
    rumble_last: legaia_engine_system::rumble::RumbleFrame,
}

impl GamepadHost {
    /// Open the platform's controller backend. `None` (logged) when this
    /// build has no gamepad support or the backend cannot start; the window
    /// then runs keyboard-only, as it always could.
    pub fn open() -> Option<Self> {
        if crate::platform::get().is_some() {
            return Some(Self {
                source: Source::Platform(Box::default()),
                ..Self::scripted()
            });
        }
        #[cfg(gilrs)]
        {
            match gilrs::Gilrs::new() {
                Ok(gilrs) => Some(Self {
                    source: Source::Gilrs(Box::new(gilrs)),
                    tracker: StandardGamepad::default(),
                    mapping: GamepadMapping::default(),
                    dead_zone: STICK_DEAD_ZONE,
                    phys_held: 0,
                    swallow: 0,
                    rumble: None,
                    watch: Default::default(),
                    rumble_last: Default::default(),
                }),
                Err(e) => {
                    log::warn!("gamepad: controller backend unavailable ({e}); keyboard only");
                    None
                }
            }
        }
        #[cfg(not(gilrs))]
        {
            log::debug!("gamepad: built without the `gamepad` feature; keyboard only");
            None
        }
    }

    /// A controller whose folded word the caller sets ([`Self::set_scripted`]).
    pub(crate) fn scripted() -> Self {
        Self {
            source: Source::Scripted(0),
            tracker: StandardGamepad::default(),
            mapping: GamepadMapping::default(),
            dead_zone: STICK_DEAD_ZONE,
            phys_held: 0,
            swallow: 0,
            #[cfg(gilrs)]
            rumble: None,
            #[cfg(gilrs)]
            watch: Default::default(),
            rumble_last: Default::default(),
        }
    }

    /// Hold `word` on a [`Self::scripted`] controller from the next poll.
    // Without the `gamepad` feature `Scripted` is the only variant.
    #[allow(irrefutable_let_patterns)]
    pub(crate) fn set_scripted(&mut self, word: u16) {
        if let Source::Scripted(w) = &mut self.source {
            *w = word;
        }
    }

    /// Report a press of the scripted `buttons` to the next poll, on top of
    /// what [`Self::set_scripted_buttons`] holds.
    pub(crate) fn press_scripted_buttons(&mut self, buttons: u32) {
        if let Source::ScriptedButtons { pressed, .. } = &mut self.source {
            *pressed |= buttons;
        }
    }

    /// Hold `held` (a bit per W3C standard index) and `stick` on a
    /// [`Self::scripted`] controller from the next poll, as physical
    /// buttons: the poll folds them through the live table.
    pub(crate) fn set_scripted_buttons(&mut self, held: u32, stick: (f32, f32)) {
        match &mut self.source {
            Source::ScriptedButtons {
                held: h, stick: s, ..
            } => {
                *h = held;
                *s = stick;
            }
            other => {
                *other = Source::ScriptedButtons {
                    held,
                    stick,
                    prev: 0,
                    pressed: 0,
                }
            }
        }
    }

    /// Where the touch host leaves what it read; `None` for a controller
    /// that is not the platform's.
    pub(crate) fn platform_input(&mut self) -> Option<&mut PlatformInput> {
        match &mut self.source {
            Source::Platform(p) => Some(p),
            _ => None,
        }
    }

    /// The controllers connected now, by name: what the launcher's Controls
    /// page names, as the play page's *Controller:* line does. Empty for a
    /// scripted controller; a platform's controllers are followed from their
    /// connect and disconnect events instead.
    pub fn connected_names(&self) -> Vec<String> {
        #[cfg(gilrs)]
        if let Source::Gilrs(g) = &self.source {
            return g
                .gamepads()
                .filter(|(_, gp)| gp.is_connected())
                .map(|(_, gp)| shown_name(gp.name()))
                .collect();
        }
        Vec::new()
    }

    /// The controllers connected now, whether their buttons are known, and
    /// what each holds: the launcher's Controls page. Empty for a scripted
    /// controller.
    pub fn controllers(&self) -> Vec<ControllerStatus> {
        match &self.source {
            #[cfg(gilrs)]
            Source::Gilrs(g) => self.watch.statuses(g, self.dead_zone),
            Source::Platform(_) => crate::platform::get()
                .map_or_else(Vec::new, |p| p.controllers())
                .into_iter()
                .map(ControllerStatus::from)
                .collect(),
            _ => Vec::new(),
        }
    }

    /// The window got or lost the keyboard focus. Windows gives controller
    /// input to the window in front alone, so the log says which it was.
    pub fn note_focus(&mut self, focused: bool) {
        log::info!(
            "gamepad: window {} the focus",
            if focused { "has" } else { "lost" }
        );
    }

    /// Fold through `mapping` from the next poll (the window's live table,
    /// re-sent after a Key Config bind).
    pub fn set_mapping(&mut self, mapping: &GamepadMapping) {
        if self.mapping != *mapping {
            self.mapping = mapping.clone();
        }
    }

    /// The left stick holds a d-pad direction past `fraction` of full
    /// deflection (`OptionsState::stick_dead_zone_fraction`).
    pub fn set_dead_zone(&mut self, fraction: f32) {
        self.dead_zone = fraction;
    }

    /// A Key Config bind just landed: every controller button held now is
    /// left out of the fold until it is let go. The button that made the bind
    /// is still down, and through the new table it is a different PSX
    /// button - without this its first poll reads as a fresh press of that
    /// button (a bind onto Cross re-opened the row's wait at once).
    pub fn swallow_held(&mut self) {
        self.swallow = self.phys_held;
    }

    /// Drain the backend's events and fold every connected controller's
    /// state through the live table.
    pub fn poll(&mut self) -> GamepadPoll {
        let swallow = self.swallow;
        let raw = match &mut self.source {
            #[cfg(gilrs)]
            Source::Gilrs(gilrs) => poll_gilrs(
                gilrs,
                &mut self.watch,
                &self.mapping,
                self.dead_zone,
                swallow,
            ),
            Source::Scripted(word) => RawPoll {
                word: *word,
                ..Default::default()
            },
            Source::ScriptedButtons {
                held,
                stick,
                prev,
                pressed,
            } => {
                let folded = *held & !swallow;
                let buttons = (0..32usize)
                    .filter(|i| folded & (1 << i) != 0)
                    .map(|i| (i, 1.0));
                let word = self.mapping.fold(buttons, [*stick], self.dead_zone);
                let new = *held & !*prev;
                *prev = *held;
                let pressed = std::mem::take(pressed) & !swallow;
                let taps = (0..32usize)
                    .filter(|i| pressed & (1 << i) != 0)
                    .filter_map(|i| self.mapping.button_for(ButtonSpace::Standard, i))
                    .fold(0, |w, b| w | b.mask());
                let capture = (new != 0)
                    .then(|| capture_name(ButtonSpace::Standard, new.trailing_zeros() as usize))
                    .flatten()
                    .map(|n| (n, GlyphSet::default()));
                RawPoll {
                    word,
                    phys: *held,
                    taps,
                    capture,
                    ..Default::default()
                }
            }
            Source::Platform(input) => {
                let controllers = crate::platform::get().map_or_else(Vec::new, |p| p.controllers());
                poll_platform(
                    std::mem::take(input.as_mut()),
                    input,
                    &controllers,
                    &self.mapping,
                    self.dead_zone,
                    swallow,
                )
            }
        };
        // The effects are built for the controllers connected at the time:
        // one that comes later gets its own at the next rumble.
        #[cfg(gilrs)]
        if !raw.connected.is_empty() || !raw.disconnected.is_empty() {
            self.rumble = None;
            self.rumble_last = Default::default();
        }
        self.phys_held = raw.phys;
        self.swallow &= raw.phys;
        let space = raw.capture.and_then(|(name, _)| parse_capture_name(name));
        GamepadPoll {
            labels: match space {
                _ if raw.guessed => ButtonSpace::Raw,
                Some((space, _)) => space,
                None => ButtonSpace::default(),
            },
            edges: self.tracker.update(raw.word),
            taps: raw.taps,
            capture: raw.capture,
            connected: raw.connected,
            disconnected: raw.disconnected,
            touched: raw.touched,
        }
    }

    /// Drive the controllers' motors at `frame`'s levels (the session's
    /// `BootSession::rumble_frame`, once per redraw after its ticks). A
    /// scripted controller has no motors; it only records the levels.
    pub(crate) fn set_rumble(&mut self, frame: legaia_engine_system::rumble::RumbleFrame) {
        let close = |a: f32, b: f32| (a - b).abs() < 1.0 / 64.0;
        if close(frame.strong, self.rumble_last.strong) && close(frame.weak, self.rumble_last.weak)
        {
            return;
        }
        self.rumble_last = frame;
        if matches!(self.source, Source::Platform(_))
            && let Some(p) = crate::platform::get()
        {
            p.rumble(frame.strong, frame.weak);
        }
        #[cfg(gilrs)]
        if let Source::Gilrs(gilrs) = &mut self.source {
            if self.rumble.is_none() && frame.is_active() {
                self.rumble = rumble_effects(gilrs);
            }
            if let Some([strong, weak]) = &self.rumble {
                let _ = strong.set_gain(frame.strong);
                let _ = weak.set_gain(frame.weak);
            }
        }
    }

    /// The levels [`Self::set_rumble`] last applied.
    #[cfg(test)]
    pub(crate) fn rumble_levels(&self) -> legaia_engine_system::rumble::RumbleFrame {
        self.rumble_last
    }

    /// Focus loss: forget the held word, so a button still held re-enters
    /// as a fresh press (the pages' `legaiaResetGamepad`).
    pub fn reset(&mut self) {
        self.tracker.reset();
    }
}

/// The standard-space bits of [`GamepadHost::swallow_held`]'s word a raw
/// button shares: raw indices start above them.
const RAW_PHYS_SHIFT: usize = legaia_engine_system::gamepad::STANDARD_BUTTON_COUNT;

/// The bit of [`GamepadHost::swallow_held`]'s word a button takes.
fn phys_slot(space: ButtonSpace, i: usize) -> usize {
    match space {
        ButtonSpace::Standard => i,
        // The last raw buttons share a bit; a swallow only outlasts a bind.
        ButtonSpace::Raw => (RAW_PHYS_SHIFT + i).min(31),
    }
}

/// One poll of the platform's controllers and the on-screen controls. `next`
/// keeps what outlives the poll: the on-screen buttons still held.
fn poll_platform(
    input: PlatformInput,
    next: &mut PlatformInput,
    controllers: &[crate::platform::Controller],
    mapping: &GamepadMapping,
    dead_zone: f32,
    swallow: u32,
) -> RawPoll {
    next.touch_held = input.touch_held;
    let mut out = RawPoll {
        word: input.touch_held,
        taps: input.touch_taps,
        touched: input.touch_taps != 0,
        connected: input.connected,
        disconnected: input.disconnected,
        ..Default::default()
    };
    for (space, index, glyphs) in input.presses {
        if swallow & (1 << phys_slot(space, index)) == 0
            && let Some(b) = mapping.button_for(space, index)
        {
            out.taps |= b.mask();
        }
        if out.capture.is_none() {
            out.capture = capture_name(space, index).map(|n| (n, glyphs));
        }
    }
    let mut standard = Vec::new();
    for c in controllers {
        for (space, held) in [(ButtonSpace::Standard, c.held), (ButtonSpace::Raw, c.raw)] {
            for i in (0..32).filter(|i| held & (1 << i) != 0) {
                let bit = 1 << phys_slot(space, i);
                out.phys |= bit;
                if swallow & bit != 0 {
                    continue;
                }
                match space {
                    ButtonSpace::Standard => standard.push((i, 1.0)),
                    ButtonSpace::Raw => {
                        out.word |= mapping.button_for(space, i).map_or(0, |b| b.mask());
                    }
                }
            }
        }
    }
    out.word |= mapping.fold(standard, controllers.iter().map(|c| c.stick), dead_zone);
    out
}

/// The `[strong, weak]` pair of endless full-magnitude effects on every
/// connected controller that supports force feedback, playing at gain `0`
/// until [`GamepadHost::set_rumble`] raises them. `None` when no controller
/// can rumble (logged once by gilrs' own refusal).
#[cfg(gilrs)]
fn rumble_effects(gilrs: &mut gilrs::Gilrs) -> Option<[gilrs::ff::Effect; 2]> {
    use gilrs::ff::{BaseEffect, BaseEffectType, EffectBuilder, Replay, Ticks};
    let ids: Vec<gilrs::GamepadId> = gilrs
        .gamepads()
        .filter(|(_, gp)| gp.is_connected() && gp.is_ff_supported())
        .map(|(id, _)| id)
        .collect();
    if ids.is_empty() {
        return None;
    }
    let mut build = |kind| {
        let effect = EffectBuilder::new()
            .add_effect(BaseEffect {
                kind,
                scheduling: Replay {
                    play_for: Ticks::from_ms(1000),
                    ..Default::default()
                },
                ..Default::default()
            })
            .gamepads(&ids)
            .finish(gilrs)
            .map_err(|e| log::warn!("gamepad: rumble unavailable ({e})"))
            .ok()?;
        let _ = effect.set_gain(0.0);
        effect.play().ok()?;
        Some(effect)
    };
    let strong = build(BaseEffectType::Strong {
        magnitude: u16::MAX,
    })?;
    let weak = build(BaseEffectType::Weak {
        magnitude: u16::MAX,
    })?;
    Some([strong, weak])
}

/// One gilrs poll: the word every connected controller holds through
/// `mapping`, every button pressed since the last poll (a tap shorter than a
/// frame), the first such press as a capture name, and the controllers that
/// came and went.
#[cfg(gilrs)]
fn poll_gilrs(
    gilrs: &mut gilrs::Gilrs,
    watch: &mut super::pad_watch::PadWatch,
    mapping: &GamepadMapping,
    dead_zone: f32,
    swallow: u32,
) -> RawPoll {
    let mut out = RawPoll::default();
    watch.sync(gilrs);
    while let Some(ev) = gilrs.next_event() {
        watch.note(ev.id, &ev.event);
        match ev.event {
            gilrs::EventType::ButtonPressed(b, code) => {
                let Some((space, index)) = watch.press(ev.id, b, code) else {
                    continue;
                };
                if swallow & (1 << phys_slot(space, index)) == 0
                    && let Some(btn) = mapping.button_for(space, index)
                {
                    out.taps |= btn.mask();
                }
                if out.capture.is_none() {
                    let glyphs = glyphs_of(&gilrs.gamepad(ev.id));
                    out.capture = capture_name(space, index).map(|n| (n, glyphs));
                    out.guessed = watch.layout(ev.id) == Layout::Guessed;
                }
            }
            gilrs::EventType::Connected => {
                let pad = gilrs.gamepad(ev.id);
                let mut name = shown_name(pad.name());
                if watch.connected(ev.id, &pad) == Layout::Guessed {
                    name.push_str(" (buttons guessed)");
                }
                out.connected.push(name);
            }
            gilrs::EventType::Disconnected => {
                watch.disconnected(ev.id);
                out.disconnected
                    .push(shown_name(gilrs.gamepad(ev.id).name()));
            }
            _ => {}
        }
    }
    watch.tell_silence();
    let mut buttons = Vec::with_capacity(16);
    let mut sticks = Vec::new();
    for (id, gp) in gilrs.gamepads() {
        let now = watch.read(id, &gp);
        if let Some(i) = watch.quiet_press(id, &now)
            && out.capture.is_none()
        {
            out.capture = capture_name(ButtonSpace::Standard, i).map(|n| (n, glyphs_of(&gp)));
        }
        for (i, value) in now.standard {
            if value > legaia_engine_system::gamepad::BUTTON_PRESS_THRESHOLD {
                out.phys |= 1 << i;
            }
            if swallow & (1 << i) == 0 {
                buttons.push((i, value));
            }
        }
        for i in now.raw {
            let bit = 1 << phys_slot(ButtonSpace::Raw, i);
            out.phys |= bit;
            if swallow & bit == 0 {
                out.word |= mapping
                    .button_for(ButtonSpace::Raw, i)
                    .map_or(0, |b| b.mask());
            }
        }
        sticks.push(now.stick);
    }
    out.word |= mapping.fold(buttons, sticks, dead_zone);
    out
}

#[cfg(all(test, gilrs))]
mod tests {
    use super::*;
    use legaia_engine_system::gamepad::{STANDARD_BUTTONS, standard_button};

    #[test]
    fn a_long_controller_name_fits_its_line() {
        assert_eq!(shown_name("Xbox 360 Controller"), "Xbox 360 Controller");
        assert_eq!(
            shown_name("Sony Interactive Entertainment DualSense Wireless Controller"),
            "DualSense Wireless Controller"
        );
        let long = shown_name("Generic Maker   USB  Joystick With Twelve Buttons");
        assert!(long.len() <= 30 && long.ends_with("..."), "{long}");
    }

    #[test]
    fn gilrs_buttons_land_on_the_shared_layout_by_position() {
        for (i, b) in MAPPED_BUTTONS.iter().enumerate() {
            assert_eq!(standard_index(*b), Some(i), "{b:?}");
        }
        assert_eq!(MAPPED_BUTTONS.len(), STANDARD_BUTTONS.len());
        use legaia_engine_system::input::PadButton;
        // A PlayStation pad through gilrs: South is Cross, East Circle,
        // West Square, North Triangle.
        let psx = |b| standard_index(b).and_then(standard_button);
        assert_eq!(psx(gilrs::Button::South), Some(PadButton::Cross));
        assert_eq!(psx(gilrs::Button::East), Some(PadButton::Circle));
        assert_eq!(psx(gilrs::Button::West), Some(PadButton::Square));
        assert_eq!(psx(gilrs::Button::North), Some(PadButton::Triangle));
        assert_eq!(psx(gilrs::Button::Mode), None);
    }
}

#[cfg(test)]
mod table_tests {
    use super::*;
    use legaia_engine_system::input::PadButton;

    /// Scripted physical buttons fold through the live table, a fresh press
    /// is a capture, and a bind swallows the button that made it until it
    /// is let go.
    #[test]
    fn the_host_folds_through_the_table_and_a_bind_swallows_the_held_button() {
        let mut gp = GamepadHost::scripted();
        gp.set_scripted_buttons(1 << 3, (0.0, 0.0));
        let p = gp.poll();
        assert_eq!(p.edges.held, PadButton::Triangle.mask());
        assert_eq!(p.capture.map(|c| c.0), Some("Pad3"));
        let mut m = GamepadMapping::default();
        m.bind(ButtonSpace::Standard, 3, PadButton::Cross);
        gp.set_mapping(&m);
        gp.swallow_held();
        let p = gp.poll();
        assert_eq!(p.edges.held, 0, "the binding button is swallowed");
        assert_eq!(p.capture, None, "and is no fresh capture");
        gp.set_scripted_buttons(0, (0.0, 0.0));
        let _ = gp.poll();
        gp.set_scripted_buttons(1 << 3, (0.0, 0.0));
        let p = gp.poll();
        assert_eq!(
            p.edges.pressed,
            PadButton::Cross.mask(),
            "pressed again: its new button"
        );
        // The dead zone reaches the stick.
        gp.set_scripted_buttons(0, (0.4, 0.0));
        gp.set_dead_zone(0.5);
        assert_eq!(gp.poll().edges.held, 0);
        gp.set_dead_zone(0.3);
        assert_eq!(gp.poll().edges.held, PadButton::Right.mask());
    }
}

#[cfg(test)]
mod platform_tests {
    use super::*;
    use crate::platform::Controller;
    use legaia_engine_system::input::PadButton;

    /// A controller, a button the standard layout has no place for and the
    /// on-screen controls fold into one word; a tap shorter than a poll is
    /// kept, and an on-screen press is never a rebind capture.
    #[test]
    fn platform_controllers_and_touch_fold_together() {
        let mut m = GamepadMapping::default();
        m.bind(ButtonSpace::Raw, 17, PadButton::L2);
        let pad = Controller {
            held: 1,
            raw: 1 << 17,
            stick: (0.0, -1.0),
            ..Default::default()
        };
        let input = PlatformInput {
            touch_held: PadButton::R1.mask(),
            touch_taps: PadButton::R1.mask(),
            presses: vec![(ButtonSpace::Standard, 9, GlyphSet::Xbox)],
            ..Default::default()
        };
        let mut next = PlatformInput::default();
        let out = poll_platform(input, &mut next, std::slice::from_ref(&pad), &m, 0.5, 0);
        assert_eq!(
            out.word,
            PadButton::Cross.mask()
                | PadButton::L2.mask()
                | PadButton::Up.mask()
                | PadButton::R1.mask()
        );
        assert_eq!(out.taps, PadButton::Start.mask() | PadButton::R1.mask());
        assert_eq!(out.capture.map(|c| c.0), Some("Pad9"));
        assert!(out.touched);
        assert_eq!(next.touch_held, PadButton::R1.mask(), "still held");
        let touch = PlatformInput {
            touch_taps: PadButton::Cross.mask(),
            ..Default::default()
        };
        let out = poll_platform(touch, &mut next, &[], &m, 0.5, 0);
        assert_eq!((out.capture, out.word), (None, 0));
        // The button a bind was made with stays quiet until it is let go.
        let out = poll_platform(Default::default(), &mut next, &[pad], &m, 0.5, 1);
        assert_eq!(out.word & PadButton::Cross.mask(), 0);
        assert_eq!(out.phys & 1, 1);
    }
}

#[cfg(test)]
mod rumble_tests {
    use super::*;
    use legaia_engine_system::rumble::RumbleFrame;

    /// The window hands every frame's levels on, and skips a frame whose
    /// levels have not moved.
    #[test]
    fn the_host_takes_the_session_rumble_levels() {
        let mut gp = GamepadHost::scripted();
        let on = RumbleFrame {
            strong: 0.75,
            weak: 0.5,
        };
        gp.set_rumble(on);
        assert_eq!(gp.rumble_levels(), on);
        gp.set_rumble(RumbleFrame {
            strong: 0.751,
            ..on
        });
        assert_eq!(gp.rumble_levels(), on, "a sub-step change is not re-sent");
        gp.set_rumble(RumbleFrame::default());
        assert!(!gp.rumble_levels().is_active());
    }
}
