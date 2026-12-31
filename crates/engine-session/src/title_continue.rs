//! The title's CONTINUE screen both play hosts run: the retail save-select
//! over the console's two memory-card ports, opened by the title rather than
//! by the pause menu.
//!
//! Retail runs Continue inside the title overlay's own card manager
//! (`FUN_801DDCCC`; [`SaveSelectSession::title_continue`] carries the
//! sub-mode chain). No field runs under the title, so no pause-menu gate
//! stands in front of it, and a backed-out Continue returns to the title
//! card. [`ContinueScreen`] is that screen as one object: the save-select
//! session, the shared save-screen driver ([`SaveScreenFlow`]: the card read,
//! the 5x3 block-grid cursor, the empty-block Load gate, the refusal notice),
//! and the frame order that runs them.
//!
//! The native window and the browser play page used to host it separately -
//! the window as a standalone boot state over its own `save_flow`, the page
//! as a title-opened pause-menu sub-screen - and their frame orders differed
//! (where the refusal notice took the pad, whether the screen's cursor blips
//! fired). One owner leaves each host only its glue: the pad word in, the
//! [`ContinueStep`] out, the draws through
//! `legaia_engine_screens::pause_screens::save_select_overlay_draws` over
//! [`ContinueScreen::flow`] / [`ContinueScreen::session`], and the landing of
//! a loaded save through the host's own scene entry
//! ([`crate::BootSession::resume_save`] natively, `play_resume_save` on the
//! page).
//!
//! The card ports are [`CardPorts`]: both hosts mount every port as a
//! [`MountedCard`], so the rack, the block read and the Continue-enable scan
//! are decided here once ([`card_port_rack`], [`card_port_blocks`],
//! [`rack_has_save`]).

use legaia_engine_menus::menu_cues::{MenuBlip, menu_edge_blip};
use legaia_engine_menus::save_screen::{
    SLOT_GRID_CELLS, SaveCommitKind, SaveRefusal, SaveScreenFlow, card_port_snapshot,
};
use legaia_engine_menus::save_select::{
    SaveRack, SaveSelectSession, SelectInput, SelectOutcome, SlotSnapshot, card_block_snapshots,
};
use legaia_engine_system::retail_pad::RetailPadState;
use legaia_save::emu::MountedCard;

use crate::front_end::pump_repeat;

/// Memory-card ports the console has: retail's save screen is `SLOT 1` /
/// `SLOT 2` and nothing else.
pub const CARD_PORTS: usize = 2;

/// A host's two card ports, each holding a mounted card image or nothing.
pub type CardPorts<'a> = [Option<&'a MountedCard>; CARD_PORTS];

/// The save rack over `ports`: retail's two-stage card flow, each pill built
/// through [`card_port_snapshot`] (the card's label when one is mounted).
pub fn card_port_rack(ports: CardPorts<'_>) -> SaveRack {
    SaveRack::CardPorts(
        (0..CARD_PORTS as u8)
            .map(|port| card_port_snapshot(port, ports[port as usize].map(|c| c.label.as_str())))
            .collect(),
    )
}

/// The fifteen blocks behind `port` - the answer to
/// [`SaveScreenFlow::pending_read`]. A port with nothing in it reads fifteen
/// free cells, never the other port's: the grid previews the port picked.
pub fn card_port_blocks(ports: CardPorts<'_>, port: u8) -> Vec<SlotSnapshot> {
    match ports.get(port as usize).copied().flatten() {
        Some(card) => card_block_snapshots(card),
        None => (0..SLOT_GRID_CELLS).map(SlotSnapshot::empty).collect(),
    }
}

/// Whether any port holds a readable save: the title's Continue row is live
/// exactly then (a port guard with no retail counterpart; see
/// `docs/subsystems/save-screen.md`).
pub fn rack_has_save(ports: CardPorts<'_>) -> bool {
    ports
        .iter()
        .flatten()
        .any(|card| card_block_snapshots(card).iter().any(|b| b.present))
}

/// A save the Continue screen loaded, for the host to land.
#[derive(Debug, Clone)]
pub struct ContinueLoad {
    /// The port the save was read from (0-based).
    pub port: u8,
    /// The card block it occupies (1..=15; block 0 is the directory).
    pub block: u8,
    /// The save itself.
    pub save: legaia_save::SaveFile,
    /// The scene the save resumes in (empty when it names none).
    pub scene: String,
    /// The place's name as the save carries it (empty when it carries none).
    pub location: String,
}

/// What one [`ContinueScreen::step`] did.
#[derive(Debug, Clone)]
pub enum ContinueStep {
    /// The screen is still up. `blip` is the menu cue this frame's edge
    /// earns, off the edge the refusal notice and the block grid let
    /// through: a Load confirm on an empty block opens nothing but still
    /// sounds the confirm cue, as retail's grid writes it before the cell test
    /// (`SaveScreenFlow::blip_edge`).
    Running { blip: Option<MenuBlip> },
    /// The player backed out and the pills have run back off the title: the
    /// host puts its menu back up.
    BackedOut { blip: Option<MenuBlip> },
    /// A block was confirmed and read: the host lands the save and drops
    /// the screen.
    Loaded {
        load: Box<ContinueLoad>,
        blip: Option<MenuBlip>,
    },
}

impl ContinueStep {
    /// The frame's menu cue, whichever way the step went.
    pub fn blip(&self) -> Option<MenuBlip> {
        match self {
            Self::Running { blip } | Self::BackedOut { blip } | Self::Loaded { blip, .. } => *blip,
        }
    }
}

/// The title's Continue screen ([module docs](self)).
#[derive(Debug, Clone)]
pub struct ContinueScreen {
    select: SaveSelectSession,
    flow: SaveScreenFlow,
    /// The menu overlay's pre-roll `0x801EF120`: mode `0x18` runs it up
    /// `0x80` a frame from the title's `0` to `0x1000` as the Load window
    /// opens (`0x801E00C4..`), which dims the backdrop from `0x80` to `0x40`.
    preroll: i32,
    /// The picked pill's timer `0x801EF194` as the backdrop reads it, at the
    /// tick's tail: `0x100` ahead of the pill while it runs up, since the
    /// epilogue steps it after the pill is drawn (`0x801DFDDC..0x801DFE14`);
    /// at `0x1000` the backdrop is not drawn.
    alpha_b: u16,
    /// The host shows a loading window over the landing
    /// ([`Self::carry_music`]).
    carries_music: bool,
    /// The player backed out: the pills run back off the title
    /// ([`Self::closing`]).
    closing: bool,
    /// The screen's own pad pump, for the cursors' auto-repeat.
    pad: RetailPadState,
}

impl ContinueScreen {
    /// Open Continue over `ports`: the Load screen
    /// ([`SaveSelectSession::title_continue`]) with a fresh driver.
    pub fn open(ports: CardPorts<'_>) -> Self {
        Self {
            select: SaveSelectSession::title_continue(&card_port_rack(ports)),
            flow: SaveScreenFlow::new(),
            preroll: 0,
            alpha_b: 0,
            carries_music: false,
            closing: false,
            pad: RetailPadState::default(),
        }
        .with_pill_preroll()
    }

    /// Open the block cursor on save number `cell`, the last one a Load or a
    /// Save was confirmed on since the game started
    /// ([`SaveScreenFlow::save_number`]).
    pub fn at_save_number(mut self, cell: u8) -> Self {
        self.flow.seat_save_number(cell);
        self
    }

    fn with_pill_preroll(mut self) -> Self {
        self.flow.set_pill_preroll(self.preroll);
        self
    }

    /// The save-select session (what the screen draws).
    pub fn session(&self) -> &SaveSelectSession {
        &self.select
    }

    /// The session, mutably (a test shortening the "Now checking" beat).
    pub fn session_mut(&mut self) -> &mut SaveSelectSession {
        &mut self.select
    }

    /// The save-screen driver (the block grid, the refusal notice).
    pub fn flow(&self) -> &SaveScreenFlow {
        &self.flow
    }

    /// Whether the title art stays up behind the screen this frame: retail
    /// keeps the dimmed title strips behind the slot pills
    /// (`FUN_801DD35C` calls `FUN_801E0418` while `_DAT_8007BB00` is set)
    /// and pivots to black once a slot is confirmed.
    pub fn shows_title_backdrop(&self) -> bool {
        self.title_backdrop_shade().is_some()
    }

    /// The brightness the title art behind the screen draws at this frame,
    /// or `None` once it has gone to black: the menu overlay's ramp
    /// ([`legaia_engine_title::title_overlay::backdrop_shade`]) over the
    /// screen's pre-roll and alpha channel B, the entry word raised and the
    /// attract countdown held (the Load window does not run it down).
    pub fn title_backdrop_shade(&self) -> Option<u8> {
        legaia_engine_title::title_overlay::backdrop_shade(1, 16, self.preroll, self.alpha_b.into())
    }

    /// The live audio level the screen stores this frame, or `None` while it
    /// leaves the level alone. A successful Load's result line is retail's
    /// `LaunchFade`, which writes the level each frame under the title's
    /// entry word: `254` through the hold, then down to `0` over the launch
    /// ramp ([`legaia_engine_menus::save_select::launch_fade_music_level`]),
    /// so the title theme swells to sequence volume `127` under "Load
    /// successful." and fades out before the field loads. The pause menu's
    /// Load runs the same arm with the word down, and stores nothing.
    ///
    /// Under [`Self::carry_music`] the level holds instead of ramping down:
    /// the theme then fades as the loading window leaves.
    pub fn music_level(&self) -> Option<u8> {
        self.select
            .load_launch_ramp()
            .map(|ramp| if self.carries_music { 0 } else { ramp })
            .map(legaia_engine_menus::save_select::launch_fade_music_level)
    }

    /// Say whether the host will show a loading window over this screen's
    /// landing: the title theme then plays on under it rather than fading
    /// out with "Load successful.", which left the wait silent. A host with
    /// no window to show (the retail-faithful mode among them) never does.
    pub fn carry_music(&mut self, on: bool) {
        self.carries_music = on;
    }

    /// Whether the landing carries the theme ([`Self::carry_music`]).
    pub fn carries_music(&self) -> bool {
        self.carries_music
    }

    /// The player backed out and the pills are running back off the title:
    /// sub-mode `0x10` takes the pre-roll down `0x80` a frame, drawing the
    /// two pills alone over the brightening card and reading no button, before
    /// its menu is live (`0x801DDB30..0x801DDB74`).
    pub fn closing(&self) -> bool {
        self.closing
    }

    /// One frame of the way back to the title; `true` once it is done.
    ///
    /// PORT: FUN_801DD35C (the pre-roll's run back, `0x801DDB30..0x801DDB74`)
    fn step_closing(&mut self) -> bool {
        self.preroll -= 0x80;
        self.flow.run_pills_back(self.preroll.max(0));
        self.preroll < 0
    }

    /// One frame of the pre-roll, at a frame step of one.
    fn step_preroll(&mut self) {
        self.preroll = (self.preroll + 0x80).min(0x1000);
        self.flow.set_pill_preroll(self.preroll);
    }

    /// Step the screen one frame on `edge`, the frame's just-pressed pad
    /// bits, and `held`, the pad word itself, over the host's `ports`.
    ///
    /// The pill row and the block grid read the title tick's cursor word, the
    /// press with the pad pump's repeat pulse (`0x801DD3F8..0x801DD40C`), so
    /// a held direction walks them.
    ///
    /// The order: a refusal notice owns the pad while it is up (the edge
    /// that dismisses it drives nothing behind it); then the card read the
    /// driver is waiting on is answered off `ports`; then the block-grid
    /// cursor and the empty-block Load gate filter the edge
    /// ([`SaveScreenFlow::before_tick`]) before the session ticks on it, so
    /// a confirm commits the cell on screen. A confirmed block is read off
    /// its card; a block that will not read raises the `CardReadFailed`
    /// notice over a fresh screen instead of closing on nothing.
    // REF: FUN_801DDCCC
    pub fn step(&mut self, edge: u16, held: u16, ports: CardPorts<'_>) -> ContinueStep {
        let repeat = pump_repeat(&mut self.pad, held);
        if self.closing {
            return if self.step_closing() {
                ContinueStep::BackedOut { blip: None }
            } else {
                ContinueStep::Running { blip: None }
            };
        }
        // The card screen's own tests are `0x44` and `0x21` (`0x801DEAAC`,
        // `0x801DEC84`): L1 confirms and L2 cancels here too.
        let mut edge = legaia_engine_system::pad::mask_word(edge, edge | repeat, 0);
        // Mode `0x18` runs the pre-roll up and reads no pad; the pill row's
        // mode `0x14` takes over from its end (`0x801DDD94..0x801DDDD8`).
        if self.preroll < 0x1000 {
            edge = 0;
        }
        self.sync_ports(ports);
        let on_pills = self.select.phase().shows_title_backdrop();
        let step = self.step_screen(edge, ports);
        let ahead = if on_pills || self.select.backing_out() {
            0
        } else {
            0x100
        };
        self.alpha_b = (self.select.slide_anim_t() + ahead).min(0x1000);
        if !self.closing {
            self.step_preroll();
        }
        step
    }

    /// Take up a card put in or pulled while the screen is up (the page's
    /// rack is open to the player all along).
    fn sync_ports(&mut self, ports: CardPorts<'_>) {
        for (i, card) in ports.iter().enumerate() {
            let port = i as u8;
            if self.select.port_mounted(port) == Some(card.is_some()) {
                continue;
            }
            self.select
                .set_port(card_port_snapshot(port, card.map(|c| c.label.as_str())));
            self.flow.forget_blocks(port);
        }
    }

    fn step_screen(&mut self, edge: u16, ports: CardPorts<'_>) -> ContinueStep {
        if self.flow.tick_refusal(edge) {
            return ContinueStep::Running { blip: None };
        }
        if let Some(port) = self.flow.pending_read(&self.select) {
            self.flow
                .install_blocks(port, card_port_blocks(ports, port));
        }
        let edge = self.flow.before_tick(&mut self.select, edge);
        // Inside the save screen Start is an ordinary edge, not a close.
        let blip = menu_edge_blip(self.flow.blip_edge(edge), false);
        let pill = self.select.current_slot();
        let _ = self.select.tick(SelectInput::from_pad_edge(edge));
        let Some(outcome) = self.select.outcome() else {
            return ContinueStep::Running { blip };
        };
        if !matches!(outcome, SelectOutcome::Loaded(_)) {
            // Cancelled is the only other outcome a Load screen reaches.
            self.closing = true;
            self.flow.close_pills(pill);
            return ContinueStep::Running { blip };
        }
        let read = self
            .flow
            .commit(&self.select)
            .filter(|c| c.kind == SaveCommitKind::Load)
            .and_then(|c| {
                let card = ports.get(c.port as usize).copied().flatten()?;
                // The grid cell is the save number; its file sits in
                // whatever block the card put it.
                let block = card.block_of_save_number(usize::from(c.cell))?;
                let (save, resume) = card.save_numbered(usize::from(c.cell))?;
                Some(ContinueLoad {
                    port: c.port,
                    block,
                    save,
                    scene: resume.scene,
                    location: resume.location,
                })
            });
        match read {
            Some(load) => {
                log::info!(
                    "continue: loaded port {} block {} (scene '{}')",
                    load.port + 1,
                    load.block,
                    load.scene
                );
                ContinueStep::Loaded {
                    load: Box::new(load),
                    blip,
                }
            }
            None => {
                log::warn!("continue: the confirmed block holds no readable save");
                self.select = SaveSelectSession::title_continue(&card_port_rack(ports));
                self.flow.reset();
                self.flow.refuse(SaveRefusal::CardReadFailed);
                ContinueStep::Running { blip }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_menus::save_select::SelectPhase;

    const CROSS: u16 = 0x4000;
    const CIRCLE: u16 = 0x2000;

    fn blank_card() -> MountedCard {
        MountedCard::from_bytes(legaia_save::card::formatted_card_image(), "blank")
            .expect("a formatted card mounts")
    }

    #[test]
    fn rack_pills_follow_the_mounted_ports() {
        let card = blank_card();
        let rack = card_port_rack([None, Some(&card)]);
        assert!(rack.is_card_ports());
        let pills = rack.slots();
        assert_eq!(pills.len(), CARD_PORTS);
        assert!(!pills[0].present);
        assert!(pills[1].present);
        assert_eq!(pills[1].label, "blank");
        assert!(
            !rack_has_save([None, Some(&card)]),
            "a blank card has no save"
        );
        assert_eq!(
            card_port_blocks([None, None], 0).len(),
            SLOT_GRID_CELLS as usize
        );
    }

    /// Circle on the pills runs them back off the title over 33 frames, the
    /// card brightening behind them, and only then hands the title back: a
    /// retail film of it holds the menu's own card from the 32nd frame on.
    #[test]
    fn circle_on_the_pills_runs_them_back_off_the_title() {
        let card = blank_card();
        let ports = [Some(&card), None];
        let mut screen = ContinueScreen::open(ports);
        for _ in 0..40 {
            screen.step(0, 0, ports);
        }
        match screen.step(CIRCLE, CIRCLE, ports) {
            ContinueStep::Running { blip } => assert_eq!(blip, Some(MenuBlip::Cancel)),
            other => panic!("expected the way out, got {other:?}"),
        }
        assert!(screen.closing());
        let mut shades = vec![];
        loop {
            // No button is read on the way out.
            match screen.step(CROSS, CROSS, ports) {
                ContinueStep::Running { blip: None } => {}
                ContinueStep::BackedOut { blip: None } => break,
                other => panic!("{other:?}"),
            }
            let m = screen.flow().overlay_model(screen.session()).unwrap();
            assert_eq!((m.title, m.pill_cursor), ("", None));
            assert_eq!(m.pills, [0, 1]);
            shades.push(screen.title_backdrop_shade().unwrap());
        }
        assert_eq!(shades.len(), 32);
        assert_eq!((shades[0], shades[31]), (0x42, 0x80));
    }

    /// A port with no card in it is checked like any other and says so; a
    /// card put in while the line is up is read at once.
    #[test]
    fn an_empty_port_says_no_card_is_inserted() {
        use legaia_engine_menus::save_screen::CardNotice;
        let card = blank_card();
        let mut screen = ContinueScreen::open([None, None]);
        let none = [None, None];
        for _ in 0..40 {
            screen.step(0, 0, none);
        }
        screen.step(CROSS, CROSS, none);
        let mut checked = 0;
        while screen.flow().card_notice(screen.session()).is_none() {
            screen.step(0, 0, none);
            checked += 1;
            assert!(checked < 600);
        }
        assert_eq!(
            screen.flow().card_notice(screen.session()),
            Some(CardNotice::NoCard)
        );
        let m = screen.flow().overlay_model(screen.session()).unwrap();
        assert!(m.preview.is_none(), "no grid under it");
        let one = [Some(&card), None];
        screen.step(0, 0, one);
        assert!(matches!(
            screen.session().phase(),
            SelectPhase::NowChecking { slot: 0, .. }
        ));
    }

    /// The title art behind the slot pills fades from the title's `0x80` to
    /// the rest level `0x40` over 32 frames, then to black over 16 from the
    /// frame after a slot is confirmed (the `save_select_idle` state's ramp words).
    #[test]
    fn the_backdrop_dims_in_then_goes_to_black_on_a_confirm() {
        let card = blank_card();
        let ports = [Some(&card), None];
        let mut screen = ContinueScreen::open(ports);
        assert_eq!(screen.title_backdrop_shade(), Some(0x80));
        for _ in 0..32 {
            screen.step(0, 0, ports);
        }
        assert_eq!(screen.title_backdrop_shade(), Some(0x40));
        screen.step(CROSS, CROSS, ports);
        assert!(!screen.session().phase().shows_title_backdrop());
        let mut frames = 1;
        while screen.title_backdrop_shade().is_some() {
            screen.step(0, 0, ports);
            frames += 1;
            assert!(frames <= 17, "the fade outlasts alpha B's ramp");
        }
        assert_eq!(frames, 17);
    }

    /// A confirm on a blank card never loads: it puts the notice over the
    /// grid away and the screen goes back to the card ports.
    #[test]
    fn a_blank_card_never_loads() {
        let card = blank_card();
        let ports = [Some(&card), None];
        let mut screen = ContinueScreen::open(ports);
        screen.session_mut().set_now_checking_frames(1);
        let (mut noticed, mut dismissed) = (false, false);
        for f in 0..400u32 {
            let edge = if f % 4 == 0 { CROSS } else { 0 };
            match screen.step(edge, edge, ports) {
                ContinueStep::Running { .. } => {}
                other => panic!("frame {f}: {other:?}"),
            }
            match screen.session().phase() {
                SelectPhase::SlotPreview { .. } => noticed = true,
                SelectPhase::Browsing { .. } => dismissed |= noticed,
                SelectPhase::NowChecking { .. } => {}
                other => panic!("frame {f}: {other:?}"),
            }
        }
        assert!(noticed && dismissed, "{noticed} {dismissed}");
    }
}
