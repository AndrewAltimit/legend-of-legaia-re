//! The battle half of the retail comparison corpus: read a battle save
//! state's encounter out of RAM, put the engine into the same fight through
//! its real encounter entry, and score the battle channels.
//!
//! Retail side (every address a battle-resident SCUS global or the battle
//! context it points at, `docs/subsystems/battle.md`):
//!
//! - **battle context** `*0x8007BD24` (`0x800EB654` while a fight is
//!   resident): `+0x00` party count, `+0x01` monster count, `+0x06` the
//!   command-flow byte, `+0x07` the action-state cursor;
//! - **formation cell** `0x8007BD0C[0..4]` - monster seat `m`'s id;
//! - **per-battle flags** `0x8007BD60` - bit `0x80` is the scripted-fight
//!   header bit the entity SM ORs in for a row whose `record[+0]` is set;
//! - **run state** `0x8007BD71` (`0xFF` running, `0xFE` ending);
//! - **combatants** through the eight-slot actor pointer table `0x801C9370`
//!   (party `0..2`, monsters `3..7`, fixed slots): HP `+0x14C` / max
//!   `+0x14E`, MP `+0x150` / max `+0x152`;
//! - **camera** the same rotation / translation globals the field uses
//!   (`0x8007B790/92`, `0x800840B8..C0`) plus GTE `H`.
//!
//! Engine side: the scene is entered through the card-load path and the
//! field settles [`legaia_engine_capture::SETTLE_TICKS`] frames (the fight
//! is entered from a running field, as retail's was: the entry scripts start
//! the scene's track first). The retail formation is matched against the
//! scene's registered MAN rows (the id space a region roll or a scripted
//! carrier produces) and, when no row carries it, registered as a formation
//! of its own - then [`legaia_engine_core::world::World::force_encounter`]
//! arms it through the ordinary transition, exactly as `play-window
//! --battle` does. Once the mode flips to battle the retail combatants' live
//! HP / MP are written over the engine's (the capture is mid-fight; the seed
//! carries its damage), and the session is placed at the capture's phase
//! ([`SeedPlan`]): sampled at the flip for an opening capture, parked on the
//! round prompt for a prompt capture, a summon-band cast replayed
//! ([`PhaseGate`]), and any other menu surface or action in flight reached
//! through the engine's own pad path ([`BattleDrive`]).

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result, bail};
use legaia_engine_battle_menus::battle_flow::BattleFlowState;
use legaia_engine_capture::bar_seeds::*;
use legaia_engine_capture::battle_drive::*;
use legaia_engine_capture::hud_glide::*;
use legaia_engine_capture::phase_gate::*;
use legaia_engine_mode::mode::SceneMode;
use psx_ram_image::game_anchors;
use serde::{Deserialize, Serialize};

use crate::retail_compare::{CameraObs, RetailObs};
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

mod camera_align;
mod camera_pool;
mod capture_drive;
mod display_lag;
mod effect_children;
mod engine_run;
mod frame_step;
mod framing_body;
mod hud_glide;
mod hud_glide_pool;
mod inflight_seeds;
mod part_rate_history;
mod popup_cells;
mod spirit_gauge;
mod walker_tasks;
pub use inflight_seeds::UndriftActing;
pub(crate) mod ram_read;
mod scoring;
mod seed_plan;
mod summon_fade;

use camera_align::*;
use camera_pool::*;
use capture_drive::*;
pub use display_lag::*;
use effect_children::*;
pub use engine_run::*;
pub use frame_step::*;
pub use framing_body::{actor_headings, with_earlier_headings};
use hud_glide::*;
use hud_glide_pool::*;
pub use popup_cells::*;
use ram_read::*;
pub use scoring::*;
pub use seed_plan::*;
use spirit_gauge::*;
pub use summon_fade::*;
pub use walker_tasks::{camera_words, with_displayed_words};

/// Battle context pointer.
const BATTLE_CTX: u32 = 0x8007_BD24;
/// Formation cell, one monster id per seat.
const FORMATION_CELL: u32 = 0x8007_BD0C;
/// Per-battle flags; bit `0x80` = the formation row's header byte was set.
const PER_BATTLE_FLAGS: u32 = 0x8007_BD60;
/// The map id word battle init adds the stage variant to (`FUN_800513F0`,
/// `0x80051A2C`): the loaded scene's raw CDNAME define, unless a fight
/// start rewrote it.
const MAP_DEFINE: u32 = 0x8008_4540;
/// Battle run state (`0xFF` running, `0xFE` ending, `0x00` opening).
const RUN_STATE: u32 = 0x8007_BD71;
/// Battle stage id (`0` none; `1` the Tetsu tutorial module).
const STAGE_ID: u32 = 0x8007_B64A;
/// Battle init's keep-object-1 byte: set, `FUN_800513F0` keeps the backdrop
/// shell's object 1 (`0x80051ABC`).
const KEEP_BACKDROP_OBJECT_1: u32 = 0x8007_B64B;
/// `_DAT_8007BD84`, the Mystic Shield's effect handle.
const MYSTIC_SHIELD_HANDLE: u32 = 0x8007_BD84;
/// The backdrop draw's slot-1 Y angle: the second row's `+2` of the per-slot
/// angle table at `0x800891C8` (`FUN_8001ADA4`'s backdrop arm reads it,
/// `FUN_80046A20` winds it while [`KEEP_BACKDROP_OBJECT_1`] is up).
const BACKDROP_SLOT_1_YAW: u32 = 0x8008_91D2;
/// Present-party list: pool slot -> roster character id (1-based; `4` is
/// the AI-companion seat).
const SEAT_CHARS: u32 = 0x8007_BD10;
/// The battle-id word a development launcher writes ([`RetailBattle::battle_id`]).
const BATTLE_ID_WORD: u32 = 0x8007_B7FC;
/// The system flags the field entity SM's battle-entry tail writes
/// (`FUN_801DA51C`, `0x801DA6C4..0x801DA6EC`): `0` and the report flag under
/// its arm, and the victory latch it lowers.
pub(crate) const BATTLE_ENTRY_TAIL_FLAGS: [u16; 3] = [
    0,
    legaia_engine_battle::battle_tutorial::BATTLE_REPORT_FLAG,
    legaia_engine_battle::battle_tutorial::BATTLE_ENTRY_CLEARED_FLAG,
];
/// The map id a Muscle Dome leg's fight start `FUN_801D1510` stores in
/// `0x80084540` (`other6`, [`RetailBattle::map_define`]).
pub(crate) const DOME_LEG_MAP_DEFINE: u16 = 0x4C6;
/// The options screen's Battle Camera config word.
const BATTLE_CAMERA_OPTION: u32 = 0x8008_46C0;
/// The options screen's Sound config word (Stereo `0` / Monaural `1`).
const SOUND_OPTION: u32 = 0x8008_46BC;
/// The options screen's Select Attack config word.
const SELECT_ATTACK_OPTION: u32 = 0x8008_46C4;
/// Eight-slot battle actor pointer table.
const ACTOR_TABLE: u32 = 0x801C_9370;
/// The party seats' action-entry tables (`lui 0x801d; addiu -0x6ca0` at
/// `0x8004BD7C`): `seat * 4` holds the table, `slot * 4` in it the entry.
const PARTY_ENTRY_TABLES: u32 = 0x801C_9360;
/// The entry slots a party commit indexes (`+0x1DA`): the base clips and the
/// two dynamic art slots `0x10` / `0x11`.
const PARTY_ENTRY_SLOTS: u32 = 0x12;
/// A battle actor's position history ring: 32 `(i32 X, i32 Z)` slots
/// (`FUN_80047430`, `0x80047E58..0x80048060`).
const POSITION_RING: u32 = 0x4C;
/// The ring slot the displayed frame was drawn on: the display lag is two
/// game frames ([`display_lag_vsyncs`]), one ring slot each.
const DISPLAYED_FRAMES_BACK: u32 = 2;
/// The tint-state byte `actor[+0x21C]`'s defeat-fade value.
const DEFEAT_FADE_STATE: u8 = legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE;
/// The SCUS frame driver's battle-entry counter `gp+0x330`: below `0x80`
/// the fight loads, `0x80..=0xC0` the entry sweep owns the camera, `0xFF`
/// the battle tick runs (`FUN_80046A20`, `0x80046EEC..0x8004700C`).
const ENTRY_COUNTER: u32 = 0x8007_B648;
/// Frames a forced encounter may take to reach battle mode (the intro
/// transition runs 132 display frames).
const ENTRY_TICKS: u32 = 400;
/// The command-flow bytes `ctx[+6]` whose frames the battle tick's idle
/// orbit owns: `FUN_801D0748`'s prologue decrements the shared yaw
/// `_DAT_8007B792` only on these (`0x801D07AC..0x801D07CC`), so a capture on
/// one of them holds an orbit sample - a clock reading, not a framing.
pub const ORBIT_FLOWS: [u8; 4] = [0x1E, 0x32, 0x6E, 0xFE];

/// Engine ticks run between the battle-mode flip and sampling.
pub const BATTLE_SETTLE_TICKS: u64 = 60;
/// Frames the battle opening may take to reach the first round prompt. The
/// bound is the longest retail opening, not a typical one: the evolved-Cort
/// arrival (PROT 0968) parks the flow byte at `0x0C` for about 3200 vsyncs
/// before it hands round one back (`docs/subsystems/battle.md`, flow `0x0C`
/// is the boss stage module's baton). Every other fight leaves the loop on
/// its first prompt, so the bound costs nothing there.
const OPENING_TICKS: u32 = 4800;
/// Frames a replayed cast may take to reach the capture's phase. The summon
/// band's longest pre-creature stretch is the caster's clip plus the `0x78`
/// flash-out; a creature's own choreography (`0x36`) runs longer.
const INFLIGHT_TICKS: u32 = 1200;
/// The extra capture deadline a phase-gated `play-window` child gets.
pub const INFLIGHT_DEADLINE: u64 = INFLIGHT_TICKS as u64;
/// The world stream's state at the encounter entry, tried in order on the
/// headless seed; the one used reaches the `play-window` child as
/// `LEGAIA_BATTLE_RNG_SEED`.
///
/// A capture's RNG state at the instant its fight began is not observable,
/// so the engine's stream at the entry is otherwise an arbitrary function of
/// how many field draws its settle window happened to take. Every battle
/// channel that rides the stream (monster picks, the camera and its framing,
/// the frame) then moved whenever a field-side port changed its draw count
/// or shape, with no change to the battle itself. Pinning the stream at the
/// entry - and holding it there through the field-side intro transition,
/// whose NPC and ambient programs keep drawing
/// (`EncounterState::rng_hold`) - keeps a battle state's scores a property
/// of the battle.
///
/// A capture taken on a monster's action (or on anything else a draw
/// decides) is one realisation of the stream. When the first seed's drive or
/// replayed cast never reaches the capture's phase, the next seed is tried,
/// so the state is scored at the event retail showed under some stream rather
/// than dropped for the one stream the corpus happened to hold.
///
/// The list only ever grows at its tail: a state keeps the first seed that
/// reaches, so an appended seed moves no state an earlier one already
/// reaches. The tail exists for captures whose round order is a tie a draw
/// breaks (`FUN_801DABA4`'s pick): any change in how long an action holds
/// shifts which draw breaks it, so a state can lose every early seed to a
/// party wipe without anything in the battle being wrong.
pub const BATTLE_RNG_SEEDS: [u32; 48] = [
    0x1234_5678,
    0x9E37_79B9,
    0x0BAD_F00D,
    0x7F4A_7C15,
    0xC0FF_EE01,
    0x2545_F491,
    0x6A09_E667,
    0xBB67_AE85,
    0x3C6E_F372,
    0xA54F_F53A,
    0x510E_527F,
    0x9B05_688C,
    0x1F83_D9AB,
    0x5BE0_CD19,
    0x428A_2F98,
    0x7137_4491,
    0xB5C0_FBCF,
    0xE9B5_DBA5,
    0x3956_C25B,
    0x59F1_11F1,
    0x923F_82A4,
    0xAB1C_5ED5,
    0xD807_AA98,
    0x1283_5B01,
    0x09E6_633D,
    0x3D95_588A,
    0x9DEB_E964,
    0x6369_1762,
    0x54F7_AE41,
    0x49C1_6D38,
    0x43DE_897D,
    0x9A3B_E366,
    0xAE2A_57C2,
    0x9115_780A,
    0xFBD4_4AC9,
    0xF0FE_EC45,
    0xBC5D_413F,
    0xE805_AD94,
    0xEA78_4A98,
    0xBAED_D782,
    0xB307_DC35,
    0x78A0_C04B,
    0x9EF3_D083,
    0x847A_F270,
    0x04EF_5376,
    0xCBAA_DB89,
    0x7B54_AE6C,
    0x8BAE_8BFB,
];
/// Per-state streams tried ahead of [`BATTLE_RNG_SEEDS`] ([`pinned_seed`]).
///
/// The capture's own stream word cannot be stepped back to its entry (the
/// engine's draw count to the phase moves with the stream it is dealt), so
/// which stream replays a drive or a cast stays a search result. These are
/// that search's results for the states whose first reaching stream frames
/// the capture's phase further from retail than another, or whose image
/// child never reaches the phase on it: each is the first stream, from
/// [`BATTLE_RNG_SEEDS`] in its order, that reaches the phase headlessly,
/// gets a frame from the child, and scores the camera and then the frame no
/// worse than the corpus held. The seed runs the retail-faithful mode the
/// child runs (`retail_compare::pin_seed_retail`), so a pin is searched under
/// it. A pin that stops reaching falls through to the list; the search is in
/// `docs/tooling/retail-compare/battle-seeding.md` ("The stream at the entry").
pub const BATTLE_RNG_PINS: &[(&str, u32)] = &[
    ("battle_melee_hit_spark", 0x9E37_79B9),
    ("battle_jou_gola_gola_v3_strike", 0x0BAD_F00D),
    ("gaza2_pre_neo_star_slash", 0x3C6E_F372),
    ("shiny_refactor_gimard_levelup", 0x1F83_D9AB),
    // The first reaching stream plays a Divide into the driven rounds, and
    // the capture's label then reads one slime of two.
    ("battle_map03_acid_slime_strike", 0xB5C0_FBCF),
    ("battle_korb2_ghost_knight_strike", 0x7B54_AE6C),
    // The first reaching stream gives the round to the other monster, and
    // the capture's strike is then another seat's.
    ("battle_retockin_evil_shadow_strike", 0x59F1_11F1),
    // Strikes whose gate lands one pass apart by stream: about half the
    // list frames each as the corpus does, the other half a pass off.
    ("battle_cave01_theeder_strike", 0x3C6E_F372),
    ("battle_teien_berserker_strike", 0x0BAD_F00D),
    ("battle_map01_hornet_strike", 0x9E37_79B9),
    // The first two reaching streams land the strike's burst off the gate:
    // the frame loses the splash the capture drew (`.985` against `.999`).
    ("battle_map01_gomboo_strike", 0x2545_F491),
    // Pre-cast and command-input captures whose driven round lands its
    // gate a few ticks apart by stream, on a HUD bar still unfolding.
    ("nilboa_lava_face_pre_fissure", 0x2545_F491),
    ("nilboa_rock_lizard_pre_earthquake", 0x0BAD_F00D),
    ("nilboa_lucifer_pre_cross_beam", 0xC0FF_EE01),
    ("nilboa_neo_grude_pre_power_up", 0x2545_F491),
    ("teien_berserker_pre_stone_circle", 0x9E37_79B9),
    ("garmel_zeto_pre_poisonous_bubbles", 0x9E37_79B9),
    ("garmel_zeto_pre_call_wave", 0x9E37_79B9),
    ("rugi_rogue_pre_rogue_wind", 0x9E37_79B9),
    ("rugi_rogue_pre_element_change", 0x9E37_79B9),
    ("rugi_rogue_pre_rogue_thunder", 0x9E37_79B9),
    ("kor_shade_pre_fatal_decision", 0x2545_F491),
    ("delilas_gi_spirit_streaks_v2", 0x428A_2F98),
    ("noaru_songi_pre_genocidal_cannon", 0x9E37_79B9),
    // The first reaching stream frames Vahn's last swing a few pixels off.
    ("rim_elm_gimard_seru_capture_before", 0x9E37_79B9),
    // On the side-band stage's pass cadence the list's first stream reaches
    // the round with the party standing where no other stream does: the
    // frame loses retail's ghosted party body (`.980`), while every other
    // reaching stream frames it as the corpus held (`.993`).
    ("battle_nilboa_aluru_v2_strike", 0x0BAD_F00D),
];

/// The stream a state's search tries first, when it has one.
pub fn pinned_seed(label: &str) -> Option<u32> {
    BATTLE_RNG_PINS
        .iter()
        .find(|(l, _)| *l == label)
        .map(|&(_, s)| s)
}

/// The battle projection's `H` (`FUN_8003D254`; `battle_cam_script::GTE_H`).
const BATTLE_H: i16 = 256;

/// One combatant's HP / MP, both sides.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Combatant {
    pub hp: u16,
    pub hp_max: u16,
    pub mp: u16,
    pub mp_max: u16,
}

/// One pool slot as the capture held it: the live pair `+0x34` / `+0x38`,
/// the body pair `+0x3C` / `+0x40`, the current clip `+0x1D9` and - for a
/// monster seat - the size class its record carries (`+0x1F` through the
/// record-pointer table `0x801C9348[slot - 3]`, the byte the range law
/// `FUN_8004E2F0` reads).
pub type CapturedActor = ([i16; 2], [i16; 2], u8, u8);

/// The action SM's capture band `0x6E..=0x71`.
pub(crate) const CAPTURE_BAND_STATES: std::ops::RangeInclusive<u8> = 0x6E..=0x71;

/// The Spirit / Item band past the pre-arm that raises `ctx[+0x243]`: `0x3D`'s
/// stage wait to `0x40`'s post-damage. The backdrop weight runs from `0x3C`
/// ([`RetailBattle::capture_band_backdrop_cue`]).
pub(crate) const SPIRIT_STAGE_STATES: std::ops::RangeInclusive<u8> = 0x3D..=0x40;

/// Where a party attacker's walk began, as the capture's history rings hold
/// it ([`RetailBattle::approach_start`]). In the strike loop of a party
/// Attack or arts string, the walk is the ring slots whose id is the
/// approach entry `1` (state `0x14` stages `+0x1DA = 1`, the anim tick stamps
/// the committed slot into `+0x1FB`); the slot just older is the seed pass
/// `0x0C`, which recentred the formation, and the slot older again the pass
/// that entered the seed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApproachStart {
    /// The acting seat's live pair on the seed pass: where state `0x14`'s
    /// range poll measured it from.
    pub ground: [i16; 2],
    /// The target's pool seat and its idle-loop cursor on the pass that
    /// entered the seed, when the target stood on its idle (clip `0`) then:
    /// the loop's pose decides the body pair the approach polls.
    pub target_idle: Option<(u8, i32)>,
}

/// A cast ground source's displayed phase gate and its clip cursors
/// (`(pool slot, clip, cursor)`), as [`RetailBattle::cast_idle`] keeps them.
pub type CastIdleSource = (
    legaia_engine_capture::phase_gate::PhaseGate,
    Vec<(u8, u8, i32)>,
);

/// Everything the battle channels read off a retail battle state.
#[derive(Debug, Clone)]
pub struct RetailBattle {
    pub party_count: u8,
    pub monster_count: u8,
    /// `ctx[+0x06]`.
    pub flow: u8,
    /// `ctx[+0x07]`.
    pub action_state: u8,
    /// The frame step the capture's frame ran at (`*(0x1F800393)`, rebuilt
    /// from the frame-time ring - [`frame_step`]).
    pub frame_step: u8,
    /// The newest passes' common step and how many passes ran at it
    /// ([`newest_step_run`]).
    pub step_run: (u8, usize),
    /// [`Self::step_run`] over the passes that ran, a pass to come left out
    /// ([`ran_step_run`]).
    pub ran_step_run: (u8, usize),
    /// The frame-cost ring the capture holds ([`frame_cost_ring`]).
    pub cost_ring: Option<([u16; 16], u8)>,
    /// Where a run shorter than the history began, on the acting body: its
    /// playing clip `+0x1D9` and its anim-cursor history `+0x17A` at the
    /// pass before the run, when the run stays inside that clip (the
    /// history ring id `+0x1FB` holds over it).
    pub step_run_start: Option<(u8, i32)>,
    pub run_state: u8,
    pub stage_id: u8,
    /// The scripted-fight byte `ctx[+0x287]` battle setup latched. The bit
    /// it was latched from (`0x8007BD60 & 0x80`) does not survive the first
    /// action's `0x5A` wipe scan.
    pub scripted: bool,
    /// The battle-id word `0x8007B7FC`: non-zero on a fight a development
    /// launcher entered by monster id rather than the field entity SM
    /// `FUN_801DA51C` (the boss casts captured in `jou`). Such a fight never
    /// ran the SM's entry tail, so the system flags the tail writes are the
    /// save's ([`BATTLE_ENTRY_TAIL_FLAGS`]).
    pub battle_id: u8,
    /// `0x8007BD60 & 0x1F` - the battle-stage variant the region reader
    /// stamped for the tile the fight started on; battle init loads the
    /// backdrop from entry `scene_index + variant` (`FUN_800513F0`).
    pub stage_variant: u8,
    /// `0x80084540` - the map id battle init added the variant to. A Muscle
    /// Dome leg's fight start `FUN_801D1510` stores `0x4C6` (`other6`) while
    /// the field under it stays `koin1`, so the stage comes from the arena
    /// data file, not the scene the state stands in.
    pub map_define: u16,
    /// `0x8007BAC0` - the special-battle word. A Muscle Dome leg holds the
    /// arena's word for the length of the contest, and every spoils gate of
    /// the battle end reads it (no result window, no experience); the seed
    /// stands a dome leg's fight on it ([`Self::dome_leg`]).
    pub special_word: u32,
    /// `0x8007B64B != 0` - battle init kept the backdrop shell's object 1
    /// (the region reader's long-layout `+8` bit 5).
    pub keep_backdrop_object_1: bool,
    /// `0x8007BD84 != 0` - Cort's Mystic Shield is up: the handle of the
    /// sphere PROT 0940's arm 4 seated on an earlier turn. Nothing in the
    /// replayed fight casts it again before the captured phase, so the seed
    /// raises it on the first battle tick (`World::raise_mystic_shield`).
    pub mystic_shield: bool,
    /// The state's live slot-B cast parts (`FUN_80021DF4` nodes whose
    /// record `+0x48` lies in the module image), each as the halfwords the
    /// image child seats over the replay's part of the same record on the
    /// capture frame (`LEGAIA_SEAT_CAST_PARTS`).
    pub cast_parts: Vec<legaia_engine_effects::summon::CastPartSeed>,
    /// The BIOS `rand()` stream word the displayed frame's draw dealt its
    /// jittered rings from (`ram_read::displayed_draw_rand`), seated as
    /// `LEGAIA_SEAT_DRAW_RAND`; `None` where the frame draws none.
    pub draw_rand: Option<u32>,
    /// Every live part of the cast module's records as `(record, +0x54)`,
    /// in actor-list order: the part list's age on the RAM's pass, which a
    /// capture-band retake counts its display lag back from
    /// (`LEGAIA_CAPTURE_PART_AGES`, [`retail_part_ages`](ram_read::retail_part_ages)).
    pub part_ages: Vec<(u32, i16)>,
    /// The state's turning effect-script table parts (`FUN_80021DF4` nodes
    /// whose record lies in the battle overlay's prototype band), each as
    /// its displayed rotation trio, which the image child seats over the
    /// replay's part of the same record on the capture frame
    /// (`LEGAIA_SEAT_ACTION_FX_PARTS`).
    pub action_fx_parts: Vec<legaia_engine_effects::summon::CastPartSeed>,
    /// The state's live effect-pool children (`_DAT_8007BD30 + 0x10`) as
    /// the displayed frame held them, which the image child stands in its
    /// own pool on the capture frame (`LEGAIA_SEAT_EFFECT_CHILDREN`) -
    /// an empty pool included. `None` when the state holds no pool.
    pub effect_children: Option<Vec<legaia_engine_core::world::EffectChildSeed>>,
    /// The same pool as the RAM holds it, with no rewind
    /// (`LEGAIA_SEAT_EFFECT_CHILDREN_RAM`): what a film, which runs on from
    /// the gate on the RAM's world, stands in its pool.
    pub effect_children_ram: Option<Vec<legaia_engine_core::world::EffectChildSeed>>,
    /// The pool's live masters as the RAM holds them
    /// (`LEGAIA_SEAT_EFFECT_MASTERS_RAM`, a film's seat beside
    /// [`Self::effect_children_ram`]). `None` when the state holds no pool.
    pub effect_masters_ram: Option<Vec<legaia_engine_core::world::EffectMasterSeed>>,
    /// The after-image ghosts the displayed frame drew, as each body's
    /// history ring held them, which the image child seats over the
    /// replay's ring on the capture frame (`LEGAIA_SEAT_GHOST_RING`).
    pub ghost_ring: Vec<legaia_engine_capture::ghost_ring::GhostRingSeed>,
    /// `0x800891D2` - the Y angle the backdrop draw turns its slot 1 by, in
    /// 4096ths of a turn. Time spent in keeping fights since boot, so a
    /// replay carries it over rather than winding its own.
    pub backdrop_slot_1_yaw: u16,
    /// `0x8007BD10[0..party_count]`.
    pub seat_chars: Vec<u8>,
    /// Each party seat's character record's maximum HP (`0x80084708 +
    /// (char - 1) * 0x414 + 0x104`), against which a seat's own word `+0x14E`
    /// shows a probe's raise ([`Self::party_seat_pool_raised`]).
    pub record_hp_max: Vec<u16>,
    /// Each party seat's character record's maximum MP (`+0x108`), against
    /// which a seat's own word `+0x152` shows a battle-local write
    /// ([`Self::party_seat_mp_max_off_record`]).
    pub record_mp_max: Vec<u16>,
    /// The party seats whose base ATK or INT (`+0x15A` / `+0x16A`) is not
    /// their record's (`+0x112` / `+0x11A`, which the battle loader copies
    /// with no fold): a Seru spell's side effect lowered them, or an elixir
    /// raised them. The seat and its ten stat halfwords `+0x158..+0x16A`.
    pub changed_stats: Vec<(u8, [u16; 10])>,
    /// Each party seat's committed action category `+0x1DE` (`4` = Spirit).
    /// For the seats a menu capture's member follows, this round's commit.
    pub party_categories: Vec<u8>,
    /// Formation-cell ids, trimmed to the monster count.
    pub monster_ids: Vec<u8>,
    /// Party slots `0..party_count` (fixed pool slots).
    pub party: Vec<Option<Combatant>>,
    /// Each party seat's HP readout as the capture shows it: the displayed
    /// word `+0x172` and the bar step's signed accumulator `+0x10`, which
    /// stand off the live HP `+0x14C` while a heal or a hit rolls the figure
    /// (`FUN_80047430`). `None` for an empty seat.
    pub party_hp_shown: Vec<Option<(u16, i32)>>,
    /// The effect-script table parts as the RAM holds them, for a film that
    /// runs on from the state's instant (`LEGAIA_SEAT_ACTION_FX_PARTS_RAM`).
    pub action_fx_parts_ram: Vec<legaia_engine_effects::summon::CastPartSeed>,
    /// Each seat's tint blend `+0x0C` (pool slots `0..7`, party and
    /// monsters alike) as the displayed frame drew it, on a seat whose tint
    /// state machine sits in its decay arm (`+0x21C == 0`) with a blend
    /// left: the lanes `+0x04` beside it while they still ease home, and
    /// once home the blend alone, draining `0x20` a vsync
    /// (`ram_read::displayed_tint_blend`). `None` for any other seat.
    pub tint_blends: Vec<Option<(u16, Option<u32>)>>,
    /// Each seat (pool slots `0..7`) whose tint state machine sits in the
    /// bystander dim arm (`+0x21C == 1`): its blend `+0x0C` and the colour
    /// lanes `+0x04` as the displayed frame drew them
    /// (`ram_read::displayed_dim_lanes`), seated as `LEGAIA_SEAT_DIM_LANES`.
    pub dim_lanes: Vec<(u8, u16, u32)>,
    /// Each seat (pool slots `0..7`) whose tint state machine sits in a
    /// fixed-colour arm (`+0x21C` of `3`, `4` or `6..=10`): the colour lanes
    /// `+0x04` as the displayed frame drew them
    /// (`ram_read::displayed_arm_lanes`), seated as `LEGAIA_SEAT_ARM_LANES`.
    pub arm_lanes: Vec<(u8, u32)>,
    /// Monster seats (pool slots `3..3 + monster_count`).
    pub monsters: Vec<Option<Combatant>>,
    /// `ctx[+0x13]` - the seat the action SM is running; ahead of the seed
    /// pass ([`PRE_SEED_STATES`]) the seat it is about to run, `ctx[+0x274]`.
    pub active_actor: u8,
    /// The active seat's queued action id `+0x1DF` (a spell id on a cast).
    pub queued_action: u8,
    /// The active seat's target byte `+0x1DD`.
    pub target_code: u8,
    /// The active seat's committed action category `+0x1DE` (`1` item, `2`
    /// magic, `3` attack, `4` spirit, `5` run).
    pub queued_category: u8,
    /// The active seat's first shot byte `+0x1E1`, the case the magic band's
    /// `0x2B` calls `FUN_801DC0A0` on.
    pub queued_shot: u8,
    /// The summon band's live flash, when one is up ([`RetailFade`]).
    pub summon_fade: Option<RetailFade>,
    /// `ctx[+0x279]` - the resident summon module's phase byte.
    pub module_phase: u8,
    /// `ctx[+0x276]` - the side-band applier stage, up while the cast's
    /// `summon.dat` slots are still streaming.
    pub sideband_stage: u8,
    /// The acting seat's latch word `0x801C8FE0 + (ctx[+0x13] + 1) * 4`.
    pub caster_latch: u32,
    /// Vsyncs the capture's displayed frame lags its RAM
    /// ([`display_lag_vsyncs`]).
    pub display_lag: u16,
    /// Vsyncs the displayed frame lags the RAM by on the double buffer's
    /// own phase ([`displayed_lag_vsyncs`]): one pass for a state saved
    /// after the frame-end flip, two otherwise.
    pub display_phase_lag: u16,
    /// The evolved Cort's arrival columns after the hand-back
    /// ([`arrival_columns`]): `Some(Some(cue))` while the drop's column
    /// `0x801F72D0` is still up, its depth-cue level `+0x78` on the displayed
    /// frame; `Some(None)` once it has gone; `None` outside that fight.
    pub arrival_cue: Option<Option<u16>>,
    /// Where the arrival's column node stands while it is up
    /// (`ram_read::arrival_column_position`).
    pub arrival_pos: Option<[i16; 3]>,
    /// Dohati's Spirit gauge `+0x170`, which sizes his body and his framing
    /// (`legaia_engine_battle_vm::battle_impact_fx::dohati_growth`); `None`
    /// in any other formation.
    pub dohati_gauge: Option<u16>,
    /// How each monster seat's display name `+0x1BC` was composed: a seat a
    /// split added reads unlike one the formation seated.
    pub split_names: Vec<legaia_engine_battle_vm::battle_action::SplitName>,
    /// Vsyncs the two passes the displayed frame lags by spanned, each on
    /// its own step ([`display_pass_steps`]).
    pub display_pass_lag: u16,
    /// What the frame driver wound the slot-1 backdrop angle by over the
    /// same two passes: half each pass's step (`0x80046D34..0x80046D5C`)
    /// ([`Self::displayed_backdrop_slot_1_yaw`]).
    pub display_pass_backdrop_wind: u16,
    /// What the action SM's prologue drifted the yaw counter `ctx[+0x6DA]`
    /// by over the same two passes: `max(1, 4 * step / 3)` a pass
    /// (`0x801E29E4..0x801E2A24`).
    pub display_pass_yaw_drift: u16,
    /// What the action SM's wait arm `0x0A` turned the camera yaw by over
    /// the same two passes, taken back: the RAM's yaw plus this is the
    /// displayed frame's while the capture sits in that arm
    /// ([`wait_arm_yaw_back`]).
    pub display_wait_yaw_back: i32,
    /// Vsyncs the displayed frame's screen fades lag the RAM's fade actors
    /// by ([`displayed_fade_lag_vsyncs`]).
    pub display_fade_lag: u16,
    /// `ctx[+0x87C]` - the close-up accumulator the active actor's clip
    /// commit zeroes.
    pub cam_accum: u32,
    /// `ctx[+0x6D8]`, the summon band's sustain word while the band owns it.
    pub band_word: i16,
    /// The active seat's committed clip `+0x1D9`.
    pub caster_clip: u8,
    /// The active seat's anim-node cursor (`*(+0x22C) + 0x68`, 12.4
    /// sixteenths of a keyframe) in the RAM, not taken back to the displayed
    /// frame as [`Self::clip_cursors`] are.
    pub caster_cursor: u16,
    /// The active monster's walk cursor as its arrival pass advanced it,
    /// read off the history rings ([`ram_read::arrival_walk_cursor`]).
    pub arrival_walk_cursor: Option<u16>,
    /// The active seat's latched raw staged id `+0x1DB` - the byte its last
    /// commit installed, before an art id was rewritten to a dynamic slot.
    pub caster_latched: u8,
    /// `ctx[+0x6DA]` - the yaw base a module walk arm swings.
    pub walk_yaw_base: u16,
    /// Whether the active party seat's action-entry table
    /// (`0x801C9360[seat][slot]`) holds an entry whose `+0x87` byte is `2`:
    /// the only commit `FUN_8004E13C` re-seeds the yaw counter on
    /// (`0x8004E254..0x8004E2B4`). `false` for a monster seat, which the
    /// re-seed's `ctx[+0x13] < 3` gate excludes.
    pub swing_reseed_entry: bool,
    /// The steps of the capture's last sixteen passes, newest first
    /// ([`frame_step::recent_pass_steps`]): the rate the yaw counter
    /// `ctx[+0x6DA]` climbed at near the capture, `max(1, 4 * step / 3)` an
    /// SM pass of `step` vsyncs (`0x801E29E4..0x801E2A24`).
    pub ring_steps: [u8; 16],
    /// A party attack capture's strike string as the replay ran it: vsyncs
    /// from the acting seat's first strike-loop pass `0x1E` to the capture's
    /// phase, measured on a first run ([`Self::with_party_combo`]). `None`
    /// until measured; [`Self::capture_approach_yaw`] needs it for a party
    /// seat.
    pub party_combo_vsyncs: Option<u32>,
    /// The backdrop pair's depth-cue weight, the record `ctx[+0x106C]`'s
    /// `+0x78` ([`Self::capture_band_backdrop_cue`]).
    pub backdrop_cue: Option<u16>,
    /// The action latch `ctx[+0x243]` the depth-cue pass ramps the backdrop
    /// weight by: up, toward a ceiling; down, back to `0`.
    pub backdrop_latch: u8,
    /// `ctx[+0x26D]` - the per-action track coin `FUN_8004E13C` rolls on a
    /// clip commit (`rand() % 2`).
    pub track_coin: u8,
    /// PROT 0903's countdown word
    /// ([`legaia_engine_cast::cast_module_camera::GIMARD_COUNTDOWN_VA`]) - only
    /// meaningful while that module is resident.
    pub gimard_countdown: i32,
    /// PROT 0904's settle word
    /// ([`legaia_engine_cast::cast_module_camera::THEEDER_SETTLE_VA`]) and
    /// trail count (`THEEDER_TRAIL_COUNT_VA`) - only meaningful while that
    /// module is resident.
    pub theeder_settle: i32,
    pub theeder_trail: u8,
    /// `ctx[+0xD]` - the acting action's framing style.
    pub cam_style: u8,
    /// The earlier actor whose framing a capture parked ahead of the seed pass
    /// still holds ([`camera_align::prior_framing`]).
    pub prior_framing: Option<legaia_engine_capture::battle_drive::PriorFraming>,
    /// Retail's live camera and the endpoints its tween table
    /// (`ctx[+0x118C]`) steps toward, in the engine's pose space
    /// ([`retail_cam_tween`]): `(live, end)`.
    pub cam_tween: (
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    ),
    /// The step magnitude of each of the tween table's nine records
    /// ([`retail_cam_tween`]'s order): a one-frame shot's step is the whole
    /// gap it closed, so it names the pose the pass before stood on.
    pub cam_tween_steps: [u16; 9],
    /// The older ordering table's floor quads, the pass before the RAM's
    /// (`camera_pool::older_ground_quads`); `None` without two floor tables
    /// or when the live pose names neither.
    pub older_floor: Option<Vec<camera_pool::FloorQuad>>,
    /// Retail's camera and endpoints at the cast's own `0x0A`, off the
    /// capture's pre-cast state (`RetailObs::seat_cast_start`); `None`
    /// without one.
    pub cast_start_cam: Option<(
        legaia_engine_camera::projection::BattleCamPose,
        legaia_engine_camera::projection::BattleCamPose,
    )>,
    /// Each pool slot's ground off the capture's cast ground source
    /// (`RetailObs::seat_cast_ground`): the same cast ahead of its
    /// knockback, keyed as [`Self::ground`]. `None` without one.
    pub cast_ground: Option<Vec<Option<[i16; 2]>>>,
    /// The cast ground source's displayed phase gate and clip cursors,
    /// beside [`Self::cast_ground`]: where every idle loop stood at an
    /// earlier phase of the same cast, ahead of its hits
    /// ([`Self::with_inflight_idle`]). `None` without a source.
    pub cast_idle: Option<CastIdleSource>,
    /// The turn cursor `ctx[+0x1A]`: order entries this round has consumed.
    pub turn_cursor: u8,
    /// The round counter `ctx[+0x28A]`: `0` in the first round, bumped by
    /// the action SM's round-end arm (`0x801E6800..0x801E6810`).
    pub round: u8,
    /// The newest sixteen passes' frame steps ([`recent_pass_steps`]),
    /// newest first.
    pub recent_steps: [u8; 16],
    /// One channel of the ambient word `0x8007B7B0`.
    pub ambient_word: u8,
    /// `ctx[+0x6D0]`, the depth case 6 frames at, before the projection
    /// prescale.
    pub cam_depth: u16,
    /// Each pool slot's committed category `+0x1DE`.
    pub seat_category: Vec<Option<u8>>,
    /// [`Self::cam_tween`] with the live pose walked back to the frame the
    /// display shows ([`displayed_cam_live`]).
    pub displayed_cam_live: legaia_engine_camera::projection::BattleCamPose,
    /// [`displayed_cam_live`] on the oldest pass's other exact root, where
    /// the magic band's re-armed framing has one
    /// (`camera_align::displayed_cam_live_alt`): the image child picks between
    /// the two per component on its own forward replay.
    pub displayed_cam_alt: Option<legaia_engine_camera::projection::BattleCamPose>,
    /// Whether the walker tasks the pool keeps named [`Self::displayed_cam_live`]
    /// (`walker_tasks`), rather than an ease law's walk back.
    pub displayed_cam_chained: bool,
    /// Whether that chain also leads onto the floor the pass before the RAM's
    /// drew, to the last corner (`walker_tasks::floor_proven`).
    pub displayed_cam_proven: bool,
    /// The eye and focus words that floor proves only to a few values
    /// (`walker_tasks::floor_open_words`).
    pub displayed_open_words: Vec<(usize, Vec<i32>)>,
    /// A walk-in body's displayed pose one pass past arm 0, per style arm 0
    /// may have rolled (`camera_align::walk_entry_poses`): the image child
    /// stands on the one nearest its own replay's pose.
    pub walk_entry_poses: Option<[legaia_engine_camera::projection::BattleCamPose; 4]>,
    /// The pose the near-camera ghost pass read for that frame
    /// ([`displayed_ghost_pose`]).
    pub displayed_ghost_pose: legaia_engine_camera::projection::BattleCamPose,
    /// [`Self::cam_tween`]'s endpoints as the displayed frame's own pass
    /// armed them: the RAM's, moved where a walker moved them
    /// ([`walker_end_shift`]).
    pub displayed_cam_end: legaia_engine_camera::projection::BattleCamPose,
    /// [`Self::cam_tween`]'s live pose walked back to the displayed frame
    /// along a table built once, as a slot-B module's shot is
    /// ([`displayed_module_cam_live`]).
    pub displayed_module_cam_live: legaia_engine_camera::projection::BattleCamPose,
    /// Whether every tweened component of retail's camera reads its
    /// endpoint ([`camera_landed`]).
    pub cam_landed: bool,
    /// Whether the capture stands on a module arm that writes the camera
    /// globals itself every pass while no shot walks under it
    /// ([`displayed_module_drift_live`]): the table's gap is the drift's
    /// sum, not a shot's frames left.
    pub cam_drift_owned: bool,
    /// A round-prompt capture whose far framing (case 9) was still walking:
    /// the display frames of its arm the displayed frame had left
    /// ([`displayed_menu_glide_left`]).
    pub menu_glide_left: Option<f32>,
    /// The same arm's frames left on the RAM's own instant, which is what
    /// the headless camera channel reads.
    pub menu_glide_left_live: Option<f32>,
    /// The pose retail's own table stands that displayed frame on
    /// ([`displayed_menu_glide_pose`]).
    pub menu_glide_pose: Option<legaia_engine_camera::projection::BattleCamPose>,
    /// The frame driver's entry counter `gp+0x330` ([`ENTRY_COUNTER`]).
    pub entry_counter: u8,
    /// The options screen's Battle Camera word `0x800846C0` (Close `0` /
    /// Normal `1` / Far `2`), which the action shots read. It sits in the
    /// saved game-state window, but the save lift does not carry options,
    /// so the seed stamps it (`World::toggles.battle_camera`).
    pub camera_option: u8,
    /// The options screen's Sound word `0x800846BC` (Stereo `0` / Monaural
    /// `1`), which libsnd's `SsSetMono` flag follows. Nothing on screen reads
    /// it; the cast channel's recording does (`audio.md`, "Real retail PCM"),
    /// so the seed stamps it like the Battle Camera word.
    pub sound_option: u8,
    /// No HUD widget glide is in flight: every tracked record
    /// `ctx[+0x11B4 + slot * 0xC]` reads `total == 0`, which is what
    /// `FUN_801D9BBC` leaves once a glide has snapped onto its target
    /// (`0x801D9BE4` skips a record whose `total` byte is zero).
    pub hud_glides_landed: bool,
    /// The monster AI's counter `0x801C8FE4`: the roll PROT 0964's strike forks on.
    pub ai_counter: u32,
    /// PROT 0957's dealt card table `0x801FA288` (four words, each `1..=4`
    /// once Death Game's arm 0 has dealt): read for any capture, meaningful
    /// only past that arm.
    pub death_game_table: [u32; 4],
    /// The HUD widget glides in flight, each as the displayed frame shows
    /// it ([`HudGlideSeat`]); empty when every record has landed.
    pub hud_glides: Vec<HudGlideSeat>,
    /// The glide table's in-flight records as the RAM holds them, no lag
    /// taken off: what a film that runs on from the state's instant stands
    /// its plates on.
    pub hud_glides_ram: Vec<HudGlideSeat>,
    /// The weapon-trail sweep's capture scratch (`0x801C8DA0`,
    /// [`ram_read::trail_scratch`]), which no sweep clears. Empty when no
    /// sweep has written it.
    pub trail_scratch: Vec<i16>,
    /// The combo cluster's closing values `(hits, total)` while its anchor
    /// glides back out (`hud_glide::combo_close_values`).
    pub combo_close: Option<(u8, u32)>,
    /// The glide table holds records and every one of them was spawned
    /// after the displayed frame was built: its raw `elapsed` is under
    /// [`Self::display_lag`]. The menu state the RAM holds opened its
    /// surface on a pass the display has not shown yet
    /// ([`Self::displayed_menu_flow`]).
    pub hud_glides_unseen: bool,
    /// The pool seats the Done band's closing glides name, when the glide
    /// table holds one: the actor whose plaque (or Spirit pair) leaves,
    /// `ctx[+0x13]` - still the finished actor through the next actor's
    /// `0x0A` - the readout bar's member `ctx[+0x20]`
    /// ([`legaia_engine_battle_loop::battle_state::ActionHudClose`]), and
    /// the finished actor's target `+0x1DD` where it is one seat, whose
    /// plaque leaves beside them.
    pub hud_close_seats: Option<(u8, u8, Option<u8>)>,
    /// The newest damage numeral as the displayed frame drew it: its struck
    /// pool slot and the engine popup age whose rise matches retail's
    /// (`hud_glide::popup_age_seat`); `None` with no live numeral.
    pub popup_age: Option<(u8, u16)>,
    /// The numeral cells the displayed frame drew, off the packet arenas
    /// ([`displayed_popup_cells`]).
    pub popup_cells: Option<Vec<DigitQuad>>,
    /// The numerals of a frame two passes behind the RAM's, as the renderer's
    /// law lays them out from the struck bodies' ring trios
    /// ([`displayed_popup_law`]); taken over [`Self::popup_cells`] where read.
    pub popup_law: Option<Vec<PopupLawSeat>>,
    /// A Spirit turn's AP bar width and AP plate value as the displayed
    /// frame shows them (`spirit_gauge::retail_spirit_gauge`), through the
    /// pair's closing glides past the band; `None` with neither up.
    pub spirit_gauge: Option<(i16, i16)>,
    /// The arts entry's Triangle list, open: its page (the row offset
    /// `_DAT_8007B458` over five) and the window's slide counter
    /// `0x801F4E0A` (`FUN_801D3444`); `None` while the list is closed or
    /// the menu is not in the entry state `0x50`.
    pub arts_list: Option<(u8, u8)>,
    /// The options screen's Select Attack word `0x800846C4` (Select `0` /
    /// Automatic `1` / Command `2`): whether the ring's Attack arm opens
    /// the `Auto | Command` prompt `0x78`.
    pub select_attack: u8,
    /// `ctx[+0x269]` - the Seru a killing blow absorbed this action, staged
    /// for the Done band's grant (`sb v0,0x269(a0)` at `0x801EE2E8`) and
    /// cleared when `0x52` leaves.
    pub absorbed_seru: u8,
    /// `ctx[+0x26] == 0x65` - the summon-magic level check `FUN_801E70BC`
    /// levelled the acting seat's cast spell this action (`sb v0,0x26(v1)`
    /// at `0x801E723C`, beside the level byte's own `sb v0,0x729(a2)` at
    /// `0x801E7224`), and the next action seed clears it.
    pub magic_level_up: bool,
    /// Whether the active seat's committed queue `+0x1DF..+0x1EE` holds an
    /// art starter (`0x19` / `0x1A`) or opens on a direction swing
    /// (`0x0C..=0x0F`): the turn replays through the directional command
    /// entry, not the Auto swing.
    pub arts_queue: bool,
    /// The active seat's committed queue `+0x1DF..+0x1EE` itself - the
    /// tokenized turn the player entered ([`ActionSteer::queue`]).
    pub committed_queue: [u8; 16],
    /// `ctx[+0x6D2]` / `ctx[+0x6D4]`: the approach terms the next melee hit's
    /// block roll reads.
    pub approach_terms: (i16, i16),
    /// The active seat's working ATK `+0x158`.
    pub acting_attack: u16,
    /// `ctx[+0x15]` - the strike cursor into that queue.
    pub strike_cursor: u8,
    /// A monster strike gated on its first swing clip has its strike stream
    /// stood on [`Self::committed_queue`] by the drive
    /// (`ActionSteer::queue`). Not a capture fact: the battle search raises
    /// it only when no stream reaches the phase on the picks the replay drew
    /// itself, so every state a stream reaches keeps its own fight.
    pub strike_stream_steer: bool,
    /// A monster strike's physical turns aimed at the capture's target
    /// (`ActionSteer::strike_aim`). Not a capture fact: the battle search
    /// raises it only once no stream reached the phase on the targets the
    /// replay picked itself.
    pub strike_aim_steer: bool,
    /// A party attack's other members commit Spirit on the replay
    /// (`BattleDrive::Action`'s `spare`). Not a capture fact: the battle
    /// search raises it only once no stream reached the phase with the
    /// acting seat on the capture's target ([`Self::party_target_steerable`]):
    /// the earlier members' replayed swings can strike down the monster
    /// retail's harvest pool kept standing, and the seat's art then lands on
    /// the next one.
    pub party_spare: bool,
    /// A monster strike's drive pinned to the capture's round
    /// (`ActionSteer::round`). Not a capture fact: the battle search lowers
    /// it only once no stream reached the phase in the capture's round or
    /// later, so a capture the replay cannot carry that far still seeds on
    /// the round it reaches.
    pub round_pin: bool,
    /// A battle-end capture's win pose seated over the replay's own pick
    /// (`ActionSteer::win_pose`, `BattleState::forced_victory_pose`). Not a
    /// capture fact: the battle search raises it only once every stream that
    /// reached the phase drew another pose.
    pub pose_seat: bool,
    /// The active seat's live action gauge `+0x154` and its base `+0x156`.
    /// A Spirit turn's round boundary extends the live gauge
    /// (`(base * 7) / 5 + 8`), and the extension decides both the arts
    /// entry's AP pool and which saved command band it preseeds.
    pub acting_gauge: Option<(u16, u16)>,
    /// The acting seat's SPD, working `+0x164` over base `+0x166`.
    pub acting_spd: Option<(u16, u16)>,
    /// The battle-end sequence's position, when the capture is past the end
    /// signal ([`SpanGate`]).
    pub span_gate: SpanGate,
    /// The win pose the battle-end sequence latched on its pose actor
    /// (`ctx[+0x13]`'s `+0x1DB`), for a capture past the end signal. The
    /// results framing is that pose's script ([`legaia_engine_battle_vm::battle_cam_script`]'s
    /// `battle_over_script`), and the sequencer draws the pose from the
    /// stream, so a seed that reaches the phase on another pose frames
    /// another shot.
    pub win_pose: Option<u8>,
    /// The hits the action in flight has already landed, as `(pool slot,
    /// amount)` pairs off the damage-number ring ([`action_hits`]). The
    /// replay re-deals them, so the seed takes them back off the bars
    /// ([`Self::pre_action_hp`]).
    pub action_hits: Vec<(u8, u16)>,
    /// The same ring in push order ([`action_hit_sequence`]): a party melee
    /// replay lands these amounts rather than its own rolls
    /// ([`Self::melee_hit_seeds`]).
    pub action_hit_sequence: Vec<(u8, u16)>,
    /// How many of [`Self::action_hit_sequence`]'s newest pushes the acting
    /// body's playing clip landed ([`clip_own_pushes`]).
    pub clip_pushes: u8,
    /// The string's running total `DAT_8007BD14` (the `TOTAL` the combo
    /// cluster draws; the melee kernel's HP write stores it,
    /// `0x801EEA64..0x801EEA78`).
    pub combo_total: u32,
    /// The sum of the hits an open string has landed on its victim and not
    /// yet taken off its HP (the victim's `+0x00`, [`open_string_sum`]).
    pub open_string_sum: u32,
    /// Each pool slot's live `+0x34` / `+0x38` pair (party `0..=2`,
    /// monsters `3..=7`), `None` for an empty slot.
    pub ground: Vec<Option<[i16; 2]>>,
    /// The system flags the fight's own record raised on its way into the
    /// entry op and the capture therefore holds ([`entry_latches`]): held
    /// back from the scene entry the seed runs and raised once the field
    /// has settled, where retail's record raised them. Empty as read; the
    /// corpus run fills it.
    pub entry_latches: Vec<u16>,
    /// The system flags the same record lowered within its battle-entry
    /// window and the capture holds down ([`entry_latches`]'s CLEAR arms):
    /// lowered once the field has settled, so a landing that re-ran the
    /// record's opening (`jouine`'s Cort cutscene raising `0x645`) leaves the
    /// flags where retail's entry op found them. Empty as read.
    pub entry_lowers: Vec<u16>,
    /// The system-script PC the seed's settle stops on: retail's, when it is
    /// parked straight after spawning the fight's record
    /// ([`engine_run::SpawnPark`]). `None` as read; the corpus run fills it.
    pub entry_park: Option<usize>,
    /// The state was made on a shiny-Seru patched disc (its `resident_patch`
    /// names `shiny-seru`): that build's battle init takes one `rand()` draw
    /// for the shiny roll ahead of the formation draws
    /// (`legaia_code_hooks::shiny_seru`, the setup routine's `jal rand`), so
    /// the engine stands in for it with `WorldToggles::shiny_seru` on, on
    /// both the headless seed and the image child. Off, both sides run
    /// retail's entry with no such draw. `false` as read; the corpus run
    /// fills it.
    pub resident_shiny_seru: bool,
    /// The scenario's `harvest` topic (`CorpusEntry::harvest`): the drive
    /// paces its arts target cursor as the harvest probe did
    /// (`ActionSteer::harvest_pacing`). `false` as read; the corpus run
    /// fills it.
    pub harvest_pacing: bool,
    /// Each pool slot's captured live pair, body pair `+0x3C` / `+0x40` and
    /// current clip `+0x1D9`, as read - [`Self::ground`] is what a seed
    /// places and [`Self::undrift`] moves it; this is what the capture
    /// held. The post-strike framings read the body pair (cases 7 and 8).
    pub captured: Vec<Option<CapturedActor>>,
    /// Each pool slot's live pair on the **displayed** frame: slot
    /// [`DISPLAYED_FRAMES_BACK`] of the position history ring `+0x4C` (an
    /// `i32` X / Z pair every 8 bytes, slot 0 the live pair, shifted one
    /// slot a battle frame by the anim tick `FUN_80047430`,
    /// `0x80047E58..0x80048060`). The frame on screen is the one built two
    /// game frames before the RAM's ([`display_lag_vsyncs`]), and a seat
    /// that moved inside those two frames drew where the ring says.
    pub displayed_ground: Vec<Option<[i16; 2]>>,
    /// The make-way countdown `ctx[+0x6D6]`: while it is above zero the
    /// action SM's shared tail (`0x801E6814`) steps every bystander - each
    /// pool slot but the pass's attacker and its target - along its make-way
    /// heading `ctx[+0x6E6 + slot*2]` each pass
    /// ([`Self::engine_image_displayed_bystanders`]).
    pub make_way_countdown: i16,
    /// The acting seat's position-ring slot `1`: the live pair the RAM's
    /// pass began on. The action SM arms its framing before that pass's
    /// anim tick moves the body (`FUN_801E295C` ahead of `FUN_80047430` in
    /// the frame), so the table's endpoint was read off this pair, not off
    /// the RAM's live pair ([`Self::arrival_arm_snaps`]).
    pub arm_ground: Option<[i16; 2]>,
    /// A party seat's approach start, read off the capture's history rings
    /// ([`ApproachStart`]).
    pub approach_start: Option<ApproachStart>,
    /// Each pool slot: whether its anim node committed a clip between the
    /// displayed frame and the RAM's - the ring id `+0x1FB` changed, or the
    /// cursor ring `+0x17A` stepped back, inside the
    /// [`DISPLAYED_FRAMES_BACK`] newest slots. The commit's strike-loop tail
    /// (`FUN_8004AD80`, `0x8004BF7C..0x8004C118`) steps the live pair along
    /// the bearing to the target in one pass, so a seat that recommitted in
    /// that window drew on the ring's pair, not on the RAM's.
    pub displayed_recommit: Vec<bool>,
    /// Each pool slot's clip and cursor on the **displayed** frame, read
    /// off the history rings rather than walked back from the RAM's cursor:
    /// slot [`DISPLAYED_FRAMES_BACK`] of the clip-record ring `+0x234` (the
    /// committed entry pointer, a word a frame), resolved to its index in
    /// the monster record's entry array (at `+0x4C` of the record
    /// `0x801C9348[slot - 3]`), and the same slot of the cursor ring
    /// `+0x17A`. A monster
    /// seat only (`None` for the party and for a pointer the array does not
    /// hold). It differs from the RAM's clip where the anim node committed
    /// inside the display lag, which the walk back cannot see.
    pub displayed_clips: Vec<Option<(u8, u16)>>,
    /// Each party seat's clip on the displayed frame and on the RAM's, as
    /// `(displayed (clip, cursor), live clip)`: the clip-record ring
    /// `+0x234` resolved through the member's clip table `0x801C9360 +
    /// seat * 4` ([`ram_read::party_ring_clip`]). `None` where a ring word
    /// is not in the table.
    pub party_clips: Vec<Option<((u8, u16), u8)>>,
    /// Each pool slot: the `+0x77` byte of the clip entry its displayed frame
    /// played (`0` for a party seat or an entry the ring does not name) -
    /// the spell id a monster clip's commit names its move by
    /// (`FUN_8004AD80`, `0x8004AF08..0x8004AF88`).
    pub displayed_move_labels: Vec<u8>,
    /// The attacker's heading on the displayed frame, where that frame is its
    /// walk's last pass ([`camera_align::walk_heading`]).
    pub displayed_strike_heading: Option<u16>,
    /// The acting monster's heading on the displayed frame where that
    /// frame's pass still ran the approach walk
    /// ([`ram_read::displayed_walk_heading`]), or stood before a module
    /// cast's first walk pass ([`ram_read::displayed_cast_begin_heading`]).
    pub displayed_walk_heading: Option<u16>,
    /// The heading a strike-loop attacker was drawn on in the displayed
    /// frame, off the camera tasks' yaw endpoints
    /// ([`walker_tasks::strike_heading_back`]).
    pub displayed_loop_heading: Option<u16>,
    /// Each pool slot's playing clip `+0x1D9` and the cursor of its anim
    /// node (`*(+0x22C) + 0x68`, 12.4 sixteenths of a keyframe) taken back
    /// to the **displayed** frame, two game frames before the RAM's: as
    /// `(pool slot, clip, cursor)`, the cursor possibly below zero (the
    /// clip wraps). The frame the capture shows each body on
    /// ([`legaia_engine_capture::clip_cursors`]).
    pub clip_cursors: Vec<(u8, u8, i32)>,
    /// The caster's body pair the displayed frame's summon close-up was
    /// framed on, in the summon band's `0x33` / `0x34`
    /// ([`legaia_engine_battle_vm::battle_cam_script::SUMMON_CAST_STATES`]):
    /// `FUN_801DC0A0` case `0x12` focuses on the body pair every pass, and
    /// the displayed frame's pass read the pair of the pose three passes
    /// behind the RAM's cursor (`framing_body`). `None` outside the band.
    pub summon_focus: Option<[i16; 2]>,
    /// The eye trio `0x800840B8..0x800840C0` the displayed frame's summon
    /// close-up drew, in the band's `0x33` / `0x34`: the walker tasks'
    /// chain back from the RAM's live task ([`walker_tasks`]), a word `None`
    /// where the chain cannot name it. `None` outside the band or where the
    /// chain breaks.
    pub summon_eye: Option<[Option<i32>; 3]>,
    /// Each live monster seat's live pair on the displayed frame inside a
    /// summon module's band (`0x35` / `0x36`): slot `DISPLAYED_FRAMES_BACK`
    /// of its position ring `+0x4C`, as `(pool slot, x, z)`. Empty outside
    /// the band.
    pub module_band_ground: Vec<(u8, i16, i16)>,
    /// The idle-loop cursor each engine battle slot takes at an in-flight
    /// cast's dispatch ([`legaia_engine_battle_loop::battle_state::InflightCastSeed::idle`]):
    /// empty on the RAM read, filled from a first replay's measured advance
    /// ([`Self::with_inflight_idle`]).
    pub inflight_idle:
        [Option<i32>; legaia_engine_battle_loop::battle_state::INFLIGHT_GROUND_SLOTS],
    /// Each pool slot's heading `+0x46` (12-bit), beside [`Self::ground`]:
    /// the attack band's facing recompute stores it every frame of a
    /// swing and nothing turns the actor back, so a member stands facing
    /// the last target it struck. The results framing reads it (case 6's
    /// battle-over yaw is `0x800 - actor[+0x46]`).
    pub facing: Vec<Option<u16>>,
    /// Each pool slot's target byte `+0x1DD`. A body's root motion reads
    /// it: a positive clip speed steps the live pair only while the range
    /// law reads the body out of reach of its own target (`jal 0x8004E2F0`
    /// at `0x80047D50`), and a struck monster's target is the seat its own
    /// last action aimed at, which the commit that struck it never rewrites
    /// ([`Self::engine_seat_targets`]).
    pub seat_targets: Vec<Option<u8>>,
    /// Each pool slot's colour lanes `+0x04`, for a slot whose tint state
    /// `+0x21C` is the defeat fade (`2`): a monster killed earlier has
    /// stepped its lanes to black (`noa_levelup_banner`'s Gobu reads `0`)
    /// and the per-actor draw skips it, so the seed lands it there rather
    /// than standing a body retail no longer draws.
    pub defeat_lanes: Vec<Option<u32>>,
    /// Each pool slot's initiative key `+0x16C`. The round's seeder
    /// `FUN_801DA780` gives every living combatant a non-zero key and the
    /// action SM's `0x0C` dispatch zeroes the one it takes
    /// (`sh zero,0x16c(s3)` at `0x801E2CDC`), so a living combatant reading
    /// `0` has already acted in the capture's round.
    pub init_keys: Vec<Option<u16>>,
    /// Each pool slot's queued strike: its target `+0x1DD` and the swings
    /// `+0x1DF..+0x1ED`, read where its category `+0x1DE` is `3`.
    pub queued_strikes: Vec<Option<(u8, [u8; legaia_engine_capture::bar_seeds::STRIKE_BYTES])>>,
    /// The party seat whose character index `DAT_8007BD00` holds: the actor
    /// of the last action that raised or tore down HUD element `0x52`, the
    /// spirit-gauge panel (`FUN_801D8DE8`'s case `0x52`, `sb v0,-0x4300(v1)`
    /// at `0x801D9094`, `DAT_8007BD10[ctx[+0x13]] - 1`). The action seed's
    /// Spirit arm raises it (`0x801E2FDC`), so after a party Spirit it names
    /// that member: the earlier actor a monster's case-6 walk sets out from.
    /// `None` when the byte names no seated member.
    pub gauge_actor: Option<u8>,
    /// `ctx[+0x291]`: the formation advantage state `0x00` latched off `+0x290`
    /// for the round it rolled on.
    pub formation_latch: u8,
    /// `ctx[+0x274]` as read: the actor the initiative pick `FUN_801DABA4`
    /// handed the turn to. Inside a party member's attack band it names that
    /// member, except on a counterattack, where it still names the monster
    /// whose swing the counter answers (`battle_vahn_tri_somersault_super`:
    /// Vahn's strike loop on seat `0`, the turn seat `4`'s).
    pub turn_owner: u8,
    /// Each pool slot's status word `+0x16E` (the ailment bits the tint
    /// pass colours a body by - `0x1` Venom `0xFF2020`, `0x2` Toxic, ...,
    /// [`legaia_engine_battle_vm::status_effects::display_flags`]), `None` for an
    /// empty slot.
    pub status: Vec<Option<u16>>,
    /// The timed message up in the capture (HUD element `0x66`): the
    /// battle-overlay string its content word `0x800775B4` points at, and
    /// the hold `0x801F6964` left on it. `None` when the hold is spent.
    pub timed_message: Option<(u32, i16)>,
    /// Record `0x51`'s content word `0x800773BC` is zero: the strike loop's
    /// counter swap cleared the target plaque.
    pub target_plate_cleared: bool,
    /// The active seat's target (`+0x1DD`) in the defeat fade (`+0x21C ==
    /// 2`, written by the death arm of `FUN_8004AD80` at `0x8004B66C`): its
    /// colour word `+0x04`'s first 10-bit lane, which the fade walks down
    /// from `0x200` by `dt << 3` a frame - so it dates the death commit.
    pub target_fade_lane: Option<u16>,
    /// That target's committed clip `+0x1D9` and its anim node's cursor on the
    /// displayed frame ([`Self::clip_cursors`]), where the fade has not yet stepped (lane still
    /// `0x200`) and the body plays a clip other than its idle. With a Seru
    /// staged, the death arm raises the fade and the get-up then plays on
    /// the undimmed body (`rim_elm_gimard_seru_capture_before`: lane `0x200`,
    /// clip `4` sixteen frames in), so the lane cannot date the death there
    /// and the get-up's cursor does.
    pub target_fade_clip: Option<(u8, u16)>,
    /// The death-spoils caption is up: `ctx[+0x18]` holds HUD element
    /// `0x5B`, which the steal / thief's-loot arm of `FUN_8004AD80` raises.
    pub spoils_caption: bool,
    /// On a capture on the results frame or past it ([`SpanGate::Results`] /
    /// [`SpanGate::Exit`]) of a won fight, the item the report's drop row
    /// names, `0` for a report without one; `None` elsewhere
    /// ([`results_drop`](ram_read::results_drop)).
    pub results_drop: Option<u8>,
}

mod results_undo;
pub use results_undo::*;

/// Ticks `play-window --battle` runs before the capture: the intro
/// transition, the opening to the first round prompt, and the same settle
/// the headless side takes.
pub const BATTLE_CAPTURE_TICK: u64 = 320;

/// Retail's present list as 0-based roster slots (`0x8007BD10` holds 1-based
/// roster ids; `4` is the guest / AI-companion record).
fn retail_roster_slots(battle: &RetailBattle) -> Vec<u8> {
    battle
        .seat_chars
        .iter()
        .filter(|&&c| (1..=4).contains(&c))
        .map(|&c| c - 1)
        .collect()
}

impl RetailBattle {
    /// The fight's formation cell, as [`FormationCell::register`] stands it
    /// up where no MAN row carries it.
    ///
    /// [`FormationCell::register`]: legaia_engine_capture::formation_cell::FormationCell::register
    pub fn formation_cell(&self) -> legaia_engine_capture::formation_cell::FormationCell {
        legaia_engine_capture::formation_cell::FormationCell {
            ids: self.monster_ids.clone(),
            scripted: self.scripted,
        }
    }

    /// A Muscle Dome leg: battle init's map id is the arena's
    /// ([`DOME_LEG_MAP_DEFINE`]) while the field under it stays `koin1`.
    pub fn dome_leg(&self) -> bool {
        self.map_define == DOME_LEG_MAP_DEFINE
    }
}

/// The `play-window` arguments that reproduce this fight: the MAN row (or,
/// with none, the formation cell the headless seed registered) and the
/// retail party composition (`0x8007BD10` ids are 1-based roster ids).
pub fn play_window_args(battle: &RetailBattle, row: Option<u16>) -> Vec<String> {
    let entry = row.map_or_else(|| battle.formation_cell().to_spec(), |r| r.to_string());
    let mut args = vec!["--battle".to_string(), entry];
    let party: Vec<String> = retail_roster_slots(battle)
        .iter()
        .map(|c| c.to_string())
        .collect();
    if !party.is_empty() {
        args.push("--party".into());
        args.push(party.join(","));
    }
    args
}

#[cfg(test)]
mod tests;
