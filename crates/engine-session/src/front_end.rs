//! The boot front end both play hosts run: the publisher logos, the title
//! card, its attract movie, and the title's hand-off.
//!
//! Retail's cold boot is `init.pak`'s logo sequencer (`FUN_801CEFD4`), whose
//! phase-3 arm branches on the entry word to `CARD INIT` (the front end) or
//! `CONFIG INIT` (the debug menu); the front end is the title overlay's
//! `FUN_801DD35C`, whose `AttractIdle` arm hands the screen to `fmv_id 0` and
//! whose confirm arms leave for the field launch (NEW GAME) or the card
//! manager (CONTINUE). [`FrontEnd`] is that chain as one state machine over
//! the engine's own sessions
//! ([`PublisherLogosSession`], [`TitleSession`]): which pad bits skip the
//! logos, the mode-table hand-off after them, the Continue-enable scan's
//! place, the title-row counter carried on the [`ModeSeat`], the order of the
//! attract hand-off against the title tick, and the skip edge that aborts
//! the movie.
//!
//! What stays a host's: the pixels (each host draws the sessions through the
//! shared `engine-ui` / `engine-screens` builders), the movie lane the
//! attract plays on ([`AttractLane`]), the save scan behind Continue's enable
//! bit (a closure, because the two hosts' card racks are different stores),
//! and acting on the [`TitleOutcome`]: New Game through
//! `BootSession::start_new_game` (the page's `play_new_game`), Continue into
//! the save-select (`SaveSelectSession::title_continue`), Options into the
//! pause menu's Options row.
//!
//! The headless soak harness drives the same object, which is how the
//! title -> New Game -> naming chain and the title -> Continue chain are
//! exercised without a window.

use legaia_engine_mode::mode::{GameMode, ModeSeat};
use legaia_engine_system::input::PadButton;
use legaia_engine_system::retail_pad::RetailPadState;
use legaia_engine_title::publisher_logos::PublisherLogosSession;
use legaia_engine_title::title::{TitleEvent, TitleInput, TitleOutcome, TitlePhase, TitleSession};

/// The title's pad decode off a frame's just-pressed word, the word held and
/// the pad pump's auto-repeat pulse. Its confirm test is `0x844`
/// (`0x801DDC04`): Start, Cross or L1, off the press alone; the cursor reads
/// the press and the pulse together (`0x801DD3F8..0x801DD40C`).
pub fn title_input(edge: u16, held: u16, repeat: u16) -> TitleInput {
    let hit = |w: u16, b: PadButton| w & b.mask() != 0;
    TitleInput {
        up: hit(edge | repeat, PadButton::Up),
        down: hit(edge | repeat, PadButton::Down),
        cross: edge & legaia_engine_system::pad::CONFIRM_MASK != 0,
        start: hit(edge, PadButton::Start),
        held: (edge | held) != 0,
    }
}

/// The four directions of the engine pad word.
const DIRECTIONS: u16 = PadButton::Up.mask()
    | PadButton::Down.mask()
    | PadButton::Left.mask()
    | PadButton::Right.mask();

/// The directions of the pad pump's repeat pulse `_DAT_8007B93C` after one
/// frame of `held` ([`RetailPadState::repeat_pulse`]): a direction held for
/// 32 vsyncs steps the title's cursors again, then every 8.
pub(crate) fn pump_repeat(pad: &mut RetailPadState, held: u16) -> u16 {
    pad.pump_raw(held, 1);
    pad.repeat_pulse as u16 & DIRECTIONS
}

/// Whether `edge` skips the publisher logos: Start or Cross.
pub fn logos_skip_edge(edge: u16) -> bool {
    edge & (PadButton::Start.mask() | PadButton::Cross.mask()) != 0
}

/// The movie lane a host plays the title's attract movie on.
///
/// The native window decodes it through its MDEC path; the browser page arms
/// it on its FMV lane. Both answer the same two questions.
pub trait AttractLane {
    /// The player pressed the movie's skip edge: end it.
    fn request_skip(&mut self);
    /// Whether the movie still owns the screen. Called once per frame while
    /// the attract plays; `false` returns the title to its menu.
    fn running(&mut self) -> bool;
    /// Whether the disc reads around the movie hold the screen as long as
    /// retail's (`WorldToggles::skip_load_holds` off).
    fn load_holds(&self) -> bool {
        false
    }
}

/// Which screen the front end shows.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone)]
pub enum FrontEndScreen {
    /// The publisher logos (PROT 0895's sequencer).
    Logos(PublisherLogosSession),
    /// The title card.
    Title(TitleSession),
}

/// What one [`FrontEnd::step`] did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FrontEndStep {
    /// The logos still own the screen.
    Logos,
    /// The logos finished and the mode table raised the title card this
    /// step. `mode` is what the seat's hand-off returned: `CardInit` on a
    /// shipped boot; anything else is the debug-menu route, which the port
    /// has no screen for and lands on the title without Continue. The host
    /// starts the title theme.
    TitleOpened(GameMode),
    /// The title ticked; these are its events.
    Title(Vec<TitleEvent>),
    /// The attract countdown fired this step: the host starts `fmv_id` on
    /// its movie lane. The title is frozen until the lane ends.
    AttractStart(i16),
    /// The attract movie owns the screen.
    AttractPlaying,
    /// The attract movie ended this step (played out or skipped) and the
    /// title is back on its menu. The host ends the movie's audio.
    AttractEnded,
    /// CARD INIT's last frame behind the movie, the screen still white: the host
    /// starts the title theme ([`TitleSession::theme_due`]). Only on a lane
    /// with [`AttractLane::load_holds`].
    TitleTheme,
    /// The player confirmed a row. The title stays in place (a host may
    /// keep it as the save-select backdrop) until the host replaces it.
    Picked(TitleOutcome),
}

/// The boot front end ([module docs](self)).
#[derive(Debug, Clone)]
pub struct FrontEnd {
    screen: FrontEndScreen,
    /// The front end's own pad pump, for the cursor's auto-repeat.
    pad: RetailPadState,
}

impl FrontEnd {
    /// A cold boot: the publisher logos when the disc's `init.pak` built an
    /// atlas, else straight to the title.
    pub fn cold_boot(seat: &ModeSeat, has_logos: bool) -> Self {
        if has_logos {
            Self::logos()
        } else {
            Self::title_entry(seat)
        }
    }

    /// The front end on its publisher-logo stage.
    pub fn logos() -> Self {
        Self::on(FrontEndScreen::Logos(
            PublisherLogosSession::after_read_init(
                &legaia_engine_title::publisher_logos::read_init(
                    legaia_engine_title::publisher_logos::ReadInitFlags::RETAIL,
                ),
            ),
        ))
    }

    fn on(screen: FrontEndScreen) -> Self {
        Self {
            screen,
            pad: RetailPadState::default(),
        }
    }

    /// The front end on the title a screen over it hands back to
    /// ([`TitleSession::for_front_end_returned`]): the options, the rules
    /// screen, a backed-out Continue. The menu is up, on the seat's row
    /// counter (`_DAT_8007B820`, which retail never resets).
    pub fn title(seat: &ModeSeat) -> Self {
        Self::on(FrontEndScreen::Title(TitleSession::for_front_end_returned(
            seat.title_row(),
        )))
    }

    /// The front end on the title as retail enters it
    /// ([`TitleSession::for_front_end_at`]): the menu washing in from white,
    /// on the seat's row counter. A cold boot with no logos and a party wipe
    /// land here.
    pub fn title_entry(seat: &ModeSeat) -> Self {
        Self::on(FrontEndScreen::Title(TitleSession::for_front_end_at(
            seat.title_row(),
        )))
    }

    /// The current screen.
    pub fn screen(&self) -> &FrontEndScreen {
        &self.screen
    }

    /// The logo session, while the logos play.
    pub fn logos_session(&self) -> Option<&PublisherLogosSession> {
        match &self.screen {
            FrontEndScreen::Logos(s) => Some(s),
            FrontEndScreen::Title(_) => None,
        }
    }

    /// The title session, once the card is up.
    pub fn title_session(&self) -> Option<&TitleSession> {
        match &self.screen {
            FrontEndScreen::Title(s) => Some(s),
            FrontEndScreen::Logos(_) => None,
        }
    }

    /// The title session, mutably.
    pub fn title_session_mut(&mut self) -> Option<&mut TitleSession> {
        match &mut self.screen {
            FrontEndScreen::Title(s) => Some(s),
            FrontEndScreen::Logos(_) => None,
        }
    }

    /// Release the title session (a Continue parks it as the save-select's
    /// backdrop).
    pub fn into_title(self) -> Option<TitleSession> {
        match self.screen {
            FrontEndScreen::Title(s) => Some(s),
            FrontEndScreen::Logos(_) => None,
        }
    }

    /// The outcome the title resolved to, if it has.
    pub fn outcome(&self) -> Option<TitleOutcome> {
        self.title_session().and_then(TitleSession::outcome)
    }

    /// The live audio level the title stored this frame
    /// ([`TitleSession::music_level`]): the theme's fade ahead of the attract
    /// movie. A host hands it to `AudioDirector::front_end_level_frame`.
    pub fn music_level(&self) -> Option<u8> {
        self.title_session().and_then(TitleSession::music_level)
    }

    /// Step the front end one retail frame on `edge`, the frame's
    /// just-pressed pad bits, and `held`, the pad word itself.
    ///
    /// `lane` is asked only while the attract movie plays.
    ///
    /// The title frame's order: a playing attract owns the frame (its skip
    /// edge, then whether the lane still runs) and the title does not tick;
    /// otherwise the title ticks, the row counter lands on the seat, and a
    /// countdown that fired this tick hands the movie to the lane the same
    /// frame - retail's `AttractIdle` arm writes the movie id and master
    /// mode `0x1A` in the frame its countdown underflows.
    // REF: FUN_801CEFD4, FUN_801DD35C
    pub fn step(
        &mut self,
        seat: &mut ModeSeat,
        edge: u16,
        held: u16,
        lane: &mut dyn AttractLane,
    ) -> FrontEndStep {
        let repeat = pump_repeat(&mut self.pad, held);
        match &mut self.screen {
            FrontEndScreen::Logos(logos) => {
                if logos_skip_edge(edge) {
                    logos.request_skip();
                }
                logos.tick();
                if !logos.is_done() {
                    return FrontEndStep::Logos;
                }
                // `init.pak`'s phase-3 arm: the core-state reset, then the
                // branch on the entry word (`ModeSeat::boot_handoff`).
                let mode = seat.boot_handoff();
                if mode != GameMode::CardInit {
                    log::info!(
                        "front end: boot hand-off went to {mode:?}; no engine screen owns it, \
                         opening the title"
                    );
                }
                self.screen =
                    FrontEndScreen::Title(TitleSession::for_front_end_at(seat.title_row()));
                FrontEndStep::TitleOpened(mode)
            }
            FrontEndScreen::Title(title) => {
                title.set_load_holds(lane.load_holds());
                if let Some(step) = service_attract(title, edge, lane) {
                    return step;
                }
                let events = title.tick(title_input(edge, held, repeat));
                seat.set_title_row(title.row_counter());
                for ev in &events {
                    log_title_event(*ev, title.retail_submode());
                }
                if let Some(fmv_id) = title.attract_pending() {
                    title.mark_attract_started();
                    return FrontEndStep::AttractStart(fmv_id);
                }
                if title.theme_due() {
                    return FrontEndStep::TitleTheme;
                }
                match title.outcome() {
                    Some(o) => FrontEndStep::Picked(o),
                    None => FrontEndStep::Title(events),
                }
            }
        }
    }
}

impl<S: legaia_engine_audio::AudioSink> crate::BootSession<S> {
    /// Step `front_end` against this session's mode seat
    /// ([`FrontEnd::step`]).
    pub fn step_front_end(
        &mut self,
        front_end: &mut FrontEnd,
        edge: u16,
        held: u16,
        lane: &mut dyn AttractLane,
    ) -> FrontEndStep {
        front_end.step(&mut self.mode_seat, edge, held, lane)
    }

    /// The title card on this session's seat ([`FrontEnd::title`]).
    pub fn front_end_title(&self) -> FrontEnd {
        FrontEnd::title(&self.mode_seat)
    }

    /// The title a party wipe lands on, on this session's seat
    /// ([`FrontEnd::title_entry`]).
    pub fn front_end_title_entry(&self) -> FrontEnd {
        FrontEnd::title_entry(&self.mode_seat)
    }

    /// Score the title card: the global-pool title theme
    /// ([`legaia_engine_system::music_labels::TITLE_THEME_BGM_ID`]). The
    /// director suppresses a same-id restart, so re-opening the title from
    /// Options or a backed-out Continue never drops the playhead. `false`
    /// when the bank or the director is missing (the title stays silent).
    ///
    /// The live audio level goes back to the configured one first: the title
    /// left it at silence as the attract movie took over.
    pub fn start_title_bgm(&mut self) -> bool {
        if let Some(d) = self.bgm.as_mut() {
            d.rest_audio_level();
        }
        self.start_global_bgm(legaia_engine_system::music_labels::TITLE_THEME_BGM_ID)
    }
}

impl FrontEnd {
    /// The attract half of a title frame on its own: while the movie plays,
    /// its skip edge and whether the lane still runs; `None` when no attract
    /// is playing. [`Self::step`] runs it first every title frame. A host
    /// whose lane can settle the movie the frame it is armed (the browser
    /// page's lane finishes an unplayable movie at once) calls it again
    /// right after arming, so that movie never outlives its frame.
    pub fn service_attract(
        &mut self,
        edge: u16,
        lane: &mut dyn AttractLane,
    ) -> Option<FrontEndStep> {
        match &mut self.screen {
            FrontEndScreen::Title(title) => service_attract(title, edge, lane),
            FrontEndScreen::Logos(_) => None,
        }
    }
}

fn service_attract(
    title: &mut TitleSession,
    edge: u16,
    lane: &mut dyn AttractLane,
) -> Option<FrontEndStep> {
    if !title.attract_playing() {
        return None;
    }
    title.attract_frame();
    let fmv_id = match title.phase() {
        TitlePhase::Attract { fmv_id, .. } => fmv_id,
        _ => legaia_engine_title::title_overlay::ATTRACT_FMV_ID,
    };
    // Retail's abort: a face button / Select on `fmv_id 0`
    // (`FUN_801CF098`'s `_DAT_8007B850 & 0x1F0` test).
    if legaia_engine_system::movie::cutscene::fmv_skip_edge_hit(fmv_id, edge) {
        lane.request_skip();
    }
    if lane.running() {
        return Some(FrontEndStep::AttractPlaying);
    }
    title.finish_attract();
    Some(FrontEndStep::AttractEnded)
}

/// The one log line per title transition both hosts print. The retail
/// sub-mode is what a capture reads at `FUN_801DD35C`'s state word: NEW GAME
/// moves to `0x16` (`LaunchFade`), CONTINUE to `0x18` (`ContinueFadeIn`).
fn log_title_event(ev: TitleEvent, submode: u8) {
    match ev {
        TitleEvent::NewGameSelected => {
            log::info!("title: New Game (retail sub-mode 0x{submode:02X})")
        }
        TitleEvent::ContinueSelected => {
            log::info!("title: Continue (retail sub-mode 0x{submode:02X})")
        }
        TitleEvent::AttractTimeout => {
            log::info!("title: attract countdown fired (retail sub-mode 0x{submode:02X})")
        }
        TitleEvent::OptionsSelected => log::info!("title: Options"),
        _ => {}
    }
}

/// A lane with no movie: the attract ends the frame it starts, which is
/// what a host without STR playback (or a headless driver) does.
#[derive(Debug, Default, Clone, Copy)]
pub struct NoMovieLane;

impl AttractLane for NoMovieLane {
    fn request_skip(&mut self) {}
    fn running(&mut self) -> bool {
        false
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const START: u16 = 0x0008;
    const CROSS: u16 = 0x4000;
    const DOWN: u16 = 0x0040;

    /// Drive the front end with `pad` until `stop` holds or `limit` frames.
    fn drive(
        fe: &mut FrontEnd,
        seat: &mut ModeSeat,
        limit: u32,
        mut pad: impl FnMut(u32) -> u16,
        mut stop: impl FnMut(&FrontEndStep) -> bool,
    ) -> Option<FrontEndStep> {
        for f in 0..limit {
            let step = fe.step(seat, pad(f), pad(f), &mut NoMovieLane);
            if stop(&step) {
                return Some(step);
            }
        }
        None
    }

    #[test]
    fn logos_skip_on_start_and_hand_off_through_the_seat() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::logos();
        let opened = drive(
            &mut fe,
            &mut seat,
            600,
            |f| if f == 3 { START } else { 0 },
            |s| matches!(s, FrontEndStep::TitleOpened(_)),
        );
        assert_eq!(
            opened,
            Some(FrontEndStep::TitleOpened(GameMode::CardInit)),
            "a Start edge skips the logos to the title, through CARD INIT"
        );
        assert!(fe.title_session().is_some());
    }

    #[test]
    fn logos_play_out_without_input() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::logos();
        let opened = drive(
            &mut fe,
            &mut seat,
            20_000,
            |_| 0,
            |s| matches!(s, FrontEndStep::TitleOpened(_)),
        );
        assert!(opened.is_some(), "the logo sequencer ends on its own");
    }

    /// The title stores silence as the movie takes over and no level under or
    /// after it: the window starts the theme again ahead of the step that
    /// ends the attract, and that step's level is the last word.
    #[test]
    fn no_level_is_stored_under_the_attract_movie() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let armed = drive(
            &mut fe,
            &mut seat,
            40_000,
            |_| 0,
            |s| matches!(s, FrontEndStep::AttractStart(_)),
        );
        assert!(armed.is_some());
        assert_eq!(fe.music_level(), Some(0));
        let step = fe.step(&mut seat, 0, 0, &mut NoMovieLane);
        assert_eq!(step, FrontEndStep::AttractEnded);
        assert_eq!(fe.music_level(), None);
    }

    /// A wipe's title opens on the menu under its wash, on the seat's row,
    /// and takes its first press once the wash is spent.
    #[test]
    fn a_wipes_title_opens_on_the_menu_and_washes_in() {
        let mut seat = ModeSeat::new_at_boot();
        seat.set_title_row(1);
        let mut fe = FrontEnd::title_entry(&seat);
        let title = fe.title_session().expect("the title card");
        assert_eq!(title.phase(), TitlePhase::MainMenu { cursor: 1 });
        assert_eq!(title.entry_wash_level(), Some(0xFF));
        // Cross held down through the wash confirms nothing under it.
        let picked = drive(
            &mut fe,
            &mut seat,
            32,
            |_| CROSS,
            |s| matches!(s, FrontEndStep::Picked(_)),
        );
        assert_eq!(picked, None, "no button is read under the wash");
        assert_eq!(fe.title_session().unwrap().entry_wash_level(), None);
        assert_eq!(
            fe.step(&mut seat, CROSS, CROSS, &mut NoMovieLane),
            FrontEndStep::Picked(TitleOutcome::Continue)
        );
    }

    /// The logos hand over to the same entry: the menu, up out of white.
    #[test]
    fn the_logos_hand_over_to_the_menu_under_the_wash() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::logos();
        while fe.title_session().is_none() {
            fe.step(&mut seat, START, START, &mut NoMovieLane);
        }
        let title = fe.title_session().unwrap();
        assert_eq!(title.phase(), TitlePhase::MainMenu { cursor: 0 });
        assert_eq!(title.entry_wash_level(), Some(0xFF));
    }

    /// Down held: the press steps, then the pad pump's pulse steps again once
    /// the direction has been held 32 vsyncs, and every 8 after. A held Cross
    /// never repeats.
    #[test]
    fn a_held_direction_steps_the_title_cursor_again() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let mut moved = vec![];
        let mut row = 0;
        for f in 0..64u32 {
            fe.step(
                &mut seat,
                if f == 0 { DOWN } else { 0 },
                DOWN,
                &mut NoMovieLane,
            );
            if seat.title_row() != row {
                row = seat.title_row();
                moved.push(f);
            }
        }
        assert_eq!(moved, [0, 32, 40, 48, 56]);
        assert!(!title_input(0, CROSS, 0).cross);
    }

    /// Start takes the row the cursor is on: New Game is row 0.
    #[test]
    fn title_new_game_off_start() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let picked = drive(
            &mut fe,
            &mut seat,
            2_000,
            |f| if f == 4 { START } else { 0 },
            |s| matches!(s, FrontEndStep::Picked(_)),
        );
        assert_eq!(picked, Some(FrontEndStep::Picked(TitleOutcome::NewGame)));
        assert_eq!(fe.outcome(), Some(TitleOutcome::NewGame));
    }

    /// Down onto CONTINUE, then Cross; the row counter lands on the seat.
    #[test]
    fn title_continue_carries_the_row_to_the_seat() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let mut picked = None;
        for pad in [0, DOWN, 0, CROSS] {
            if let FrontEndStep::Picked(o) = fe.step(&mut seat, pad, pad, &mut NoMovieLane) {
                picked = Some(o);
            }
        }
        assert_eq!(picked, Some(TitleOutcome::Continue));
        assert_eq!(seat.title_row(), 1);
        // A later title opens on the row the seat carries.
        let again = FrontEnd::title(&seat);
        assert_eq!(again.title_session().unwrap().row_counter(), 1);
    }

    /// Continue is live on every front-end title: Down reaches it and the
    /// cursor opens on the row the seat carries, whatever the card rack
    /// holds (the Continue screen is where a card gets inserted).
    #[test]
    fn continue_is_live_on_every_title() {
        let mut seat = ModeSeat::new_at_boot();
        seat.set_title_row(1);
        let fe = FrontEnd::title(&seat);
        let t = fe.title_session().unwrap();
        assert!(t.continue_enabled);
        assert_eq!(t.row_counter(), 1);
    }

    /// A lane that plays for `frames` frames and records skips.
    struct CountLane {
        frames: u32,
        skipped: bool,
    }

    impl AttractLane for CountLane {
        fn request_skip(&mut self) {
            self.skipped = true;
        }
        fn running(&mut self) -> bool {
            if self.skipped || self.frames == 0 {
                return false;
            }
            self.frames -= 1;
            true
        }
    }

    #[test]
    fn attract_starts_the_frame_it_fires_and_freezes_the_title() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let mut lane = CountLane {
            frames: 5,
            skipped: false,
        };
        let mut started = None;
        for f in 0..10_000u32 {
            match fe.step(&mut seat, 0, 0, &mut lane) {
                FrontEndStep::AttractStart(id) => {
                    started = Some((f, id));
                    break;
                }
                FrontEndStep::Title(_) => {}
                other => panic!("unexpected {other:?}"),
            }
        }
        let (_, id) = started.expect("the idle countdown fires");
        assert_eq!(id, legaia_engine_title::title_overlay::ATTRACT_FMV_ID);
        let mut playing = 0;
        loop {
            match fe.step(&mut seat, 0, 0, &mut lane) {
                FrontEndStep::AttractPlaying => playing += 1,
                FrontEndStep::AttractEnded => break,
                other => panic!("unexpected {other:?}"),
            }
        }
        assert_eq!(playing, 5);
        assert!(!fe.title_session().unwrap().attract_playing());
    }

    /// A lane in the retail-faithful mode: the reads round the movie hold.
    struct HoldLane(CountLane);

    impl AttractLane for HoldLane {
        fn request_skip(&mut self) {
            self.0.request_skip();
        }
        fn running(&mut self) -> bool {
            self.0.running()
        }
        fn load_holds(&self) -> bool {
            true
        }
    }

    #[test]
    fn a_held_attract_opens_its_theme_once_behind_the_movie() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let mut lane = HoldLane(CountLane {
            frames: 5,
            skipped: false,
        });
        let steps: Vec<_> = (0..10_000u32)
            .map(|_| fe.step(&mut seat, 0, 0, &mut lane))
            .collect();
        let at = |f: fn(&FrontEndStep) -> bool| steps.iter().position(f);
        let ended = at(|s| matches!(s, FrontEndStep::AttractEnded)).expect("the movie ends");
        let theme = at(|s| matches!(s, FrontEndStep::TitleTheme)).expect("the theme opens");
        assert_eq!(theme - ended, 101);
        let next = steps[ended..]
            .iter()
            .position(|s| matches!(s, FrontEndStep::AttractStart(_)));
        let end = next.map_or(steps.len(), |n| ended + n);
        let themes = steps[..end]
            .iter()
            .filter(|s| matches!(s, FrontEndStep::TitleTheme));
        assert_eq!(themes.count(), 1);
    }

    #[test]
    fn attract_skip_edge_ends_the_movie() {
        let mut seat = ModeSeat::new_at_boot();
        let mut fe = FrontEnd::title(&seat);
        let mut lane = CountLane {
            frames: 1_000,
            skipped: false,
        };
        while !matches!(
            fe.step(&mut seat, 0, 0, &mut lane),
            FrontEndStep::AttractStart(_)
        ) {}
        assert_eq!(
            fe.step(&mut seat, 0, 0, &mut lane),
            FrontEndStep::AttractPlaying
        );
        assert_eq!(
            fe.step(&mut seat, CROSS, CROSS, &mut lane),
            FrontEndStep::AttractEnded
        );
        assert!(lane.skipped);
    }
}

#[cfg(test)]
mod pad_tests {
    use super::*;

    #[test]
    fn the_title_confirms_on_start_cross_and_l1() {
        assert!(title_input(PadButton::L1.mask(), 0, 0).cross);
        assert!(title_input(PadButton::Cross.mask(), 0, 0).cross);
        assert!(title_input(PadButton::Start.mask(), 0, 0).start);
        assert!(!title_input(PadButton::L2.mask(), 0, 0).cross);
    }
}
