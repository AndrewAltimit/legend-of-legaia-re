//! PSX-shaped pad input state.
//!
//! Mirrors the bit layout of the SCEI 16-bit digital pad word that the
//! retail engine reads via `_DAT_8007BAxx` after a controller poll. The
//! engine layer talks to this module; how those bits arrive (winit
//! key-events, gilrs gamepads, scripted demo input) is the host's problem.
//!
//! No windowing or HID dependencies live here so `legaia-engine-core` stays
//! engine-agnostic. The `asset-viewer` crate builds the keyboard / gamepad
//! mapping on top of [`PadButton`] and [`InputState`].

use std::collections::HashMap;
use std::path::Path;
use std::time::{Duration, Instant};

/// The raw PSX pad-bit layout; lives in `crate::pad` so the
/// minigame crate shares it.
pub use crate::pad::PadButton;
use anyhow::Result;
use serde::{Deserialize, Serialize};

/// Host-side latch for key **taps** shorter than a display frame.
///
/// A host that builds its pad word from key events (held keys) and samples it
/// once per display frame loses a key pressed and released between two
/// samples: the bit is set and cleared before any tick reads it, so the press
/// never becomes an edge. The browser page keeps a `pulse` set for exactly
/// this and ORs it into the first tick of the next frame; this is the same
/// rule as a type, for the native window.
///
/// Rule: every press is latched; the first tick of the next frame sees
/// `held | latched` and the latch clears, so a tap lands as exactly one
/// held tick (one press edge, then a release edge) however many ticks the
/// frame runs, and a key still held is unaffected.
///
/// A button the last tick saw held, let go **and** pressed again since, is a
/// new press, but the levels the ticks compare never show it up. That frame's
/// ticks see it released and the press goes to the next frame's, as on the
/// page (`play-view-frame.js` `_frameTicks`). The host reports a release
/// through [`Self::release`], so a second key or controller pressing a button
/// that is already held stays one press.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadTapLatch {
    pulse: u16,
    /// Buttons whose combined level fell since the last tick.
    dropped: u16,
    /// The word the last tick saw.
    seen: u16,
}

/// The pad words of one display frame's ticks ([`PadTapLatch::take_frame`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FramePad {
    /// The first tick's word: held plus tapped.
    pub first: u16,
    /// Every later tick's word: held.
    pub rest: u16,
}

impl PadTapLatch {
    /// Latch a press of `mask`.
    pub fn press(&mut self, mask: u16) {
        self.pulse |= mask;
    }

    /// `mask` is no longer held by any key or controller.
    pub fn release(&mut self, mask: u16) {
        self.dropped |= mask;
    }

    /// The words the frame's ticks see for the `held` level, and spend the
    /// latch. A press again of a button the last tick saw held stays latched
    /// for the next frame.
    pub fn take_frame(&mut self, held: u16) -> FramePad {
        let again = self.pulse & self.dropped & self.seen;
        let frame = FramePad {
            first: (held | self.pulse) & !again,
            rest: held & !again,
        };
        *self = Self {
            pulse: again,
            dropped: 0,
            seen: frame.first | frame.rest,
        };
        frame
    }

    /// Put back a [`Self::take_frame`] no tick ran for: `before` is the latch
    /// ahead of it, less the taps outside `offered`, which are not for the
    /// screen now up. A press again was never offered and stays.
    pub fn untake(&mut self, before: Self, offered: u16) {
        let again = self.pulse;
        *self = Self {
            pulse: (before.pulse & offered) | again,
            ..before
        };
    }

    /// Whether anything is held or was pressed since the last frame, and
    /// spend the latch: a screen any button leaves.
    pub fn take_any(&mut self, held: u16) -> bool {
        let any = held | self.pulse != 0;
        self.clear();
        any
    }

    /// Drop anything latched (a scripted harness that owns the pad word).
    pub fn clear(&mut self) {
        *self = Self::default();
    }
}

/// Snapshot + edge-tracking pad state.
///
/// Hosts call [`InputState::set_pad`] each frame with the latest button
/// bitmask; the struct retains the previous frame's mask so per-frame
/// edge detection ([`InputState::just_pressed`] / [`InputState::just_released`])
/// works without the caller having to remember it.
#[derive(Debug, Clone, Default)]
pub struct InputState {
    /// Current frame's button mask.
    pad: u16,
    /// Last frame's button mask.
    pad_prev: u16,
    /// Left analog stick, two `i8` axes (X right-positive, Y down-positive).
    /// Matches the PSX dual-shock raw range when scaled to `[-127, 127]`.
    /// Hosts that don't have an analog input can leave this at `(0, 0)`.
    lstick: (i8, i8),
    /// Right analog stick, same coordinate convention as [`Self::lstick`].
    rstick: (i8, i8),
    /// Wall-clock timestamp of the last [`InputState::set_pad`] call. Used
    /// only by [`InputState::held_for`] for "is this button held for at
    /// least N millis" queries.
    last_set: Option<Instant>,
    /// Per-button "first time held" timestamp. Reset when the button is
    /// released. Used by [`Self::held_for`].
    pressed_at: [Option<Instant>; 16],
    /// The retail per-frame pad pump ([`crate::retail_pad::RetailPadState`],
    /// `FUN_8001822C`). Driven by **both** setters - [`Self::set_pad_reports`]
    /// runs the full pump from raw libpad reports, [`Self::set_pad`] runs its
    /// packed half - so the 32-vsync auto-repeat window retail's menus key
    /// off, which the plain edge pair cannot express, is live for every host.
    ///
    /// REF: FUN_8001822C
    retail: crate::retail_pad::RetailPadState,
    /// The host's held word of the last five sim ticks, newest first
    /// ([`Self::record_screen_held`]): what [`Self::retail_screen_edge`] reads
    /// a host screen's presses from.
    screen_held: [u16; 5],
    /// The cursor auto-repeat the last screen tick raised, for the next
    /// ([`Self::retail_screen_edge`]).
    screen_repeat_prev: u16,
    /// The window kernel's repeat count over the held word a retail screen
    /// reads (`screen_held[2]`), and what it raised on the last pump: the
    /// count is behind the press by the same pipeline as the press.
    screen_repeat: crate::retail_pad::MenuRepeat,
    screen_repeat_now: u16,
    /// A harness whose screen presses are one-tick edges authored for a
    /// screen that reads them on their tick: host screens take the pad
    /// immediately even in the retail-faithful mode, while the field keeps
    /// its pipeline. Never set by a play path.
    screen_immediate: bool,
    /// A harness whose battle presses are one-tick edges authored for a
    /// fight that reads them on their tick (a battle drive's even-tick
    /// presses): the fight takes the pad immediately even in the
    /// retail-faithful mode, while the field keeps its pipeline. Never set
    /// by a play path.
    battle_immediate: bool,
}

/// The cursor bits of a menu edge word: the D-pad and the four shoulders,
/// the window kernel's chord (`0xF00F` packed).
pub const SCREEN_CURSOR_BITS: u16 = 0x0FF0;

/// Wall-clock read for the held-duration bookkeeping.
///
/// `std::time::Instant::now()` **panics** on `wasm32-unknown-unknown` (the
/// target has no monotonic clock), and the browser build routes every frame's
/// pad through [`InputState::set_pad`] - so the timestamps are `None` there and
/// [`InputState::held_for`] answers `false`. Nothing in the engine's field /
/// battle paths reads a held *duration* (they all key on the pressed / edge
/// queries, which are pure bitmask compares), so this costs the WASM host
/// nothing.
fn now() -> Option<Instant> {
    #[cfg(not(target_arch = "wasm32"))]
    {
        Some(Instant::now())
    }
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
}

impl InputState {
    pub fn new() -> Self {
        Self::default()
    }

    /// Drive the pad from **raw libpad reports**, the way retail does.
    ///
    /// PORT: FUN_8001822c - the per-frame pad handler, via
    /// [`crate::retail_pad::RetailPadState::pump`]. Where [`Self::set_pad`]
    /// takes an already-packed mask, this runs the retail pump: the two-port
    /// pack, the analog stick fold-ins, the SOCD cancels, the debug-mode
    /// truncation, and the 32-vsync held-history ring behind menu auto-repeat.
    /// The resulting held word feeds [`Self::set_pad`], so every existing edge
    /// query keeps working unchanged.
    ///
    /// `vsync_delta` is `DAT_1F800393` - the adaptive frame step
    /// (`legaia_engine_vm::frame_clock::FrameClock::frame_step`), not a constant `1`. That is what
    /// keeps the auto-repeat rate wall-clock-constant across a cadence change.
    ///
    /// REPLACED-BY: [`Self::set_pad`], which runs the same pump's packed half
    /// (`FUN_8001822C` from `0x800184E0`) and is the entry every shipped host
    /// takes. The distinction is in the *input shape*, not the behaviour: this
    /// entry decodes raw two-port libpad report buffers, and no host has one -
    /// winit hands the shell decoded key / gamepad events and the browser hands
    /// the WASM host a key set, so both assemble a packed mask upstream and the
    /// SOCD cancels, analog fold-ins and two-port pack happen there rather than
    /// here. A producer needs a real PSX pad or an emulator bridge; the routine
    /// stays as that backend's entry and as the decode's spec.
    ///
    /// One retail behaviour does **not** reach the hosts through the packed
    /// entry, and it is a property of that entry rather than of this one:
    /// [`Self::set_pad`] pumps with a hard-coded one-vsync step, so menu
    /// auto-repeat runs at a fixed rate where retail's tracks the adaptive
    /// frame step `DAT_1F800393`. Closing that means giving the packed entry
    /// the host's `FrameClock::frame_step`, not producing reports.
    pub fn set_pad_reports(
        &mut self,
        port0: &crate::retail_pad::PadReport,
        port1: &crate::retail_pad::PadReport,
        debug_mode: bool,
        vsync_delta: u32,
    ) {
        self.retail.pump(port0, port1, debug_mode, vsync_delta);
        let held = self.retail.held as u16;
        self.record_screen_held(held);
        // Publish the mask without re-running the pump (set_pad would pump
        // again at one vsync and double-advance the history ring).
        self.publish_pad(held);
    }

    /// The retail pad pump's full state - held / changed / pressed words plus
    /// the auto-repeat window. Live for **every** host: [`Self::set_pad`]
    /// feeds the pump's packed half too, so the window is populated whether
    /// the host supplies raw reports or an assembled mask.
    pub fn retail_pad(&self) -> &crate::retail_pad::RetailPadState {
        &self.retail
    }

    /// The window kernel's cursor auto-repeat this pump raised, as an engine
    /// pad word to OR over the edge word, once: a catch-up tick reads none.
    pub fn take_menu_repeat(&mut self) -> u16 {
        crate::pad::retail_packed(self.retail.take_menu_repeat())
    }

    /// Start the cursor auto-repeat over: a list just opened.
    pub fn reset_menu_repeat(&mut self) {
        self.retail.reset_menu_repeat();
        self.screen_repeat_prev = 0;
        self.screen_repeat.last = 0;
        self.screen_repeat_now = 0;
    }

    /// [`Self::screen_immediate`]: whether a harness has the host screens
    /// read their presses on their tick in the retail-faithful mode.
    pub fn screen_immediate(&self) -> bool {
        self.screen_immediate
    }

    /// Set [`Self::screen_immediate`] (a harness seat); returns the old value.
    pub fn set_screen_immediate(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.screen_immediate, on)
    }

    /// [`Self::battle_immediate`]: whether a harness has the fight read its
    /// presses on their tick in the retail-faithful mode.
    pub fn battle_immediate(&self) -> bool {
        self.battle_immediate
    }

    /// Set [`Self::battle_immediate`] (a harness seat); returns the old value.
    pub fn set_battle_immediate(&mut self, on: bool) -> bool {
        std::mem::replace(&mut self.battle_immediate, on)
    }

    /// Note the host's held word for this sim tick, whoever owns the tick:
    /// [`Self::pump_held`] on a tick a screen owns, the world's `set_pad` on
    /// a field tick (ahead of its pad pipeline), one or the other a tick.
    pub fn record_screen_held(&mut self, held: u16) {
        self.screen_held.rotate_right(1);
        self.screen_held[0] = held;
        // One pump a vsync, on the word the screens' frame latched.
        self.screen_repeat_now = crate::pad::retail_packed(self.screen_repeat.step(
            crate::pad::retail_packed(self.screen_held[2]),
            crate::retail_pad::MENU_REPEAT_MASK,
            1,
        ));
    }

    /// The host's held word `vsyncs` pumps ago (`0` this one), as far back as
    /// the history goes: what a screen on frames longer than a vsync samples.
    pub fn screen_held_back(&self, vsyncs: usize) -> u16 {
        self.screen_held[vsyncs.min(self.screen_held.len() - 1)]
    }

    /// The edge word a menu-overlay screen reads on this tick under the
    /// retail pad pipeline, with the window kernel's cursor auto-repeat
    /// folded in.
    ///
    /// Retail's screens run a frame a vsync and read the pad the frame
    /// before latched (`FUN_8001822C` at the frame body's end), so a press
    /// reaches the confirm and cancel two vsyncs on: the picker
    /// `FUN_801D688C` tests them on the edge word `_DAT_8007B874`
    /// (`0x801D68B0`). Its cursor step reads `_DAT_8007BB84` (`0x801D6914`),
    /// which the window kernel `FUN_80031D00` rebuilds from `_DAT_8007B874`
    /// and the auto-repeat at its top (`0x80031D48..0x80031DA8`); every
    /// screen handler calls the picker before the kernel (`0x801D6BA8`, then
    /// `0x801D6D1C`), so a step reads the frame before's word: three vsyncs
    /// on, and the repeat a frame late with it.
    ///
    /// `cursor_lags = false` is a screen whose step reads the frame's own
    /// edge word: its cursor bits come with the confirm's, two vsyncs on.
    ///
    /// L1 confirms and L2 cancels ([`crate::pad::fold_mask_buttons`]) on the
    /// edge word alone: with the face buttons, never a frame late with the
    /// cursor and never on the repeat. `own` names the shoulder buttons the
    /// screen keeps for itself.
    // REF: FUN_801D688C, FUN_80031D00
    pub fn retail_screen_edge(&mut self, cursor_lags: bool, own: u16) -> u16 {
        let h = self.screen_held;
        let now = h[2] & !h[3];
        let repeat = std::mem::take(&mut self.screen_repeat_now);
        self.retail.take_menu_repeat();
        if !cursor_lags {
            self.screen_repeat_prev = 0;
            return crate::pad::mask_word(now, now | repeat, own);
        }
        let face = crate::pad::mask_word(now, 0, own);
        let cursor = ((h[3] & !h[4]) | self.screen_repeat_prev) & SCREEN_CURSOR_BITS;
        self.screen_repeat_prev = repeat;
        face | crate::pad::mask_word(0, cursor, own)
    }

    /// The memory-card screen's edge word: the frame's own edge with the pad
    /// pump's repeat pulse ([`crate::retail_pad::RetailPadState::repeat_pulse`])
    /// folded in, so a direction held 32 vsyncs walks the pills and the block
    /// grid every 8th (`0x801DD3F8..0x801DD40C`). `immediate` reads `edge`,
    /// the host's just-pressed word; otherwise the pad pipeline's, as
    /// [`Self::retail_screen_edge`] does.
    // REF: FUN_801DD35C
    pub fn card_screen_edge(&mut self, edge: u16, immediate: bool) -> u16 {
        // The lists' own repeat is dropped, not kept for the next screen.
        self.screen_repeat_now = 0;
        self.retail.take_menu_repeat();
        let h = self.screen_held;
        let edge = if immediate { edge } else { h[2] & !h[3] };
        let pulse = self.retail.repeat_pulse as u16 & 0x00F0;
        crate::pad::mask_word(edge, edge | pulse, 0)
    }

    /// Run the retail pump for a tick no [`Self::set_pad`] is made on: a
    /// screen that holds the field (the pause menu, a shop, the naming
    /// prompt) owns the tick and reads the cursor auto-repeat
    /// ([`Self::take_menu_repeat`]), which only a pump raises. `mask` is the
    /// held pad word. The published mask ([`Self::pad`]) is not touched: the
    /// field's own edges resume from where its last tick left them. One pump
    /// a tick: a tick that calls [`Self::set_pad`] must not call this too.
    pub fn pump_held(&mut self, mask: u16) {
        self.retail.pump_raw(mask, 1);
        self.record_screen_held(mask);
    }

    /// Publish a pad mask on a tick [`Self::pump_held`] has already pumped:
    /// the field running on around a prompt that took the pad. The pump
    /// keeps the button really held, so the prompt's cursor goes on
    /// repeating.
    pub fn publish_pumped(&mut self, mask: u16) {
        self.publish_pad(mask);
    }

    /// Replace the pad mask. The previous frame's mask is rotated into
    /// `pad_prev` so edge queries reflect the transition between the last
    /// and current call.
    pub fn set_pad(&mut self, mask: u16) {
        self.record_screen_held(mask);
        self.set_pad_unrecorded(mask);
    }

    /// [`Self::set_pad`] without noting `mask` as the tick's held word: the
    /// world's `set_pad`, which notes the host's word ahead of its pad
    /// pipeline and publishes the pipeline's.
    pub fn set_pad_unrecorded(&mut self, mask: u16) {
        // Feed the retail pump's second half (`FUN_8001822C` from
        // `0x800184E0`) so every host - including the ones that assemble a
        // mask themselves rather than decoding libpad reports - gets the
        // retail edge words and the 32-vsync auto-repeat window through
        // [`Self::retail_pad`]. A host with no cadence to supply implies one
        // vsync per call; [`Self::set_pad_reports`] takes the real
        // `DAT_1F800393`.
        self.retail.pump_raw(mask, 1);
        self.publish_pad(mask);
    }

    /// Rotate `mask` into the current/previous pair and refresh the
    /// held-duration timestamps. The half of [`Self::set_pad`] that does not
    /// touch the retail pump, so a caller that already pumped can publish
    /// without double-advancing the history ring.
    fn publish_pad(&mut self, mask: u16) {
        self.pad_prev = self.pad;
        self.pad = mask;
        let now = now();
        self.last_set = now;
        for bit in 0..16u8 {
            let m = 1u16 << bit;
            let pressed_now = mask & m != 0;
            let pressed_prev = self.pad_prev & m != 0;
            match (pressed_prev, pressed_now) {
                (false, true) => self.pressed_at[bit as usize] = now,
                (true, false) => self.pressed_at[bit as usize] = None,
                _ => {}
            }
        }
    }

    /// Drop this frame's pad **edges** without changing what is held.
    ///
    /// `pad_prev` is forced to `pad`, so every `just_pressed` / `just_released`
    /// query reads false until the next [`Self::set_pad`]. This is the retail
    /// pad-latch clear (`_DAT_8007B880 = 0`) that mode transitions perform so
    /// the button that opened a mode is not also consumed as that mode's first
    /// input - see `legaia_engine_minigames::dance::dance_scene_stage`.
    ///
    /// It deliberately leaves the retail pump and the held-duration timestamps
    /// alone: a held button stays held, it just stops looking newly pressed.
    pub fn clear_edges(&mut self) {
        self.pad_prev = self.pad;
    }

    /// Make `mask` this frame's whole pad edge, whatever the player holds, and
    /// drop the pump's 32-vsync held window with it.
    ///
    /// The sparring tutorial's synthetic Cancel: the hook's countdown clears
    /// the three pad masks (`0x801F7240..0x801F726C`) and, on its expiry,
    /// stores the cancel mask over the press word (`0x801F72A4`).
    ///
    /// REF: FUN_801F6B70
    pub fn inject_press(&mut self, mask: u16) {
        self.pad_prev = self.pad & !mask;
        self.pad |= mask;
        self.retail.held_32 = 0;
    }

    /// Set the left analog stick position. Axes are signed bytes with the
    /// PSX range `[-127, 127]`.
    pub fn set_lstick(&mut self, axes: (i8, i8)) {
        self.lstick = axes;
    }

    /// Set the right analog stick position.
    pub fn set_rstick(&mut self, axes: (i8, i8)) {
        self.rstick = axes;
    }

    /// Raw 16-bit pad mask for this frame.
    pub fn pad(&self) -> u16 {
        self.pad
    }

    /// Raw 16-bit pad mask for the previous frame.
    pub fn pad_prev(&self) -> u16 {
        self.pad_prev
    }

    /// Is the button currently held?
    pub fn pressed(&self, button: PadButton) -> bool {
        self.pad & button.mask() != 0
    }

    /// Was the button up last frame and down this frame?
    pub fn just_pressed(&self, button: PadButton) -> bool {
        let m = button.mask();
        self.pad & m != 0 && self.pad_prev & m == 0
    }

    /// A new press of a button in retail's confirm mask
    /// ([`crate::pad::CONFIRM_MASK`]: Cross or L1).
    pub fn confirm_pressed(&self) -> bool {
        self.pad & !self.pad_prev & crate::pad::CONFIRM_MASK != 0
    }

    /// A new press of a button in retail's cancel mask
    /// ([`crate::pad::CANCEL_MASK`]: Circle or L2).
    pub fn cancel_pressed(&self) -> bool {
        self.pad & !self.pad_prev & crate::pad::CANCEL_MASK != 0
    }

    /// Was the button down last frame and up this frame?
    pub fn just_released(&self, button: PadButton) -> bool {
        let m = button.mask();
        self.pad & m == 0 && self.pad_prev & m != 0
    }

    /// Has the button been continuously held for at least `dur`? Returns
    /// `false` if the button isn't pressed or no timestamp is recorded yet.
    pub fn held_for(&self, button: PadButton, dur: Duration) -> bool {
        if !self.pressed(button) {
            return false;
        }
        let bit = button.mask().trailing_zeros() as usize;
        match (self.pressed_at[bit], now()) {
            (Some(t), Some(n)) => n.duration_since(t) >= dur,
            _ => false,
        }
    }

    /// Left analog stick, axes in `[-127, 127]`.
    pub fn lstick(&self) -> (i8, i8) {
        self.lstick
    }

    /// Right analog stick, axes in `[-127, 127]`.
    pub fn rstick(&self) -> (i8, i8) {
        self.rstick
    }

    /// Convenience: compose a u16 mask out of an iterator of pressed
    /// buttons. Useful for tests and scripted demo input.
    pub fn mask_of<I: IntoIterator<Item = PadButton>>(it: I) -> u16 {
        it.into_iter().fold(0u16, |acc, b| acc | b.mask())
    }
}

/// Action mapping at a higher level than raw pad bits - what the field VM
/// and menu code typically want to ask. The retail engine has comparable
/// helpers in the input dispatcher; see `FUN_8001822c` in
/// `docs/reference/functions.md`.
#[derive(Debug, Clone, Copy)]
pub struct FieldActions<'a> {
    pub input: &'a InputState,
}

impl<'a> FieldActions<'a> {
    pub fn new(input: &'a InputState) -> Self {
        Self { input }
    }
    pub fn confirm(&self) -> bool {
        self.input.just_pressed(PadButton::Cross)
    }
    pub fn cancel(&self) -> bool {
        self.input.just_pressed(PadButton::Circle)
    }
    pub fn menu(&self) -> bool {
        self.input.just_pressed(PadButton::Start)
    }
    pub fn move_x(&self) -> i8 {
        let mut x: i32 = 0;
        if self.input.pressed(PadButton::Left) {
            x -= 127;
        }
        if self.input.pressed(PadButton::Right) {
            x += 127;
        }
        let lx = self.input.lstick().0 as i32;
        if lx.abs() > x.abs() {
            x = lx;
        }
        x.clamp(-127, 127) as i8
    }
    pub fn move_y(&self) -> i8 {
        let mut y: i32 = 0;
        if self.input.pressed(PadButton::Up) {
            y -= 127;
        }
        if self.input.pressed(PadButton::Down) {
            y += 127;
        }
        let ly = self.input.lstick().1 as i32;
        if ly.abs() > y.abs() {
            y = ly;
        }
        y.clamp(-127, 127) as i8
    }
}

/// Persistent keyboard-to-pad-button binding table. Serialises to and from
/// TOML so the player can override the default layout from a config file.
///
/// Keys are user-friendly keyboard names (e.g. `"Z"`, `"Up"`, `"Enter"`,
/// `"RShift"`); values are [`PadButton`] names (e.g. `"Cross"`, `"Start"`).
/// The set of recognized key names is determined by the host shell (e.g.
/// `legaia-engine`) which translates winit `KeyCode` values to these strings.
///
/// # Default layout
///
/// ```text
/// Up / Down / Left / Right  → D-pad directions
/// Z / X / A / S             → Cross / Square / Triangle / Circle
/// Q / W                     → L1 / R1
/// 1 / 2                     → L2 / R2
/// Enter                     → Start
/// RShift                    → Select
/// ```
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Mapping {
    /// `key_name → button_name`.
    pub bindings: HashMap<String, String>,
    /// The controller's table ([`crate::gamepad::GamepadMapping`]), saved
    /// in the same file so one *Key Config* screen and one reset cover both.
    /// A file written before controllers were rebindable has no
    /// `[gamepad]` table and loads the default layout.
    #[serde(default)]
    pub gamepad: crate::gamepad::GamepadMapping,
}

impl Default for Mapping {
    fn default() -> Self {
        let mut b = HashMap::new();
        for (key, btn) in [
            ("Up", "Up"),
            ("Down", "Down"),
            ("Left", "Left"),
            ("Right", "Right"),
            ("Z", "Cross"),
            ("X", "Square"),
            ("A", "Triangle"),
            ("S", "Circle"),
            ("Q", "L1"),
            ("W", "R1"),
            ("1", "L2"),
            ("2", "R2"),
            // Start takes Enter and Space. Two keys on one button is what the
            // `key_name -> button_name` shape is for, and Space is the key a
            // keyboard player reaches for on a pause button.
            ("Enter", "Start"),
            ("Space", "Start"),
            ("RShift", "Select"),
        ] {
            b.insert(key.to_string(), btn.to_string());
        }
        Self {
            bindings: b,
            gamepad: Default::default(),
        }
    }
}

/// The key-name vocabulary [`Mapping`] uses, paired with the browser's
/// `KeyboardEvent.code` for the same physical key.
///
/// A [`Mapping`] is keyed by the host-agnostic names the TOML config and
/// `legaia-engine config set --binding` speak (`"Up"`, `"Z"`, `"RShift"`).
/// The native window resolves those through its own winit `KeyCode` match;
/// a browser host has `KeyboardEvent.code` instead, and this is the one
/// place the two vocabularies are related.
///
/// It exists so the browser pages can **read** the binding table rather than
/// keep their own. Three hand-maintained tables had already drifted apart -
/// `X` was Square in the window and Circle in the tab, `S` was Circle in one
/// and Down in the other, and Select / L1 / R1 / L2 / R2 were simply absent
/// from the page - none of which is visible in any diff, because no file
/// contains both tables.
///
/// The list is every key a player can put a pad button on: every key on a
/// standard keyboard except the play hosts' own - the function keys, the
/// navigation block, `Esc`, `Tab`, `Backspace`, the modifiers (`Ctrl` and
/// `Alt` start the window's chords), and the four option-hotkey letters. A
/// hotkey on a key listed here would take that button off the keyboard
/// (`legaia_engine_session::hotkeys` holds the other half of that rule). A
/// name with no entry here resolves to `None` and is skipped by
/// [`Mapping::dom_code_bindings`], which is the honest answer: the browser
/// cannot report a key it has no code for.
pub const KEY_NAME_DOM_CODES: [(&str, &str); 64] = [
    // The arrows.
    ("Up", "ArrowUp"),
    ("Down", "ArrowDown"),
    ("Left", "ArrowLeft"),
    ("Right", "ArrowRight"),
    // Every letter but the four the play hosts keep for their option
    // hotkeys (`I`, `R`, `T`, `Y`: `legaia_engine_session::hotkeys`).
    ("A", "KeyA"),
    ("B", "KeyB"),
    ("C", "KeyC"),
    ("D", "KeyD"),
    ("E", "KeyE"),
    ("F", "KeyF"),
    ("G", "KeyG"),
    ("H", "KeyH"),
    ("J", "KeyJ"),
    ("K", "KeyK"),
    ("L", "KeyL"),
    ("M", "KeyM"),
    ("N", "KeyN"),
    ("O", "KeyO"),
    ("P", "KeyP"),
    ("Q", "KeyQ"),
    ("S", "KeyS"),
    ("U", "KeyU"),
    ("V", "KeyV"),
    ("W", "KeyW"),
    ("X", "KeyX"),
    ("Z", "KeyZ"),
    // The digit row.
    ("0", "Digit0"),
    ("1", "Digit1"),
    ("2", "Digit2"),
    ("3", "Digit3"),
    ("4", "Digit4"),
    ("5", "Digit5"),
    ("6", "Digit6"),
    ("7", "Digit7"),
    ("8", "Digit8"),
    ("9", "Digit9"),
    ("Enter", "Enter"),
    ("Space", "Space"),
    ("RShift", "ShiftRight"),
    ("LShift", "ShiftLeft"),
    // Punctuation, less the window's own `/` (help), `\` (cards) and
    // `` ` `` (game modes).
    ("Minus", "Minus"),
    ("Equal", "Equal"),
    ("LBracket", "BracketLeft"),
    ("RBracket", "BracketRight"),
    ("Semicolon", "Semicolon"),
    ("Quote", "Quote"),
    ("Comma", "Comma"),
    ("Period", "Period"),
    // The keypad.
    ("Num0", "Numpad0"),
    ("Num1", "Numpad1"),
    ("Num2", "Numpad2"),
    ("Num3", "Numpad3"),
    ("Num4", "Numpad4"),
    ("Num5", "Numpad5"),
    ("Num6", "Numpad6"),
    ("Num7", "Numpad7"),
    ("Num8", "Numpad8"),
    ("Num9", "Numpad9"),
    ("NumAdd", "NumpadAdd"),
    ("NumSub", "NumpadSubtract"),
    ("NumMul", "NumpadMultiply"),
    ("NumDiv", "NumpadDivide"),
    ("NumDot", "NumpadDecimal"),
    ("NumEnter", "NumpadEnter"),
];

/// What a screen shows for [`Mapping`] key name `name`: the key's own
/// character for the punctuation keys (`"LBracket"` reads `[`), `Num` and
/// the key's character for the keypad (`"NumAdd"` reads `Num +`,
/// `"NumEnter"` `Num Enter`), and the name itself for every other key
/// (`"Z"`, `"Up"`, `"RShift"`). The config file, the CLI and the binding
/// table keep the name; only what a player reads goes through this, so the
/// in-game Key Config screen, the launcher's Controls page, the key hints
/// and the play page's rebind list name a key the same way.
pub fn key_label(name: &str) -> &str {
    match name {
        "Minus" => "-",
        "Equal" => "=",
        "LBracket" => "[",
        "RBracket" => "]",
        "Semicolon" => ";",
        "Quote" => "'",
        "Comma" => ",",
        "Period" => ".",
        "Num0" => "Num 0",
        "Num1" => "Num 1",
        "Num2" => "Num 2",
        "Num3" => "Num 3",
        "Num4" => "Num 4",
        "Num5" => "Num 5",
        "Num6" => "Num 6",
        "Num7" => "Num 7",
        "Num8" => "Num 8",
        "Num9" => "Num 9",
        "NumAdd" => "Num +",
        "NumSub" => "Num -",
        "NumMul" => "Num *",
        "NumDiv" => "Num /",
        "NumDot" => "Num .",
        "NumEnter" => "Num Enter",
        other => other,
    }
}

/// The [`Mapping`] key name a person typed as `typed`, in the table's own
/// spelling: any case of a name (`"z"`, `"rshift"` read `Z`, `RShift`), or
/// the key's W3C code (`"KeyZ"`, `"NumpadEnter"`). `None` for a key no host
/// can bind - a name the binding file would keep and no key press would
/// ever reach.
pub fn canonical_key_name(typed: &str) -> Option<&'static str> {
    let typed = typed.trim();
    KEY_NAME_DOM_CODES
        .iter()
        .find(|(name, code)| name.eq_ignore_ascii_case(typed) || code.eq_ignore_ascii_case(typed))
        .map(|(name, _)| *name)
}

/// Browser `KeyboardEvent.code` for a [`Mapping`] key name, if one exists.
pub fn dom_code_for_key_name(key_name: &str) -> Option<&'static str> {
    KEY_NAME_DOM_CODES
        .iter()
        .find(|(name, _)| *name == key_name)
        .map(|(_, code)| *code)
}

/// The inverse: a [`Mapping`] key name for a browser `KeyboardEvent.code`.
///
/// What a browser host needs to *edit* a binding rather than read one - the
/// key-rebind screen is handed a `code` by the DOM and has to store the name
/// the table is keyed by. A code outside [`KEY_NAME_DOM_CODES`] answers
/// `None`, which is the honest answer and the same bound the native window's
/// `keycode_to_name` filter imposes: neither host can bind a key the shared
/// vocabulary has no name for.
pub fn key_name_for_dom_code(code: &str) -> Option<&'static str> {
    KEY_NAME_DOM_CODES
        .iter()
        .find(|(_, c)| *c == code)
        .map(|(name, _)| *name)
}

impl Mapping {
    /// The browser play page's keyboard layout.
    ///
    /// A second *named* layout rather than a host-side override table: both
    /// hosts still read their bindings from here, so there is exactly one
    /// place a binding is written down and the drift gate can compare the two.
    ///
    /// It differs from [`Default`] because the web page binds `WASD` to the
    /// d-pad, which the desktop layout spends on Triangle / Circle / R1. A
    /// `HashMap<key, button>` cannot hold both `S -> Down` and `S -> Circle`,
    /// so the two layouts are genuinely distinct rather than one being a patch
    /// over the other. The face buttons move to `Z` / `X` / `C` / `V` and the
    /// shoulders to `Q` / `E`, which is what the page's hand-written table
    /// used before it was retired.
    ///
    /// ```text
    /// Arrow keys, WASD          -> D-pad
    /// Z                         -> Cross      X -> Circle
    /// C                         -> Triangle   V -> Square
    /// Q -> L1   E -> R1   1 -> L2   2 -> R2
    /// Enter, Space              -> Start
    /// RShift                    -> Select
    /// ```
    pub fn web_default() -> Self {
        let mut b = HashMap::new();
        for (key, btn) in [
            ("Up", "Up"),
            ("Down", "Down"),
            ("Left", "Left"),
            ("Right", "Right"),
            // WASD alongside the arrows - both reach the same four bits.
            ("W", "Up"),
            ("A", "Left"),
            ("S", "Down"),
            ("D", "Right"),
            ("Z", "Cross"),
            ("X", "Circle"),
            ("C", "Triangle"),
            ("V", "Square"),
            ("Q", "L1"),
            ("E", "R1"),
            ("1", "L2"),
            ("2", "R2"),
            // Start takes Enter and Space on both hosts - see `Mapping::default`.
            ("Enter", "Start"),
            ("Space", "Start"),
            ("RShift", "Select"),
        ] {
            b.insert(key.to_string(), btn.to_string());
        }
        Self {
            bindings: b,
            gamepad: crate::gamepad::GamepadMapping::web_default(),
        }
    }

    /// Look up which [`PadButton`] `key_name` is bound to, if any.
    pub fn pad_button_for_key(&self, key_name: &str) -> Option<PadButton> {
        let btn_name = self.bindings.get(key_name)?;
        PadButton::from_name(btn_name)
    }

    /// The key a prompt should name for pad button `button_name` (`"Circle"`,
    /// `"Start"`, ...), or `None` when nothing is bound to it.
    ///
    /// A host prints this rather than a hand-typed key letter so a key hint
    /// follows a rebind (and the layout the host actually runs). When several
    /// keys share a button (Start takes Enter and Space) the alphabetically
    /// first name is returned, so the label is stable across calls.
    pub fn key_label_for_button(&self, button_name: &str) -> Option<&str> {
        self.bindings
            .iter()
            .filter(|(_, btn)| btn.as_str() == button_name)
            .map(|(key, _)| key.as_str())
            .min()
            .map(key_label)
    }

    /// What a prompt names for pad button `button` (`"Cross"`): the key
    /// [`Self::key_label_for_button`] gives, or - while a controller was the
    /// last thing pressed (`pad`) - the button on it that drives `button`,
    /// in the labels it is shown with (`"A"`, `"Cross"`). A pad whose buttons
    /// arrive in its driver's order says nothing about which is which, so its
    /// prompt keeps the game's own name for the button (Key Config numbers
    /// them, `"Btn 3"`). `None` when nothing is bound to it on that device.
    pub fn prompt_label(
        &self,
        button: &str,
        pad: Option<crate::gamepad::PadStyle>,
    ) -> Option<String> {
        match pad {
            None => self.key_label_for_button(button).map(str::to_string),
            Some(style) => {
                let want = PadButton::from_name(button)?;
                match style.space {
                    crate::gamepad::ButtonSpace::Standard => {
                        self.gamepad.label_for(style.space, want, style.glyphs)
                    }
                    crate::gamepad::ButtonSpace::Raw => {
                        (!self.gamepad.indices_for(style.space, want).is_empty())
                            .then(|| button.to_string())
                    }
                }
            }
        }
    }

    /// This mapping as `(KeyboardEvent.code, pad bit)` pairs, sorted by code.
    ///
    /// The shape a browser host wants: its keydown handler has a `code` and
    /// needs a bit. Bindings whose key name has no DOM code
    /// ([`dom_code_for_key_name`]) or whose button name does not parse are
    /// dropped rather than guessed.
    ///
    /// Sorted so the serialisation is stable - a page that caches this must
    /// not see it reorder between calls.
    pub fn dom_code_bindings(&self) -> Vec<(&'static str, u16)> {
        let mut out: Vec<(&'static str, u16)> = self
            .bindings
            .iter()
            .filter_map(|(key, btn)| {
                Some((
                    dom_code_for_key_name(key)?,
                    PadButton::from_name(btn)?.mask(),
                ))
            })
            .collect();
        out.sort_unstable();
        out
    }

    /// Load from a TOML file, falling back to [`Default`] if the file is
    /// absent or unparseable.
    pub fn load_or_default(path: &Path) -> Self {
        let Ok(text) = std::fs::read_to_string(path) else {
            return Self::default();
        };
        let mut m: Self = toml::from_str(&text).unwrap_or_default();
        m.gamepad.adopt_driver_order();
        m
    }

    /// Persist to a TOML file. Creates parent directories as needed. The
    /// text goes into a file beside it that is then renamed over it, so a
    /// full disk leaves the old bindings whole: a file cut short does not
    /// parse, and [`Self::load_or_default`] answers it with the defaults.
    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(parent) = path.parent()
            && !parent.as_os_str().is_empty()
        {
            std::fs::create_dir_all(parent)?;
        }
        let text = toml::to_string(self)?;
        // A link keeps pointing at the file it names.
        let path = std::fs::canonicalize(path).unwrap_or_else(|_| path.to_path_buf());
        let mut staging = path.as_os_str().to_owned();
        staging.push(".tmp");
        let staging = std::path::PathBuf::from(staging);
        std::fs::write(&staging, text)
            .and_then(|()| std::fs::rename(&staging, &path))
            .inspect_err(|_| {
                let _ = std::fs::remove_file(&staging);
            })?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    /// The controller table rides in the same file as the keys: a rebind
    /// round-trips, and a file written before it existed loads the default
    /// controller layout under its own keys.
    /// A direction held on the card screen steps on the press, then on the
    /// pump's pulse: nothing for 32 vsyncs, every 8th after.
    #[test]
    fn the_card_screen_repeats_on_the_pumps_pulse() {
        let down = PadButton::Down.mask();
        let mut input = InputState::new();
        let mut fired = Vec::new();
        for f in 0..64 {
            input.pump_held(down);
            if input.card_screen_edge(if f == 0 { down } else { 0 }, true) != 0 {
                fired.push(f);
            }
        }
        assert_eq!(fired[0], 0);
        assert!((31..40).contains(&fired[1]), "{fired:?}");
        assert!(fired[1..].windows(2).all(|w| w[1] - w[0] == 8), "{fired:?}");
    }

    /// The old file is replaced whole, never written over in place: its
    /// bytes are still there under a second name.
    #[test]
    fn a_save_never_leaves_the_bindings_cut_short() {
        let dir = std::env::temp_dir().join(format!("legaia-bindings-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let (path, before) = (dir.join("input.toml"), dir.join("before.toml"));
        super::Mapping::default().save(&path).unwrap();
        let old = std::fs::read(&path).unwrap();
        std::fs::hard_link(&path, &before).unwrap();
        let mut m = super::Mapping::default();
        m.bindings.insert("F1".into(), "Cross".into());
        m.save(&path).unwrap();
        assert_eq!(std::fs::read(&before).unwrap(), old);
        assert_eq!(super::Mapping::load_or_default(&path).bindings, m.bindings);
        assert_eq!(std::fs::read_dir(&dir).unwrap().count(), 2);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    /// A file from before the desktop read unnamed pads gets the desktop's
    /// guess for them; a rebound table stays.
    #[test]
    fn an_old_bindings_file_gets_the_drivers_button_order() {
        use crate::gamepad::{ButtonSpace, STANDARD_BUTTONS};
        let path = std::env::temp_dir().join(format!("legaia-raw-{}.toml", std::process::id()));
        let raw = |m: &super::Mapping, i| m.gamepad.button_for(ButtonSpace::Raw, i);
        let mut m = super::Mapping::default();
        for (slot, b) in m.gamepad.raw_buttons.iter_mut().zip(STANDARD_BUTTONS) {
            *slot = b.name().to_string();
        }
        m.save(&path).unwrap();
        let back = super::Mapping::load_or_default(&path);
        assert_eq!(raw(&back, 0), Some(PadButton::Square));
        assert_eq!(back.gamepad, super::Mapping::default().gamepad);
        m.gamepad.bind(ButtonSpace::Raw, 9, PadButton::Select);
        m.save(&path).unwrap();
        let back = super::Mapping::load_or_default(&path);
        assert_eq!(raw(&back, 0), Some(PadButton::Cross));
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn the_controller_table_is_saved_with_the_keys() {
        use crate::gamepad::{ButtonSpace, GamepadMapping};
        let mut m = super::Mapping::default();
        m.gamepad.bind(ButtonSpace::Standard, 2, PadButton::Cross);
        m.gamepad.stick_dpad = false;
        let text = toml::to_string(&m).unwrap();
        let back: super::Mapping = toml::from_str(&text).unwrap();
        assert_eq!(back.gamepad, m.gamepad);
        assert_eq!(back.bindings, m.bindings);
        let old: super::Mapping = toml::from_str("[bindings]\nZ = \"Circle\"\n").unwrap();
        assert_eq!(old.gamepad, GamepadMapping::default());
        assert_eq!(old.pad_button_for_key("Z"), Some(PadButton::Circle));
    }

    /// A prompt names the key, or - after a controller press - the button on
    /// that controller, following a rebind of either.
    #[test]
    fn a_prompt_names_the_device_pressed_last() {
        use crate::gamepad::{ButtonSpace, GlyphSet, PadStyle};
        let mut m = super::Mapping::default();
        assert_eq!(m.prompt_label("Cross", None).as_deref(), Some("Z"));
        let ps = PadStyle {
            glyphs: GlyphSet::PlayStation,
            space: ButtonSpace::Standard,
        };
        assert_eq!(m.prompt_label("Cross", Some(ps)).as_deref(), Some("Cross"));
        let xbox = PadStyle {
            glyphs: GlyphSet::Xbox,
            ..ps
        };
        let raw = PadStyle {
            space: ButtonSpace::Raw,
            ..xbox
        };
        assert_eq!(m.prompt_label("Cross", Some(raw)).as_deref(), Some("Cross"));
        assert_eq!(m.prompt_label("Circle", Some(xbox)).as_deref(), Some("B"));
        m.gamepad.bind(ButtonSpace::Standard, 3, PadButton::Circle);
        assert_eq!(m.prompt_label("Circle", Some(xbox)).as_deref(), Some("Y"));
        assert_eq!(m.prompt_label("Nope", Some(xbox)), None);
    }

    /// A key hint names the key the layout really binds: the web layout's
    /// Triangle is `C`, its Start the first of Enter / Space, and an unbound
    /// button has no label.
    #[test]
    fn key_label_follows_the_layout() {
        let web = super::Mapping::web_default();
        assert_eq!(web.key_label_for_button("Triangle"), Some("C"));
        assert_eq!(web.key_label_for_button("Circle"), Some("X"));
        assert_eq!(web.key_label_for_button("Start"), Some("Enter"));
        let native = super::Mapping::default();
        assert_eq!(native.key_label_for_button("Triangle"), Some("A"));
        let mut empty = native.clone();
        empty.bindings.clear();
        assert_eq!(empty.key_label_for_button("Start"), None);
        let mut punct = native.clone();
        punct.bindings.clear();
        punct.bindings.insert("Semicolon".into(), "Start".into());
        assert_eq!(punct.key_label_for_button("Start"), Some(";"));
    }

    /// Every bindable key reads as something other than its raw name where
    /// the raw name is a word for a symbol, and no two keys read the same.
    #[test]
    fn every_bindable_key_has_a_distinct_label() {
        let labels: std::collections::HashSet<&str> = KEY_NAME_DOM_CODES
            .iter()
            .map(|(n, _)| super::key_label(n))
            .collect();
        assert_eq!(
            labels.len(),
            KEY_NAME_DOM_CODES.len(),
            "two keys read alike"
        );
        assert_eq!(super::key_label("LBracket"), "[");
        assert_eq!(super::key_label("NumEnter"), "Num Enter");
        assert_eq!(super::key_label("Z"), "Z");
        for (name, _) in KEY_NAME_DOM_CODES {
            let l = super::key_label(name);
            assert!(l.is_ascii() && !l.is_empty(), "{name} -> {l:?}");
        }
    }

    /// A key pressed and released between two frames still reaches the
    /// first tick of the next frame as a held bit - one press edge - and is
    /// gone by the following frame; a key still held is unchanged.
    #[test]
    fn a_sub_frame_tap_lands_on_exactly_one_tick() {
        let mut latch = PadTapLatch::default();
        let cross = PadButton::Cross.mask();
        latch.press(cross);
        // Released before the frame: `held` no longer carries it.
        let mut st = InputState::default();
        st.set_pad(latch.take_frame(0).first);
        assert!(st.just_pressed(PadButton::Cross), "the tap is an edge");
        st.set_pad(latch.take_frame(0).first);
        assert!(!st.pressed(PadButton::Cross), "and only for one tick");
        // A held key passes through untouched.
        assert_eq!(latch.take_frame(cross).first, cross);
    }

    /// A button let go and pressed again between two frames is up for one
    /// frame and pressed on the next, whichever way it ends; a release or a
    /// press alone reaches the frame it was made in. The page's own rows
    /// (`crates/web-play/tests/page_pad_taps.rs`).
    #[test]
    fn a_release_and_press_between_two_frames_is_a_press_of_its_own() {
        let cross = PadButton::Cross.mask();
        let words = |l: &mut PadTapLatch, held| {
            let f = l.take_frame(held);
            (f.first, f.rest)
        };
        let mut l = PadTapLatch::default();
        l.press(cross);
        assert_eq!(words(&mut l, cross), (cross, cross), "pressed and held");
        l.release(cross);
        l.press(cross);
        assert_eq!(words(&mut l, cross), (0, 0), "up for a frame");
        assert_eq!(words(&mut l, cross), (cross, cross), "then pressed");
        assert_eq!(words(&mut l, cross), (cross, cross), "and held");
        l.release(cross);
        assert_eq!(words(&mut l, 0), (0, 0), "let go");
        // Tapped twice, a frame apart: two presses with a frame up between.
        l.press(cross);
        l.release(cross);
        assert_eq!(words(&mut l, 0), (cross, 0));
        l.press(cross);
        l.release(cross);
        assert_eq!(words(&mut l, 0), (0, 0));
        assert_eq!(words(&mut l, 0), (cross, 0));
        assert_eq!(words(&mut l, 0), (0, 0));
        // A second key of the button joins the one held: no new press.
        l.press(cross);
        l.take_frame(cross);
        l.press(cross);
        assert_eq!(words(&mut l, cross), (cross, cross));
    }

    /// A redraw that runs no tick gives its words back for the one that does.
    #[test]
    fn a_frame_without_a_tick_keeps_its_presses() {
        let (cross, up) = (PadButton::Cross.mask(), PadButton::Up.mask());
        let mut l = PadTapLatch::default();
        l.press(cross);
        l.take_frame(cross);
        l.release(cross);
        l.press(cross | up);
        let before = l;
        let f = l.take_frame(cross);
        assert_eq!(f.first, up);
        l.untake(before, f.first);
        assert_eq!(l, before, "nothing was spent");
        l.take_frame(cross);
        assert_eq!(l.take_frame(cross).first, cross, "the press again");
        // A tap the screen now up does not take is dropped.
        l.press(up);
        let before = l;
        l.take_frame(cross);
        l.untake(before, 0);
        assert_eq!(l.take_frame(cross).first, cross);
    }

    use super::*;
    use crate::retail_pad::{PadReport, REPEAT_PERIOD, REPEAT_WINDOW};

    /// Every key the default layout binds must have a DOM code, or a browser
    /// host reading [`Mapping::dom_code_bindings`] silently loses that button,
    /// which is how Select and the four shoulder buttons came to be
    /// unreachable on the play page in the first place.
    #[test]
    fn the_default_layout_survives_the_round_trip_to_dom_codes() {
        let m = Mapping::default();
        let dom = m.dom_code_bindings();
        assert_eq!(
            dom.len(),
            m.bindings.len(),
            "a default binding was dropped on the way to DOM codes: {:?}",
            m.bindings
                .keys()
                .filter(|k| dom_code_for_key_name(k).is_none())
                .collect::<Vec<_>>()
        );

        // Every distinct pad button of the 14-key layout is reachable, and
        // each code carries exactly the bit the native side resolves.
        for (key, btn) in &m.bindings {
            let code = dom_code_for_key_name(key).expect("default key has a code");
            let want = PadButton::from_name(btn)
                .expect("default button parses")
                .mask();
            assert_eq!(
                dom.iter().find(|(c, _)| *c == code).map(|(_, b)| *b),
                Some(want),
                "{key} ({code}) must carry {btn}"
            );
        }

        // Two keys must never collide onto one code: a browser handler keys
        // on the code alone and would resolve the wrong button.
        let mut codes: Vec<&str> = dom.iter().map(|(c, _)| *c).collect();
        codes.sort_unstable();
        let before = codes.len();
        codes.dedup();
        assert_eq!(before, codes.len(), "two key names share one DOM code");
    }

    /// The vocabulary is one name per key and one key per name, carries every
    /// letter but the four option hotkeys and the whole digit row, and leaves
    /// the window's own keys (function keys, navigation block, `Esc`, `Tab`,
    /// `Backspace`, the modifiers, `/`, `\`, `` ` ``) out.
    #[test]
    fn the_vocabulary_takes_every_key_but_the_hosts_own() {
        let names: std::collections::HashSet<&str> =
            KEY_NAME_DOM_CODES.iter().map(|(n, _)| *n).collect();
        let codes: std::collections::HashSet<&str> =
            KEY_NAME_DOM_CODES.iter().map(|(_, c)| *c).collect();
        assert_eq!(names.len(), KEY_NAME_DOM_CODES.len(), "a name repeats");
        assert_eq!(codes.len(), KEY_NAME_DOM_CODES.len(), "a code repeats");
        for c in 'A'..='Z' {
            let bindable = key_name_for_dom_code(&format!("Key{c}")).is_some();
            assert_eq!(bindable, !"IRTY".contains(c), "letter {c}");
        }
        for d in 0..10 {
            assert!(key_name_for_dom_code(&format!("Digit{d}")).is_some());
            assert!(key_name_for_dom_code(&format!("Numpad{d}")).is_some());
        }
        for own in [
            "F1",
            "F5",
            "F11",
            "F12",
            "Escape",
            "Tab",
            "Backspace",
            "Delete",
            "Home",
            "End",
            "Insert",
            "PageUp",
            "PageDown",
            "PrintScreen",
            "ControlLeft",
            "ControlRight",
            "AltLeft",
            "AltRight",
            "MetaLeft",
            "Slash",
            "Backslash",
            "Backquote",
        ] {
            assert_eq!(key_name_for_dom_code(own), None, "{own}");
        }
    }

    /// The bindings the browser pages used to hardcode, pinned against the
    /// engine default. These are the four that disagreed key-for-key.
    #[test]
    fn the_web_disagreements_resolve_to_the_native_meaning() {
        let dom = Mapping::default().dom_code_bindings();
        let bit = |code: &str| dom.iter().find(|(c, _)| *c == code).map(|(_, b)| *b);
        assert_eq!(bit("KeyZ"), Some(PadButton::Cross.mask()));
        assert_eq!(bit("KeyX"), Some(PadButton::Square.mask()), "not Circle");
        assert_eq!(bit("KeyS"), Some(PadButton::Circle.mask()), "not Down");
        assert_eq!(bit("KeyA"), Some(PadButton::Triangle.mask()), "not Left");
        // Absent from every hand-maintained page table.
        assert_eq!(bit("ShiftRight"), Some(PadButton::Select.mask()));
        assert_eq!(bit("KeyQ"), Some(PadButton::L1.mask()));
        assert_eq!(bit("KeyW"), Some(PadButton::R1.mask()));
        assert_eq!(bit("Digit1"), Some(PadButton::L2.mask()));
        assert_eq!(bit("Digit2"), Some(PadButton::R2.mask()));
    }

    /// The web layout walks on `WASD` *and* the arrows, and moves the four
    /// face buttons off the keys that costs.
    ///
    /// This is the property the browser page would otherwise lose by reading
    /// [`Mapping::default`]: that layout spends `A` / `S` / `W` on Triangle /
    /// Circle / R1, so a page reading it walks on the arrow keys only. Pinned
    /// because "the d-pad still works, just not on the keys everyone reaches
    /// for" is exactly the kind of regression a passing test suite hides.
    #[test]
    fn the_web_layout_walks_on_wasd_and_the_arrows() {
        let dom = Mapping::web_default().dom_code_bindings();
        let bit = |code: &str| dom.iter().find(|(c, _)| *c == code).map(|(_, b)| *b);

        for (wasd, arrow, button) in [
            ("KeyW", "ArrowUp", PadButton::Up),
            ("KeyA", "ArrowLeft", PadButton::Left),
            ("KeyS", "ArrowDown", PadButton::Down),
            ("KeyD", "ArrowRight", PadButton::Right),
        ] {
            assert_eq!(bit(wasd), Some(button.mask()), "{wasd} must walk");
            assert_eq!(bit(arrow), Some(button.mask()), "{arrow} must walk too");
        }

        // The face buttons the desktop layout parks on A/S/W live elsewhere.
        assert_eq!(bit("KeyZ"), Some(PadButton::Cross.mask()));
        assert_eq!(bit("KeyX"), Some(PadButton::Circle.mask()));
        assert_eq!(bit("KeyC"), Some(PadButton::Triangle.mask()));
        assert_eq!(bit("KeyV"), Some(PadButton::Square.mask()));
        // Shoulders and Select, which no hand-written page table ever had.
        assert_eq!(bit("KeyQ"), Some(PadButton::L1.mask()));
        assert_eq!(bit("KeyE"), Some(PadButton::R1.mask()));
        assert_eq!(bit("ShiftRight"), Some(PadButton::Select.mask()));

        // Same no-collision rule as the desktop layout: a browser handler
        // keys on the code alone, so one code must mean one button.
        let mut codes: Vec<&str> = dom.iter().map(|(c, _)| *c).collect();
        codes.sort_unstable();
        let before = codes.len();
        codes.dedup();
        assert_eq!(before, codes.len(), "two key names share one DOM code");
    }

    /// Start answers to Enter *and* Space, on every host, and Space survives
    /// the trip through the browser vocabulary.
    ///
    /// Two keys on one button is the shape `key_name -> button_name` already
    /// supports; the risk is not the mapping but the bridge, since a key the
    /// browser has no `KeyboardEvent.code` for is silently dropped from
    /// `dom_code_bindings` - which is how a binding can be live on the desktop
    /// build and absent in the tab with nothing in either file to show it.
    #[test]
    fn start_answers_to_both_enter_and_space_on_both_hosts() {
        for m in [Mapping::default(), Mapping::web_default()] {
            for key in ["Enter", "Space"] {
                assert_eq!(
                    m.pad_button_for_key(key),
                    Some(PadButton::Start),
                    "{key} must be Start"
                );
            }
            let dom = m.dom_code_bindings();
            for code in ["Enter", "Space"] {
                assert!(
                    dom.iter()
                        .any(|(c, b)| *c == code && *b == PadButton::Start.mask()),
                    "{code} must reach the browser table as Start"
                );
            }
        }
    }

    /// A rebinding to a key the browser has no code for is dropped, not
    /// guessed at - and the rest of the table still resolves.
    #[test]
    fn a_desktop_only_rebinding_is_dropped_rather_than_guessed() {
        let mut m = Mapping::default();
        m.bindings.insert("F13".into(), "Cross".into());
        let dom = m.dom_code_bindings();
        assert_eq!(dom.len(), m.bindings.len() - 1);
        assert!(
            dom.iter()
                .any(|(c, b)| *c == "KeyZ" && *b == PadButton::Cross.mask())
        );
    }

    /// Driving from raw reports must produce the same edge queries as the
    /// packed-mask path, so wiring the retail pump in changes nothing for
    /// existing callers.
    #[test]
    fn raw_reports_feed_the_same_edge_queries_as_a_packed_mask() {
        let mut s = InputState::new();
        let cross = PadReport::digital(PadButton::Cross.mask());
        s.set_pad_reports(&cross, &PadReport::DISCONNECTED, false, 1);
        assert!(s.just_pressed(PadButton::Cross));
        assert_eq!(s.pad(), PadButton::Cross.mask());
        s.set_pad_reports(&cross, &PadReport::DISCONNECTED, false, 1);
        assert!(s.pressed(PadButton::Cross) && !s.just_pressed(PadButton::Cross));
        s.set_pad_reports(&PadReport::DISCONNECTED, &PadReport::DISCONNECTED, false, 1);
        assert!(s.just_released(PadButton::Cross));
    }

    /// The retail pump carries state the packed path cannot: a button held
    /// for the whole 32-vsync window pulses the auto-repeat, and the window
    /// is counted in VSYNCS, so a cadence of 2 reaches it in half the ticks.
    #[test]
    fn a_typed_key_name_reads_in_the_tables_spelling() {
        assert_eq!(canonical_key_name("z"), Some("Z"));
        assert_eq!(canonical_key_name(" rshift "), Some("RShift"));
        assert_eq!(canonical_key_name("NumpadEnter"), Some("NumEnter"));
        assert_eq!(canonical_key_name("KeyQ"), Some("Q"));
        assert_eq!(canonical_key_name("Tab"), None);
        assert_eq!(
            canonical_key_name("T"),
            None,
            "an option hotkey is not bindable"
        );
        for (name, _) in KEY_NAME_DOM_CODES {
            assert_eq!(canonical_key_name(name), Some(name));
        }
    }

    #[test]
    fn the_auto_repeat_window_is_counted_in_vsyncs() {
        let up = PadReport::digital(PadButton::Up.mask());
        let mut fast = InputState::new();
        for _ in 0..REPEAT_WINDOW {
            fast.set_pad_reports(&up, &PadReport::DISCONNECTED, false, 1);
        }
        assert_eq!(
            fast.retail_pad().held_32,
            u32::from(PadButton::Up.mask()),
            "held across the whole window"
        );

        // At cadence 2 the same wall-clock span takes half the ticks.
        let mut slow = InputState::new();
        for _ in 0..(REPEAT_WINDOW / 2) {
            slow.set_pad_reports(&up, &PadReport::DISCONNECTED, false, 2);
        }
        assert_eq!(slow.retail_pad().held_32, fast.retail_pad().held_32);

        // And the repeat pulse rearms on the documented period.
        let mut pulses = 0;
        for _ in 0..(REPEAT_PERIOD * 4) {
            fast.set_pad_reports(&up, &PadReport::DISCONNECTED, false, 1);
            if fast.retail_pad().repeat_pulse != 0 {
                pulses += 1;
            }
        }
        assert_eq!(pulses, 4, "one pulse every REPEAT_PERIOD vsyncs");
    }

    /// The cursor auto-repeat reaches a host that hands over an assembled
    /// mask: a held direction re-fires, as that direction, and a held face
    /// button never does.
    #[test]
    fn the_cursor_repeat_follows_the_held_direction_on_the_mask_entry() {
        let mut s = InputState::new();
        let mut fired = Vec::new();
        for f in 0..30 {
            s.set_pad(PadButton::Down.mask());
            let r = s.take_menu_repeat();
            if r != 0 {
                assert_eq!(r, PadButton::Down.mask(), "frame {f}");
                fired.push(f);
            }
        }
        assert_eq!(fired, [20, 23, 26, 29]);
        let mut s = InputState::new();
        for _ in 0..60 {
            s.set_pad(PadButton::Cross.mask());
            assert_eq!(s.take_menu_repeat(), 0, "a held Cross repeats nothing");
        }
    }

    #[test]
    fn pressed_just_pressed_cycle() {
        let mut s = InputState::new();
        assert!(!s.pressed(PadButton::Cross));
        s.set_pad(PadButton::Cross.mask());
        assert!(s.pressed(PadButton::Cross));
        assert!(s.just_pressed(PadButton::Cross));
        // Second frame: held but no longer "just" pressed.
        s.set_pad(PadButton::Cross.mask());
        assert!(s.pressed(PadButton::Cross));
        assert!(!s.just_pressed(PadButton::Cross));
        // Release.
        s.set_pad(0);
        assert!(!s.pressed(PadButton::Cross));
        assert!(s.just_released(PadButton::Cross));
    }

    /// Under the retail pipeline a screen sees a confirm two ticks after its
    /// press and a cursor step three, each once.
    #[test]
    fn a_retail_screen_reads_a_confirm_two_ticks_on_and_a_step_three() {
        let mut s = InputState::default();
        let cross = PadButton::Cross.mask();
        let down = PadButton::Down.mask();
        let mut seen = Vec::new();
        for t in 0..8u16 {
            let held = if t == 1 { cross | down } else { 0 };
            s.pump_held(held);
            seen.push(s.retail_screen_edge(true, 0));
        }
        assert_eq!(
            seen[3], cross,
            "the confirm, two ticks after the press at 1"
        );
        assert_eq!(seen[4], down, "the step, three ticks after");
        assert!(
            seen.iter()
                .enumerate()
                .all(|(t, &e)| e == 0 || t == 3 || t == 4)
        );
    }

    /// A direction held under the retail pipeline steps again `0x14` vsyncs
    /// after its first step and then every third.
    #[test]
    fn a_held_direction_repeats_twenty_vsyncs_after_the_step_a_retail_screen_took() {
        for (lags, first) in [(true, 4), (false, 3)] {
            let mut s = InputState::default();
            let down = PadButton::Down.mask();
            let mut seen = Vec::new();
            for t in 0..40 {
                s.pump_held(if t >= 1 { down } else { 0 });
                if s.retail_screen_edge(lags, 0) & down != 0 {
                    seen.push(t);
                }
            }
            assert_eq!(seen[..4], [first, first + 20, first + 23, first + 26]);
        }
    }

    /// A held L1 confirms once, on the tick Cross does, whatever the cursor
    /// reads; a screen that keeps L1 for itself gets the button instead.
    #[test]
    fn a_held_l1_confirms_a_retail_screen_once() {
        let (l1, cross) = (PadButton::L1.mask(), PadButton::Cross.mask());
        for lags in [true, false] {
            for (own, want) in [(0, cross), (l1, l1)] {
                let mut s = InputState::default();
                let mut first = None;
                let mut crosses = 0;
                for t in 0..60 {
                    s.pump_held(if t >= 1 { l1 } else { 0 });
                    let e = s.retail_screen_edge(lags, own);
                    if e != 0 && first.is_none() {
                        first = Some((t, e));
                    }
                    crosses += u32::from(e & cross != 0);
                }
                let late = u16::from(lags && own != 0);
                assert_eq!(first, Some((3 + late, want)), "lags {lags} own {own:#x}");
                assert_eq!(crosses, u32::from(own == 0));
            }
        }
    }

    /// L1 is in the confirm mask and L2 in the cancel mask.
    #[test]
    fn the_shoulder_buttons_of_the_masks_confirm_and_cancel() {
        let mut s = InputState::new();
        s.set_pad(PadButton::L1.mask());
        assert!(s.confirm_pressed() && !s.cancel_pressed());
        s.set_pad(PadButton::L1.mask() | PadButton::L2.mask());
        assert!(!s.confirm_pressed() && s.cancel_pressed());
        assert_eq!(
            crate::pad::fold_mask_buttons(PadButton::L1.mask()),
            PadButton::L1.mask() | PadButton::Cross.mask()
        );
        assert_eq!(
            crate::pad::fold_mask_buttons(PadButton::R1.mask()),
            PadButton::R1.mask()
        );
    }

    #[test]
    fn mask_of_combines_buttons() {
        let m = InputState::mask_of([PadButton::Up, PadButton::Cross]);
        assert_eq!(m, PadButton::Up.mask() | PadButton::Cross.mask());
    }

    #[test]
    fn field_actions_dpad_overrides_idle_stick() {
        let mut s = InputState::new();
        s.set_pad(PadButton::Right.mask());
        let a = FieldActions::new(&s);
        assert_eq!(a.move_x(), 127);
        assert_eq!(a.move_y(), 0);
    }

    #[test]
    fn field_actions_stick_overrides_dpad_when_stronger() {
        let mut s = InputState::new();
        s.set_pad(PadButton::Right.mask());
        // The d-pad already set x = +127. A stronger stick reading would
        // need to be >127; clamp prevents anything stronger so test the
        // "weaker dpad, no stick" path instead.
        s.set_lstick((50, 0));
        let a = FieldActions::new(&s);
        assert_eq!(a.move_x(), 127);
    }

    #[test]
    fn field_actions_stick_only() {
        let mut s = InputState::new();
        s.set_lstick((-80, 60));
        let a = FieldActions::new(&s);
        assert_eq!(a.move_x(), -80);
        assert_eq!(a.move_y(), 60);
    }

    #[test]
    fn pad_button_round_trips_name() {
        for btn in [
            PadButton::Cross,
            PadButton::Circle,
            PadButton::Start,
            PadButton::L1,
            PadButton::R2,
        ] {
            assert_eq!(PadButton::from_name(btn.name()), Some(btn));
        }
    }

    #[test]
    fn mapping_default_z_is_cross() {
        let m = Mapping::default();
        assert_eq!(m.pad_button_for_key("Z"), Some(PadButton::Cross));
        assert_eq!(m.pad_button_for_key("Up"), Some(PadButton::Up));
        assert_eq!(m.pad_button_for_key("Enter"), Some(PadButton::Start));
    }

    #[test]
    fn mapping_unknown_key_returns_none() {
        let m = Mapping::default();
        assert_eq!(m.pad_button_for_key("F13"), None);
    }

    #[test]
    fn mapping_toml_round_trip() {
        let m = Mapping::default();
        let text = toml::to_string(&m).expect("serialize");
        let m2: Mapping = toml::from_str(&text).expect("deserialize");
        assert_eq!(m2.pad_button_for_key("Z"), Some(PadButton::Cross));
        assert_eq!(m2.bindings.len(), m.bindings.len());
    }

    #[test]
    fn confirm_and_cancel_use_just_pressed() {
        let mut s = InputState::new();
        s.set_pad(PadButton::Cross.mask());
        let a = FieldActions::new(&s);
        assert!(a.confirm());
        assert!(!a.cancel());
        // Hold - confirm fires only on the press edge.
        s.set_pad(PadButton::Cross.mask());
        let a = FieldActions::new(&s);
        assert!(!a.confirm());
    }
}
