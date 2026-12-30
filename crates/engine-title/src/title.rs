//! Title screen state machine.
//!
//! Drives the boot-time UI: the title washes in from white on its menu
//! (New Game / Continue), then hands off to either field boot or
//! save-select. Engines render via the existing renderer text overlay;
//! audio host fires the title-music BGM through the BGM director.
//!
//! ## States
//!
//! - [`TitlePhase::MainMenu`] - the NEW GAME / CONTINUE rows. Up / Down move
//!   the cursor; Start, L1 or Cross confirms. A title that opens through
//!   retail's entry reads no input until its white wash is spent
//!   ([`TitleSession::entry_wash_level`]).
//! - [`TitlePhase::Attract`] - the opening movie owns the screen.
//! - [`TitlePhase::Done`] - the player chose; engine inspects
//!   [`TitleSession::outcome`].
//!
//! Engines run [`TitleSession::tick`] each frame and react to the
//! returned [`TitleEvent`]s (CursorMoved, MenuConfirmed, etc.). The
//! session is intentionally renderer-free - it knows only abstract phase
//! state, not pixel coordinates.
//!
//! ## What is retail's and what is the port's
//!
//! The menu runs retail's own law: [`TitleSession::tick`] packs its
//! booleans into the repacked pad word and steps
//! [`crate::title_overlay::TitleMenuState`], the port of the
//! title tick's `AttractIdle` (`0x10`) block. That gets both hosts the
//! retail cursor step + wrap, the `Start | L1 | Cross` confirm mask, the
//! `0x21` / `0x20` cue pair, and the attract countdown's input-freeze
//! band, from one kernel. So does the entry: `Init` -> `0x11`
//! `AttractDelay`, which drains the white wash -> `0x10` `AttractIdle`,
//! after the logos, after the attract movie and after a party wipe alike.
//! The strip table carries a PRESS START BUTTON record, but the tick never
//! draws it, and there is no prompt in front of the menu.
//!
//! Notes on the graph, and what is the port's own:
//!
//! - The menu's attract countdown runs from the moment `AttractIdle` is up.
//!   Its last sixteen frames read no pad, dim the card and take the audio
//!   level down with it ([`TitleSession::card_shade`],
//!   [`TitleSession::music_level`]).
//!   The sub-mode **word** is `0x801F0204`
//!   (`0x801DD920` / `0x801DD97C` are the *instruction* addresses of the
//!   two stores), and the `0x02` arm is unreachable on retail because
//!   `init.pak` raises the entry word `_DAT_8007BB00` at `0x801CEB84`
//!   and the tick's shared epilogue rewrites `0x02` to `0x10` again at
//!   `0x801DFEF8`. The "`0x02 -> 0x14` is the default graph" reading is
//!   falsified; the executable graph is
//!   [`crate::title_overlay::TitleTickState`].
//! - `continue_enabled` skipping the CONTINUE row has no retail
//!   counterpart - retail always lets the row be picked and lets the
//!   save screen say "No data". The shipped front end
//!   ([`TitleSession::for_front_end`]) keeps every row live; only the
//!   synthetic [`TitleSession::without_save_data`] driver skips it.
//! - The attract countdown is **opt-in per host**
//!   ([`TitleSession::attract_enabled`]), because a host with no movie
//!   destination would freeze input for the last sixteen frames of every
//!   idle period and then do nothing. Both shipped hosts now set it: the
//!   native window plays `fmv_id 0` through its windowed MDEC path, and
//!   the browser play page enters the same [`TitlePhase::Attract`] and
//!   finishes it immediately (the play page has no STR/MDEC playback -
//!   the deviation its `play_cutscene` module already documents). With
//!   the flag off the session is bit-identical to a session with no
//!   countdown at all.

/// Phase of the title state machine.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitlePhase {
    MainMenu {
        cursor: u8,
    },
    /// The attract countdown underflowed and the screen belongs to the
    /// opening movie. Retail's `AttractIdle` arm zeroes `_DAT_8007BA78`
    /// and writes master game mode `0x1A` (`0x801DDCE8` / `0x801DDCF0`),
    /// so `fmv_id` is always `0`. `playing` is set once a host has picked
    /// the movie up; [`TitleSession::finish_attract`] returns to the menu
    /// the way retail's re-entry does (`Init` with the entry word at
    /// `2`, which still takes the `0x11` -> `0x10` arm).
    Attract {
        fmv_id: i16,
        playing: bool,
    },
    Done(TitleOutcome),
}

/// Final outcome of the title session.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleOutcome {
    NewGame,
    /// Player picked Continue - engines drop into save-select.
    Continue,
    /// Player opened the Options panel - engines push the menu.
    Options,
}

/// Per-frame input bundle.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct TitleInput {
    /// Up / Down: the frame's press or the pad pump's auto-repeat pulse
    /// (retail ORs the two words, `0x801DD3F8..0x801DD40C`).
    pub up: bool,
    pub down: bool,
    pub cross: bool,
    pub start: bool,
    /// Any button at all is held this frame: it re-arms the attract
    /// countdown (`_DAT_8007B850`, `0x801DDC74`).
    pub held: bool,
}

/// Events emitted per `tick` call. Engines fold these into HUD blips
/// and audio-cue triggers.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleEvent {
    /// Cursor moved in the main menu.
    CursorMoved { row: u8 },
    /// Player confirmed a menu row.
    MenuConfirmed { row: u8 },
    /// Player picked New Game.
    NewGameSelected,
    /// Player picked Continue.
    ContinueSelected,
    /// Player picked Options.
    OptionsSelected,
    /// The attract countdown underflowed - retail's hand-off to master
    /// game mode `0x1A` (the opening movie). Only ever emitted with
    /// [`TitleSession::attract_enabled`] set; see the module docs for why
    /// it is off by default.
    AttractTimeout,
}

/// Title screen state machine.
#[derive(Debug, Clone)]
pub struct TitleSession {
    phase: TitlePhase,
    /// Number of menu rows. Default 2 (New Game / Continue). Retail
    /// only carries those two rows; Options is reached through the
    /// in-game field menu, not from the title screen.
    rows: u8,
    /// Set to `false` if no save data is present - disables the Continue
    /// row in the menu.
    pub continue_enabled: bool,
    /// Retail's title-menu state: the row counter, the attract countdown
    /// and the last cue. Stepped once per frame in [`Self::tick`].
    menu: crate::title_overlay::TitleMenuState,
    /// Whether the attract countdown may fire. Off by default and set by
    /// each host for itself; both shipped hosts set it. See the module
    /// docs for why it is not on by default.
    pub attract_enabled: bool,
    /// Retail's own front-end tick state, stepped alongside the session so
    /// the host can ask which sub-mode of `FUN_801DD35C` the title is in.
    ///
    /// It is seeded the way retail seeds it - by **raising the entry word**
    /// `_DAT_8007BB00` and running `Init`, not by writing a sub-mode - so
    /// the boot lands in `0x11` `AttractDelay` and then `0x10`
    /// `AttractIdle`, which is what a cold-boot capture sees.
    tick: crate::title_overlay::TitleTickState,
    /// The entry wash `_DAT_8007BAB4` of a title entered through CARD INIT:
    /// the level the `AttractDelay` arm drains by `8` a frame while the
    /// tick's head draws it as an additive white quad. `0` on a title that
    /// opened without one.
    entry_wash: i32,
    /// The audio level the last tick stored ([`Self::music_level`]).
    level: Option<u8>,
    /// Whether the disc reads around the attract movie hold the screen as
    /// long as retail's do ([`Self::set_load_holds`]).
    load_holds: bool,
    /// Frames of black left ahead of the attract movie's first picture.
    movie_wait: u16,
    /// Frames of white left behind the attract movie, ahead of the wash.
    card_init_wait: u16,
}

/// Black vsyncs between the frame that stores mode `0x1A` and the attract
/// movie's start: the movie overlay's read, the file lookup and the seek. A
/// PCSX-Redux film of the title left alone reads mode `0x1A` from row `946`
/// and shows the movie's third picture on row `1020`, which puts the start of
/// its track on row `1006` (`movie_frame_at`'s picture lag and two frames).
///
/// REF: FUN_801CEA3C, FUN_801CF098
pub const ATTRACT_MOVIE_WAIT_VSYNCS: u16 = 59;

/// Vsyncs of game mode `0x16`, CARD INIT, behind the attract movie. The movie
/// dispatch leaves the whole frame white for it: its `fmv_id 0` arm clears
/// `0x1E0 x 0x1E8` with `0xFF, 0xFF, 0xFF` and raises the entry word to `2`
/// (`0x801CECE8..0x801CEDD0`). Played out and skipped alike, two films read
/// `102`, and open the title theme on the last.
///
/// REF: FUN_801CEA3C
pub const ATTRACT_CARD_INIT_VSYNCS: u16 = 102;

/// Vsyncs of game mode `0x17` behind it before the wash's level falls: the
/// title's overlay is resident, so its `Init` reads nothing. A film of the
/// level's word reads `0x100` on the mode's first two rows and `0xF8` on the
/// third.
pub const ATTRACT_TITLE_INIT_VSYNCS: u16 = 2;

/// The count the card's last picture ahead of the attract movie shows, plus
/// one. The arm that fires the movie clears both frame buffers at once
/// (`ClearImage` of `0x140 x 0x1E0`, `0x801DDD3C..0x801DDD60`) while the
/// pictures of the counts from here down are still on their way to the
/// display, so a retail film goes from the shade of count `2` to black.
///
/// REF: FUN_801DD35C
pub const ATTRACT_CLEARED_BELOW: i32 = 2;

impl TitleSession {
    pub fn new() -> Self {
        Self {
            phase: TitlePhase::MainMenu { cursor: 0 },
            rows: crate::title_overlay::TITLE_MENU_ROWS,
            continue_enabled: true,
            menu: crate::title_overlay::TitleMenuState::new(),
            attract_enabled: false,
            tick: Self::cold_boot_tick(),
            entry_wash: 0,
            level: None,
            load_holds: false,
            movie_wait: 0,
            card_init_wait: 0,
        }
    }

    /// Whether the disc reads around the attract movie hold the screen
    /// ([`ATTRACT_MOVIE_WAIT_VSYNCS`], [`ATTRACT_CARD_INIT_VSYNCS`]), as in
    /// the retail-faithful mode, or take no time.
    pub fn set_load_holds(&mut self, hold: bool) {
        self.load_holds = hold;
    }

    /// Whether this tick was CARD INIT's last behind the attract movie: it
    /// opens the title theme on it.
    pub fn theme_due(&self) -> bool {
        self.card_init_wait == ATTRACT_TITLE_INIT_VSYNCS + 1
    }

    /// The title as retail's front end enters it, opened on `row`: the menu
    /// coming up out of white, every row live, the attract countdown armed.
    ///
    /// Every entry is CARD INIT with the entry word raised - the boot after
    /// the logos, the return from the attract movie, MAIN INIT's wipe arm
    /// (`0x8003B5D0` / `0x8003B5E0`). The SCUS stager seeds the wash level
    /// `_DAT_8007BAB4` with `0x100` (`0x8002579C`), and the title tick
    /// `FUN_801DD35C` runs `Init` -> `0x11` `AttractDelay` -> `0x10`
    /// `AttractIdle`. Every frame's head draws the level, clamped to `0xFF`,
    /// as one additive white quad over the whole card
    /// (`FUN_80024EE4(0, 1, level * 0x10101)`, `0x801DD38C..0x801DD3E8`), and
    /// `AttractDelay` takes `8 * frame_scalar` off it (`0x801DDAD8..0x801DDAEC`),
    /// so the NEW GAME / CONTINUE menu comes up out of white over 32 frames
    /// and reads no button until the level is spent. PCSX-Redux films of a
    /// cold boot and of a wipe on `map01` both show it.
    ///
    /// `row` is the row counter `_DAT_8007B820` a host carries across titles
    /// in its `legaia_engine_mode::mode::ModeSeat::title_row`. Retail never
    /// resets the counter, so a later title opens on whichever row the last
    /// one held.
    ///
    // REF: FUN_801DD35C (the wash `0x801DD38C..0x801DD3E8`, AttractDelay `0x801DDA90..0x801DDB08`)
    pub fn for_front_end_at(row: u8) -> Self {
        let mut s = Self::for_front_end_returned(row);
        s.entry_wash = crate::title_overlay::ATTRACT_DELAY_SEED;
        s
    }

    /// The entry wash this frame draws: the white level `1..=0xFF` of the
    /// additive full-screen quad, or `None` once it is spent (or on a title
    /// that opened without one).
    pub fn entry_wash_level(&self) -> Option<u8> {
        (self.entry_wash > 0).then(|| self.entry_wash.min(0xFF) as u8)
    }

    /// Run retail's front-end entry: `Init` with the boot entry word raised,
    /// then the `AttractDelay` hand-off, leaving the state in `AttractIdle`.
    ///
    /// This is the whole point of keeping the tick state around - the entry
    /// sub-mode is *derived* from `_DAT_8007BB00` by executing `Init`
    /// (`0x801DD820`), never written by hand, so the port cannot drift into
    /// the `0x02` graph retail's `init.pak` makes unreachable.
    fn cold_boot_tick() -> crate::title_overlay::TitleTickState {
        use crate::title_overlay::{
            ATTRACT_DELAY_SEED, TitleCardStatus, TitleTickPad, TitleTickState,
        };
        let mut tick = TitleTickState::cold_boot();
        // Init -> AttractDelay, then the hold the SCUS stager seeded
        // (`0x100` at `0x8002579C`, spent at 8 a frame) -> AttractIdle.
        for _ in 0..=(2 + ATTRACT_DELAY_SEED / 8) {
            let _ = tick.step(TitleTickPad::from_edge(0), &mut TitleCardStatus::default());
        }
        tick
    }

    /// The retail sub-mode of `FUN_801DD35C` this session's title is in.
    ///
    /// A cold boot reports `0x10` (`AttractIdle`) - never `0x02`, whose
    /// handler `init.pak`'s entry word makes unreachable. Confirming NEW GAME
    /// moves it to `0x16` (`LaunchFade`) and CONTINUE to `0x18`
    /// (`ContinueFadeIn`), the two rows' real retail destinations.
    pub fn retail_submode(&self) -> u8 {
        self.tick.submode
    }

    /// The attract countdown's current value, in frames. Retail seeds it
    /// with `0x5DC` and re-arms it on any held pad bit.
    pub fn attract_countdown(&self) -> i32 {
        self.menu.countdown
    }

    /// The SFX cue the last [`Self::tick`] stored, if any - retail's
    /// `0x8007B6D8` halfword (`0x21` cursor move, `0x20` confirm).
    pub fn last_sfx_cue(&self) -> Option<u16> {
        self.menu.sfx
    }

    /// [`Self::for_front_end_at`] on NEW GAME: the cold boot's title.
    pub fn for_front_end() -> Self {
        Self::for_front_end_at(0)
    }

    /// The title a screen over it hands back to (a backed-out Continue, the
    /// options, the rules screen): the menu already up on `row`, no wash.
    ///
    /// CONTINUE is live whatever the card rack holds, as in retail: the
    /// Continue screen is where a player inserts or imports a card and reads
    /// what is on it, so a title that greyed the row on an empty rack kept a
    /// player with a save to bring from ever reaching it. On the two-row
    /// menu a greyed CONTINUE also made Up / Down wrap back onto NEW GAME,
    /// which reads as dead arrow keys.
    pub fn for_front_end_returned(row: u8) -> Self {
        let mut s = Self::new();
        s.attract_enabled = true;
        s.menu.row_counter = i32::from(row) % i32::from(s.rows.max(1));
        s.phase = TitlePhase::MainMenu {
            cursor: s.row_counter(),
        };
        s
    }

    /// The brightness the card draws at: `0x80` at rest, falling to black
    /// over the last sixteen frames of the attract countdown
    /// ([`crate::title_overlay::backdrop_shade`]), and black from there to the
    /// movie's first picture.
    pub fn card_shade(&self) -> u8 {
        if matches!(self.phase, TitlePhase::Attract { .. })
            || self.attract_enabled && self.menu.countdown < ATTRACT_CLEARED_BELOW
        {
            return 0;
        }
        crate::title_overlay::backdrop_shade(1, self.menu.countdown, 0, 0).unwrap_or(0)
    }

    /// The live audio level the last tick stored, or `None` when it left the
    /// level alone: inside the attract countdown's freeze band retail stores
    /// `countdown * 16` in `_DAT_8007B910` every frame, so the theme fades out
    /// with the card (`0x801DDC94..0x801DDCAC`).
    ///
    // REF: FUN_801DD35C
    pub fn music_level(&self) -> Option<u8> {
        self.level
    }

    /// The row counter as it stands (`0` NEW GAME, `1` CONTINUE) - what a
    /// host hands `legaia_engine_mode::mode::ModeSeat::set_title_row` each frame.
    pub fn row_counter(&self) -> u8 {
        self.menu
            .row_counter
            .rem_euclid(i32::from(self.rows.max(1))) as u8
    }

    /// Construct a session with `Continue` disabled (no save data).
    pub fn without_save_data() -> Self {
        let mut s = Self::new();
        s.continue_enabled = false;
        s
    }

    pub fn phase(&self) -> TitlePhase {
        self.phase
    }

    pub fn is_done(&self) -> bool {
        matches!(self.phase, TitlePhase::Done(_))
    }

    pub fn outcome(&self) -> Option<TitleOutcome> {
        match self.phase {
            TitlePhase::Done(o) => Some(o),
            _ => None,
        }
    }

    /// One-frame tick.
    pub fn tick(&mut self, input: TitleInput) -> Vec<TitleEvent> {
        let mut events = Vec::new();
        self.level = None;
        if self.card_init_wait > 0 {
            self.card_init_wait -= 1;
            return events;
        }
        // `AttractDelay` under the entry wash: the level drains and nothing
        // reads the pad. The frame that finds it spent stores `AttractIdle`
        // and re-arms the countdown (`0x801DDABC..0x801DDAD4`); the menu is
        // live from the next.
        if self.entry_wash > 0 {
            self.entry_wash = (self.entry_wash - 8).max(0);
            if self.entry_wash == 0 {
                self.menu.countdown = crate::title_overlay::COUNTDOWN_RESET_VALUE as i32;
            }
            return events;
        }
        let phase = self.phase;
        match phase {
            TitlePhase::MainMenu { cursor } => {
                let countdown = self.menu.countdown;
                if self.attract_enabled
                    && countdown < crate::title_overlay::ATTRACT_INPUT_FREEZE_BELOW
                {
                    self.level = Some((countdown * 16).clamp(0, 0xFF) as u8);
                }
                self.menu.row_counter = cursor as i32;
                let (edge, held) = Self::pad_words(input);
                let stepped = self
                    .menu
                    .step(edge, held, 1, crate::title_overlay::TITLE_MENU_ROWS);
                for e in stepped {
                    use crate::title_overlay::TitleMenuEvent as Vm;
                    match e {
                        Vm::CursorMoved { row } => {
                            // The port's one deviation from the retail
                            // step: a row the host greyed out is skipped.
                            let row = self.skip_disabled(cursor, row);
                            self.menu.row_counter = row as i32;
                            if row != cursor {
                                self.phase = TitlePhase::MainMenu { cursor: row };
                                events.push(TitleEvent::CursorMoved { row });
                            }
                        }
                        Vm::Confirmed { row } => {
                            // The retail graph picks the row's destination,
                            // not this session: `AttractIdle`'s confirm arm
                            // sends row 0 to `0x16` `LaunchFade`
                            // (`0x801DDC3C`) and row 1 to `0x18`
                            // `ContinueFadeIn` (`0x801DDC5C`).
                            self.tick.row_counter = row as i32;
                            let _ = self.tick.step(
                                crate::title_overlay::TitleTickPad::from_edge(
                                    crate::title_overlay::PADMASK_START_L1_CROSS,
                                ),
                                &mut crate::title_overlay::TitleCardStatus::default(),
                            );
                            let outcome = match row {
                                0 => TitleOutcome::NewGame,
                                1 => TitleOutcome::Continue,
                                2 => TitleOutcome::Options,
                                _ => TitleOutcome::NewGame,
                            };
                            self.phase = TitlePhase::Done(outcome);
                            events.push(TitleEvent::MenuConfirmed { row });
                            events.push(match outcome {
                                TitleOutcome::NewGame => TitleEvent::NewGameSelected,
                                TitleOutcome::Continue => TitleEvent::ContinueSelected,
                                TitleOutcome::Options => TitleEvent::OptionsSelected,
                            });
                        }
                        Vm::AttractFired => {
                            if self.attract_enabled {
                                events.push(TitleEvent::AttractTimeout);
                                // Retail's arm hands the screen to the
                                // opening movie: `_DAT_8007BA78 = 0` then
                                // master game mode `0x1A`.
                                self.phase = TitlePhase::Attract {
                                    fmv_id: crate::title_overlay::ATTRACT_FMV_ID,
                                    playing: false,
                                };
                                if self.load_holds {
                                    self.movie_wait = ATTRACT_MOVIE_WAIT_VSYNCS;
                                }
                            }
                            // Re-arm either way; with the flag off there
                            // is nothing to hand the screen to and the
                            // session must not sit under the input freeze.
                            self.menu.countdown =
                                crate::title_overlay::COUNTDOWN_RESET_VALUE as i32;
                        }
                    }
                }
            }
            // The movie owns the screen; the session freezes until the
            // host calls `finish_attract`.
            TitlePhase::Attract { .. } => self.movie_wait = self.movie_wait.saturating_sub(1),
            TitlePhase::Done(_) => {}
        }
        events
    }

    /// The `fmv_id` waiting for a host to pick up, or `None` when the
    /// session is not in [`TitlePhase::Attract`], the movie's load still
    /// holds the screen, or a host already took it. Always [`ATTRACT_FMV_ID`] on retail.
    ///
    /// [`ATTRACT_FMV_ID`]: crate::title_overlay::ATTRACT_FMV_ID
    pub fn attract_pending(&self) -> Option<i16> {
        match self.phase {
            TitlePhase::Attract {
                fmv_id,
                playing: false,
            } if self.movie_wait == 0 => Some(fmv_id),
            _ => None,
        }
    }

    /// Whether a host has picked the attract movie up and not yet
    /// finished it. Hosts poll this to know when their own playback
    /// drained and it is time to call [`Self::finish_attract`].
    pub fn attract_playing(&self) -> bool {
        matches!(self.phase, TitlePhase::Attract { playing: true, .. })
    }

    /// Claim the pending attract movie. A host calls this once it has
    /// started (or decided it cannot start) playback, so the session
    /// stops re-offering the same `fmv_id` every frame.
    pub fn mark_attract_started(&mut self) {
        if let TitlePhase::Attract { fmv_id, .. } = self.phase {
            self.phase = TitlePhase::Attract {
                fmv_id,
                playing: true,
            };
        }
    }

    /// A frame of the attract movie: the title does not run under it and
    /// stores no level. The silence it stored as the movie took over would
    /// otherwise still stand when the theme starts again.
    pub fn attract_frame(&mut self) {
        self.level = None;
    }

    /// Return from the attract movie to the title, the way retail does:
    /// the front-end re-enters through `Init` with the entry word at
    /// `2`, which still takes the `0x11` -> `0x10` arm, so the title comes
    /// up out of white again with the countdown re-armed and the cursor on
    /// the row it was on (`_DAT_8007B820` is not reset).
    pub fn finish_attract(&mut self) {
        if matches!(self.phase, TitlePhase::Attract { .. }) {
            let row = self.row_counter();
            self.menu = crate::title_overlay::TitleMenuState::new();
            self.menu.row_counter = i32::from(row);
            self.tick = Self::cold_boot_tick();
            self.phase = TitlePhase::MainMenu { cursor: row };
            self.entry_wash = crate::title_overlay::ATTRACT_DELAY_SEED;
            if self.load_holds {
                self.card_init_wait = ATTRACT_CARD_INIT_VSYNCS + ATTRACT_TITLE_INIT_VSYNCS;
            }
        }
    }

    /// Stand the menu on a running title's own words, for a harness: the
    /// attract countdown `_DAT_801EF16C`.
    pub fn seat_countdown(&mut self, countdown: i32) {
        self.menu.countdown = countdown;
    }

    /// Pack a [`TitleInput`] into the two pad words the ported menu
    /// kernel reads: the just-pressed word the cursor and confirm test,
    /// and the held word the attract countdown re-arms from.
    ///
    /// The bit layout is Legaia's repacked pad word (`FUN_8001822C`):
    /// `0x1000` Up, `0x4000` Down, `0x40` Cross, `0x04` L1, `0x800` Start.
    /// A button the menu does not read stands as Select (`0x100`) in the
    /// held word.
    fn pad_words(input: TitleInput) -> (u16, u16) {
        let mut w = 0u16;
        if input.up {
            w |= crate::title_overlay::PADMASK_CURSOR_PREV;
        }
        if input.down {
            w |= crate::title_overlay::PADMASK_CURSOR_NEXT;
        }
        if input.cross {
            w |= 0x0040;
        }
        if input.start {
            w |= 0x0800;
        }
        (w, if input.held { w | 0x0100 } else { w })
    }

    /// Walk past a row the host disabled. Port-only; retail lets every
    /// row be picked.
    fn skip_disabled(&self, from: u8, to: u8) -> u8 {
        if self.continue_enabled || to != 1 {
            return to;
        }
        from
    }

    #[allow(dead_code)]
    fn step_cursor(&self, from: u8, dir: i8) -> u8 {
        let n = self.rows as i16;
        let mut cursor = from as i16;
        for _ in 0..self.rows {
            cursor = (cursor + dir as i16).rem_euclid(n);
            if !self.continue_enabled && cursor == 1 {
                continue;
            }
            return cursor as u8;
        }
        from
    }
}

impl Default for TitleSession {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const IDLE: TitleInput = TitleInput {
        up: false,
        down: false,
        cross: false,
        start: false,
        held: false,
    };
    const CROSS: TitleInput = TitleInput {
        cross: true,
        ..IDLE
    };
    const DOWN: TitleInput = TitleInput { down: true, ..IDLE };
    const UP: TitleInput = TitleInput { up: true, ..IDLE };

    #[test]
    fn a_front_end_title_washes_in_on_the_menu_and_reads_no_button_under_the_wash() {
        let mut s = TitleSession::for_front_end_at(1);
        assert!(s.continue_enabled && s.attract_enabled);
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 1 });
        assert_eq!(s.entry_wash_level(), Some(0xFF), "0x100 clamps to 0xFF");
        let press = TitleInput {
            cross: true,
            up: true,
            ..IDLE
        };
        let mut levels = vec![];
        while let Some(l) = s.entry_wash_level() {
            levels.push(l);
            assert!(s.tick(press).is_empty(), "no input under the wash");
            assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 1 });
        }
        assert_eq!(levels.len(), 32, "0x100 at 8 a frame");
        assert_eq!(&levels[..3], &[0xFF, 0xF8, 0xF0]);
        assert_eq!(levels.last(), Some(&8));
        // The menu is live from the next frame: CONTINUE confirms.
        assert!(s.tick(CROSS).contains(&TitleEvent::ContinueSelected));
        // A title a screen over it hands back to is already up.
        let back = TitleSession::for_front_end_returned(1);
        assert_eq!(back.entry_wash_level(), None);
        assert_eq!(back.phase(), TitlePhase::MainMenu { cursor: 1 });
    }

    /// Retail's row counter outlives the title: a title opened at the row
    /// the last one held opens its menu there, and reports it back. The first
    /// opens on NEW GAME even with saves on the card: the only writer besides
    /// Up / Down is init.pak's scan, which matches "BISCUS-94254PRO-", a
    /// prefix no US save carries.
    #[test]
    fn a_later_title_opens_on_the_row_the_last_one_held() {
        let mut first = TitleSession::for_front_end_returned(0);
        assert_eq!(first.phase(), TitlePhase::MainMenu { cursor: 0 });
        first.tick(DOWN);
        assert_eq!(first.row_counter(), 1);
        let again = TitleSession::for_front_end_at(first.row_counter());
        assert_eq!(again.phase(), TitlePhase::MainMenu { cursor: 1 });
    }

    #[test]
    fn cursor_skips_continue_when_disabled() {
        // With only two rows (NewGame / Continue) and Continue disabled,
        // pressing Down wraps right back to NewGame - that's the
        // intended UX (don't land on a greyed-out row).
        let mut s = TitleSession::without_save_data();
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 0 });
        s.tick(DOWN);
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 0 });
    }

    #[test]
    fn confirm_emits_menu_confirmed_and_specific() {
        let mut s = TitleSession::new();
        s.tick(DOWN);
        let events = s.tick(CROSS);
        assert!(events.contains(&TitleEvent::MenuConfirmed { row: 1 }));
        assert!(events.contains(&TitleEvent::ContinueSelected));
        assert_eq!(s.outcome(), Some(TitleOutcome::Continue));
        let mut s = TitleSession::new();
        s.tick(CROSS);
        assert_eq!(s.outcome(), Some(TitleOutcome::NewGame));
    }

    #[test]
    fn cursor_wraps_around() {
        let mut s = TitleSession::new();
        s.tick(UP);
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 1 });
        s.tick(UP);
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 0 });
    }

    /// The last sixteen frames of the countdown take the card to black and
    /// the audio level down with it: a retail film of the attract holds the
    /// sequence volume (half the level) at 127, 120, 112 .. 16, then the
    /// movie's mode.
    #[test]
    fn the_card_and_the_level_fade_out_ahead_of_the_attract_movie() {
        let mut s = TitleSession::for_front_end_returned(1);
        let (mut shades, mut levels) = (vec![], vec![]);
        while s.attract_pending().is_none() {
            s.tick(IDLE);
            if let Some(l) = s.music_level() {
                levels.push(l);
                shades.push(s.card_shade());
            } else {
                assert_eq!(s.card_shade(), 0x80);
            }
        }
        assert_eq!(levels.len(), 17);
        assert_eq!(&levels[..3], &[0xFF, 0xF0, 0xE0]);
        assert_eq!(levels.last(), Some(&0));
        assert_eq!(&shades[..3], &[0x78, 0x70, 0x68]);
        s.mark_attract_started();
        s.finish_attract();
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 1 });
        assert_eq!(s.entry_wash_level(), Some(0xFF), "in from white again");
        s.tick(IDLE);
        assert_eq!(s.music_level(), None);
    }

    /// Any held button keeps the attract away, one the menu does not read
    /// included.
    #[test]
    fn a_held_button_re_arms_the_countdown() {
        let mut s = TitleSession::for_front_end_returned(0);
        for _ in 0..100 {
            s.tick(IDLE);
        }
        let armed = crate::title_overlay::COUNTDOWN_RESET_VALUE as i32;
        assert_eq!(s.attract_countdown(), armed - 100);
        let events = s.tick(TitleInput { held: true, ..IDLE });
        assert!(events.is_empty());
        assert_eq!(s.phase(), TitlePhase::MainMenu { cursor: 0 });
        assert_eq!(s.attract_countdown(), armed - 1);
    }
}
