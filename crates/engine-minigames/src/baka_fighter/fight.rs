//! The [`BakaFight`] session state, its builders and read accessors.

use super::*;
use legaia_engine_system::rand::BiosRand;
use legaia_minigame_formats::baka_opponents::{BakaActionSet, BakaOpponent};

/// The base every host folds its frame count into to seed a cabinet
/// (`BAKA_RNG_BASE ^ frame`): the play hosts with the world frame, the
/// standalone minigames page with its own stepped-frame count. A port
/// choice, not a retail literal - one shared base keeps a replayed pad
/// stream deterministic on every host.
pub const BAKA_RNG_BASE: u32 = 0xBA4A_F19A;

/// What one [`BakaFight::frame`] hands the host's winnings accumulator
/// (retail's mode-24 `_DAT_80084440`, the coin prize - not party gold).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct BakaFrameOutcome {
    /// Coins the result tally drained this frame (`FUN_801D239C`'s add).
    pub paid: u32,
    /// The game-over state forfeited the pot: the accumulator empties.
    pub forfeit: bool,
    /// The cabinet's exit state finished: the host leaves the minigame.
    pub exit: bool,
}

/// Match phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MatchPhase {
    /// Exchanges run; fighters choose and resolve.
    Fighting,
    /// A round just ended (winner indexed); the next tick starts the next round.
    RoundOver(usize),
    /// The match is decided.
    MatchOver(usize),
}

/// The SFX cue the duel fires when an exchange's damage lands.
///
/// Retail queues sound by writing a cue id straight into the 4-entry ring at
/// `_DAT_8007B6D8`, which the drainer `FUN_80016B6C` resolves against the
/// static descriptor table (`&DAT_8006F198 + id*8`, see
/// `docs/formats/sfx-table.md`). The damage kernel `FUN_801D3B18` writes `9`.
///
/// It is the only cue the *fight* fires: a sweep of the whole duel overlay
/// finds exactly four ring writes - this one plus the menu / tally blips
/// ([`BAKA_CUE_CONFIRM`] / [`BAKA_CUE_CURSOR`] / [`BAKA_CUE_CANCEL`]), which
/// belong to the surrounding UI, not to [`BakaFight`]. Round-start banners,
/// KOs, draws and victory poses are **silent** in retail.
pub const BAKA_CUE_HIT: u8 = 0x09;
/// Menu confirm blip (duel menu SM). Not fired by [`BakaFight`] - the host's
/// UI owns it.
pub const BAKA_CUE_CONFIRM: u8 = 0x20;
/// Menu cursor-move blip, also the score-tally tick (`FUN_801D239C`).
pub const BAKA_CUE_CURSOR: u8 = 0x21;
/// Menu cancel blip.
pub const BAKA_CUE_CANCEL: u8 = 0x37;

/// The stand of an afterimage's ghosts ([`BakaFight::ghost_stand`]).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GhostStand {
    /// Each seat's world position.
    pub at: [[f32; 3]; 2],
    /// The actors' view it was carried into eye space under.
    pub view: legaia_engine_camera::psx_camera::FieldCameraView,
}

/// The running Baka Fighter duel.
#[derive(Debug, Clone)]
pub struct BakaFight {
    pub(super) cfg: [FighterConfig; 2],
    pub(super) f: [FighterState; 2],
    /// SFX cue ids queued this tick, in fire order - the host's view of the
    /// retail cue-ring writes. Drained by [`BakaFight::take_cues`].
    pub(super) cues: Vec<u8>,
    /// Which slots the CPU picker drives (slot 1 in retail; both for demos).
    pub(super) ai_controlled: [bool; 2],
    /// Round index (`DAT_801dbf20`).
    pub(super) round: u32,
    /// Per-exchange settle timer (`DAT_801dbf54`). No seeder exists in the
    /// dumped corpus - it only ever decays - so it starts (and stays) 0
    /// unless a host installs a pace.
    pub(super) settle_timer: i32,
    pub(super) phase: MatchPhase,
    pub(super) rng: BiosRand,
    pub(super) last_exchange: Option<ExchangeReport>,
    /// The end-of-match score tally, installed once the player takes the
    /// match (`FUN_801d239c`'s screen). `None` until then, and on a loss -
    /// a beaten player is paid nothing.
    pub(super) tally: Option<BakaTally>,
    /// The two overlay score-bonus tables, when a host has parsed them.
    pub(super) score_tables: Option<BakaScoreTables>,
    /// `DAT_801dbec8` - the running **maximum** of the player's hit streak,
    /// which retail latches once per frame in the HUD renderer
    /// (`FUN_801d2afc`: `if (DAT_801dbec8 <= DAT_801dc094) DAT_801dbec8 =
    /// DAT_801dc094;`). `DAT_801dc094` is `&DAT_801dbfec[1 * 0x2a]` - slot 1's
    /// consecutive-hits-taken counter, i.e. how long a streak the player is
    /// currently landing.
    pub(super) max_combo: i32,
    /// The player took the round and its score is not in the rows yet.
    pub(super) round_unpaid: bool,
    /// The three score rows `FUN_801d2a28` accumulates into
    /// (`DAT_801dbee0` / `DAT_801dbed8` / `DAT_801dbedc`), which the
    /// end-of-match [`BakaTally`] then drains.
    pub(super) score_rows: [i32; 3],
    /// The round chrome, advanced once per [`BakaFight::tick_with_input`].
    pub(super) chrome: crate::baka_fighter_chrome::BakaChrome,
    /// The chrome frame the last tick produced.
    pub(super) chrome_frame: crate::baka_fighter_chrome::ChromeFrame,
    /// The round-result banner sub-state `DAT_801DBF84`: non-zero once this
    /// round's result banners are up, so they rise once per round.
    pub(super) result_latch: bool,
    /// Each seat's colour word `+0x74` and depth-cue level `+0x78`, as its
    /// combat tick last wrote them ([`crit_flash_colour`]).
    pub(super) fighter_colour: [(u32, u16); 2],
    /// `DAT_801DBF24` - the player has not been hit this round. Raised at the
    /// round's setup, cleared by the two exchange arms that damage slot 0;
    /// a win with it still up is the PERFECT!! banner.
    pub(super) player_untouched: bool,
    /// The cabinet shell state machine (`FUN_801CF388`), stepped once per
    /// tick. Retail has the nesting the other way up - the cabinet SM owns the
    /// frame and the fight resolution runs under it - but the port's host
    /// enters through the duel, so the duel owns the frame and the cabinet
    /// runs as its shell. The state the cabinet occupies while a duel is live
    /// is the same one retail uses ([`crate::baka_cabinet::ST_DUEL`]), so the
    /// bracket it drives (round count, stage advance, the win / lose exits,
    /// the pot) is retail's.
    pub(super) cabinet: crate::baka_cabinet::BakaCabinet,
    /// The cabinet frame the last tick produced.
    pub(super) cabinet_frame: crate::baka_cabinet::CabinetFrame,
    /// The picture the exit state fades: the cabinet's cells as the last frame
    /// ahead of it drew them, and the subtraction each of retail's two display
    /// buffers has taken so far (`hold_exit_picture`).
    pub(super) exit_hold: Option<(Vec<crate::baka_cabinet::SheetCell>, [u32; 2])>,
    /// The cabinet's live fade actors.
    pub(super) fades: Vec<legaia_engine_system::fade::FadeState>,
    /// The roster + action tables the fight was built from, kept so the
    /// cabinet's between-rung opponent install (`ST_OPPONENT_INSTALL`) can
    /// seat the next rung's fighter. `None` for a fight built from bare
    /// configs, which re-seats the same opponent instead.
    pub(super) tables: Option<std::sync::Arc<(Vec<BakaOpponent>, Vec<BakaActionSet>)>>,
    /// The packed pad edge the host handed over for the next cabinet tick
    /// (consumed by it). See [`Self::set_cabinet_pad`].
    pub(super) cabinet_pad: u16,
    /// The retail pad pump's second half over the held word [`Self::frame`]
    /// is handed (`FUN_8001822C` from `0x800184E0`), kept for its 32-vsync
    /// AND window `_DAT_8007B938`: the player select folds it into the edge
    /// (`0x801CFA74`), so a direction held for the whole window steps the
    /// cursor every frame. One pump per call, which is one vsync.
    pub(super) cabinet_hold: legaia_engine_system::retail_pad::RetailPadState,
    /// The frame-step floor the cabinet last stored (`_DAT_8007B9D8`):
    /// [`SECRET_TALLY_FRAME_STEP`] once the secret opponent's tally arm has
    /// run, `1` again once the opponent install has. The pacing tail raises
    /// the measured step to it ([`super::pacing::BakaPacer::end_frame`]).
    pub(super) step_floor: i32,
    /// Vsyncs since [`Self::frame`]'s last game tick.
    pub(super) vsync_phase: i32,
    /// A harness's word on the next vsync ([`Self::seat_frame`]).
    pub(super) seated_frame: Option<Option<super::SeatedFrame>>,
    /// Vsyncs the last game frame spans ([`super::pacing::BakaPacer::end_frame`]).
    pub(super) frame_span: i32,
    /// The step the running game frame was ticked with.
    pub(super) running_step: i32,
    /// The frame driver's step law over the cabinet's frames.
    pub(super) pacer: super::pacing::BakaPacer,
    /// Retail's pad pipeline ([`Self::set_retail_pad`]): the held words of
    /// the vsyncs since the frame before opened, the vsync each frame samples
    /// and the word the last sample took.
    pub(super) retail_pad: Option<super::pacing::FramePad>,
    /// Pad edges seen on vsyncs between two game ticks, held for the next.
    pub(super) held_edge: u16,
    /// Hold the opponent install `0x1E` for its CD load
    /// ([`super::OPPONENT_INSTALL_LOAD_VSYNCS`]), as retail does; off by
    /// default, where the load is instant ([`Self::set_install_load_hold`]).
    pub(super) install_load_hold: bool,
    /// Vsyncs the install's load still holds the cabinet; `0` when no load is
    /// in flight.
    pub(super) install_wait: i32,
    /// Opponent installs this cabinet has held for: the first reads from
    /// the attract card's head position, a later one from the tally's
    /// ([`super::NEXT_OPPONENT_INSTALL_LOAD_VSYNCS`]).
    pub(super) installs_held: u32,
    /// Vsyncs the all-clear fighter's load still holds the cabinet
    /// ([`super::CLEAR_FIGHTER_LOAD_VSYNCS`]); `0` when none is in flight.
    pub(super) clear_load_wait: i32,
    /// Both fighters' strike data. With it installed an exchange is booked
    /// only on the tick the winner's strike lands (retail's `+0x0C == 1`
    /// gate); without it (a fight built from bare configs) the exchange
    /// resolves the tick both sides have chosen.
    pub(super) strike: Option<[StrikeTable; 2]>,
    /// `DAT_1F80037D` - the frame-rate divisor both clips step by.
    pub(super) rate_divisor: i32,
    /// The live afterimage actors (one per special commit).
    pub(super) afterimages: Vec<crate::baka_fighter_chrome::AfterimageActor>,
    /// What each afterimage drew on the last tick, by owner slot.
    pub(super) afterimage_frames: Vec<(usize, crate::baka_fighter_chrome::AfterimageFrame)>,
    /// Every roster fighter's clip headers, when a host staged them.
    pub(super) roster_clips: Option<std::sync::Arc<Vec<ClipHeaders>>>,
    /// Each seat's display clip (actor `+0x5C` / `+0x68`), stepped every
    /// tick by [`Self::tick_presentation`].
    pub(super) motion: [crate::baka_duel::FighterMotion; 2],
    /// The arena camera.
    pub(super) camera: crate::baka_duel::DuelCamera,
    /// Each seat's roster `+0x44` stand-off (`0` for a bare-config fight).
    pub(super) stand_off: [i32; 2],
    /// Each seat's Z off the duel line (the result close-up's step).
    pub(super) stand_z: [i32; 2],
    /// The player's special-commit camera glides, by party fighter.
    pub(super) special_cameras: Vec<[i16; 20]>,
    /// The packed held pad word (`_DAT_8007B850`) the host handed over for
    /// the next tick ([`Self::set_held_pad`]).
    pub(super) held_pad: u16,
    /// A round setup (cabinet state `0x32`) is due on the next presentation
    /// tick - the first round's and every later one's.
    pub(super) setup_pending: bool,
    /// Frames the player-select lineup has been on stage - the clock its
    /// three idle clips run off ([`Self::select_lineup`]).
    pub(super) select_clock: i32,
    /// The lineup's three idle clips ([`Self::lineup_cursors_after`]).
    pub(super) select_motion: [crate::baka_duel::FighterMotion; 3],
    /// The round-start cameo's actor, while it walks: its phase `+0x22` and
    /// the clip cursor `+0x68` its clip selector advances.
    pub(super) cameo: Option<CameoActor>,
    /// The all-clear fighter, from the `0xFB -> 0xFC` edge to the exit.
    pub(super) clear_fighter: Option<crate::baka_fighter_chrome::ClearFighter>,
    /// `DAT_801DBF50` - raised by a special's commit (`0x801D4578`), cleared
    /// by the round setup (`0x801CFFD8`). The impact pair reads it for its
    /// Z lift.
    pub(super) special_latch: bool,
    /// The impact pair's effect parts ([`crate::baka_impact_fx`]).
    pub(super) impact: crate::baka_impact_fx::ImpactFx,
    /// The pause menu's disc text ([`Self::with_overlay_text`]). Without it the
    /// menu has nothing to draw, so the duel's pause edge stays shut.
    pub(super) pause_text: Option<legaia_minigame_formats::baka_opponents::BakaPauseText>,
    /// `DAT_801DC124`: the action the player's commit left for the opponent's
    /// tick to answer, `-1` when there is none. Seeded `-1` by the round setup
    /// (`0x801D015C`).
    pub(super) player_commit: i32,
    /// The duel's pause gate `DAT_801DBEC4`, as the last combat ticks that
    /// ran their logic half left it ([`Self::pause_ready`]).
    pub(super) pause_gate: bool,
    /// The attack each seat's pad asks for on the next combat tick.
    pub(super) pad_attack: [Option<BakaAttack>; 2],
    /// `DAT_801DBEA0` / `DAT_801DBEA4`: the two motor levels the damage arms
    /// store and the round SM decays, which the cabinet hands to the rumble
    /// words every frame (`0x801CF3E8..0x801CF3F4`).
    pub(super) rumble: [i32; 2],
    /// The round SM retired itself on a teardown phase
    /// ([`super::RoundSmHead::Retire`]); the next match spawns a new one.
    pub(super) round_sm_retired: bool,
    /// `DAT_801DBEC0`: what the damage kernel's push has left for the
    /// camera focus to follow (`0x801D1FEC..0x801D2070`).
    pub(super) push_ease: i32,
    /// The facing words, block `+0x28` per seat (`DAT_801DBFE4` /
    /// `DAT_801DC08C`): the round setup clears the player's and sets the
    /// opponent's (`0x801CFFF8` / `0x801CFFFC`), and the round SM's body
    /// re-derives both from the actors' X every duel frame
    /// ([`super::facing_flags`]).
    pub(super) facing: [bool; 2],
    /// Both actors' X off the round setup's stand: the kernel's `+/-0x20`.
    pub(super) push_x: i32,
    /// Where each seat's tick drew its shadow disc ([`Self::disc_position`]).
    pub(super) disc_at: [[f32; 3]; 2],
    /// Both seats' positions and the actors' view as the last frame's draw
    /// walk had them.
    pub(super) stood: Option<GhostStand>,
    /// [`Self::ghost_stand`].
    pub(super) ghost_stand: Option<GhostStand>,
    /// Actor `+0x6A` before its `>> 3`: `speed * divisor`.
    pub(super) clip_rate: [i32; 2],
    /// The combat ticks ran this frame's clip selectors.
    pub(super) clips_stepped: bool,
}

/// The round-start cameo actor (`FUN_801D6310`'s record): its phase and the
/// clip cursor under the clip it is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CameoActor {
    /// `+0x22`.
    pub phase: i16,
    /// `+0x68`, 1/16 frame.
    pub cursor: i32,
    /// `+0x5C` the cursor belongs to.
    pub clip: i16,
}

impl CameoActor {
    /// This frame's pose ([`crate::baka_fighter_chrome::cameo_pose`]).
    pub fn pose(&self) -> Option<crate::baka_fighter_chrome::CameoPose> {
        crate::baka_fighter_chrome::cameo_pose(self.phase)
    }
}

/// The colour word a fighter draws under: the neutral `0x808080`.
pub const FIGHTER_COLOUR_WORD: u32 = 0x0080_8080;
/// The comeback critical's flash word: the far colour `(0xE0, 0xE0, 0x80)`.
pub const CRIT_FLASH_COLOUR_WORD: u32 = 0x0080_E0E0;
/// The flash's depth-cue level: all the way to the far colour.
pub const CRIT_FLASH_LEVEL: u16 = 0x1000;

/// The colour word `+0x74` and depth-cue level `+0x78` the combat tick
/// writes on its fighter every frame: a seat with a comeback critical pending
/// (block `+0xA0`) flashes on the cabinet's odd frames (`DAT_801DC130 & 1`),
/// cued all the way to `0x80E0E0`, and draws at the neutral word otherwise.
///
/// PORT: FUN_801d3f44 (`0x801D3FCC..0x801D4010`)
pub fn crit_flash_colour(crit_pending: bool, cabinet_frames: i32) -> (u32, u16) {
    if crit_pending && cabinet_frames & 1 != 0 {
        (CRIT_FLASH_COLOUR_WORD, CRIT_FLASH_LEVEL)
    } else {
        (FIGHTER_COLOUR_WORD, 0)
    }
}

impl BakaFight {
    /// Start a best-of-3 match: `player_cfg` in slot 0 (pad-driven),
    /// `opponent_cfg` in slot 1 (CPU picker).
    pub fn new(player_cfg: FighterConfig, opponent_cfg: FighterConfig, seed: u32) -> Self {
        Self {
            cfg: [player_cfg, opponent_cfg],
            f: [FighterState::new(), FighterState::new()],
            cues: Vec::new(),
            ai_controlled: [false, true],
            round: 0,
            settle_timer: 0,
            phase: MatchPhase::Fighting,
            rng: BiosRand::new(seed),
            last_exchange: None,
            tally: None,
            score_tables: None,
            max_combo: 0,
            round_unpaid: false,
            score_rows: [0; 3],
            chrome: crate::baka_fighter_chrome::BakaChrome::default(),
            chrome_frame: crate::baka_fighter_chrome::ChromeFrame::default(),
            result_latch: false,
            fighter_colour: [(FIGHTER_COLOUR_WORD, 0); 2],
            player_untouched: true,
            cabinet: {
                let mut c = crate::baka_cabinet::BakaCabinet::new();
                c.enter_duel();
                c
            },
            // Born in the duel state, whose frames draw the arena.
            exit_hold: None,
            cabinet_frame: crate::baka_cabinet::CabinetFrame {
                draw_arena: true,
                ..Default::default()
            },
            fades: Vec::new(),
            tables: None,
            cabinet_pad: 0,
            cabinet_hold: Default::default(),
            step_floor: 1,
            vsync_phase: 0,
            seated_frame: None,
            frame_span: 1,
            running_step: 1,
            pacer: super::pacing::BakaPacer::default(),
            retail_pad: None,
            held_edge: 0,
            install_load_hold: false,
            install_wait: 0,
            installs_held: 0,
            clear_load_wait: 0,
            strike: None,
            rate_divisor: STRIKE_RATE_DIVISOR,
            afterimages: Vec::new(),
            afterimage_frames: Vec::new(),
            roster_clips: None,
            motion: Default::default(),
            // Born in the duel state: no banner arm runs to spin the camera.
            camera: crate::baka_duel::DuelCamera::settled(),
            stand_off: [0; 2],
            stand_z: [0; 2],
            special_cameras: Vec::new(),
            held_pad: 0,
            setup_pending: true,
            select_clock: 0,
            select_motion: Default::default(),
            cameo: None,
            clear_fighter: None,
            special_latch: false,
            impact: crate::baka_impact_fx::ImpactFx::default(),
            pause_text: None,
            player_commit: -1,
            // A fight stands as the duel state's entry frame leaves it: the
            // cabinet zeroes the gate on the way in (`0x801D05E4`) and that
            // frame's combat ticks raise it again on the idle clip.
            pause_gate: true,
            pad_attack: [None; 2],
            rumble: [0; 2],
            round_sm_retired: false,
            push_ease: 0,
            facing: super::ROUND_SETUP_FACING,
            push_x: 0,
            disc_at: [[0.0; 3]; 2],
            stood: None,
            ghost_stand: None,
            clip_rate: [super::SPAWN_CLIP_RATE; 2],
            clips_stepped: false,
        }
    }

    /// Install the impact pair's four spawn templates
    /// ([`crate::baka_impact_fx::ImpactTemplates::from_overlay`]). Without
    /// them a decided exchange spawns no effect.
    pub fn with_impact_templates(mut self, t: crate::baka_impact_fx::ImpactTemplates) -> Self {
        self.impact = crate::baka_impact_fx::ImpactFx::with_templates(t);
        self
    }

    /// [`Self::with_impact_templates`] off the as-loaded PROT 0976 image; a
    /// no-op when the templates do not read.
    pub fn with_impact_overlay(self, overlay_0976: &[u8]) -> Self {
        match crate::baka_impact_fx::ImpactTemplates::from_overlay(overlay_0976) {
            Some(t) => self.with_impact_templates(t),
            None => self,
        }
    }

    /// Read the pause menu's text off the as-loaded PROT 0976 image.
    pub fn with_overlay_text(mut self, overlay_0976: &[u8]) -> Self {
        self.pause_text = legaia_minigame_formats::baka_opponents::parse_pause_text(overlay_0976);
        self
    }

    /// The pause menu's frame and lines this frame, or `None` off its states.
    /// The arm that ran draws it, whatever state it leaves for: the frame the
    /// duel opens the menu on still shows the duel, and the frame a press
    /// closes it on still shows the menu.
    pub fn pause_panel(
        &self,
    ) -> Option<(
        crate::baka_cabinet::PauseFrame,
        Vec<crate::baka_cabinet::PauseLine>,
    )> {
        crate::baka_cabinet::pause_panel(
            self.cabinet.ran(),
            self.cabinet.menu_cursor(),
            self.pause_text.as_ref()?,
        )
    }

    /// The live impact effect parts.
    pub fn impact_fx(&self) -> &crate::baka_impact_fx::ImpactFx {
        &self.impact
    }

    /// Install both fighters' strike data (action-record speed + strike
    /// frames), switching exchange booking to the retail keyframe gate.
    pub fn with_strike_tables(mut self, tables: [StrikeTable; 2]) -> Self {
        self.strike = Some(tables);
        self
    }

    /// A fighter's strike clock, for a host that paces the swing off it.
    pub fn strike_clock(&self, slot: usize) -> StrikeClock {
        self.f[slot].clock
    }

    /// Stage one fighter's clip headers (its ANM bank's records for actions
    /// `0..9`), so the strike clock honours the double-step bit and the
    /// afterimage expires on the special clip's real end. A no-op on a fight
    /// without strike tables.
    pub fn set_clip_headers(&mut self, slot: usize, clips: ClipHeaders) {
        if let Some(st) = self.strike.as_mut()
            && let Some(t) = st.get_mut(slot)
        {
            t.clips = clips;
        }
    }

    /// Stage every roster fighter's clip headers ([`roster_clip_headers`]):
    /// both seats take theirs now, and each rung the cabinet installs takes
    /// its own.
    pub fn with_roster_clip_headers(mut self, headers: Vec<ClipHeaders>) -> Self {
        for slot in 0..2 {
            if let Some(h) = headers.get(self.cfg[slot].roster_id) {
                self.set_clip_headers(slot, *h);
            }
        }
        self.roster_clips = Some(std::sync::Arc::new(headers));
        self
    }

    /// The frame-rate divisor both fighters' clips step by (`DAT_1F80037D`).
    pub fn rate_divisor(&self) -> i32 {
        self.rate_divisor
    }

    /// A seat's display clip ([`crate::baka_duel::FighterMotion`]).
    pub fn motion(&self, slot: usize) -> crate::baka_duel::FighterMotion {
        self.motion[slot & 1]
    }

    /// The arena camera.
    pub fn duel_camera(&self) -> &crate::baka_duel::DuelCamera {
        &self.camera
    }

    /// Stage the player's special-commit camera glides
    /// ([`crate::baka_duel::parse_special_cameras`]). Without them a
    /// player special leaves the camera where it is.
    pub fn with_special_cameras(mut self, rows: Vec<[i16; 20]>) -> Self {
        self.special_cameras = rows;
        self
    }

    /// Hand the duel this frame's **packed** held pad word (`_DAT_8007B850`,
    /// Legaia's layout). Its one reader is the round setup's cameo test
    /// (`0x801D0190..0x801D01C4`): Triangle held (`0x10`) at a round setup
    /// sends the ring girl on.
    /// Run retail's CD-load hold on the opponent install: the play hosts
    /// raise it with `WorldToggles::skip_load_holds` off (the retail-faithful
    /// mode), the minigames page leaves it off.
    pub fn set_install_load_hold(&mut self, on: bool) {
        self.install_load_hold = on;
        if !on {
            self.install_wait = 0;
            self.clear_load_wait = 0;
        }
    }

    /// Which machine's CD response the announcer's polls pace the frames
    /// against ([`super::pacing::CdPollTiming`]; PCSX-Redux's by default).
    pub fn set_cd_timing(&mut self, timing: super::pacing::CdPollTiming) {
        self.pacer.set_timing(timing);
    }

    /// Read the pad as retail's frame driver does: once a frame, at the end
    /// of the frame body (`FUN_8001822C` from `FUN_80016B6C`), acted on by
    /// the frame after ([`super::pacing::FramePad`]). Off (the default), a
    /// press reaches the cabinet's next game tick from the vsync it lands
    /// on. The play hosts raise it with `WorldToggles::immediate_pad` down.
    pub fn set_retail_pad(&mut self, on: bool) {
        if on != self.retail_pad.is_some() {
            self.retail_pad = on.then(super::pacing::FramePad::default);
        }
    }

    /// The frame step the next game frame runs on (`DAT_1F800393`).
    pub fn frame_step(&self) -> u8 {
        self.pacer.step()
    }

    /// What the last game frame stored in the frame driver's ring.
    pub fn frame_cost(&self) -> u16 {
        self.pacer.newest()
    }

    pub fn set_held_pad(&mut self, packed: u16) {
        self.held_pad = packed;
    }

    /// [`crate::baka_cabinet::BakaCabinet::enter_all_clear`].
    #[doc(hidden)]
    pub fn enter_all_clear(&mut self, stage_display: i32) {
        self.cabinet.enter_all_clear(stage_display);
    }

    /// The all-clear fighter, while it is on stage.
    pub fn clear_fighter(&self) -> Option<crate::baka_fighter_chrome::ClearFighter> {
        self.clear_fighter
    }

    /// Seat `slot`'s colour word `+0x74` and depth-cue level `+0x78`: the
    /// comeback critical's flash ([`crit_flash_colour`]).
    pub fn fighter_colour(&self, slot: usize) -> (u32, u16) {
        self.fighter_colour[slot & 1]
    }

    /// Whether the all-clear has retired duel seat `slot`: the opponent's
    /// actor on the `0xFA -> 0xFB` edge (`+0x10 |= 8`, `0x801D1A20..0x801D1A40`),
    /// the player's on `0xFB -> 0xFC` (`0x801D1A84..0x801D1AA4`). Both
    /// fighters retire themselves once the match phase is torn down
    /// (`0x801D3F84..0x801D3F9C`), as a lost match's wipe closes.
    pub fn seat_retired(&self, slot: usize) -> bool {
        use crate::baka_cabinet::{ST_CLEAR_B, ST_CLEAR_C, ST_CLEAR_E};
        let first = if slot & 1 == 1 {
            ST_CLEAR_B
        } else {
            ST_CLEAR_C
        };
        (first..=ST_CLEAR_E).contains(&self.cabinet.state())
            || (self.cabinet.match_phase() == 0 && !self.cabinet.front_end())
    }

    /// Whether the player's fighter draws nothing this frame: its block's
    /// visibility word is down (`BakaCabinet::player_shown`) or the scene is
    /// suppressed, when the fighter tick leaves before its shadow too
    /// ([`Self::scene_suppressed`]).
    ///
    /// PORT: FUN_801d3f44 (`0x801D4014..0x801D406C`, the hide bit `+0x10 |= 2`)
    pub fn player_hidden(&self) -> bool {
        !self.cabinet.player_shown() || self.scene_suppressed()
    }

    /// The scene suppress `0x801DBED4`: no arena, no HUD and no player while
    /// it is up - from a lost match's wipe through the game-over screen, and
    /// from a secret challenger's announcement to its round's camera spin.
    pub fn scene_suppressed(&self) -> bool {
        self.cabinet.scene_suppressed()
    }

    /// The round-start cameo, while it is on stage.
    pub fn cameo(&self) -> Option<CameoActor> {
        self.cameo
    }

    /// The roster id in the player seat.
    pub fn player_roster(&self) -> usize {
        self.cfg[0].roster_id
    }

    /// A seat's world position: the round setup stands the player at
    /// `X = -(stand_off + 200)` and the opponent at `+(stand_off + 200)`, on
    /// the `Y = Z = 0` duel line (`0x801D005C..0x801D00F4`).
    pub fn fighter_position(&self, slot: usize) -> [f32; 3] {
        let x = (self.stand_off[slot & 1] + 200) as f32;
        let z = self.stand_z[slot & 1] as f32;
        let x = if slot & 1 == 0 { -x } else { x };
        [x + self.push_x as f32, 0.0, z]
    }

    /// Where a seat's shadow disc draws this frame. Each combat tick draws its
    /// own (`jal 0x801D6BB8` at `0x801D47F4`), and the round SM runs between
    /// the two: on the frame of a blow the player's disc stands where he
    /// stood ahead of the push, the opponent's where it leaves him.
    pub fn disc_position(&self, slot: usize) -> [f32; 3] {
        self.disc_at[slot & 1]
    }

    /// What an afterimage's ghosts stand by this frame. Their own transform
    /// call (`jal 0x8003D344` at `0x801D4B98`) goes through a register the
    /// routine never sets, so the mesh pass reads the actor's `+0x2C` as the
    /// last frame's draw walk left it: that frame's position under that
    /// frame's view, turned by this one's. `None` ahead of a first frame.
    ///
    /// REF: FUN_801d49e8, FUN_8001b964
    pub fn ghost_stand(&self) -> Option<&GhostStand> {
        self.ghost_stand.as_ref()
    }

    /// A seat's yaw: the combat tick writes `+0x26 = 0x400` while the block's
    /// facing word `+0x28` is clear and `-0x400` while it is set
    /// (`0x801D4070..0x801D4084`); the round setup clears it for the player
    /// and sets it for the opponent (`0x801CFFF8` / `0x801CFFFC`), and the
    /// round SM re-derives it from the actors' X ([`super::facing_flags`]).
    pub fn fighter_yaw(&self, slot: usize) -> i32 {
        if self.facing[slot & 1] { -0x400 } else { 0x400 }
    }

    /// A seat's facing word, block `+0x28` ([`super::facing_flags`]).
    pub fn facing(&self, slot: usize) -> bool {
        self.facing[slot & 1]
    }

    /// A seat's world X as the actor's `+0x14` halfword holds it: the round
    /// setup's stand ([`Self::fighter_position`]) plus the pushes the damage
    /// kernel steps both actors by, wrapped to 16 bits as the `sh` stores it.
    pub fn fighter_x(&self, slot: usize) -> i16 {
        let x = self.stand_off[slot & 1] + 200;
        let x = if slot & 1 == 0 { -x } else { x };
        x.wrapping_add(self.push_x) as i16
    }

    /// The afterimages the last tick drew: `(owner slot, frame)` per live
    /// actor, with each ghost pass's lagged cursor and depth-cue level.
    pub fn afterimages(&self) -> &[(usize, crate::baka_fighter_chrome::AfterimageFrame)] {
        &self.afterimage_frames
    }

    /// Hand the cabinet this frame's **packed** pad edge (`_DAT_8007B874`,
    /// Legaia's layout - `baka_cabinet::CABINET_*`).
    ///
    /// The duel state's one read is the pause edge `0x110`. Triangle is one of
    /// its bits and also the button the round setup's cameo test reads held,
    /// which does not collide: the setup reads the level before the duel state
    /// is up, the duel state reads the edge. Without the disc's menu text
    /// ([`Self::with_overlay_text`]) the edge stays shut, so a bare test
    /// fixture never pauses on nothing.
    pub fn set_cabinet_pad(&mut self, edge: u16) {
        self.cabinet_pad = edge;
    }

    /// The roster id of the fighter in the opponent seat.
    pub fn opponent_roster(&self) -> usize {
        self.cfg[1].roster_id
    }

    /// Supply the two overlay score-bonus tables so the per-round score rows
    /// accumulate. Without them every [`baka_round_score`] lookup misses and
    /// the rows stay empty.
    pub fn with_score_tables(mut self, tables: BakaScoreTables) -> Self {
        self.cabinet.seats = tables.seats;
        self.score_tables = Some(tables);
        self
    }

    /// Arm the cabinet's intro title card so the first ticks run it.
    pub fn with_intro_card(mut self) -> Self {
        self.chrome = crate::baka_fighter_chrome::BakaChrome::with_intro();
        self
    }

    /// The announcer lines to stage ahead of use
    /// ([`crate::baka_fighter_chrome::BakaChrome::take_xa_prestage`]): the
    /// chrome's whole list on the first call, the next round's banner line
    /// on each round advance. Both play hosts drain it every duel tick.
    pub fn take_xa_prestage(&mut self) -> Vec<crate::baka_fighter_chrome::XaCue> {
        self.chrome.take_xa_prestage(self.round as i32)
    }

    /// The chrome frame the last tick produced - the round banner, countdown
    /// and title-card draws plus any announcer line they fired.
    pub fn chrome_frame(&self) -> &crate::baka_fighter_chrome::ChromeFrame {
        &self.chrome_frame
    }

    /// Whether this round's result banners are up: the round SM's banner
    /// sub-state `DAT_801DBF84` non-zero.
    pub fn result_raised(&self) -> bool {
        self.result_latch
    }

    /// The chrome runner itself, for a host that wants its sprite pool.
    pub fn chrome(&self) -> &crate::baka_fighter_chrome::BakaChrome {
        &self.chrome
    }

    /// The cabinet frame the last tick produced - the shell state, the
    /// arena / HUD draw flags and the HUD layout
    /// ([`crate::baka_cabinet::BakaCabinet`], the `FUN_801CF388` port).
    pub fn cabinet_frame(&self) -> &crate::baka_cabinet::CabinetFrame {
        &self.cabinet_frame
    }

    /// Whether the exit state holds the last picture: nothing is redrawn under
    /// its fade (`hold_exit_picture`).
    pub fn picture_held(&self) -> bool {
        self.exit_hold.is_some()
    }

    /// The farthest ordering-table bucket drawn undithered this frame, or
    /// `None`. The gradient wipe and the all-clear fade each link a draw-mode
    /// packet with the dither bit down at the head of their bucket
    /// (`SetDrawMode(0, 0, 0x46)` at `0x801D6530..0x801D654C`, and
    /// `FUN_80024EE4`'s at `0x80024FAC..0x80024FCC`), and no widget nearer
    /// than it raises the bit again.
    ///
    /// REF: FUN_801D6480, FUN_80024EE4
    pub fn dither_cut(&self) -> Option<u32> {
        let frame = &self.cabinet_frame;
        let wipe = frame.wipe.map(|w| w.bucket);
        let fade = frame
            .clear_fade
            .map(|_| crate::baka_cabinet::CLEAR_FADE_BUCKET);
        wipe.into_iter().chain(fade).max()
    }

    /// The vsyncs the running game frame spans, and the step it runs at
    /// (`DAT_1F800393`).
    pub fn frame_span_vsyncs(&self) -> u64 {
        self.frame_span.max(1) as u64
    }

    /// Say for the next vsync whether a game frame opens on it, on which step
    /// and under which pad words, in place of the pacer, the pad pipeline and
    /// the install's load hold: a film of retail's cabinet runs the port's on
    /// retail's own frames. A harness seat; unset, the pacer's law stands.
    #[doc(hidden)]
    pub fn seat_frame(&mut self, opens: Option<super::SeatedFrame>) {
        self.seated_frame = Some(opens);
    }

    /// Stand the cabinet's blink phase (`DAT_801DC12C`) on a capture's word:
    /// it runs from the overlay's load and nothing clears it. A harness seat.
    #[doc(hidden)]
    pub fn seat_blink(&mut self, phase: i32) {
        self.cabinet.seat_blink(phase);
    }

    pub fn running_step(&self) -> u32 {
        self.running_step.max(1) as u32
    }

    /// A secret challenger's announcement, from its first frame: a seam for
    /// what takes four won matches and a score of 250,000 to reach.
    #[doc(hidden)]
    pub fn seat_secret_challenger(&mut self) {
        self.cabinet.seat_secret_challenger();
        self.camera.result_close_up(true);
    }

    /// The cabinet's live full-screen fades ([`CabinetFrame::fade`]), in spawn
    /// order.
    ///
    /// [`CabinetFrame::fade`]: crate::baka_cabinet::CabinetFrame::fade
    pub fn fades(&self) -> &[legaia_engine_system::fade::FadeState] {
        &self.fades
    }

    /// The cabinet shell itself, for a host that wants its stage counter, its
    /// secret-opponent override or its prize pot.
    pub fn cabinet(&self) -> &crate::baka_cabinet::BakaCabinet {
        &self.cabinet
    }

    /// Mutable access to the cabinet shell, for a host driving the ladder
    /// (installing the running high score, seeding the stage, banking a prize).
    pub fn cabinet_mut(&mut self) -> &mut crate::baka_cabinet::BakaCabinet {
        &mut self.cabinet
    }

    /// Install the parsed action tables into the cabinet so its developer
    /// editor state has something to dump (`FUN_801D553C`).
    pub fn with_action_tables(
        mut self,
        tables: Vec<legaia_minigame_formats::baka_opponents::BakaActionSet>,
    ) -> Self {
        self.cabinet = std::mem::take(&mut self.cabinet).with_action_tables(tables);
        self.cabinet.enter_duel();
        self
    }

    /// Start the cabinet at its **boot** state instead of mid-duel, so the
    /// attract sequence - and with it the intro title card - runs before the
    /// fight. Retail's cabinet always enters here; the port's hosts enter
    /// through the duel, which is why the card had no production caller.
    pub fn with_attract(mut self) -> Self {
        self.cabinet.reboot();
        // Until the first tick the frame is the boot state's, which draws no
        // arena: the duel's own stood under the entry for one frame.
        self.cabinet_frame.draw_arena = false;
        self
    }

    /// The running maximum player hit streak (`DAT_801dbec8`).
    pub fn max_combo(&self) -> i32 {
        self.max_combo
    }

    /// The three accumulated score rows.
    pub fn score_rows(&self) -> [i32; 3] {
        self.score_rows
    }

    /// Build both fighters straight from the parsed overlay tables. `None`
    /// when either roster id is out of range.
    pub fn from_tables(
        opponents: &[BakaOpponent],
        actions: &[BakaActionSet],
        player_roster: usize,
        opponent_roster: usize,
        seed: u32,
    ) -> Option<Self> {
        let p =
            FighterConfig::from_tables(opponents.get(player_roster)?, actions.get(player_roster)?);
        let o = FighterConfig::from_tables(
            opponents.get(opponent_roster)?,
            actions.get(opponent_roster)?,
        );
        // The cabinet's developer editor dumps these same tables, so a duel
        // built from the disc hands them straight over; the fight keeps both
        // for the between-rung installs.
        let strike = [
            StrikeTable::from_actions(&actions[player_roster]),
            StrikeTable::from_actions(&actions[opponent_roster]),
        ];
        let mut fight = Self::new(p, o, seed)
            .with_action_tables(actions.to_vec())
            .with_strike_tables(strike);
        fight.stand_off = [
            i32::from(opponents[player_roster].stand_off),
            i32::from(opponents[opponent_roster].stand_off),
        ];
        fight.tables = Some(std::sync::Arc::new((opponents.to_vec(), actions.to_vec())));
        Some(fight)
    }

    /// Current match phase.
    pub fn phase(&self) -> MatchPhase {
        self.phase
    }

    /// Round index (0-based).
    pub fn round(&self) -> u32 {
        self.round
    }

    /// A fighter's current HP.
    pub fn hp(&self, slot: usize) -> i32 {
        self.f[slot].hp
    }

    /// A fighter's round-win count.
    pub fn round_wins(&self, slot: usize) -> u32 {
        self.f[slot].round_wins
    }

    /// A fighter's consecutive-hits-taken combo counter.
    pub fn combo(&self, slot: usize) -> i32 {
        self.f[slot].combo
    }

    /// A fighter's chosen attack this exchange, if any.
    pub fn chosen(&self, slot: usize) -> Option<BakaAttack> {
        self.f[slot].chosen
    }

    /// Whether a fighter can commit an attack right now. On the disc tables
    /// that is the combat tick's gate: an edge is read in the duel state, a
    /// struck fighter's pad is masked, and a commit needs the clip idle or the
    /// last strike booked (`0x801D42F0`, `0x801D4498..0x801D44B0`).
    pub fn can_choose(&self, slot: usize) -> bool {
        if self.strike.is_some() {
            return self.phase == MatchPhase::Fighting
                && self.cabinet.state() == crate::baka_cabinet::ST_DUEL
                && !self.special_latch
                && !self.f[slot].locked
                && !self.f[0].committed
                && !self.f[1].committed
                && (self.motion[slot].record == 0
                    || self.motion[slot].ended
                    || self.f[slot].clock.state == StrikeState::Consumed);
        }
        self.phase == MatchPhase::Fighting
            && self.f[slot].hp > 0
            && self.f[slot].chosen.is_none()
            && !self.f[slot].committed
            && self.f[slot].cooldown <= 0
    }

    /// The two motor levels this frame, in the order the cabinet copies them
    /// to `_DAT_8007B92C` and `_DAT_8007B930` (`0x801CF3E8..0x801CF3F4`). Each
    /// hit stores `200`, or `0` on the first when the opponent took it, and
    /// the round SM decays them `dt << 4` a frame.
    pub fn rumble(&self) -> [i32; 2] {
        self.rumble
    }

    /// Seat the `rand()` stream, as a harness standing the cabinet on a
    /// capture's BIOS seed does (the minigame film).
    #[doc(hidden)]
    pub fn seat_rng(&mut self, state: u32) {
        self.rng = BiosRand::new(state);
    }

    /// The `rand()` stream's state, for the differential.
    pub fn rng_state(&self) -> u32 {
        self.rng.state()
    }

    /// Whether a seat is struck: its pad is masked until the clip ends
    /// (block `+0x20`).
    pub fn locked(&self, slot: usize) -> bool {
        self.f[slot].locked
    }

    /// Whether a seat took the finisher's last strike (block `+0x2C`).
    pub fn knocked_down(&self, slot: usize) -> bool {
        self.f[slot].committed
    }

    /// Seat `slot`'s held-type timer, block `+0x8C`: the frames its chosen
    /// attack (types `1..=3`) has stood, zero otherwise (`0x801D4438..
    /// 0x801D446C`). The HUD's lit type icon flashes off it.
    pub fn type_hold(&self, slot: usize) -> i32 {
        self.f[slot & 1].hold
    }

    /// The duel's pause gate `DAT_801DBEC4` as the frame's combat ticks
    /// leave it. Only a tick that runs its logic half touches it
    /// ([`Self::combat_tick`]): the player's raises or drops it on whether
    /// the player stands on the idle clip, and either drops it while a
    /// knockdown latch `+0x2C` is up. A tick that takes the draw-only exit
    /// (the cabinet off the duel state, or its own latch up) leaves it as it
    /// stood, so it outlives the round that set it.
    pub fn pause_ready(&self) -> bool {
        self.pause_gate
    }

    /// `DAT_801DC124`, for the differential.
    pub fn player_commit(&self) -> i32 {
        self.player_commit
    }

    /// The last resolved exchange, for the host HUD.
    /// Drain the SFX cue ids the fight queued since the last call, in fire
    /// order (retail's cue-ring writes; see [`BAKA_CUE_HIT`]). Hosts route
    /// each through their SFX bank - the site's arts/minigame pages resolve
    /// them against the disc's class-2 sound bank.
    pub fn take_cues(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.cues)
    }

    /// Cue ids queued but not yet drained.
    pub fn pending_cues(&self) -> &[u8] {
        &self.cues
    }

    pub fn last_exchange(&self) -> Option<ExchangeReport> {
        self.last_exchange
    }

    /// The end-of-match tally, once the player has taken the match.
    pub fn tally(&self) -> Option<&BakaTally> {
        self.tally.as_ref()
    }

    /// Take the coins the tally has drained since the last call, for the
    /// host to add to party gold. `0` while no tally is running.
    pub fn take_tally_gold(&mut self) -> i32 {
        self.tally.as_mut().map(BakaTally::take_gold).unwrap_or(0)
    }

    /// Coins the tally has not paid out yet - what a host owes the player if
    /// the duel is left before the tally finishes. `0` when no prize is due
    /// (a lost match) or the tally has fully drained.
    pub fn tally_gold_remaining(&self) -> i32 {
        self.tally
            .as_ref()
            .map(BakaTally::gold_remaining)
            .unwrap_or(0)
    }

    /// Gold prize for beating the slot-1 opponent (roster record `+0x20`).
    pub fn gold_reward(&self) -> u32 {
        self.cfg[1].gold_reward
    }

    /// The match winner, once decided.
    pub fn winner(&self) -> Option<usize> {
        match self.phase {
            MatchPhase::MatchOver(w) => Some(w),
            _ => None,
        }
    }

    /// `true` once the match is decided.
    pub fn match_over(&self) -> bool {
        matches!(self.phase, MatchPhase::MatchOver(_))
    }
}
