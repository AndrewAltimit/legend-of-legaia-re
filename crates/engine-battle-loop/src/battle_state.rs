//! Live battle session state: per-seat stat arrays, command / submenu sessions, flow + round state, tutorial, intro transition, escape timer, buffs, hit / effect queues and the end-of-battle latches.
//!
//! One subsystem's state, held as a unit on the composite `World`.
//! Fields keep their retail provenance notes.

use legaia_engine_battle::battle_events::{BattleHitEvent, BattleHitFx};
use legaia_engine_battle::levelup::LevelUpResult;
use legaia_engine_battle_vm::battle_action::BattleEndCause;

use legaia_engine_mode::mode::SceneMode;

/// A party cast to dispatch at the first command prompt instead of waiting
/// for the pad: what a retail capture taken mid-cast holds in RAM - the
/// active seat `ctx[+0x13]`, the caster's queued action id `+0x1DF` and its
/// target byte `+0x1DD` (a slot, or the group codes `8` = party /
/// `9` = enemy row). A **debug affordance** for the retail comparison corpus
/// (`docs/tooling/retail-compare.md`), not a player surface: it skips the
/// round's command band and initiative walk and hands the caster straight to
/// the action SM's Magic band, so a capture of the summon band compares
/// against the same band rather than against a round prompt.
#[derive(Debug, Clone, PartialEq, Eq)]
/// The Tactical Arts twin of [`InflightCastSeed`]: the caster's entered arrow
/// string (direction bytes `1..=4`, the same `sequence` the arts screen
/// commits) dispatched at the battle's first command prompt, through the real
/// queue builder and strike loop. A **debug affordance** behind the site's
/// art viewer, not a player surface.
pub struct InflightArtSeed {
    /// Battle ordinal of the caster (a party seat).
    pub caster: u8,
    /// The entered arrows, one byte per direction: `1` Left, `2` Right,
    /// `3` Down, `4` Up.
    pub sequence: Vec<u8>,
    /// Retail's `+0x1DD` target byte, as [`InflightCastSeed::target`].
    pub target: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InflightCastSeed {
    /// Battle ordinal of the caster (a party seat).
    pub caster: u8,
    /// The queued action id (`+0x1DF`) - a spell-table id.
    pub spell_id: u8,
    /// Retail's `+0x1DD` target byte.
    pub target: u8,
    /// Where each combatant stands, by engine battle slot (party
    /// `0..party_count`, then the monsters): the capture's live `+0x34` /
    /// `+0x38` pair. Retail never walks a combatant home after an action
    /// (`docs/subsystems/battle-action/port.md`, "Where an action leaves its
    /// combatants"), so a mid-fight capture's actors stand wherever earlier
    /// actions left them - the caster included - and a fresh entry's
    /// authored seats frame the cast somewhere else. `None` keeps the seat.
    pub ground: [Option<[i16; 2]>; INFLIGHT_GROUND_SLOTS],
    /// The node cursor `+0x68` (sixteenths of a keyframe) each combatant's
    /// idle loop (entry `0`) stands on at the dispatch, by engine battle
    /// slot. An idle loop is a clock the replay reaches on its own, and the
    /// pose it shows moves the body pair `+0x3C..+0x40` the separation pass
    /// `FUN_80050BB8` measures, so a bystander swaying at another phase than
    /// retail's is pushed where retail's was not
    /// (`theeder_summon_mid_cast`). The retail comparison sets it to the
    /// capture's cursor less the advance the replay's own loop makes between
    /// the dispatch and the capture's phase. `None` keeps the replay's
    /// phase.
    pub idle: [Option<i32>; INFLIGHT_GROUND_SLOTS],
}

/// Battle slots an [`InflightCastSeed`] places: three party seats and five
/// monster seats.
pub const INFLIGHT_GROUND_SLOTS: usize = 8;

/// Capture alignment (lane A harness seat, `LEGAIA_SEAT_STAGE_CYCLERS`): one
/// mode-3 HSV cycler a retail state holds live - its captured rect
/// (`+0xA0` / `+0xA4`), its HSV adds (`+0x90` / `+0x92` / `+0x94`), their
/// rates (`+0x96` / `+0x98` / `+0x9A`) and its gate counter (`+0x9C`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StageCyclerSeed {
    /// The captured rect `(x, y, w, h)` the seed matches a part on.
    pub rect: [u16; 4],
    /// The H / S / V adds.
    pub hsv: [i16; 3],
    /// The adds' rates.
    pub rates: [i16; 3],
    /// The gate counter.
    pub gate: i32,
    /// The part's move-VM position beside the adds. The adds walk a
    /// triangle whose rates the part's own program stores as it loops;
    /// seated without its position, the replay's program flips the rates on
    /// its own clock and the walk runs off the triangle (Doomsday's backdrop
    /// row 479 ran to black). `None` keeps the replay's position.
    pub vm: Option<StageCyclerVm>,
    /// The texels the part's op `0x2C` captured when it armed (a rect under
    /// `0x11` wide keeps them inline at `+0xAC`), the source every pass
    /// recolours. Empty keeps the replay's own capture.
    pub capture: Vec<u16>,
    /// The retail vsyncs from the state's instant to the cast begin. The
    /// seed is the state's, but it lands on the replay's first armed pass,
    /// at the fresh fight's start: the part runs on from there, its state
    /// this many vsyncs on is kept, and the cast begin puts it back
    /// ([`StageCyclerTrack`]), so the cycler stands where retail's does at
    /// the cast begin. `None` leaves the part to run on from the seat.
    pub lead_vsyncs: Option<u32>,
}

/// The move-VM position a [`StageCyclerSeed`] carries: PC `+0x70`, wait
/// `+0x54`, and the jump-back loops' saved PCs `+0x88` / `+0x8A` and
/// counters `+0x8C` / `+0x8E`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct StageCyclerVm {
    /// `+0x70`, in halfwords.
    pub pc: i16,
    /// `+0x54`.
    pub wait: i16,
    /// `+0x88`, `+0x8A`.
    pub loop_pcs: [u16; 2],
    /// `+0x8C`, `+0x8E`.
    pub loop_counts: [u16; 2],
}

/// A seated cycler's run from its seat to the cast begin (capture alignment,
/// [`StageCyclerSeed::lead_vsyncs`]).
#[derive(Debug, Clone)]
pub struct StageCyclerTrack {
    /// The part's captured rect.
    pub rect: [u16; 4],
    /// Vsyncs the part has run since the seat.
    pub elapsed: u32,
    /// The vsyncs retail's runs from the state to the cast begin.
    pub lead: u32,
    /// The part's state once [`Self::elapsed`] reached [`Self::lead`].
    pub kept: Option<Box<legaia_engine_vm::move_vm::ActorState>>,
}

/// One op-`0x30` hand-back: the captured rect `(x, y, w, h)` and its texels,
/// or `None` when the engine had not captured the rect yet
/// (`BattleState::cell_restores`).
pub type CellRestore = ((u16, u16, u16, u16), Option<Vec<u16>>);

/// What a target step's cancel hands back ([`BattleState::target_step_pick`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TargetStepPick {
    /// The item id the item window's target step was raised for.
    Item(u8),
    /// The spell id the magic window's target step was raised for.
    Spell(u8),
}

/// The GPU draw mode each untextured primitive of one battle body, or of one
/// of its after-image ghosts, blends under this frame
/// (`engine-scene-host::draw_mode_walk`).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BodyDrawModes {
    /// The body's actor slot.
    pub slot: u8,
    /// Which of the body's ghosts, in the walk's order; `None` for the body.
    pub ghost: Option<u8>,
    /// `(TMD object, ABR)` per untextured primitive of the objects drawn, in
    /// the TMD's order. `None` for one that links no packet, or that no
    /// textured packet draws ahead of.
    pub prims: Vec<(u8, Option<u8>)>,
}

/// Live battle session state: per-seat stat arrays, command / submenu sessions, flow + round state, tutorial, intro transition, escape timer, buffs, hit / effect queues and the end-of-battle latches.
#[derive(Debug)]
pub struct BattleState {
    /// The loaded scene's **map id** - retail's `_DAT_80084540`, the scene's
    /// raw CDNAME `#define` number (`town01` = `3`, `map01` = `0x55`; every
    /// catalogued save state reads the define of the scene named at
    /// `0x80084548`). It is the raw-TOC index, **two above** the extraction
    /// index `legaia_engine_scene::scene::Scene::start` carries. Stamped by the scene host
    /// on every scene load; battle init's map-gated arms key on it (the
    /// alternate monster seat family, the formation roll's scripted ambush,
    /// the intro style picker).
    pub map_id: u32,
    /// The regular battle's half of the special-battle word `_DAT_8007BAC0`
    /// (the Muscle Dome session carries its own). Battle init clears a lone
    /// [`legaia_engine_battle_vm::battle_formulas::SPECIAL_RASERU_FORBIDDEN`] and raises it against
    /// monster `0xAF`; the formation roll raises it for the Rim Elm ambush
    /// (see [`legaia_engine_battle_vm::battle_formulas::battle_init_special_word`] /
    /// [`legaia_engine_battle_vm::battle_formulas::formation_roll_special_word`]). Read by the Ra-Seru
    /// chip (`legaia_engine_battle_hud::battle_magic_chip`) and its arm
    /// (`World::tick_battle_command`). Every `!= 0` reader - the gold, EXP,
    /// drop, steal, capture, spell-XP and monster-flee gates - reads it through
    /// `World::special_battle_word`, together with the arena's.
    pub special_word: u32,
    /// Per-slot weapon attack used by `art_strike::apply_art_strike` to
    /// compute Tactical-Art damage. Engines populate from the active
    /// character record's weapon power. Default zero - un-populated slots
    /// produce floor-clamped damage (`= 1`).
    pub attack: [u16; 8],
    /// Per-slot **equipment** attack bonuses, one byte per character-record
    /// equipment slot (`+0x196..+0x19A`: body, head, slot 2, slot 3,
    /// footwear), as the equipment table's `+1` attack byte resolves them.
    /// Retail never folds these into the actor's ATK at battle load - the
    /// arms execution resolver `FUN_801EC3E4` adds **half** of the slot the
    /// executing command reads (`arms_weapon_atk_fold`) on every swing, so
    /// [`crate::battle_state::BattleState::attack`] stays the un-equipped base and this array
    /// supplies the per-command half. Party slots only; monster slots stay
    /// zero.
    pub equip_atk: [[u8; legaia_engine_battle_vm::battle_formulas::EQUIP_SLOTS]; 8],
    /// Per-slot magic attack scalar used by `spells::cast_spell` for the
    /// caster's `mag` column when resolving a player-driven battle Magic cast.
    /// Engines populate from the active character record; default zero (which
    /// floors damage spells at 1).
    pub magic: [u16; 8],
    /// Per-slot defense facing the strike. The retail engine selects UDF
    /// or LDF based on the strike's `power_target`; this single field is a
    /// minimum-viable substitute that engines wishing to model both can
    /// override via `set_battle_defense_for_target`.
    pub defense: [u16; 8],
    /// Optional UDF / LDF defense override per slot. When set, the
    /// art-strike applier uses the matching half for the strike's target
    /// class instead of [`crate::battle_state::BattleState::defense`]. Engines that don't
    /// distinguish UDF / LDF can leave this `None`.
    pub defense_split: [Option<(u16, u16)>; 8],
    /// Per-slot **base** halfword of each working stat above - retail's
    /// second `sh` of every pair in the record -> actor copy
    /// (`FUN_80054CB0` / `FUN_80053CB8`): ATK `+0x15A`, UDF `+0x15E`, LDF
    /// `+0x162`, SPD `+0x166`, INT `+0x16A`.
    ///
    /// The working half is what the damage kernels read; the base half is
    /// what **nothing during a fight writes except a debuff**, which is what
    /// makes it retail's own "has anything moved this stat since battle
    /// load?" probe - the compare the Seru side-effect stager gates on
    /// ([`legaia_engine_battle_vm::seru_side_effect::StatCompare`],
    /// `FUN_801F3D3C`). Seeded working-equal by
    /// [`BattleState::sync_battle_stat_bases`] at battle entry, so a
    /// slot that never took a debuff answers "unchanged".
    ///
    /// AGL's pair is not here: it is the actor's own `agl` / `agl_base`
    /// (`+0x154` / `+0x156`), and MP's base half (`+0x152`) is the monster
    /// record's MP, which no battle write moves.
    ///
    /// REF: FUN_80054CB0, FUN_801F3D3C
    pub attack_base: [u16; 8],
    /// UDF / LDF base halves (`+0x15E` / `+0x162`) - see
    /// [`crate::battle_state::BattleState::attack_base`]. `None` on a slot with no
    /// split configured, exactly like
    /// [`crate::battle_state::BattleState::defense_split`].
    pub defense_base: [Option<(u16, u16)>; 8],
    /// SPD base half (`+0x166`) - see
    /// [`crate::battle_state::BattleState::attack_base`].
    pub speed_base: [u16; 8],
    /// INT base half (`+0x16A`) - see
    /// [`crate::battle_state::BattleState::attack_base`]. Its working half is
    /// [`crate::battle_state::BattleState::accuracy`], which is the same retail
    /// halfword (`+0x168`).
    pub accuracy_base: [u16; 8],
    /// Per-slot SPD (turn-order initiative seed, retail actor `+0x164`).
    /// Party slots are seeded from each character record's live SPD in
    /// `World::load_party`; monster slots from [`legaia_engine_battle::monster_catalog::MonsterDef::speed`]
    /// at battle setup. When **every** living actor has SPD `0` (the
    /// disc-free / synthetic case) the battle stays on the round-robin
    /// turn-order fallback (`World::next_living_combatant`); when any actor
    /// carries real SPD the next-actor selector switches to the SPD-seeded
    /// initiative scheme (`World::next_combatant_by_initiative`, the port of
    /// `recompute_battle_order` / `FUN_801daba4`).
    ///
    /// REF: FUN_801DABA4
    pub speed: [u16; 8],
    /// Battle-camera framing height / distance - retail `ctx+0x6D0`. Recomputed
    /// at every action seed by the port of `FUN_801F0348`
    /// ([`legaia_engine_battle_vm::battle_formulas::camera_height_for_frame`]) from the
    /// acting actor's target slot and its own slot, over the monster records'
    /// `+0x1F` size class ([`legaia_engine_battle::monster_catalog::MonsterDef::size_class`]).
    ///
    /// Seeded to the retail floor `0x0C00`
    /// ([`legaia_engine_battle_vm::battle_formulas::CAMERA_HEIGHT_MIN`]), which is also
    /// where every fight frames when no size classes are loaded - so a
    /// disc-free battle keeps the default distance.
    ///
    /// REF: FUN_801F0348
    pub camera_frame_height: i16,
    /// Per-slot accuracy stat (retail actor `+0x168`, the AGL-derived
    /// hit/dodge seed). Used as the **attacker's** term in the selector-9
    /// accuracy roll ([`legaia_engine_battle_vm::battle_formulas::accuracy_roll`]).
    /// Party slots are seeded from each character's resolved `acc` in
    /// `World::seed_party_battle_stats`; monster slots from
    /// [`legaia_engine_battle::monster_catalog::MonsterDef::accuracy`] at battle setup. When
    /// the attacker's accuracy is `0` (the disc-free / synthetic case) the
    /// strike auto-hits and consumes no RNG, so battles that don't seed these
    /// stats keep their always-land behaviour and bit-identical RNG streams.
    pub accuracy: [u16; 8],
    /// Per-slot evasion stat - the **defender's** term in the selector-9
    /// accuracy roll. Same field as [`crate::battle_state::BattleState::accuracy`] in retail
    /// (`+0x168` serves both rolls); kept separate here so equipment that
    /// modifies only accuracy or only evasion is representable. Seeded
    /// alongside accuracy.
    pub evasion: [u16; 8],
    /// Number of physical swings the active monster attacker lands on its
    /// current turn - the enemy multi-action budget. Computed at monster-turn
    /// arm (`World::arm_monster_strike_budget`) from the monster's AGL gauge
    /// ([`legaia_engine_battle::monster_catalog::MonsterDef::agl`]) + its swing costs
    /// (`action_costs`) via the port of `FUN_801E9FD4`'s budget loop
    /// ([`legaia_engine_battle_vm::battle_action::enemy_action_budget`]), then consumed
    /// by `World::apply_basic_attack`. Always `1` for a party attacker (its
    /// multi-hit is the AP/arts system) and for a monster with no AGL / swing
    /// data (the disc-free / synthetic catalog), so unbudgeted battles stay
    /// bit-identical. Defaults to `1`.
    ///
    /// REF: FUN_801E9FD4
    pub monster_strike_budget: u8,
    /// The AGL-budget picks of the monster whose physical strike is being
    /// armed, as archive **entry indices** (the anim ids the attack band
    /// stages) - filled by `World::arm_monster_strike_budget` alongside
    /// [`crate::battle_state::BattleState::monster_strike_budget`] and moved into the monster's action
    /// stream by its arming. Empty when the catalog carries no aligned
    /// entry list.
    pub monster_strike_entries: Vec<u8>,
    /// The cast clips the AI picker's generic core stored for the cast it
    /// picked: `(slot, spell, +0x1E0, +0x1E7)`, as the walk's last match left
    /// them (`legaia_engine_battle::monster_ai::generic_core`). The cast arm
    /// stages them in place of its own walk; a cast armed for another seat
    /// or spell (a scripted override) ignores them.
    pub monster_core_clip: Option<(u8, u8, u8, u8)>,
    /// The monster seat whose swing budget the AI picker's core already
    /// rolled (its physical arm runs the budget loop before the flee
    /// checkpoint and the switch, `FUN_801E9FD4` `0x801EA1FC..0x801EA3CC`):
    /// [`Self::monster_strike_budget`] / [`Self::monster_strike_entries`]
    /// hold its picks, and the strike arm takes them rather than roll again.
    pub monster_budget_armed: Option<u8>,
    /// "Previous action cleared" gate - toggled by the engine when an
    /// animation transition completes.
    pub prev_action_cleared: bool,
    /// Last-issued battle-end cause (for inspection / engine side-effects).
    pub end: Option<BattleEndCause>,
    /// The overlay word `0x801F698C`: the Seru-absorb puff's one-shot cue
    /// `0x1B` has sounded this action (`FUN_80047430` `0x80047BA0..
    /// 0x80047BBC`). The action SM's Begin arm clears it (`0x801E2CB0`).
    pub absorb_cue_latch: bool,
    /// The armed end-of-battle presentation (retail's results sequencer
    /// `FUN_8004E568`, run every frame the battle-end signal is up). While
    /// `Some` the scene stays in [`legaia_engine_mode::mode::SceneMode::Battle`], the action SM does
    /// not step, and `World::tick_battle_end_sequence` walks the load /
    /// results / exit-fade phases before `World::finish_battle` runs. See
    /// `world::battle::victory`.
    pub victory: Option<legaia_engine_battle::victory::VictorySequence>,
    /// Set by the results frame once `World::apply_battle_loot` has run for
    /// this battle, so the deferred `World::finish_battle` does not credit
    /// the rewards a second time. Cleared by `finish_battle`.
    pub loot_applied: bool,
    /// Presentation-only per-strike HP deltas surfaced for HUD damage
    /// popups. The gameplay-state HP mutation has *already* happened by
    /// the time an entry lands here (the live battle loop folds art-strike
    /// damage and applies the generic physical strike before queuing the
    /// matching FX), so engines must NOT re-apply these to HP - they only
    /// drive the floating-number / status overlay. Drained by the host via
    /// `World::drain_battle_hit_fx`; cleared on battle exit.
    pub hit_fx: Vec<BattleHitFx>,
    /// The hit events the attack band resolved this frame - one
    /// [`BattleHitEvent`] per `FUN_801EC3E4` resolution (index, power byte,
    /// damage, running combo total, whether the total landed on HP). The
    /// impact-FX and HIT / TOTAL counter layers consume it; cosmetic, like
    /// [`crate::battle_state::BattleState::hit_fx`]. Drained via
    /// `World::drain_battle_hit_events`; cleared on battle exit.
    pub hit_events: Vec<BattleHitEvent>,
    /// Battle **effect CLUT stages** queued this frame - one `0x801F6418`
    /// source x per table-form effect spawn whose map byte is non-zero
    /// (`FUN_801DEA50`, `0x801df0dc..0x801df134`). Cosmetic: each is a 16x1
    /// palette-row copy onto VRAM `(224, 476)` a host applies with
    /// [`legaia_engine_battle::battle_effect_clut::stage_effect_clut`]. Drained via
    /// `World::drain_battle_clut_stages`; cleared on battle exit.
    pub clut_stages: Vec<u8>,
    /// Battle effect-script spawn requests queued this frame - one per
    /// effect record the per-actor effect-script walk consumed
    /// ([`legaia_engine_effects::action_effect_script::step_effect_script`], driven by
    /// `World::tick_battle_animations`). Cosmetic: each names an effect id
    /// and a world position already rotated by the acting actor's facing;
    /// the host routes them into its battle FX layer (the direct form into
    /// the 2D effect pool, the table form into the `0x801F6324` scene-graph
    /// spawner). Drained via `World::drain_battle_effect_spawns`; cleared
    /// on battle exit.
    pub effect_spawns: Vec<legaia_engine_battle::battle_events::BattleEffectSpawn>,
    /// The scripted countdown timer the field VM arms with `0x4C 0xD3`
    /// (`SCHEDULE_TIMED_FLAGS`). Retail keeps it in three globals -
    /// `_DAT_800845A0` remaining, `_DAT_800845BC` below-threshold trigger,
    /// `_DAT_800845B8` armed - which is the triple
    /// [`legaia_engine_field::escape_timer::EscapeTimer`] models.
    /// `World::tick_escape_timer` drains it once per retail frame.
    pub escape_timer: legaia_engine_field::escape_timer::EscapeTimer,
    /// The packed flag word the same installer writes to `_DAT_800845C0`:
    /// low half = the below-threshold flag, high half = the expiry flag.
    /// Both are masked to 12 bits before they reach the system-flag bank.
    pub escape_timer_flag_word: u32,
    /// This frame's escape-timer HUD readout, recomputed by
    /// `World::tick_escape_timer` while the timer is armed and cleared
    /// when it is not: `(minutes, seconds, hundredths, ink)`. Retail's
    /// `FUN_801D2EBC` decomposes and colours the readout in the same
    /// function that drains the counter, so the values are a per-frame
    /// product of the tick rather than something a renderer derives.
    pub escape_timer_hud: Option<(i32, i32, i32, legaia_engine_field::escape_timer::TimerInk)>,
    /// The HUD actor that owns the countdown (`FUN_801D2EBC` is its handler):
    /// alive from the arming op until its expired readout's hold runs out.
    pub escape_timer_actor: Option<legaia_engine_field::escape_timer::EscapeTimerHud>,
    /// Per-actor status-effect tracker (Toxic / Numb / Venom /
    /// Sleep / Confuse / Curse / Stone / Faint). Populated by
    /// `World::fold_battle_event` on `ApplyArtStrike` events whose
    /// `enemy_effect` is non-`None`; ticked per turn by engines that
    /// drive a battle round. See [`legaia_engine_battle_vm::status_effects`].
    pub status_effects: legaia_engine_battle_vm::status_effects::StatusEffectTracker,
    /// Per-character command-budget counter, the port's own (live Arts
    /// input spends the AGL-based command pool, not this).
    /// Index 0..=2 maps to party slots; engines call
    /// [`legaia_engine_battle::ap_gauge::ApGauge::reset_for_turn`] at turn start and
    /// [`legaia_engine_battle::ap_gauge::ApGauge::charge_spirit`] when the player
    /// presses Spirit during command input.
    pub ap_gauges: [legaia_engine_battle::ap_gauge::ApGauge; 3],
    /// Per-party-slot guard stance for the current battle: `true` after the
    /// slot's **Spirit** command until its next turn starts. The retail state
    /// is the actor's pending-action byte `+0x1DE == 4` (Spirit), consumed by
    /// the damage finisher's guard-halve stage
    /// ([`legaia_engine_battle_vm::battle_formulas::DamageFinish::defender_guarding`]).
    pub guarding: [bool; 3],
    /// `ctx[+0x6D2]` - the **attack-angle** term the melee kernel's block
    /// roll adds to the attacker's sum. Seeded by the attack band's state
    /// `0x14` (`0x801E3068..0x801E30C8`): the attacker's new facing minus the
    /// target's, folded into `0x800..=0x1000`, minus `0x800` - the angular
    /// distance from face-on, `0` when the two face each other and `0x800`
    /// for a strike in the back. The block roll adds it to the attacker's
    /// sum, and the damage roll adds `(term * ATK) >> 16` - up to `ATK / 32`
    /// (`0x801ECED8..0x801ECF18`). Zeroed by the first hit that lands or is
    /// blocked (`0x801EE3C4` / `0x801EC888`).
    pub attack_ramp: i16,
    /// `ctx[+0x6D4]` - the **approach** term added to the defender's sum:
    /// the frame step accumulated each tick the attacker spends walking in
    /// (state `0x19`, `0x801E35DC..0x801E35EC`). The damage roll adds
    /// `(DEF * term) >> 10` to the guard (`0x801ED1E0..0x801ED220`), so a
    /// long walk-in hardens the opening hit. Zeroed with
    /// [`Self::attack_ramp`].
    pub guard_ramp: i16,
    /// `ctx[+0x0A]` - the melee kernel's **juggle** counter. Every hit
    /// `FUN_801EC3E4` resolves rewrites it (`0x801ECA20..0x801ECA80`): `1`
    /// when the defender holds its block entry (`+0x1D9 == +0x1F3`), the
    /// previous value plus one while the defender's `+0x1F7` juggle window
    /// is up, `1` otherwise. The damage roll adds `(juggle * ATK) >> 6` to the
    /// offense and `(juggle * raw) >> 6 + juggle` to the underdog rewrite.
    pub juggle: u8,
    /// Per-party-slot Fury Boost state for the current battle: `Some(delta)` is
    /// the AP added to that slot's gauge by the class-5 Fury Boost item (retail
    /// actor `+0x1F9` flag). Reverted wholesale at battle end (`finish_battle`),
    /// the same lifecycle as [`crate::battle_state::BattleState::buffs`]; `None` = not boosted.
    pub fury_boost: [Option<u8>; 3],
    /// Battle-scoped monster-AI state (cooldowns / phase counter / recent-target
    /// ring) read & written by the per-monster-id scripted-cast picker
    /// ([`legaia_engine_battle::monster_ai::decide`]). Reset on each battle enter.
    pub monster_ai_state: legaia_engine_battle::monster_ai::MonsterAiState,
    /// The stolen band + the once-per-strike-chain steal-attack latch
    /// (`0x801C8FE0`, `ctx[+0x27]`) - see [`legaia_engine_battle::battle_steal`]. Zeroed
    /// at battle load beside [`Self::monster_ai_state`].
    pub steal: legaia_engine_battle::battle_steal::StealBand,
    /// The death-spoils caption on screen (HUD element `0x5B`), if any.
    pub steal_caption: Option<legaia_engine_battle::battle_steal::StealCaption>,
    /// The acting member's Spirit owed for this turn's arts: the accumulator
    /// byte `actor[+0x224]` the queue builder fills and the action SM's cleanup
    /// arm spends (`0x801E5D74`).
    pub art_turn_spirit: u8,
    /// The message bar's raise glide (placement record 91, `(16, 234)` ->
    /// `(16, 192)`): `FUN_801D8DE8(0x5B, 0)` spawns the bar at seat A and
    /// `FUN_801D9BBC` glides it to seat B. Started by a cast module's raise
    /// (`World::raise_module_message_bar`;
    /// `legaia_engine_battle_hud::battle_message_bar_dy`).
    pub message_bar_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The party art-name label (element `0x4C`, records 76 / 77) has been
    /// taken down: the commit that replaces a party member's art clip on
    /// dynamic slot `0x11` destroys widget `0x21`
    /// (`FUN_8004AD80` `0x8004AE70..0x8004AEAC`), and the next art
    /// constant's commit opens it again (`0x8004BC34..0x8004BC40`).
    /// `legaia_engine_battle_hud::battle_move_name` answers `None` for a party
    /// attack while it is set.
    pub move_label_closed: bool,
    /// The monster move-name label: the spell id whose name element `0x4C`
    /// shows for a monster's clip. The anim commit `FUN_8004AD80` reads the
    /// clip entry's `+0x77` byte for a monster seat (`sltiu v0,s3,0x3` at
    /// `0x8004AEBC`): a non-zero byte on the outgoing clip `+0x1D9`
    /// destroys widget `0x21` (`0x8004AED8..0x8004AF04`), and a non-zero
    /// byte on the incoming clip `+0x1DA` measures the spell table's `+8`
    /// name, centres records 76 / 77 on it and opens the label
    /// (`0x8004AF08..0x8004AF88`). A physical attack's clip names its move
    /// this way (Nighto's swing), with no spell queued.
    pub monster_move_label: Option<u8>,
    /// What a monster's clip commit made of the label a cast's `0x28` arm
    /// opened, the same widget `0x21`: `Some(None)` once an outgoing clip
    /// whose `+0x77` is set destroyed it, `Some(Some(id))` where the incoming
    /// clip opened it again on that spell id ([`Self::monster_move_label`]'s
    /// two halves). `None` from the label's own open. Astral Slash's caster
    /// leaves its named slash clip mid-cast and the spell's label goes with
    /// it.
    pub cast_label_commit: Option<Option<u8>>,
    /// The item id the name label was opened for: the Item band's `0x3C`
    /// pass opens it (`FUN_801D8DE8(0x4C, 0)` at `0x801E3DC8`), so the pass
    /// that seeds `0x3C` shows none, and it stands through the Done band's
    /// `0x50` after `0x40` has zeroed the actor's category, until the
    /// teardown wipes the list ([`Self::action_hud_wiped`]).
    pub item_move_label: Option<u8>,
    /// The spell id the name label was opened for by the same `0x3C` pass
    /// under a monster's Magic action (a Heal or Hyper Heal rides the item
    /// band): as [`Self::item_move_label`], the seeding pass shows none and
    /// the label stands past `0x40`'s category clear through `0x50` and
    /// `0x51`, until the teardown's wipe.
    pub spirit_cast_label: Option<u8>,
    /// The field-to-battle transition entity, live only while the encounter
    /// session sits in [`legaia_engine_battle::encounter::EncounterPhase::Transition`].
    /// `None` outside that window.
    ///
    /// REF: FUN_801CF5BC
    pub intro: Option<legaia_render_kernels::battle_intro_transition::TransitionEntity>,
    /// Effects the last `World::tick_encounter` battle-intro tick asked for,
    /// in retail order. Hosts drain this to drive the loads the kernel cannot
    /// perform itself (mesh assembly, the battle bundle read). The world
    /// consumes two of them before publishing: `LoadBattleBgm` (the BGM swap)
    /// and `SetAudioCue` (the battle-start sound, pushed onto
    /// `crate::world::AudioState::battle_sfx_cues`) - see `World::tick_battle_intro` in
    /// `world/encounters.rs`.
    pub intro_effects: Vec<legaia_render_kernels::battle_intro_transition::TransitionEffect>,
    /// Latched when the battle-intro spin performed retail's master mode
    /// hand-off (`_DAT_8007B83C = 0x14`) - see
    /// `World::battle_mode_word_held`. Cleared when the transition ends.
    pub intro_mode_handoff: bool,
    /// Opt-in for a **player-driven** battle inside the live loop. When
    /// `false` (the default) the live loop auto-resolves each party turn with
    /// a physical Attack on the first living monster (the historical spine
    /// behaviour). When `true`, every party turn pauses the action SM and runs
    /// a [`legaia_engine_battle_menus::battle_input::BattleCommandSession`] that reads
    /// `World::input`: the player selects a command from the battle command
    /// menu and a target before the strike commits. Requires
    /// `crate::world::WorldToggles::live_gameplay_loop`; hosts that want a playable battle
    /// (`legaia-engine play-window`) set both after boot. All four commands
    /// are wired: Attack strikes; Arts opens the per-press
    /// [`crate::battle_state::BattleState::arts_input`] (the saved-chain
    /// [`crate::battle_state::BattleState::arts_menu`] is the legacy path, behind
    /// `WorldToggles::arts_saved_list`); Magic / Item open
    /// [`crate::battle_state::BattleState::spell_menu`] / [`crate::battle_state::BattleState::item_menu`].
    pub player_driven: bool,
    /// Active command-selection session for the player-driven battle. `Some`
    /// only while a party member is choosing a command/target (the action SM
    /// is parked meanwhile); `None` when the SM is running or outside battle.
    /// Managed by the live loop; hosts read it to draw the command menu /
    /// target cursor.
    pub command: Option<legaia_engine_battle_menus::battle_input::BattleCommandSession>,
    /// Active inventory submenu for the player-driven battle, opened when the
    /// player picks **Item** from the command menu. `Some` while the player
    /// browses items / picks a target (both the action SM and
    /// [`crate::battle_state::BattleState::command`] are parked meanwhile); `None` otherwise. The
    /// World owns it - not [`legaia_engine_battle_menus::battle_input::BattleCommandSession`] -
    /// because it needs the live inventory + party stats. Hosts read it to
    /// draw the item overlay.
    pub item_menu: Option<legaia_engine_menus::inventory_use::InventoryUseSession>,
    /// The ring retail's single-enemy item picker walks while it is open
    /// (`WorldToggles::enemy_item_cursor_fix` off), built as the picker
    /// opens; `None` off the picker.
    pub item_enemy_ring: Option<legaia_engine_menus::inventory_use::RetailEnemyRing>,
    /// Frames the item window's enemy cursor (`0x5B`) leaves the cancel
    /// unread after a step that moved
    /// ([`legaia_engine_battle::target_picker::STEP_CANCEL_HOLD_FRAMES`]).
    pub item_cancel_hold: u8,
    /// Active spell submenu for the player-driven battle, opened when the
    /// player picks **Magic** from the command menu. `Some` while the player
    /// browses spells / picks a target (both the action SM and
    /// [`crate::battle_state::BattleState::command`] are parked meanwhile); `None` otherwise. The
    /// World owns it because building the spell list needs the caster's
    /// learned spells + live MP. Hosts read it to draw the spell overlay.
    pub spell_menu: Option<legaia_engine_battle::battle_magic::BattleSpellSession>,
    /// Active Arts submenu for the player-driven battle, opened when the player
    /// picks **Arts** from the command menu. `Some` while the player browses
    /// saved chains / picks a target (the action SM and [`crate::battle_state::BattleState::command`]
    /// are parked meanwhile); `None` otherwise. The World owns it because each
    /// row's power profile is resolved from [`legaia_engine_menus::party_state::PartyState::saved_chains`] +
    /// `crate::world::DiscTables::art_records` by `World::build_battle_arts_rows`. Hosts read it
    /// to draw the arts overlay.
    pub arts_menu: Option<legaia_engine_battle::battle_arts::BattleArtsSession>,
    /// Active retail-model **Arts command input** - the per-press
    /// directional entry the Arts command opens
    /// ([`legaia_engine_battle::arts_command_input::ArtsCommandInputSession`], the port of
    /// the `FUN_801D0748` state-`0x50` gauge-input arm). `Some` while a
    /// party member is entering commands / reviewing / picking the Begin
    /// target; the action SM and [`crate::battle_state::BattleState::command`] are parked
    /// meanwhile. The saved-chain list ([`crate::battle_state::BattleState::arts_menu`]) is the
    /// legacy path, kept reachable via `WorldToggles::arts_saved_list`.
    pub arts_input: Option<legaia_engine_battle::arts_command_input::ArtsCommandInputSession>,
    /// The entry an abort closed, kept while its step's records leave: the
    /// entry's cancel back to the ring or the attack-mode prompt (steps
    /// `0xA` / `0x2F`) re-raises the four chips and the AP bar in mode `1`
    /// (`1B/1 .. 1E/1`, `0F/1`), so they slide off the right and bottom
    /// edges over [`Self::surface_hold_glide`] while the next surface comes
    /// in. Dropped once that glide lands.
    pub arts_input_closing:
        Option<legaia_engine_battle::arts_command_input::ArtsCommandInputSession>,
    /// The item window a cancel closed, kept while its step's records leave:
    /// the cancel back to the ring (step `6`) re-raises the list and the
    /// description (records `0x16` / `0x17`) in mode `1`, so they slide off
    /// the right and left edges over [`Self::surface_hold_glide`] while the
    /// ring comes in. The session stands as it was before the cancel. Dropped
    /// once that glide lands.
    pub item_menu_closing: Option<legaia_engine_menus::inventory_use::InventoryUseSession>,
    /// The magic window a cancel closed (step `8`: records `0x18` / `0x19`
    /// and the `Lv` / `MP` tabs `0x64` / `0x1F` in mode `1`), as
    /// [`Self::item_menu_closing`].
    pub spell_menu_closing: Option<legaia_engine_battle::battle_magic::BattleSpellSession>,
    /// The Triangle arts list's window after its entry ended, sliding out
    /// ([`legaia_engine_battle::arts_command_input::ArtsListWindow`]).
    pub arts_list_window: Option<legaia_engine_battle::arts_command_input::ArtsListWindow>,
    /// Per-party-slot **swing costs** for the Arts command gauge: the four
    /// `+0x74` AP prices (Left / Right / Down / Up = runtime action slots
    /// `0xC..=0xF`) the input session charges per directional press, for
    /// that slot's *equipped* set. Seeded from the player battle files at
    /// scene entry (`SceneHost::refresh_battle_swing_costs`, via
    /// `legaia_actor_formats::battle_char_assembly::swing_command_costs` - the
    /// same reader the Muscle Dome prices its commands with); stays at the
    /// favored-class base `0x1E` without a disc. REF: FUN_800557B8
    pub swing_costs: [[u16; 4]; 3],
    /// The battle **command-flow** cursor - retail `ctx[+0x06]`, the byte the
    /// menu-half SM `FUN_801D0748` runs on and the key the sparring-tutorial
    /// hook table indexes. Recomposed each frame from the live command session
    /// plus submenus by [`legaia_engine_battle_menus::battle_flow::flow_state_for`]; the turn-start
    /// prompt is raised directly by `World::open_battle_command`.
    pub flow: legaia_engine_battle_menus::battle_flow::BattleFlowState,
    /// The live loop's round state - which of retail's two round bands the
    /// battle is in (the command band collects every party member's command
    /// before the execution band dispatches anyone by initiative), the
    /// commands committed so far, and the member cursor `ctx[+0x13]`. See
    /// [`crate::round_flow::RoundPhase`].
    pub round_flow: crate::round_flow::RoundFlow,
    /// A debug seed that puts a Seru cast **in flight** the moment the
    /// battle's first command prompt opens - the retail comparison corpus's
    /// way into a capture taken mid-cast ([`InflightCastSeed`]). `None` on
    /// every ordinary fight; consumed (taken) by the live loop.
    pub inflight_seed: Option<InflightCastSeed>,
    /// A debug seed that plays one Tactical Art the moment the battle's first
    /// command prompt opens ([`InflightArtSeed`]). `None` on every ordinary
    /// fight; consumed (taken) by the live loop.
    pub inflight_art_seed: Option<InflightArtSeed>,
    /// A debug seed that stands in for the next battle's formation roll
    /// (`ctx+0x290`, `World::roll_battle_formation`): the roll still draws
    /// its random numbers, and its result is replaced by this one. The art
    /// and magic pages' showcase fights pin
    /// [`FormationAdvantage::None`](legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None)
    /// so a seeded action always opens its fight from the party's first
    /// prompt, with nobody turned away. `None` on every ordinary fight;
    /// consumed (taken) by the roll.
    pub formation_seed: Option<legaia_engine_battle_vm::battle_formulas::FormationAdvantage>,
    /// Set by a dispatched [`InflightArtSeed`]: the builder reads the Ra-Seru
    /// marker as up for this fight, so a Miracle or Super string plays without
    /// its story gear. Cleared at battle teardown.
    pub art_seed_ra_seru: bool,
    /// A debug seed that makes monster seat `.0` cast spell `.1` the next
    /// time its turn comes up, in place of the AI's pick - the retail
    /// comparison corpus's way into a capture taken mid monster cast (the
    /// capture holds the caster seat `ctx[+0x13]` and its queued spell id
    /// `+0x1DF`). The capture's MP is already charged, so the cast's price
    /// is credited back as it is taken. `None` on every ordinary fight;
    /// consumed (taken) by the monster pick.
    pub forced_monster_cast: Option<(u8, u8)>,
    /// A debug seed's caster has not paid yet: the cast-sequence oracle
    /// injects the cast at the command state `0x0A`, ahead of the `0x28`
    /// debit, so the price is not credited back
    /// ([`Self::inflight_seed`], [`Self::forced_monster_cast`]) and the
    /// band's own debit lands on the state's MP, wrap and all. `false` on
    /// every ordinary fight and on a still's mid-cast replay.
    pub seed_mp_unpaid: bool,
    /// A film's inject has stood the combatants on the cast's ground and the
    /// action seed has not run yet (HARNESS). Retail's bodies reach that
    /// ground on the action seed's own pass (its recentre `FUN_801EFE44`), so
    /// no separation pass measures them there before the cast; the replay's
    /// inject lands a prompt's worth of passes earlier, and the pass is held
    /// through the seed's (`World::tick_battle_separation`'s caller). `false`
    /// in play.
    pub inject_separation_held: bool,
    /// The category `+0x1DE` an [`Self::inflight_seed`] stands on its caster:
    /// `1` reads the seed's id as an item, `4` takes the Spirit turn, `5` runs
    /// (with [`Self::forced_monster_cast`], the monster leaves), anything else
    /// casts it. A debug seam (`LEGAIA_DIAG_INFLIGHT_CATEGORY`).
    pub inflight_category: u8,
    /// The party's live AGL `+0x154` as the film's state holds it, seated with
    /// the seed (`0` keeps the replay's). A Spirit turn the round before
    /// leaves a member over its base, and the AP bar opens on this word.
    pub inflight_agl: [u16; 3],
    /// The camera variant the recording's action seed rolled, when the film
    /// shows it (`BattleActionCtx::camera_variant_pin`).
    pub inflight_variant: Option<u8>,
    /// Bit 0 of the creature seat's `+0x1DC` as the last cast left it: a
    /// stage bump made on seat 7 after its node was taken off, which no tick
    /// consumed. The seat installer `FUN_801F19EC` leaves the byte alone, so
    /// the next creature's first node tick takes the bit at once
    /// (`0x800478F4`) and commits the idle the installer left staged: the
    /// creature opens at rate `4`, not the installer's `2`. PROT 0964's
    /// strikes raise it in their `0xFF` arm (`0x801F888C..0x801F8898`), so
    /// every Rogue strike of a battle but the first opens so.
    pub creature_seat_restage: bool,
    /// The summon seat a mid-cast capture holds: pool slot 7's `+0x34` /
    /// `+0x38` and facing `+0x46`. PROT 0904 seats its creature once, on arm
    /// 4, from the victim's and the caster's ground at that pass, and a
    /// capture past the sweep holds both moved on, so a replay seeded on the
    /// captured ground seats it elsewhere. The arm-4 seat takes this instead
    /// when it is set. A harness seat (`LEGAIA_SEAT_SUMMON_SEAT`).
    pub summon_seat_seed: Option<(i16, i16, u16)>,
    /// The same seed's target: the party seat the capture's caster had
    /// aimed its cast at (`+0x1DD`), or the caster itself. A single-target
    /// cast replayed off [`Self::forced_monster_cast`] lands on it when it is
    /// standing,
    /// instead of on a fresh roll. `None` on every ordinary fight.
    pub forced_monster_target: Option<u8>,
    /// The same seed's target when it names a whole side (`8` the party, `9`
    /// the enemy row), as `(caster, code)`: the replayed cast keeps the group
    /// code on its `+0x1DD` whatever the record's shape says, as the capture's
    /// did, so the seed's depth (`FUN_801F0348` frames a code `>= 8` at the
    /// bare `0x0C00`) and the cast begin's facing store (the group's centroid)
    /// read the capture's byte. Consumed by the cast it arms. `None` on every
    /// ordinary fight.
    pub forced_monster_group: Option<(u8, u8)>,
    /// Capture alignment: the parked palette column a retail state's effect
    /// row `(224, 476)` holds, copied there once the battle's VRAM has loaded
    /// (`World::apply_battle_vram_moves`). `None` on every ordinary fight.
    pub cue_clut_seed: Option<u8>,
    /// Capture alignment: the HSV cyclers a retail state holds mid-cycle
    /// ([`StageCyclerSeed`]). A replayed fight seats its stage's cyclers
    /// fresh, at the cycle's start; each seed overwrites the matching part's
    /// adds, rates and gate on its first armed pass and is consumed.
    /// Empty on every ordinary fight.
    pub stage_cycler_seeds: Vec<StageCyclerSeed>,
    /// Capture alignment (`LEGAIA_SEAT_CYCLER_STEP`): the vsyncs a retail
    /// pass took between the state and the cast begin, the recording's own
    /// step. A seed's lead then runs at the seat, on passes of this many, in
    /// place of the replay's. `None` on every ordinary fight.
    pub stage_cycler_lead_step: Option<u8>,
    /// The seated cyclers still running toward their cast-begin state
    /// ([`StageCyclerTrack`]). Empty on every ordinary fight.
    pub stage_cycler_tracks: Vec<StageCyclerTrack>,
    /// A cast-begin seed due back after this pass's part tick: the rect it
    /// matches and the state ([`StageCyclerTrack::kept`]). Empty on every
    /// ordinary fight.
    pub stage_cycler_restores: Vec<([u16; 4], Box<legaia_engine_vm::move_vm::ActorState>)>,
    /// Capture alignment: the roll a state past Element Change's arm 0
    /// accepted (`0x801C8FE4`), which the replay's arm 0 takes in place of its
    /// own. `None` on every ordinary fight.
    pub element_roll_seed: Option<u8>,
    /// With [`Self::forced_monster_cast`]: dispatch that cast the moment the
    /// battle's first command prompt opens, in place of the party's
    /// commands, as [`Self::inflight_seed`] does for a party caster - the
    /// cast-sequence oracle's way to record a monster cast from a prompt
    /// with no pad drive. `false` on every ordinary fight.
    pub forced_monster_cast_at_prompt: bool,
    /// With [`Self::forced_monster_cast_at_prompt`]: each battle slot's live
    /// pair when the forced turn is dispatched (`None` keeps the seat), the
    /// ground a capture's earlier actions left - as
    /// [`InflightCastSeed::ground`] does for a party caster.
    pub forced_monster_ground: [Option<[i16; 2]>; INFLIGHT_GROUND_SLOTS],
    /// Each battle slot's facing `+0x46` beside a debug seed's ground
    /// ([`Self::forced_monster_ground`], [`InflightCastSeed::ground`]), where
    /// the capture recorded one: an earlier actor of retail's round leaves
    /// its seat turned, and a target's body pair - what the range law reads
    /// - is the pose centroid turned by that facing. `None` keeps the seat's.
    pub forced_ground_facing: [Option<u16>; INFLIGHT_GROUND_SLOTS],
    /// Party seats a debug seed stands in the Spirit stance when the forced
    /// monster turn is dispatched from the prompt
    /// ([`Self::forced_monster_cast_at_prompt`]).
    pub forced_guard: [bool; 3],
    /// A cast module's hits land without opening the combo cluster: the
    /// readout flag `DAT_8007B64C` its wrapper hits clear and a later arm
    /// raises (PROT 0959's barrage, `BattleHud::hold_combo`).
    pub combo_cluster_held: bool,
    /// A debug seed that makes the next party killing blow's steal roll
    /// land - the retail comparison corpus's way into a capture that shows
    /// the death-spoils caption: the capture holds the outcome of a
    /// `rand() % 100` the replay's stream does not share. The roll still
    /// draws, so the stream advances as retail's did. `false` on every
    /// ordinary fight; consumed (taken) by the roll.
    pub forced_steal: bool,
    /// The same seed for a capture whose kill absorbed a Seru (`ctx[+0x269]`
    /// staged): the next party killing blow's absorb roll lands. Drawn and
    /// consumed like [`Self::forced_steal`].
    pub forced_absorb: bool,
    /// A debug seed for a capture past the battle-end signal: the engine
    /// seat retail's victory arm left in the acting slot `ctx[+0x13]`, which
    /// the results sequencer poses and frames (`FUN_8004E568`, `lbu
    /// s8,0x13(a0)` at `0x8004E5A4`). A replay that seats the capture's
    /// already-beaten monster lets whichever member acts first close the
    /// fight, so the pose stands on the capture's seat instead. `None` on
    /// every ordinary fight.
    pub forced_victory_seat: Option<u8>,
    /// The same kind of seed for the pose the capture's results sequencer
    /// latched on that seat (`+0x1DB`): it stands over the pose pick
    /// (`0x8004E78C..0x8004EAF0`) after the pick's two `rand()` draws, as
    /// retail's held-button select does (`0x8004EAF4..0x8004EB8C`), so the
    /// stream is the replay's either way. A replay that ends the fight on
    /// another stream draws another pose, and the results framing is the
    /// pose's script. `None` on every ordinary fight.
    pub forced_victory_pose: Option<u8>,
    /// The same kind of seed for a capture on the results frame or past it:
    /// the item the report's drop row names (`0` for a report with none),
    /// which the replay's own drop roll `rand()` draws do not share. The
    /// roll still draws; the outcome is the capture's. `None` on every
    /// ordinary fight; consumed (taken) by the roll.
    pub forced_drop: Option<u8>,
    /// The same kind of seed for a capture inside a melee action: the
    /// pushes its landed hits left on the damage-number ring
    /// (`ctx[+0x83C + i*4]`, struck slot at `ctx[+0x318 + i*2]`), as
    /// `(engine battle slot, amount)` in push order, `0` for an amount the
    /// ring no longer holds. Each party melee hit the replay lands on the
    /// front entry's slot pops it and takes a known amount instead of its
    /// own roll (the rolls still draw). A capture inside a monster's cast
    /// seeds the same ring, and the cast's hit on the front slot pops it
    /// (`World::cast_spell_on_slots`). Empty on every ordinary fight.
    pub forced_melee_hits: std::collections::VecDeque<(u8, u16)>,
    /// The string's total on its victim (`DAT_8007BD14`), `(engine slot,
    /// total)`: the replayed hit that lands the total (`kill_check`) takes
    /// whatever brings the string to it, and an earlier hit of unknown
    /// amount leaves room for it. The total decides more than the bar: the
    /// closing hit commits the knockdown `+0x1F1` when the string passes a
    /// quarter of the survivor's maximum, and a knockdown's get-up ends on a
    /// root step of hundreds of units. `noa_levelup_fight_pre` totals `19`
    /// against Gobu Gobu's `76`, no more than the quarter, and a replay that
    /// rolled `21` knocked him down and stood the fight 300 units off.
    pub forced_melee_total: Option<(u8, u32)>,
    /// `(clip, pushes)`: the newest `pushes` entries of
    /// [`Self::forced_melee_hits`] belong to the acting body's clip `clip`
    /// (`+0x1D9`). A party hit from another clip that reaches them - a
    /// swing the replay landed where retail's defender blocked - leaves
    /// them for that clip and takes an unknown amount, so the capture's
    /// own numeral lands its captured value.
    pub forced_melee_own_clip: Option<(u8, u8)>,
    /// A retail-comparison seed: the engine slot of an attacker held where
    /// it stands for its approach. Retail can park a monster in state
    /// `0x19` with its Move clip dead (`+0x1DC` bit 2 left set by a flinch
    /// turns the clip's natural end into idle, `0x80047B44`); the engine's
    /// approach always walks, its anti-softlock design, so a capture of the
    /// park is replayed with this seat's walk held instead. `None` on every
    /// ordinary fight.
    pub approach_hold: Option<u8>,
    /// A retail-comparison seed: set once the capture drive has seated the
    /// acting seat's target idle loop at the action seed
    /// (`ActionSteer::approach_idle`), so the seat lands once. `false` on
    /// every ordinary fight.
    pub approach_idle_seated: bool,
    /// HARNESS: whether a film's `1`-HP party stands on its maximum ahead of
    /// the driven action (`battle_drive::BattleDrive::steer`): `None` until
    /// one is found, `Some(false)` once it is back on `1`.
    pub fatal_hp_held: Option<bool>,
    /// Party melee hits that reached the damage body this battle - each one
    /// a push of retail's damage-number ring (`ctx[+0x273]`, the push at
    /// `0x801EDDE4`), which a blocked hit skips (`bne s7,zero,0x801EE6D4` at
    /// `0x801ECB60`). A running count the retail-compare drive differences
    /// across an action to tell a replayed string from retail's.
    pub party_melee_pushes: u32,
    /// The commit log's launch glide - retail's `0x35 + i` clones gliding the
    /// log off the left edge when the member leaves the ring for a sub-screen
    /// and back when they return
    /// ([`legaia_engine_battle_vm::battle_commit_log::LogLaunch`]). `None` while the
    /// log rests; cleared by a commit (the next member's row lands fresh).
    pub commit_log_launch: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The action plates' raise glides: the actor-name plaque (record `0x44`)
    /// and the target plaque (record `0x51`), each opened by the action
    /// seed's `FUN_801E6D84` with `FUN_801D8DE8(id, 0)` - spawned at seat A
    /// off screen and stepped onto seat B by `FUN_801D9BBC` over the same
    /// `ctx[+0x1C]` frames as every tracked widget. `None` until the first
    /// raise; a settled glide draws at rest
    /// (`legaia_engine_battle_hud::battle_action_plaque_dy`).
    pub action_plaque_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The target plaque's raise glide - see [`Self::action_plaque_glide`].
    pub target_plaque_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The seat the target plaque opened on: the record holds its name from
    /// there, so a module rewriting `+0x1DD` to a row code mid-cast (PROT
    /// 0909's arm 9) leaves it up.
    pub target_plaque_seat: Option<u8>,
    /// The seat the teardown's closing launch of the target plaque names
    /// (`FUN_801D8DE8(0x51, 1)`, `0x801E6344`): the record glides out on
    /// that name whatever the action state does under it, through the end
    /// gate and the first passes of the round or the battle's end behind it.
    pub target_plaque_close_seat: Option<u8>,
    /// The active-actor bar's raise glide (placement record 7, `(16, 234)`
    /// -> `(16, 192)`), started where retail opens the record with mode `0`:
    /// the action seed for a party target (`0x801E2F24..0x801E2F44`) and
    /// the item pre-arm for a party actor (`0x801E3DA0..0x801E3DC0`)
    /// (`legaia_engine_battle_hud::battle_readout_bar_dy`).
    pub readout_bar_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The Spirit turn's AP bar and AP plate raise glide. The Spirit arm of
    /// the action seed raises placement records `0x0F` (the AP bar,
    /// `(16, 234)` -> `(16, 192)`) and `0x52` (the AP plate, `(328, 172)` ->
    /// `(208, 172)`) with mode `0` on the same pass (`jal 0x801D8DE8` at
    /// `0x801E2FD4` / `0x801E2FE0`), so both walk one sixteen-vsync step
    /// together ([`BattleState::spirit_gauge_glide_offsets`]).
    pub spirit_gauge_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The roster panels' raise glide inside an action. Three openers call
    /// `FUN_801D8DE8(6, 0)`, `(0x4E, 0)`, `(0x4F, 0)` and store
    /// `ctx[+0x18] = 6` for the Done hold's close: the seed's plate routine
    /// `FUN_801E6D84` for a monster's party-wide action
    /// (`0x801E7058..0x801E7080`), the item band's `0x3E` arm for a
    /// party-wide target (`0x801E4054..0x801E407C`), and PROT 0911 (Orb)
    /// arm 9's pass (`0x801F7E64..0x801F7ED4`). Mode `0`: the panels rise
    /// from seat A to seat B (`y = 236 -> 170`) over the same sixteen
    /// vsyncs as every tracked widget. Cleared by the next action's seed
    /// (`legaia_engine_battle_hud::battle_panels_visible`).
    pub action_panels_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The round prompt's open glide. The menu SM's round-start arm runs
    /// sub-draw step 0 (`FUN_801D388C(0)` at `0x801D0EE4`), whose five pairs
    /// are all mode `0`: `Begin` (record 0), `Run` (record 3) and the three
    /// roster panels (records 6 / `0x4E` / `0x4F`) spawn at seat A and
    /// `FUN_801D9BBC` walks each to seat B over the same `0x10` vsyncs - the
    /// chips unfold from the cluster centre, the panels rise from under the
    /// screen. `None` before a round's first prompt
    /// (`legaia_engine_battle_hud::battle_round_prompt_panels_dy`,
    /// `legaia_engine_battle_hud::battle_chip_offsets`).
    pub round_prompt_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The ring's open glide. The round prompt's confirm arm runs sub-draw
    /// step 1 (`FUN_801D388C(1)` at `0x801D109C`), whose twelve pairs are
    /// `09/0 0A/0 08/0 0B/0 01/0 05/0 06/1 4E/1 4F/1 07/0 1A/0 52/0`: the
    /// four arms slide in from the right, `Begin` (record 1) walks from its
    /// prompt seat to the tab seat, `Run` (record 5) leaves to the right,
    /// the roster panels sink (mode `1`, seat B to seat A), the bar rises,
    /// the plaque drops in behind the tab and the AP plate slides in - all
    /// on the one sixteen-vsync step. `None` before a round's first ring
    /// (the `legaia_engine_battle_hud::battle_ring_*` helpers and the plate offsets).
    pub ring_open_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The glide every other surface's sub-draw step costs. `FUN_801D388C`
    /// runs a step on each `ctx[+0x06]` edge and each glides its records
    /// sixteen vsyncs: this is that glide's clock and the pad hold it
    /// leaves, and [`Self::surface_step`] names the step whose records it
    /// moves. Started by [`BattleState::start_surface_hold`] /
    /// [`BattleState::start_surface_glide`]; the prompt's and the ring's own
    /// glides also carry their hold.
    pub surface_hold_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// The sub-draw step ([`legaia_engine_battle::battle_hud_state::SUBDRAW_TABLE`])
    /// whose records [`Self::surface_hold_glide`] carries, or `None` for a
    /// hold whose step the port does not name. The HUD reads each record's
    /// motion off it (`legaia_engine_battle_hud::surface_record_seat`).
    pub surface_step: Option<u8>,
    /// The item or spell a target step's cancel hands back to its window:
    /// its name plate (record `0x3C`, raised by the target step's case code
    /// on the trail) leaves upward while the arm's tab comes back down
    /// (`3C/0` with `33/1` / `32/1` in steps `0x13`, `0x17`, `0x1E`, `0x1A`,
    /// `0x1C`). Dropped once the step's records land.
    pub target_step_pick: Option<TargetStepPick>,
    /// [`Self::surface_step`] was named by the arm that raised the glide (a
    /// commit), so the flow edge recorded after it - the ring's next tick -
    /// does not rename it. Cleared once the glide lands.
    pub surface_step_pinned: bool,
    /// `ctx[+0x06] = 0xFE` stored and its step's records still gliding: the
    /// `0xFE` arm (the action SM's start) runs on the first dispatched pass.
    pub round_armed: bool,
    /// The confirm chips' exit slide ([`CommitExit`]): the `Begin` /
    /// `Escape` confirm's sub-draw step sends the chips off both edges, the
    /// tab up and the commit log off the left edge on one sixteen-vsync
    /// glide. Raised with [`Self::round_armed`]; the `0xFE` arm's handle
    /// reset clears it. Not a gating record here: the hold it shares is
    /// [`Self::surface_hold_glide`]'s.
    pub commit_exit: Option<CommitExit>,
    /// What the glide stepper returned on this tick's pass - retail's `s0`
    /// at `0x801D0B34`, the value the menu SM leaves in `ctx[+0x6B2]`.
    /// Non-zero while a tracked glide is in flight and on the pass it lands;
    /// the menu SM dispatches no state while it is
    /// (`World::battle_command_glide_gate`).
    pub widget_glide_return: u8,
    /// `ctx[+0x6B2]`: the last non-zero stepper return, which costs a staged
    /// battle (stage id non-zero) one more undispatched pass.
    pub widget_glide_latch: u8,
    /// What the menu SM's pre-dispatch gate decided on the pass this battle
    /// frame opened with (`World::battle_command_glide_gate`): the menu SM
    /// runs once a pass, so the ticks between hold its answer.
    pub menu_gate_held: bool,
    /// A press made since the last battle pass while the sparring fight's
    /// sign-off countdown runs: the hook tests the pass's pad word once a
    /// pass (`FUN_801F6B70`, `0x801F720C`), so a press between passes is its
    /// next pass's.
    pub sparring_countdown_press: bool,
    /// The tutorial-box group the battle-open formation banner rides
    /// (`World::raise_battle_open_banner`): retail sweeps it with the enemy
    /// names on the pass the intro timer expires (`jal 0x800355F0` at
    /// `0x801D0E7C` / `0x801D0EB4`), not on a timer of its own.
    pub open_banner_group: Option<u32>,
    /// A tracked glide was still in flight as the last battle pass ended,
    /// so the stepper's return on the next pass is non-zero
    /// ([`Self::step_pass_glide_gate`]).
    pub pass_glide_live: bool,
    /// The last battle pass's menu dispatch was gated by the stepper's
    /// return: `ctx[+0x6B2]` is set ([`Self::step_pass_glide_gate`]).
    pub pass_glide_gated: bool,
    /// `ctx[+0x884]`: the press parked while the stepper's return was under
    /// `World::GLIDE_PAD_BUFFER_BELOW`, handed to the first dispatched pass
    /// that reads no press of its own.
    pub command_pad_buffer: Option<legaia_engine_battle_menus::battle_input::BattleCommandInput>,
    /// The ring arm the cross-button entry's highlight word `ctx[+0x880]`
    /// last rested on, carried between command sessions. The window opener
    /// resets the word to Left only when the panel count swaps between `2`
    /// and `4` or the flow reads `0x6E` (`FUN_801D388C`,
    /// `0x801D4C38..0x801D4C74`), so a ring reopened from a chipless surface
    /// (a window, a target cursor, the next member after a commit) opens lit
    /// where the last ring left it. `None` once a two-chip prompt has reset
    /// it.
    pub ring_highlight: Option<u8>,
    /// The result windows' raise glide: the results frame spawns the report
    /// (`0x41`) or loss (`0x42`) window and the level-up window
    /// (`0x44 + mask`) at their seat A, off screen, and `FUN_801D9BBC` walks
    /// them to seat B over the same `0x10` frames as the action plates
    /// ([`Self::result_windows_dy`]).
    pub result_windows_glide: Option<legaia_engine_battle_vm::battle_commit_log::LogLaunch>,
    /// A party wipe's boss bark is still owed: the annihilated arm's results
    /// frame clears its latch `gp+0xA3C` (`0x8004F9C8`) and every sequencer
    /// pass after tries the bark while the latch is clear, firing (and
    /// setting the latch) on the first pass the drive word `0x8007BC20`
    /// reads below `2` (`0x8004F9FC..0x8004FA28`) - so a bark waits out a
    /// battle voice clip still reading.
    pub wipe_bark_pending: bool,
    /// The target plaque's content word was cleared: the strike loop's
    /// counterattack swap zeroes record `0x51`'s string and width
    /// (`sw zero,0x7AC(s1)` / `sh zero,0x79E(s1)` at `0x801E36C8` /
    /// `0x801E36CC`, `s1 = 0x80076C10`), so the counterer's strikes carry no
    /// target plaque. The next action seed's raise rewrites it.
    pub target_plate_cleared: bool,
    /// The Done band's teardown has wiped this action's HUD elements. The
    /// `0x51` hold, once its countdown is under `0xC`, resets the whole
    /// handle list (`FUN_801D99BC` at `0x801E6170`) and then re-spawns the
    /// elements that leave on a glide with mode `1`, seat B to seat A: the
    /// target plaque only for a monster target under categories `1..=3`
    /// (`FUN_801D8DE8(0x51, 1)` at `0x801E6344`). So past the teardown the
    /// plaque is either sliding out ([`Self::target_plaque_glide`], a
    /// closing launch) or gone. Cleared by the next action seed's raise.
    pub action_hud_wiped: bool,
    /// The elements the Done band's teardown sends out on a closing glide
    /// ([`ActionHudClose`]), drawn on it into the holds between actions.
    /// `None` until a teardown; cleared by the next action seed's raise.
    pub action_hud_close: Option<ActionHudClose>,
    /// The counterer whose strikes the counterattack swap is running, while
    /// the HUD still holds the elements the **monster's** action seed opened.
    /// The swap runs no seed pass, so retail keeps the readout bar the
    /// monster's seed raised for its party target (the counterer) and the
    /// plate with the monster's name. The combo cluster opens on the
    /// counterer's applied hit as on any other (`0x801EEA68`). Cleared with [`Self::target_plate_cleared`] by the
    /// next action seed's raise.
    pub counter_hud: Option<u8>,
    /// The battle side-band's state ([`legaia_engine_battle::battle_sideband`], retail
    /// `FUN_80056208`): the stage phase cursor `ctx[+0x289]` (the sparring
    /// intro's `0` waiting / `1` caption up / `2` prompt machine live, and
    /// the arrival / form-transition modules' own phases), the caption timer,
    /// the hold flag. Ticked by `World::tick_battle_sideband`; reset at
    /// battle entry.
    pub sideband: legaia_engine_battle::battle_sideband::BattleSidebandState,
    /// The battle stage id `_DAT_8007B64A` - `0` for every fight but three:
    /// `1` the sparring tutorial (PROT 0967), `2` the Cort formation while its
    /// arrival runs (PROT 0968), `3` once its first form has fallen (PROT
    /// 0969). Written by the four retail writers' ports and read by
    /// `World::battle_stage_id`.
    pub stage_id: u8,
    /// PROT 0968's own data words while it runs.
    pub arrival: legaia_engine_battle::battle_stage_module::ArrivalState,
    /// The backdrop actors' object table has had slot 1 copied over slot 0 -
    /// the arrival's hand-back rebind
    /// ([`legaia_engine_battle::battle_stage_module::StageEffect::RebindBackdrop`]). Both
    /// hosts build the stage shell from
    /// `legaia_engine_scene_host::scene_host::SceneHost::battle_stage_object_indices`, which reads
    /// it; reset at battle entry.
    pub backdrop_rebound: bool,
    /// The fight's first round start is waiting on the battle open
    /// ([`BattleState::battle_open_held`]): the flow has not reached `0x14`,
    /// so no prompt is up (and the sparring fight's side-band has not armed
    /// its caption). Reset at battle entry.
    pub round_open_pending: bool,
    /// The Y angle of the backdrop draw's slot 1, retail `0x800891D2` (the
    /// second row of the per-slot angle table at `0x800891C8`), in 4096ths
    /// of a turn. `World::tick_battle_backdrop_spin` winds
    /// it; nothing resets it, in retail or here, so it carries from one
    /// fight to the next.
    pub backdrop_slot_1_yaw: u16,
    /// The battle frame [`Self::backdrop_slot_1_yaw`] last advanced on.
    pub backdrop_spin_frame: Option<u64>,
    /// The battle frame the near-camera ghost pass last ran on
    /// (`World::tick_battle_camera_ghost`): once a pass, as the controller
    /// node runs it.
    pub ghost_pass_frame: Option<u64>,
    /// A stage module took the camera over on this pass. It asks for its
    /// framing through `FUN_801D829C` and the walker lands it behind the
    /// ghost pass, which still reads the phase-scripted camera's pose.
    pub stage_camera_cut: bool,
    /// A successful escape is staged, which raises the survived bit
    /// `0x8007BD60 & 0x80`: every seat past the party is off the stage
    /// (`FUN_80047430`, `0x80047484..0x800474C0`).
    pub stage_fled: bool,
    /// The monster seats the flee halted (`World::clear_fled_stage`), a bit a
    /// slot, whose colour word was lit: the halt sets `+0x10` bit `3` on the
    /// node and leaves the seat's `+0x04`, so the separation pass still reads
    /// the body and the runners are pushed round it.
    pub flee_halted: u8,
    /// The battle frame the separation pass last ran on
    /// (`World::tick_battle_separation`): retail runs it once a battle
    /// frame, so a per-vsync replay runs it on the frame's first tick.
    pub separation_frame: Option<u64>,
    /// Per retail seat `0..7`: the colour word `+0x04` still read `0` when the
    /// last pass's tint tween ran (`FUN_80050120`, after the separation pass
    /// in `FUN_80046A20`). A hide's release (`+0x21C` cleared by an action
    /// state) leaves the word at `0` through that pass's separation, which
    /// gates on the word, and the tween raises it only after: the body joins
    /// the separation a pass after its release (`World::latch_battle_tint_words`).
    pub separation_tint_zero: [bool; 7],
    /// The live-pair nudges the separation pass of frame
    /// [`Self::separation_frame`] made, by engine slot. The pass's camera arm
    /// read the pairs ahead of them (`World::battle_pre_separation_live`).
    pub separation_nudges: Vec<(usize, i16, i16)>,
    /// The strike loop's drift steps of frame [`Self::drift_frame`], by
    /// engine slot: the pass's camera arm read the pairs ahead of them too
    /// (`BattleActionHost::note_swing_drift`).
    pub drift_nudges: Vec<(usize, i16, i16)>,
    /// The battle frame [`Self::drift_nudges`] were made in.
    pub drift_frame: Option<u64>,
    /// Battle VRAM `MoveImage`s a stage module issued this frame, in order.
    /// Applied to the host's battle VRAM by
    /// `World::apply_battle_vram_moves`; cleared at battle
    /// entry.
    pub vram_moves: Vec<legaia_engine_field::script_vram_move::ScriptVramMove>,
    /// Battle VRAM strip rotations the live effect parts' mode-4 render tail
    /// fired this frame - the cyclic texel scroll `FUN_80021DF4` runs on a
    /// part with `+0x5A == 4` (PROT 0903's fire tunnel animates its flame
    /// band this way). Applied with [`Self::vram_moves`] by
    /// `World::apply_battle_vram_moves`; cleared at battle
    /// entry.
    pub vram_scrolls: Vec<legaia_engine_field::vram_scroll::VramScrollFx>,
    /// The weapon-trail sweep's capture scratch (`0x801C8DA0`, three control
    /// points by sixteen steps): `FUN_80048310` writes the steps it captures
    /// and clears none, and its second lead band reads step `2` whether or
    /// not this sweep reached it, so a two-step sweep draws onto the step an
    /// earlier sweep left (`World::record_weapon_trail_scratch`).
    pub trail_scratch: [[[i16; 3]; 3]; 16],
    /// The GPU draw mode each quad of this frame's weapon-trail bands blends
    /// under, in emission order: the rule the textured packet drawn before
    /// it in the ordering table left, since the bands bring none of their
    /// own (`engine-scene-host::draw_mode_walk`). Empty when the census did
    /// not run.
    pub trail_draw_modes: Vec<u8>,
    /// The same rule for each untextured primitive of the bodies whose colour
    /// word blends this frame. Empty when none does or the census did not
    /// run, and then a body's untextured half takes its own textured
    /// packets' rule.
    pub body_draw_modes: Vec<BodyDrawModes>,
    /// The CLUT-cell recolours the live effect parts' mode-3 render tail
    /// wrote this frame - `FUN_80019D50` on a `0x4000` part that captured a
    /// VRAM rect with op `0x2C` (Mule's backdrop CLUT `0x7A00` hue cycle).
    /// Applied with [`Self::vram_moves`] by
    /// `World::apply_battle_vram_moves`; cleared at battle
    /// entry.
    pub cell_fx: Vec<legaia_engine_field::clut_cell_fx::ClutCellFx>,
    /// Each live mode-3 rect's texels as op `0x2C` captured them - the
    /// buffer every frame's recolour reads from. Dropped once no live part
    /// recolours the rect.
    pub cell_captures: std::collections::BTreeMap<(u16, u16, u16, u16), Vec<u16>>,
    /// The captures a live part's move-VM op `0x30` handed back this frame,
    /// each with its rect: `FUN_800583C8(actor + 0xA0, buf)` (`jal` at
    /// `0x80023B04` in `FUN_80023070`) `LoadImage`s the op-`0x2C` capture
    /// onto its rect, undoing the recolour. `None` when the op ran before the
    /// rect's first upload took its capture: the applier reads the capture
    /// that upload takes. Applied after [`Self::cell_fx`] by
    /// `World::apply_battle_vram_moves`, as retail's packet follows the
    /// mode-3 arm's in the same frame; cleared at battle entry.
    pub cell_restores: Vec<CellRestore>,
    /// How the engine's one-vsync ticks group into battle frames - the unit
    /// the root-motion carry truncates over and the camera steps on
    /// (`World::set_battle_frame_step`).
    pub frame_clock: crate::frame_clock::BattleFrameClock,
    /// A one-frame stretch of the battle frame clock a replay installed
    /// (`World::stretch_battle_frame`): the stretched
    /// frame's id and the step the frame after its pass returns to.
    pub frame_stretch: Option<(u64, u8)>,
    /// Whether the clock's step is a cast arm's measured one
    /// (`World::apply_cast_arm_frame_step`), to go back to the default when
    /// the band ends.
    pub cast_arm_step_on: bool,
    /// Whether the last staged pass ran a summon band on its own frames' cost
    /// (`World::summon_band_priced`): what the module's line reads as it cues,
    /// while the stager that names the module is lent to its own tick.
    pub summon_own_cost: bool,
    /// The frame driver's cost history (`FrameCostRing`), one push a pass.
    pub frame_cost_ring: crate::frame_clock::FrameCostRing,
    /// The ring as it stood before the last pass's push, while that pass
    /// was priced by an arm table: a summon pass whose arm a part's stager
    /// call steps after the push is priced again on the arm it leaves on
    /// (`World::reprice_pass_on_rendezvous`).
    pub frame_cost_ring_before: Option<crate::frame_clock::FrameCostRing>,
    /// The ring as it stood before the last pass's push, whatever priced it,
    /// with the action state and arm step that push ran under: what a film's
    /// opening pass is priced again from once the census it waited on has
    /// counted it (`World::reprice_opening_pass_on_census`). A harness seat's
    /// read.
    pub last_push: Option<(
        crate::frame_clock::FrameCostRing,
        crate::frame_clock::FrameCostRing,
        Option<u8>,
    )>,
    /// Lane G harness seat: the lead-in's census came back on this tick
    /// (`LEGAIA_LEADIN_TABLE_COST`), and the pass the film opened on, which
    /// its table priced, waits to be priced again on the census
    /// (`World::reprice_opening_pass_on_census`).
    pub reprice_opening_pass: bool,
    /// Lane G harness seat: the capture state's own frame-cost ring
    /// (`LEGAIA_FILM_COST_RING`, entries and cursor), which a film no gate
    /// seeds stands its lead-in's table entries on before the opening pass is
    /// priced again.
    pub film_cost_ring: Option<([u16; 16], u8)>,
    /// The step the ring read on the last pass.
    pub frame_cost_step: u8,
    /// The GPU's wait over the table the host drew last, in hblanks (draw
    /// plus DMA, `legaia_engine_system::gpu_draw_cost`), which the host
    /// notes after each battle frame it draws (`World::note_drawn_table_cost`)
    /// while `WorldToggles::battle_gpu_cost_step` is up. `None` before the
    /// first such frame.
    pub drawn_table_cost: Option<u16>,
    /// [`Self::drawn_table_cost`] as the last priced pass found it: the table
    /// a pass waits on. The census prices a pass on the frame drawn last, so
    /// the table the GPU was drawing while that frame was built is the one
    /// before it.
    pub waited_table_cost: Option<u16>,
    /// Words of the table the last priced pass's census counted: the one the
    /// next pass's window opens on (`grounded_cost::table_words`).
    pub waited_table_words: u32,
    /// The last priced pass's CPU share of its cost, the GPU's wait out.
    pub frame_cpu_cost: u16,
    /// The polygons the table the host drew last links
    /// (`World::note_drawn_polys`), which a pass prices its work from while
    /// `WorldToggles::battle_poly_frame_cost` is up. `None` before the first
    /// priced frame, and on a host that does not price its frames.
    pub drawn_polys: Option<u32>,
    /// The polygons the frame the world last stood on links, counted from
    /// world state by the scene host's census (`World::note_linked_polys`,
    /// `legaia_engine_scene_host::battle_link_census`): the count a pass
    /// prices its work from while `WorldToggles::battle_poly_frame_cost` is
    /// up, the same on every host. `None` before the first census.
    pub linked_polys: Option<u32>,
    /// The same census by class (`World::note_link_classes`), which the
    /// class-priced line reads on the leaves' rules
    /// (`frame_clock::class_frame_work`). `None` before the first census.
    pub link_classes: Option<crate::frame_clock::LinkClasses>,
    /// The primitives the census's floor-clipped bodies walk through the
    /// full-TMD renderer (`World::note_floor_clip_walk`), priced over
    /// [`Self::linked_polys`] at
    /// `frame_clock::FLOOR_CLIP_WALK_MILLI`.
    pub floor_clip_walk: u32,
    /// The hblanks the art commits of the pass in flight spent decoding their
    /// `"ME"` keyframe streams (`frame_clock::me_decode_work`), taken by the
    /// pass's push.
    pub me_decode_work: u16,
    /// The hblanks the results sequencer's own work adds to the pass in
    /// flight on its two heavy passes (`frame_clock::VICTORY_BANK_PASS_WORK`,
    /// `frame_clock::VICTORY_RESULTS_PASS_WORK`), taken by the pass's push.
    pub sequencer_work: u16,
    /// An art commit's own work beside its decode, in hblanks
    /// (`frame_clock::ART_COMMIT_OWN_HBLANKS`), taken by the pass's push.
    pub art_commit_work: u16,
    /// The range polls the acting member's commits of the pass in flight took
    /// walking onto the edge of their reach (`FUN_8004AD80`'s loop), taken by
    /// the pass's push (`console_cost::REACH_SNAP_POLL_CYCLES`).
    pub reach_snap_polls: u32,
    /// The move-VM parts' work and the commits' polls, running totals of the
    /// fight ([`legaia_engine_effects::part_cost`]), and where the last priced
    /// pass left them.
    pub part_work: legaia_engine_effects::part_cost::PartWork,
    /// See [`Self::part_work`].
    pub part_work_priced: legaia_engine_effects::part_cost::PartWork,
    /// The actors whose node colour (`+0x74`) is zero as the last priced pass
    /// left it, a bit an actor slot. Only a draw tick the dispatcher calls
    /// writes the word (`FUN_8004A908` from `FUN_800480D8`), so a body hidden
    /// while the camera drops it keeps the colour it was last drawn with.
    pub dark_nodes: u16,
    /// Halted parts whose nodes the walk still holds: those that halted on
    /// the last priced pass, and on the one before it.
    pub parts_dying: [u32; 2],
    /// The damage numerals the battle frame drew, as the host's presentation
    /// step left them.
    pub numerals_drawn: u32,
    /// The action state the pass being priced opened on, `None` on a fight's
    /// first.
    pub pass_opened_on: Option<u8>,
    /// The move-VM parts first met by the pass being priced
    /// (`World::count_part_births`).
    pub part_births: u16,
    /// The steps the arts queue builder took over the acting member's string
    /// (`FUN_801EED1C`), until the pass that seeds the action (`0x0C`) pays
    /// for them.
    pub queue_build: Option<legaia_art::BuilderWalk>,
    /// The same decodes in PCSX-Redux cycles
    /// (`derived_cost::me_decode_cycles`), for the derived pricing.
    pub me_decode_cycles: u64,
    /// PCSX-Redux cycles of the frame's routines that link no counted
    /// primitive: the CLUT-cell recolours of the live parts
    /// (`clut_cell_fx::hsv_cell_cycles`) and Slippery's rain
    /// (`cast_rain::RainFrame::cycles`). Taken by the pass that prices them.
    pub uncounted_cycles: u64,
    /// [`Self::uncounted_cycles`] on a console's clock
    /// (`console_cost::CLUT_CELL_MILLI`, `RAIN_MILLI`).
    pub uncounted_console_cycles: u64,
    /// The DMA interrupts those routines' own VRAM transfers raise.
    pub uncounted_transfers: u32,
    /// Cycles the battle seek-ahead selector's seek commands block the pass
    /// that issues them for (`grounded_cost::SELECTOR_SEEK_CYCLES`), until
    /// the push takes them.
    pub selector_seek_cycles: u64,
    /// Cycles the commands of a clip cued this pass block it for
    /// (`grounded_cost::CLIP_SEEK_ISSUE_CYCLES`), until the push takes them.
    pub clip_issue_cycles: u64,
    /// The live audio level, halved, as the frame-begin pass last applied it
    /// (`grounded_cost::LEVEL_CHANGE_CYCLES`).
    pub audio_level_applied: Option<i32>,
    /// The voices the score owned where the pass in progress opened on a
    /// changed level.
    pub level_change_voices: Option<u8>,
    /// What the blank the pass in progress opened on spent writing the voices
    /// the pass before marked, cycles
    /// (`grounded_cost::LEVEL_CHANGE_BLANK_CYCLES`).
    pub pass_open_level_cycles: u32,
    /// The pass whose own selector sends the seek has paid for it ahead of
    /// the port's arm (`World::charge_selector_seek_ahead`), which then
    /// charges no other.
    pub selector_seek_charged: bool,
    /// A film's lead-in leaves the selector's seek to state `0x0A` where a
    /// capture drive lands the command band's read
    /// (`LEGAIA_LEADIN_SEEK`, a harness seat; `false` in play).
    pub leadin_seek_unparked: bool,
    /// The drive has read (a battle clip, a side-band slot) since the
    /// selector last sent a seek: its next seek's commands take the longer
    /// of their two times.
    pub selector_seek_after_read: bool,
    /// The census's count of the frame by the derived pricing's units
    /// (`World::note_derived_units`), read while
    /// `WorldToggles::battle_derived_frame_cost` is up. `None` before the first.
    pub derived_units: Option<crate::derived_cost::DerivedUnits>,
    /// The HUD's retained surfaces on the frame the census counted
    /// (`World::note_hud_surfaces`), which the leaves price through the
    /// template tick's packets (`frame_clock::hud_template_work`). `None`
    /// before the first census.
    pub hud_surfaces: Option<crate::frame_clock::HudSurfaces>,
    /// What the last ring push's census priced the frame at under both
    /// pricings, whichever one the push took, for the cast recorder:
    /// `(pushes, leaf work, derived work, derived terms)`. A diagnostic.
    pub price_diag: Option<(u32, u16, u16, crate::derived_cost::DerivedTerms)>,
    /// The opt-in leaf terms of the same census, whether or not their
    /// toggles are up, for the cast recorder: the HUD's packets
    /// (`frame_clock::hud_template_packets`, `-1` on a command surface's
    /// frame or before the first census) and the effect nodes' ring builds
    /// in hblanks (`frame_clock::leaf_build_work`), and the weapon trails'
    /// sweeps over their fitted unit (`frame_clock::leaf_trail_sweep_work`).
    /// A diagnostic.
    pub leaf_terms_diag: (i16, u16, i16),
    /// The live move-VM parts on the last census-priced pass: what the next
    /// one ticks, and what its own count over it reads as spawned
    /// (`crate::grounded_cost::GroundedWorld::ticked`, `spawned`). `None`
    /// ahead of a fight's first priced pass.
    pub parts_priced: Option<u16>,
    /// The same census on the console clock, term by term
    /// ([`crate::console_cost::work_terms`]), whatever clock the push took.
    pub console_diag: Option<[u64; 14]>,
    /// The grounded pricing of the pass [`Self::price_diag`] holds, with its
    /// terms (`crate::grounded_cost::GroundedTerms`), whichever pricing the
    /// push took: a recorder holds each term against retail's own parts.
    pub grounded_diag: Option<(
        u16,
        crate::grounded_cost::GroundedTerms,
        crate::grounded_cost::GroundedWorld,
    )>,
    /// A pass a retail step track runs whose cost is still priced, for
    /// [`Self::price_diag`] alone: the push is undone behind it, so the
    /// track's steps stand. A harness seat's diagnostic.
    pub shadow_price_due: bool,
    /// What that undone push stored.
    pub shadow_cost: u16,
    /// The last ring push's raw cost (before the history's `0x2BC` clamp) and
    /// what priced it, for the cast recorder: bit `0` a clip's polls loaded it,
    /// `1` the census was set aside for the state's table, `2` an arm table's
    /// step, `3` a command surface's work, `4` an `"ME"` decode, `5` a held
    /// seek, `6` no census priced it. A diagnostic.
    pub push_diag: (u16, u8),
    /// The action state the last ring push was made in and the passes made
    /// in it before that one (`measured_frame_cost_at`).
    pub frame_cost_state: Option<(u8, u8)>,
    /// The battle end's latest data read, whose sectors the passes under it
    /// are priced with (`frame_clock::EndRead`).
    pub end_read: Option<crate::frame_clock::EndRead>,
    /// The pass being priced starts one of the battle end's data reads
    /// ([`Self::end_read`], or the Done band's side-band read on its first
    /// pass): the grounded table charges its commands.
    pub end_read_issue: bool,
    /// The work the last ring push priced the frame at, before a clip's polls
    /// or an arm table's step (the state's measured base plus its draw load):
    /// what the cast recorder logs beside the ring's entry.
    pub frame_work: u16,
    /// The action state and module phase of the last cast-arm pass
    /// (`World::apply_cast_arm_frame_step`) and the passes made under them
    /// before it: the arm's pass, which a capture arm whose line stops
    /// loading inside it reads (`cast_module_frame_step::CAPTURE_ARM_READ_TAILS`).
    pub cast_arm_pass: Option<(u8, u8, u16)>,
    /// The step the last pass left for the next one, installed when that
    /// pass opens its frame (`World::battle_sm_pass_due`): retail waits a
    /// pass's frame out on the step the pass ran at and only then copies the
    /// new one into `0x1F800392` (`0x800171C0..0x800171D8`).
    pub pending_frame_step: Option<u8>,
    /// A pass whose frame cost is still to be pushed
    /// (`World::stage_pass_frame_cost`), with the arm table's step when one
    /// names it: the SM stages it and the pass's close pushes it behind the
    /// node ticks (`World::close_pass_frame_cost`).
    pub pass_frame_cost_due: Option<Option<u8>>,
    /// The host counts the census of the frame a pass drew
    /// (`legaia_engine_scene_host::battle_link_census`), so a pass's close
    /// waits for it: set by the scene host before each tick while the census
    /// prices the frame. The world then leaves the close to
    /// `World::close_pass_after_census`, which the scene host runs at the head
    /// of the next tick, behind the frame tail that seats the pass's effect
    /// spawns and the draw; the frame is priced on the primitives its own
    /// pass links rather than the pass before's.
    pub pass_close_after_census: bool,
    /// A pass close [`Self::pass_close_after_census`] left for the host to
    /// run once its census of the tick is in.
    pub pass_close_deferred: bool,
    /// The battle frame [`Self::pending_frame_step`] was left by: only a pass
    /// that opens a later frame takes it. The effect scene graphs claim the
    /// same frame after the pass that set it, on the same tick.
    pub pending_frame_step_from: u64,
    /// A film's retail frame steps (`RetailStepTrack`): a harness seat that
    /// outranks the arm table and the default.
    pub retail_step_track: Option<crate::frame_clock::RetailStepTrack>,
    /// The retail frame time (hblanks) the step track names for the frame
    /// [`Self::pending_frame_step`] opens, handed on with it.
    pub pending_frame_cost: Option<u16>,
    /// The census's price of the last closed pass's own work, in hblanks,
    /// whatever table its step came from.
    pub pass_own_work: Option<u16>,
    /// Vsyncs the fight's passes have needed past their steps
    /// (`World::close_pass_frame_cost`), for a drive read that is timed on
    /// the wall clock.
    pub late_vsyncs: u64,
    /// The retail frame time (hblanks) of the battle frame in flight, off a
    /// film's step track: where retail's drain keys the frame's ring cues. A
    /// harness seat.
    pub retail_frame_cost: Option<u16>,
    /// A film's retail `rand()` word per battle frame (`RetailRandTrack`): a
    /// harness seat the frame driver's pass seats ahead of its draws.
    pub retail_rand_track: Option<crate::frame_clock::RetailRandTrack>,
    /// The `rand()` word the newest pass opened on, ahead of the frame
    /// driver's own draw. Read by the film recorder only: with the word the
    /// pass left it says how many draws the pass made.
    pub pass_rand_in: u32,
    /// What the effect walker's branches cost the newest census-priced pass,
    /// in hblanks (`frame_clock::effect_walk_cost`): a diagnostic the
    /// cast-sequence recorder logs (`walk`).
    pub effect_walk_cost: u16,
    /// A capture's dealt Death Game table (`0x801FA288`, each `1..=4`): a
    /// harness seat PROT 0957's arm 0 lands its deal on, after drawing as
    /// retail did. A capture past that arm holds the deal its replay cannot
    /// redraw. No play path installs one.
    pub death_game_deal_seat: Option<[u8; 4]>,
    /// The display tick the capture band's CD read answers on. Retail's `0x6E`
    /// polls `FUN_8003DE7C(1)` and `0x6F` polls `FUN_8003F2B8(1)`, and the camera
    /// walk and the framing's pull-in run on through both
    /// (`World::arm_capture_read_wait`). `0` holds nothing.
    pub capture_read_until: u64,
    /// The battle frame the capture band's `0x6E` poll answers on when a
    /// harness seats the recording's own pass count
    /// (`CastFxState::capture_read_seat`). No play path sets it.
    pub capture_read_frame_until: Option<u64>,
    /// `0x8007BDB0`, the battle seek-ahead selector's latch: the clip its
    /// last seek parked the drive on, `-1` once a gate has re-armed it
    /// (`World::tick_voice_seek_selector`). A world stands it held, so a
    /// battle seeded mid-action owes no seek until the next pick's side-band
    /// stage re-arms it.
    pub voice_seek_latch: i32,
    /// The drive the selector's seek runs on, which state `0x0A`'s
    /// `FUN_8003F2B8(1)` polls; [`Self::voice_seek_drive_at`] is the display
    /// tick its `busy` was last counted down to.
    pub voice_seek_drive: legaia_engine_battle_vm::battle_cd_drive::CdDrive,
    /// See [`Self::voice_seek_drive`].
    pub voice_seek_drive_at: u64,
    /// The start tick of the pass whose side-band applier dropped the stage
    /// `ctx[+0x276]`, until the selector's seek behind the read takes it.
    pub sideband_dropped_in: Option<u64>,
    /// The battle frame the frame driver's discarded `rand()` draw last ran
    /// on (`World::tick_battle_pass_draw`) - one draw a
    /// battle frame, however many vsyncs it spans.
    pub pass_draw_frame: Option<u64>,
    /// The battle frame the action SM last ran its pass on
    /// (`World::battle_sm_pass_due`) - one pass a battle
    /// frame, however many vsyncs it spans.
    pub sm_pass_frame: Option<u64>,
    /// The battle frame a command surface last priced
    /// (`World::price_command_surface_frame`): retail's frame driver runs the
    /// menu SM, the action SM and the draw on every frame a surface is up, and
    /// the pacer stores each one's cost, so the port prices one push a frame
    /// there too.
    pub surface_pass_frame: Option<u64>,
    /// The pass due to close (`World::close_pass_frame_cost`) is a command
    /// surface's, whose push adds the surface's own packets
    /// (`frame_clock::surface_frame_work`).
    pub surface_pass_due: bool,
    /// The display ticks the last three battle frames opened on, newest
    /// first (`World::battle_sm_pass_due`): where the page two battle frames
    /// back was drawn (`World::cast_frame_persist_vsyncs`).
    pub frame_start_ticks: [Option<u64>; 3],
    /// The world tick (`World::score_tick`) the pass in progress opened on:
    /// the clock the score's blank counts are stamped on
    /// (`World::score_blank_cycles_at`).
    pub pass_open_score_tick: Option<u64>,
    /// The score calc of the vertical blank that pass opened on, in cycles
    /// over a quiet one (`World::stamp_pass_open_score`).
    pub pass_open_score_cycles: u32,
    /// The battle frame the actor anim tick last ran its pass on
    /// (`World::battle_anim_pass_vsyncs`).
    pub anim_pass_frame: Option<u64>,
    /// The battle frame the effect-script table parts last took their part
    /// tick on (`World::action_fx_pass_vsyncs`).
    pub action_fx_pass_frame: Option<u64>,
    /// The battle frame the cast's summon parts last took their part tick on
    /// (`World::summon_fx_pass_vsyncs`).
    pub summon_fx_pass_frame: Option<u64>,
    /// The vsyncs this tick's anim pass spans: the frame step on the tick
    /// that opens a battle frame, `0` on the ticks between, `1` on the
    /// per-vsync cadence.
    pub anim_pass_vsyncs: u8,
    /// The effect-pool walker's sweeps this tick owes the battle draw tick:
    /// retail walks the pool from the draw tick (`jal 0x801E0080` at
    /// `0x80048128`), behind the frame driver's pass and ahead of the bodies'
    /// draws, so on the battle frame cadence the mode tick leaves its sweeps
    /// to the anim pass's draw preamble.
    pub walker_sweeps_owed: u8,
    /// The sweeps the last anim pass's walker made.
    pub walker_pass_sweeps: u8,
    /// The last anim pass's walker draws: the stream ahead of them, behind
    /// them, and the child slots they mirrored. The part tick runs behind the
    /// walker here and ahead of it in retail (`FUN_8002519C`'s tick walk, then
    /// `jal 0x801E0080` in the draw), so a stager that draws takes these words
    /// first and the walker's are dealt again (`World::tick_summon`). Kept for
    /// a walk that drew nothing as well: on the pass that opens Spoon's
    /// sparkles over three members the pool is idle, and the second member's
    /// legs come ahead of the first one's mirror words.
    pub walker_mirror_deal: Option<(u32, u32, Vec<legaia_engine_vm::effect_vm::MirrorDeal>)>,
    /// Whether this tick's battle pass reached the anim tick's slot (its
    /// root motion and hit walk), which on retail's cadence run after the
    /// pass (`World::tick_battle_anim_pass`).
    pub anim_slot_reached: bool,
    /// Whether this tick's battle pass reached the cast tick's slot: on
    /// retail's cadence the census and the effect-child drive run with the
    /// pass's draw, after the anim walk (`World::tick_battle_anim_pass`).
    pub cast_tick_due: bool,
    /// The prototype spawns the cast tick made from the pass's draw (a
    /// flight's lists). Each is linked at the tail of list 1 ahead of that
    /// list's render, so the host's routing stages it on the same pass on its
    /// seat run alone and its first part tick is the next pass's
    /// (`World::stage_draw_spawn`).
    pub draw_spawns: Vec<legaia_engine_battle::battle_events::BattleEffectSpawn>,
    /// The landing flashes held beside [`Self::draw_spawns`].
    pub draw_flashes: u8,
    /// Whether the cast tick now running is the draw's (the tail of the
    /// anim pass on retail's cadence).
    pub in_draw_cast_tick: bool,
    /// Whether a draw of this battle has measured the cast census yet. A
    /// battle entered mid-flight has no draw behind its first pass, which
    /// measures the census at its own head instead.
    pub cast_census_drawn: bool,
    /// The Arts banner's slide clock `ctx[+0x28C]` as this pass's draw read
    /// it, before the walk behind the draw (`FUN_801E2524` draws its layers
    /// at `0x801E2560..0x801E25FC`, then walks the clock at
    /// `0x801E2600..0x801E2630`). `None` where the draw reads the walked
    /// clock instead (the per-vsync cadence).
    pub arts_banner_drawn_level: Option<u8>,
    /// The actors this pass's hit walk committed a clip on inside their own
    /// anim tick in retail's order: the attacker's own event cut, and a
    /// reaction landed on a seat the actor walk reaches after the
    /// attacker's (`World::tick_battle_hit_events` records them,
    /// `World::tick_battle_anim_pass` walks them again).
    pub hit_commit_rewalk: Vec<usize>,
    /// The actors whose anim walk pushed a pose-history slot this pass: the
    /// node tick shifts the ring after its root motion (`0x80047E58`, past
    /// `0x80047D20..0x80047E18`), so `World::tick_battle_anim_pass` re-seats
    /// each pushed slot's position once the pass's root motion has run.
    pub ring_pushed: Vec<usize>,
    /// Where each seat's own cue pushes open in this anim pass's queue of
    /// sound-ring ops, as `(seat, index)`: a seat's post-commit walk runs
    /// behind the pass here and inside its own tick in retail, so the pass's
    /// ops are put back in seat order (`World::seat_order_pass_cues`).
    pub cue_slices: Vec<(usize, usize)>,
    /// The battle frame (`World::battle_frame_id`) each actor's anim tick
    /// last pushed its pose-history ring on. A commit made outside the tick
    /// ahead of this pass's push (a cast module's bump) finds the previous
    /// frame here and leaves the ring to the push
    /// (`World::show_committed_first_keyframe`).
    pub ring_push_frame: Vec<u64>,
    /// Each actor's clip-commit count as its own slice of the last anim
    /// walk left it (retail's cadence; `World::tick_battle_animations_walk`).
    /// A commit landed on the seat after that - by the SM's pass, a cast
    /// module's seat write, a later seat's hit walk - is one retail only
    /// stages and makes inside the seat's next tick after its advance, so
    /// that pass's advance is skipped. Empty until the first walk.
    pub anim_slice_commits: Vec<u32>,
    /// Each actor's root-motion term as its own slice of the last anim walk
    /// left it: the playing entry's `(+0x0C speed, +0x21D scale)` and the
    /// heading `+0x46` (`World::tick_battle_animations_walk`). The node tick
    /// steps the root motion of the entry it holds once its own commits are
    /// made (`lw s3,0x4c(s5)` at `0x80047B60`, read at `0x80047D34`), so a
    /// reaction a later seat's hit walk stages on this seat (`+0x1DA` with
    /// `+0x1DC |= 5`, `0x801EEC6C..0x801EEC84`) moves it from the seat's
    /// next tick on, and this pass's step is the entry the seat ticked on.
    pub anim_slice_roots: Vec<(Option<(i16, u8)>, u16)>,
    /// Each actor's zero-colour skip as its own slice of the last anim walk
    /// took it (`beq v0,zero,0x800480B0` at `0x800474E0`): the skip jumps the
    /// whole node tick, the root-motion term at `0x80047D20` with it, so the
    /// pass's root motion stands behind the verdict the slice read, not
    /// behind the word the pass's draw stores afterwards. Empty until the
    /// first walk.
    pub anim_slice_skipped: Vec<bool>,
    /// The heading a seat's draw node still holds where a later seat's hit
    /// walk turned the seat after its own slice of the anim walk. The node
    /// tick copies the seat's rotation trio `+0x44..+0x4B` into the node's
    /// `+0x24..+0x2B` at its tail (`0x80048084..0x800480A0`), and the body
    /// draw builds its matrix from the node's copy (`addiu a0,s0,0x24` /
    /// `jal 0x80026988` at `0x80048A44..0x80048A60`), so a party seat a
    /// monster's hit turns draws the turn from the next pass. `None` while
    /// the node's copy is the seat's heading.
    pub node_yaw_hold: Vec<Option<u16>>,
    /// The place a seat's draw node still holds where a cast module moved the
    /// seat behind a skipped node tick (`World::hold_moved_black_nodes`): the
    /// tick copies the live trio `+0x34..+0x3B` into the node's `+0x14..+0x1B`
    /// beside the heading (`0x80048064..0x80048080`), and a seat past the party
    /// on a zero colour word runs none of it. `None` while the node's copy is
    /// the seat's place.
    pub node_place_hold: Vec<Option<[i16; 3]>>,
    /// Each actor's display trio as the previous pass's draw stored it - the
    /// anchor the value readout projects a landed hit's numeral from
    /// (`World::battle_readout_trio`). Retail's readout `FUN_801DF6B8` runs
    /// in the first body's draw tick (`jal` at `0x80048138`, in
    /// `FUN_800480D8`'s preamble), ahead of every body's own pose decode
    /// `FUN_8004998C` (`0x80048A08`), which is what stores `+0x3C..+0x40`;
    /// so a numeral reads the bodies one pass behind the frame it is drawn
    /// in. Taken at the head of each battle-cadence anim pass; empty on the
    /// per-vsync cadence, where the readout reads the live trio.
    pub readout_trios: Vec<Option<[f32; 3]>>,
    /// Each seat's status word as its node tick last copied it to the
    /// character record (`FUN_80047430`, `lhu 0x16E` / `sh 0x6F6` at
    /// `0x80048038..0x80048040`), which the panel's status element reads. A
    /// status the pass's draw lands (an enemy special's proc in
    /// `FUN_801E09F8`) shows on the next pass. Empty where no pass has run.
    pub record_status: Vec<u16>,
    /// Whether each seat had HP as its node tick last copied it to the
    /// character record (`lhu 0x14C` / `sh 0x6CE` at
    /// `0x80047FB4..0x80047FBC`), the zero-HP arm of the same element. A
    /// member the pass's draw fells wears `Faint` on the next pass, with the
    /// drawn `0`. Taken with [`Self::record_status`].
    pub record_alive: Vec<bool>,
    /// Each actor's body pair `+0x3C` / `+0x40` as the previous pass's draw
    /// stored it, taken with [`Self::readout_trios`]: what a routine in the
    /// tick passes reads of a body, since only the draw's pose decode
    /// `FUN_8004998C` stores the pair. A summoned creature carries no seat
    /// pair of its own, so its trio's plane half is kept here.
    pub readout_pairs: Vec<Option<(i16, i16)>>,
    /// A replay's seeded battle frame step (`World::seed_battle_frame_step`)
    /// held back until the acting body plays clip `.0` at or past cursor
    /// `.1` (sixteenths): the pass a capture's step run began on, as its
    /// cursor history holds it. Not a retail field.
    pub frame_step_seed_from: Option<(u8, i32)>,
    /// A replay's seeded battle frame step held back until the close-up
    /// accumulator `ctx[+0x87C]` reaches this value: the passes of the
    /// capture state that ran before its step run began, as the
    /// accumulator's per-pass gains (`8 * step`) count them. Not a retail
    /// field.
    pub frame_step_seed_after_accum: Option<u32>,
    /// A replay's seeded battle frame step held back until the capture
    /// module's phase `ctx[+0x279]` reaches this arm: a capture's ring holds
    /// its own arm's passes, not the arms ahead of it, which keep the band's
    /// own step (the ring and the arm tables). Not a retail field.
    pub frame_step_seed_phase: Option<u8>,
    /// The capture module's phase `ctx[+0x279]` the action SM's latest pass
    /// entered on, and the one it left: [`Self::frame_step_seed_phase`]
    /// opens on the first pass that enters its arm. The pass that runs the
    /// arm ahead and stores the arm's phase drains the step of its own
    /// frame, which the recording keys on the phase that frame opened with
    /// (`battle_teien_berserker_stone_circle_mid_cast`: arm 0's pass seats
    /// the charge, whose first spin is `24` on retail's step-`3` pass). Not
    /// a retail field.
    pub frame_step_seed_pass_phases: (u8, u8),
    /// Whether [`Self::frame_step_seed_phase`] keys on the phase a pass
    /// entered on ([`Self::frame_step_seed_pass_phases`]) rather than the
    /// one the action SM's step left: set for a capture-band seed, whose
    /// opening passes are priced on the census. Not a retail field.
    pub frame_step_seed_phase_on_entry: bool,
    /// The last module arm a capture-band step seed speaks for: the
    /// capture's own arm. The ring a capture holds is its arm's passes, so
    /// once the module leaves it the band's arm tables and the ring own the
    /// step again (Mystic Circle's arm 3 runs step `3` where the capture's
    /// arm 1 ran `4`). Not a retail field.
    pub frame_step_seed_until: Option<u8>,
    /// Whether the last pass ran inside the seeded step's state, so the pass
    /// that leaves it hands the frame back to the ordinary step once and the
    /// passes after it to the arm tables and the ring. Not a retail field.
    pub frame_step_seed_in_state: bool,
    /// The buttons that went down since the SM's last pass. Retail's edge word
    /// `_DAT_8007B874` stands for a whole battle frame, so the pass reads a
    /// press made on any of the frame's vsyncs.
    pub sm_pressed: u16,
    /// The action state the SM's last pass ran (its state on entry), which
    /// the camera frames on retail's cadence
    /// (`World::battle_camera_state`).
    pub sm_ran_state: Option<u8>,
    /// The seat whose action the turn change closed, until the next SM pass:
    /// that pass runs retail's gate `0x5A`, where the port already holds the
    /// next actor in state `0x00`. The gate frames the finished seat once more
    /// (`0x801E6428..0x801E6470`) before it stores `0x0A`.
    pub turn_gate_seat: Option<u8>,
    /// The framing depth `ctx[+0x6D0]` as that pass found it. A state arm
    /// that stores the word after its own framing call frames on this one
    /// (the Spirit / Item band's exit, `battle_cam_inputs::framing_depth`).
    pub sm_ran_frame_height: Option<i16>,
    /// The framing variant `ctx[+0xD]` as that pass began, which its own
    /// framing call reads: the approach's in-range exit narrows the byte
    /// after it (`0x801E305C` ahead of `0x801E321C..0x801E322C`).
    pub sm_ran_camera_variant: Option<u8>,
    /// The acting seat `ctx[+0x13]` that pass ran on. A pass that ends an
    /// actor's turn (the Done band, the gate `0x5A`) frames that actor, and
    /// the host may arm the next one before the camera steps on the pass.
    pub sm_ran_actor: Option<u8>,
    /// The seat retail's `ctx[+0x13]` names once the pass's action SM has
    /// run. The turn's seed `0x0C` stores the picked seat there
    /// (`0x801E2C50..0x801E2C5C`), so over the states ahead of it the word
    /// still names the seat that acted last, where the port's
    /// `BattleActionCtx::active_actor` has moved on at the pick. A round's
    /// first wait reads the member cursor's own store instead: the last
    /// member to commit (`0x801D336C`). `None` before a fight's first round.
    ///
    /// REF: FUN_801E295C, FUN_801D32BC
    pub seeded_seat: Option<u8>,
    /// The acting actor's target as the SM's last pass left it, ahead of
    /// that pass's anim tick: `(acting seat, on knockdown / get-up, on the
    /// death clip 7 / 8)`, the clip tests the post-strike arms hand `FUN_801D5854` case
    /// 7 or 8 on. Retail's framing call sits inside the state arm
    /// (`0x801E5660..0x801E5684` in `0x20`), before the node ticks, so a
    /// get-up that ends on a pass is still read as the get-up by that pass's
    /// framing. Not a retail field.
    pub sm_ran_target_clip: Option<(u8, bool, bool)>,
    /// The battle frame the defeat fade's sink last lowered its bodies on
    /// (`World::tick_battle_defeat_sink`) - one
    /// `(size * step) >> 2` step a battle frame, as retail's pass takes it.
    pub defeat_sink_frame: Option<u64>,
    /// The Jette count has cleared the formation's second cell `gp+0x9F5`
    /// (`legaia_engine_battle_vm::battle_impact_fx::jette_count_clears`): the
    /// cell reads `0` for the rest of the fight. Cleared at battle entry.
    pub formation_second_cleared: bool,
    /// Battle VRAM uploads a cast's side-band stream made this frame - the
    /// `summon.dat` texture slots a player summon's case `0x32` streams to
    /// CLUT `(0, 488)` / page `(512, 0)` and `(0, 490)` / `(640, 0)`
    /// (`crate::battle_sideband_textures::record_cast_sideband_textures`).
    /// Applied with [`Self::vram_moves`] by
    /// `World::apply_battle_vram_moves`; cleared at battle
    /// entry.
    pub vram_loads: legaia_engine_battle::battle_party_form::VramWriteLog,
    /// PROT 0969's own data words while it runs.
    pub form_transition: legaia_engine_battle::battle_stage_module::FormTransitionState,
    /// The camera globals a stage module owns while it runs; `None` when the
    /// phase-scripted battle camera owns them. `World::battle_cam_pose`
    /// reads this first, so both hosts draw the module's camera.
    pub stage_camera: Option<legaia_engine_battle::battle_stage_module::StageCamera>,
    /// The arrival's boss-name banner, `(text, pen x, pen y)` - up from its
    /// phase 5 until the round opens (retail's text actor, swept by flow
    /// state `0x0B`'s `FUN_800355F0`). Measured by the host's font, so the
    /// pen x is filled in by `legaia_engine_battle_hud::battle_stage_banner`.
    pub stage_banner: Option<String>,
    /// Frames the battle-**intro** enemy-name banner has left - retail's
    /// `ctx[+0x6D6]` intro timer, which flow state `0x0A` seeds at `0x5A`
    /// (`0x78` with a formation advantage, `0x801D0E14..0x801D0E38`) and which
    /// drains by the frame step until `0x0B` sweeps the labels away. `0`
    /// = no banner. See `legaia_engine_battle_hud::battle_intro_names`.
    pub intro_names_frames: u16,
    /// Battle passes left between the entry sweep's park and the composer:
    /// flow `0x00` (`FUN_801D84C0`) and `0x0A` (`0x801D0DD0..0x801D0E38`),
    /// one pass each whatever the frame step. The names and the formation
    /// banner come up when it reaches `0`, and the intro timer drains from
    /// there.
    pub intro_lead_passes: u8,
    /// The stage loader's `rand()` words still owed to the stream: `(passes,
    /// words)`. Battle init seats the fight on the frame driver's first pass
    /// at entry counter `0x84` or more (`jal 0x800513f0` at `0x80046F74`),
    /// behind that pass's discard, so its idle phases and formation roll take
    /// the words after the sweep's opening discards. The port seats the fight
    /// at entry off those same words and steps the stream over them once the
    /// loader's pass has drawn its discard (`World::tick_battle_pass_draw`).
    pub entry_load_draws: Option<(u8, u8)>,
    /// The battle intro's style and sub-style (`DAT_801D2460` /
    /// `DAT_801D2464`) and the battle bundle its phase 2 reads (`0` for
    /// `0x36F`, `None` for a sound set of `-1`) for the transition in flight,
    /// recorded on its first frame so the fight's entry can price the intro's
    /// completion frame (`World::seat_opening_first_step`), with the records
    /// a tile shatter's walk still draws on that frame (`None` for the other
    /// styles).
    pub intro_completion_style: Option<(u8, u8, Option<u8>, Option<u16>)>,
    /// The step the entry sweep's first pass runs on: what the intro's
    /// completion frame left in `0x1F800393`
    /// ([`crate::frame_clock::intro_completion_frame_cost`]). `None` when no
    /// priced intro led into the fight.
    pub opening_first_step: Option<u8>,
    /// Vsyncs left of the battle load's hold in force: no pass runs and the
    /// screen stays on the frame ahead of it
    /// (`legaia_engine_battle_vm::battle_load`). `0` with the port's instant
    /// loads.
    pub load_hold: u16,
    /// The sweep passes left up to the stage loader's, and the hold that pass
    /// takes.
    pub loader_pass: Option<(u8, u16)>,
    /// The loader's reads behind its pass
    /// (`legaia_engine_battle_vm::battle_load::LoaderWalk`), stepped once a
    /// pass from the one after [`Self::loader_pass`] runs out. Up while they
    /// run: the side-band applier waits for them. `None` with instant loads.
    pub loader_walk: Option<legaia_engine_battle_vm::battle_load::LoaderWalk>,
    /// Vsyncs the fight's last frame ran: the field init behind it opens with
    /// two frames of that step.
    pub departing_step: u8,
    /// The player's **Auto** attack: the per-fighter flag, the round-start
    /// pool-arm queues and their disc inputs
    /// ([`crate::auto_combo::AutoComboState`]).
    pub auto_combo: crate::auto_combo::AutoComboState,
    /// The phase-scripted battle camera's state
    /// (`legaia_engine_battle_vm::battle_cam_script::BattleCamera`), stepped by
    /// `World::tick_battle_camera` from `World::tick` for every host; `None`
    /// outside battle, so each fight re-snaps.
    pub camera: Option<legaia_engine_battle_vm::battle_cam_script::BattleCamera>,
    /// The sparring-tutorial prompt machine, armed only for the Tetsu
    /// tutorial fight (battle-stage id
    /// [`legaia_engine_battle::battle_tutorial::TUTORIAL_STAGE_ID`]) via
    /// [`BattleState::arm_battle_tutorial`]. `None` in every other battle - which is
    /// every battle but one, matching retail's stage-overlay dispatch.
    pub tutorial: Option<legaia_engine_battle::battle_tutorial::BattleTutorial>,
    /// Prompt text for [`crate::battle_state::BattleState::tutorial`], read off the user's own disc
    /// copy of overlay 967. Empty when the host had no disc to read - the
    /// tutorial then emits no boxes rather than inventing text.
    pub tutorial_script: legaia_engine_battle::battle_tutorial::BattleTutorialScript,
    /// Tutorial boxes waiting to be shown, front first. While non-empty the
    /// whole battle loop is parked - the port of retail's `ctx[+0x6B2]`
    /// message-box guard, which makes `FUN_801D0748` return early.
    ///
    /// The queue is retail's single battle message box, so it carries more
    /// than the tutorial: the battle-open formation banner
    /// (`World::raise_battle_open_banner`) rides it too.
    pub tutorial_boxes:
        std::collections::VecDeque<legaia_engine_battle_menus::battle_flow::ActiveTutorialBox>,
    /// The sparring tutorial's **standing prompts**, by text-actor key: the
    /// self-dismissing styles register under key `1`, the dark-skinned
    /// "waiting" styles under key `2` ([`Self::tutorial_standing_wait`])
    /// (`FUN_801F747C` -> `FUN_8003541C(1 + waits, 0xD, ..)`). Both kinds
    /// are the same widget kind `0x0D`, which the list walker `FUN_80031D00`
    /// draws and never waits on (its jump table `0x80010DC0` sends `0x0D` to
    /// `0x800322E0`, which only the typewriter's kind `0x11` leaves on a
    /// press), so neither holds the battle: the pad goes to the menu under
    /// it. A prompt stands until the next registration under its key reuses
    /// the node (the compare at `0x80035520`), a sub-draw step whose anim
    /// byte drains the list (`FUN_801D388C` -> `FUN_801D99BC` ->
    /// `FUN_800355F0` for anim `1` / `3`), the target cursor's unregister of
    /// key `1` (`0x801F71BC..0x801F71D8`), the round's `0xFE` hand-off or the
    /// teardown. Hosts draw both with the queue's front group
    /// ([`BattleState::battle_tutorial_boxes_on_screen`]).
    pub tutorial_standing: Option<legaia_engine_battle_menus::battle_flow::ActiveTutorialBox>,
    /// The key-`2` standing prompt (a "waiting" style, `2..=7`); see
    /// [`Self::tutorial_standing`].
    pub tutorial_standing_wait: Option<legaia_engine_battle_menus::battle_flow::ActiveTutorialBox>,
    /// The boxes the last hook dispatch emitted, not yet registered: the
    /// hook is suppressed while the glide stepper's return `ctx[+0x6B2]` is
    /// non-zero (`bnez` at `0x801F6BB4`), so a state's prompts appear on the
    /// first pass after its sub-draw step's glide has landed, not on the
    /// flow edge (`s5_tetsu_battle`: `0x1E`'s pair registers one pass after
    /// the round prompt's glide returns `0`). A later edge replaces them -
    /// the hook then dispatches the state the flow has moved to.
    pub tutorial_boxes_due: Vec<legaia_engine_battle_menus::battle_flow::ActiveTutorialBox>,
    /// The boxes due are a wrong choice's: the pass that registers them also
    /// starts the rewind's countdown ([`Self::arm_due_tutorial_rewind`]),
    /// ahead of the surface's first read of the pad.
    pub tutorial_rewind_due: bool,
    /// The battle screen's chip / banner labels, read off the user's own disc
    /// ([`legaia_ui_formats::battle_ui_strings`]). Empty when the host had no disc
    /// to read - the port's own wording is used then, so the surfaces still
    /// draw rather than going blank.
    pub ui_strings: legaia_ui_formats::battle_ui_strings::BattleUiStrings,
    /// The party cast trigger's per-spell anim-pair lists
    /// (`legaia_game_tables::spell_anim_pairs`), read off the user's PROT 0898 by
    /// the host next to [`Self::ui_strings`]. Empty without a disc read, in
    /// which case a spell id below `0x25` stages no clip and folds at once.
    pub spell_anim_pairs: legaia_game_tables::spell_anim_pairs::SpellAnimPairs,
    /// The cast-effect driver's call this frame (`FUN_801DC0A0`, made from
    /// the magic band's `0x2A..=0x2D` arms) as the battle camera reads it;
    /// cleared after every camera step
    /// (`crate::battle_cam_inputs::spell_cam_inputs`).
    pub spell_cam: Option<legaia_engine_battle_vm::battle_cam_script::SpellCamInputs>,
    /// The next `World::enter_battle` is the sparring fight and should arm
    /// [`crate::battle_state::BattleState::tutorial`]. Set by
    /// [`BattleState::prime_battle_tutorial`]; the engine's stand-in for retail's
    /// per-formation battle-stage id.
    pub tutorial_pending: bool,
    /// The field party composition a battle entry set aside, restored when
    /// the battle returns to the field (`World::finish_battle`).
    /// `Some` only between an entry that seated a party other than the field
    /// list and its teardown: the Tetsu spar's Vahn alone
    /// (`World::sparring_fight_pending`), or the field list
    /// plus the AI companion (system flag `0x13`, `FUN_801DE190`).
    pub battle_party_restore: Option<Vec<u8>>,
    /// Active stat buffs / debuffs applied by battle Magic, one entry per
    /// `(slot, stat)`. Each holds the exact delta written into the per-slot
    /// scalar so expiry can undo it, plus the remaining turn count (decremented
    /// at the start of the buffed actor's turn). Cleared - and their deltas
    /// reverted - by `World::finish_battle`.
    pub buffs: Vec<BattleBuff>,
    /// Set when an escape spell (`SpellEffect::Escape`) resolves. The live
    /// battle tick returns to the field on the next pass (no loot, no
    /// game-over). Cleared by `World::finish_battle`.
    pub escaped: bool,
    /// The **scripted-fight flag** `ctx[+0x287]` for the battle in progress.
    ///
    /// Retail derives it once, at battle init: `FUN_800513F0` reads the
    /// per-battle flags byte `DAT_8007BD60` and stores `(flags >> 5) & 4`
    /// into `ctx[+0x287]` (`0x800513F0..0x80051444`), so the flag is exactly
    /// "bit `0x80` of the per-battle flags is set" - which the entity SM
    /// raises for a formation row whose `record[+0]` header byte is non-zero
    /// ([`legaia_engine_battle::monster_catalog::FormationDef::per_battle_flags`],
    /// `FUN_801DA51C`). Boss / story rows carry that byte; random-encounter
    /// rows do not.
    ///
    /// Three kernels read it, and each reads a different thing off it: the
    /// battle loader picks its stat boost profile
    /// ([`legaia_engine_battle::monster_catalog::MonsterDef::installed_stats`]), the escape
    /// roll refuses to flee ([`crate::battle_state::BattleState::no_escape`], which
    /// battle entry sets to this same value), and the Seru side-effect stager
    /// runs its suppression roll and its base-vs-record compares.
    ///
    /// Seeded at `World::enter_battle_from_formation`;
    /// cleared by `World::finish_battle`.
    ///
    /// REF: FUN_800513F0, FUN_801DA51C, FUN_80054CB0, FUN_801F3D3C
    pub scripted_fight: bool,
    /// Scripted "can't run from this battle" flag (retail battle ctx
    /// `+0x287`, the input `FUN_801E791C`'s escape roll, the monster flee
    /// roll and the formation roll all test). Battle entry
    /// (`World::enter_battle_from_formation`) sets it to
    /// [`Self::scripted_fight`], which the formation row's `record[+0]` header
    /// byte decides - not the way the fight was entered: the field-VM
    /// scripted-battle op writes no flag, and a `3E FF` row with a zero header
    /// byte (the Rim Elm ambush) lets the party run. A value raised before
    /// entry is kept (hosts and tests use it to pin a fight). Cleared by
    /// `World::finish_battle`.
    pub no_escape: bool,
    /// The cue-ring cursor `ctx[+0x09]` the clip commit `FUN_8004AD80`'s
    /// monster-death arm writes its defeat cue through (`0x8004B24C..
    /// 0x8004B298`): its own round-robin over the four ring slots, apart
    /// from the producer's `gp+0x158`.
    pub defeat_cue_cursor: u8,
    // The formation advantage (`ctx+0x290`) and its latched copy (`ctx+0x291`)
    // are **not** fields here. Retail has exactly one of each, both inside the
    // battle context the action SM owns, so the engine keeps them on
    // [`World::battle_ctx`] and reaches them through
    // [`World::battle_formation`] / [`World::battle_formation_latched`]. They
    // used to be a second copy on `World` that nothing ever pushed into the
    // context, which left the SM's advantage-seeded turn-cursor arms
    // unreachable.
    /// Formation currently being fought, captured at the `Field -> Battle`
    /// transition. Drives `World::apply_battle_loot` on victory. `None`
    /// outside battle.
    pub active_formation: Option<legaia_engine_battle::monster_catalog::FormationDef>,
    /// Aggregated rewards from the most recent victory - surfaced for the
    /// post-battle banner / HUD. `None` until the first battle resolves.
    pub last_rewards: Option<BattleRewards>,
    /// Frames left on the post-battle spoils panel. `World::finish_battle`
    /// arms it on a monster wipe (`World::SPOILS_BANNER_FRAMES`) and
    /// `World::tick` counts it down; the panel is up
    /// ([`BattleState::battle_spoils_window_up`]) while it is non-zero. Without this the
    /// XP / gold / drops in [`crate::battle_state::BattleState::last_rewards`] were applied with no
    /// on-screen acknowledgement at all.
    pub spoils_frames: u16,
    /// Scene mode to return to when the current battle finishes. Captured at
    /// the transition into [`legaia_engine_mode::mode::SceneMode::Battle`]; `World::finish_battle`
    /// restores it (an overworld encounter returns to [`legaia_engine_mode::mode::SceneMode::WorldMap`],
    /// a field encounter to [`legaia_engine_mode::mode::SceneMode::Field`]). Defaults to
    /// [`legaia_engine_mode::mode::SceneMode::Field`].
    pub return_mode: SceneMode,
    /// Raised by `World::finish_battle` on every return to
    /// the field or the overworld, taken by the host's camera half
    /// ([`legaia_engine_field::frame_step::camera_after_world_tick`]): the field camera
    /// re-seats on the player as a scene entry does.
    ///
    /// Retail leaves a battle through MAIN INIT back into field mode 3, whose
    /// init `FUN_801D6704` runs the camera reset `FUN_80025C24`
    /// unconditionally (`0x801D698C`) and, on the back-from-battle word
    /// `_DAT_8007B8B8 == 2`, re-centres the window on the saved player tile
    /// (`0x801D6E0C..0x801D6ECC`, `FUN_80017DD4`). The port keeps the field
    /// scene resident across the fight and emits no scene entry, so without
    /// this the camera kept the focus its non-zone follow arm pinned onto the
    /// party's *battle* seat, clamped to the region box's corner, until the
    /// player moved.
    pub field_camera_reseat: bool,
    /// This frame's clip-tag streak ribbon, raised by `FUN_8004CE2C` pass
    /// 2's Gala tag-`0x67` arm (`0x8004D1E8..0x8004D248`): on every frame the
    /// clip cursor sits in `0xB0..=0xF0` retail calls
    /// `FUN_801E1D98(&target[+0x3C], 0xC)` - the chained ribbon anchored on
    /// the **target's seat** with trail id `0xC`. Re-derived every tick by
    /// the impact pass (`None` off the window), so it lives exactly as long
    /// as the retail per-frame call does. Hosts draw it through
    /// `legaia_render_kernels::streak_pass::clip_ribbon_quads`.
    pub clip_ribbon: Option<ClipRibbon>,
    /// The GTE view the last battle-cadence anim pass drew through: the
    /// matrix the GTE still holds when the next pass's clip sweep
    /// (`FUN_8004CE2C`) runs, ahead of that frame's camera load, so the
    /// tag-`0x67` ribbon projects through it (`World::deal_clip_ribbon`).
    pub clip_ribbon_view: Option<legaia_render_kernels::gte::FieldGteView>,
    /// The packets this pass's tag-`0x67` ribbon call built
    /// (`World::deal_clip_ribbon`, on the game's stream through the battle
    /// view), drawn as built. `None` on a pass without the call.
    pub clip_ribbon_quads: Option<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>,
    /// [`Self::cast_ribbon_links`] for [`Self::clip_ribbon_quads`]: the
    /// seat's view depth through [`Self::clip_ribbon_view`].
    pub clip_ribbon_link: f32,
    /// This tick's streak ribbons from a cast module arm
    /// (`legaia_engine_cast::cast_module_camera::CaptureCamArm::ribbons`,
    /// PROT 0962 `0xA3`'s arm-4 ring): retail calls `FUN_801E1D98` once per
    /// point on the arm's pass, so the band rewrites it on every module tick
    /// and clears it when the arm has none. Drawn beside [`Self::clip_ribbon`].
    pub cast_ribbons: Option<legaia_engine_cast::cast_module_camera::CastRibbonRing>,
    /// The world `rand()` state each of [`Self::cast_ribbons`]' calls started
    /// on, dealt on the module pass that made them
    /// (`World::deal_cast_ribbon_rands`): the draw replays each ribbon from
    /// its word. `None` while no pass has dealt the ring.
    pub cast_ribbon_seeds: Option<[u32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS]>,
    /// The packets [`Self::cast_ribbons`]' calls built on that pass, one
    /// quad list per point: retail builds each ribbon's packets inside the
    /// call, through the GTE view and off the point the pass holds then, and
    /// the frame shows those packets. The draw shows these rather than
    /// re-running the call on the drawn camera and points, whose
    /// sub-pixel change moves every `rand() % (span + 1)` operand and so
    /// draws another ribbon on the same words.
    pub cast_ribbon_quads: Option<Vec<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>>,
    /// The view depth (`SZ`, the battle clip `w`) each of
    /// [`Self::cast_ribbon_quads`]' ribbons is linked at: `FUN_801E1D98`
    /// links every segment at the ordering-table entry its anchor's
    /// projection `FUN_800195A8` returned on the pass that built it
    /// (`jal 0x8003D2C4` at `0x801E20D8` / `0x801E2278`), so the packets sort
    /// at the building view's depth, not at the drawn camera's.
    pub cast_ribbon_links: [f32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
    /// This pass's streak ribbons from a landed move projectile: on every
    /// pass a phase-`3` homing slot's counter runs, `FUN_801E09F8` calls
    /// `FUN_801E1D98(&ctx[+0x1144 + slot * 8], record[+0x0B])` once per
    /// `0xFF` byte of the move-power record's `+0x16` list
    /// (`0x801E17EC..0x801E1834`): Thunder Break's bolts on its victim from
    /// the landing to the hit. Rewritten by every pass of the flight
    /// (`World::tick_homing_slots`), drawn beside [`Self::cast_ribbons`].
    pub flight_ribbons: Option<legaia_engine_cast::cast_module_camera::CastRibbonRing>,
    /// The `rand()` word each of [`Self::flight_ribbons`] starts from, dealt
    /// on the pass that made them (`World::deal_flight_ribbon_rands_from`), as
    /// [`Self::cast_ribbon_seeds`] is for a module arm's ring.
    pub flight_ribbon_seeds: Option<[u32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS]>,
    /// The packets [`Self::flight_ribbons`]' calls built, as
    /// [`Self::cast_ribbon_quads`] is for a module arm's ring.
    pub flight_ribbon_quads: Option<Vec<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>>,
    /// [`Self::cast_ribbon_links`] for [`Self::flight_ribbon_quads`].
    pub flight_ribbon_links: [f32; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
    /// The packets this pass's move-FX streak emitter built
    /// (`FUN_801E09F8` phase 1: one afterimage, or four chained ribbons, on
    /// the game's stream), dealt by `World::deal_move_fx_streak` and drawn as
    /// built. `None` on a pass the emitter did not run.
    pub move_fx_streak_quads: Option<Vec<legaia_render_kernels::afterimage::AfterimageQuad>>,
    /// [`Self::cast_ribbon_links`] for [`Self::move_fx_streak_quads`]: the
    /// launch point's view depth, the afterimage's `+0x120` drop included.
    pub move_fx_streak_link: f32,
    /// The part-emit accumulator `ctx[+0x328]`: the frame driver keeps its
    /// low nibble and adds `DAT_1F800393 << 3` every battle frame
    /// (`FUN_80046A20`, `0x8004713C..0x80047160`), and every body the anim
    /// decode `FUN_8004998C` runs for with a non-zero `+0x21F` selector
    /// emits one burning sprite per `0x10` of it
    /// (`World::emit_battle_burn_sprites`).
    pub burn_emit_accum: u16,
    /// The battle ambient base as the last storing `FUN_80050120` pass left
    /// it, 8 bits a channel - what the ground grid's near colour
    /// `0x8007B7B0` (base `+ 0x404040`) and far colour `0x8007BB48`
    /// (`battle_ground_grid::grid_far_colour`) are derived from. The live
    /// ramped word is `World::battle_ctx.ambient_base`; this copy lags it
    /// only on the frames the pass skips its stores
    /// (`battle_ground_grid::ambient_store_skipped`). Advanced by
    /// `World::tick_battle_ambient`; hosts read it through
    /// `World::battle_ambient_base`.
    pub ambient_stored: [u8; 3],
    /// The close-up latch `ctx[+0x243]` the next ambient pass reads, where a
    /// clip committed inside the module pass ahead of it. Retail's frame runs
    /// the module, then the ambient pass, then the node ticks that commit
    /// (`0x801F7678`, `0x8005059C`, `0x8004E240` in a store trace of Curse
    /// All's arm 0), so the pass a stage is made on still reads the latch the
    /// clip before it left.
    pub ambient_latch_hold: Option<u8>,
    /// Actor-table bits of the bystanders such a clip's sweep put in the dim
    /// arm. Their first ease step is the next pass's, the tint pass
    /// `FUN_80050120` having run ahead of the commit: Melt Spray's arm 2
    /// leaves them at `+0x21C = 1` on a full colour word.
    pub dim_sweep_hold: u64,
    /// Actor-table bits of the hidden seats such a clip's sweep shows again
    /// (`+0x21C` from `0xFF` to `0` on the side the cast targets). The words
    /// stand at zero until the next tint pass, so the frame the module hid
    /// them on draws none of them and they rise from black the pass after.
    /// The first mask waits out the tint pass of the commit's own frame, the
    /// second is the one the next pass shows.
    pub unhide_sweep: [u64; 2],
    /// The backdrop pair's depth-cue weight `+0x78` (`ctx + 0x106C` /
    /// `+0x1070`, driven in lockstep), `0x1000` = full: ramped by
    /// `World::tick_battle_ambient` through
    /// `battle_ground_grid::backdrop_cue_step`; hosts read it through
    /// `World::battle_backdrop_cue`.
    pub backdrop_cue: u16,
    /// Bit 3 of scratch `0x1F800394` as the last `FUN_80050120` pass left
    /// it: set by a storing pass (`0x800507F4..0x80050808`), cleared by a
    /// skipping one (`0x800507BC..0x800507D4`). `FUN_8001D058` calls the
    /// mode-`0x15` render `FUN_80026CE4` - whose `FUN_80026F50` is the ground
    /// grid's only draw - only while it is set (`0x8001D05C..0x8001D070`), so
    /// a cast that holds `ctx[+0x278]` bit 0 once the ambient sits on its
    /// floor (PROT 0927's `3`) takes the grid off the screen.
    pub ground_grid_drawn: bool,
    /// Whether the last `FUN_80050120` pass armed the screen wash
    /// `FUN_8004695C(0x141414)` (`0x80050884..0x800508B4`): the backdrop
    /// pair at its full weight, the pass skipping its colour stores and
    /// `ctx[+0x243] == 2`, the latch a Super / Miracle Art's solo clip
    /// raises. `World::tick_battle_ambient` sets it on each pass; hosts read
    /// it through `World::cast_armed_wash`.
    pub art_wash_armed: bool,
    /// Whether the frame driver has yet to register this fight's stage. The
    /// stage loader `FUN_800513F0` - the call that seeds the ambient base's
    /// floor (`sw v1,0x890(v0)` at `0x80051C84`) - runs from `FUN_80046A20`
    /// on the first pass whose entry counter `gp+0x330` reads `0x84` or more
    /// (`sltiu v0,a0,0x84` at `0x80046F04`, `jal 0x800513F0` at
    /// `0x80046F74`), four counter units into the entry sweep, so the floor
    /// starts its fade there rather than at the mode flip.
    pub stage_registration_pending: bool,
    /// `_DAT_8007B8FC`: the field-to-battle intro left the screen on white
    /// (`legaia_render_kernels::battle_intro_styles::intro_leaves_white`).
    /// Battle init holds the screen on that colour and the stage loader
    /// fades the fight in from it, then clears the word (`sw zero` at
    /// `0x80051D44`); clear, both fades are the black ones.
    pub entry_fade_white: bool,
    /// The world RNG word (retail's BIOS seed `0x80009010`) the transition
    /// init `FUN_801CE8CC` saw: its style seeder's `rand()` draws start
    /// here. The world steps its own stream past them on the transition's
    /// first frame and the intro emitter replays them from this word
    /// (`legaia_render_kernels::battle_intro_styles::intro_seeder_draws`).
    pub intro_rand_state: u32,
    /// The stage loader's 20-frame fade-in (`FUN_800513F0`,
    /// `0x80051C98..0x80051D2C`), its own fade actor beside the world's seat.
    /// Until the loader runs, battle init's held fade covers the screen
    /// (`World::battle_entry_fade_draw`).
    pub entry_fade: Option<legaia_engine_system::fade::FadeState>,
    /// Whether the stage is one of `DAT_80078C1C`'s outdoor stages - the
    /// `0x8007BDA8` byte the backdrop ramp's ceiling reads. The host that
    /// resolved the stage sets it when it enters battle rendering.
    pub stage_outdoor: bool,
    /// The top-of-screen message line screen elements `0x59` (Seru absorbed)
    /// and `0x65` (magic level increased) carry, from the raise to the
    /// matching unload - see `world::battle::message_banner`.
    pub message_banner: Option<crate::message_banner::BattleMessageBanner>,
    /// The line of a message banner whose unload has landed at seat A. It is
    /// off the screen and still a record of the element list, so the
    /// template tick links its packets until the list is wiped
    /// (`FUN_801D99BC`): the frame price reads it, no draw does.
    pub landed_banner: Option<String>,
    /// Bumped by every `World::enter_battle`: the identity of
    /// the fight in progress. Per-battle work that lives outside the world -
    /// the scene host's party battle-form install
    /// (`legaia_engine_scene_host::scene_host::SceneHost::ensure_battle_party_forms`) - keys on it,
    /// so two fights with no field tick between them still install twice.
    /// Not a retail word.
    pub entry_serial: u32,
    /// The live pair of every retail pool slot the engine seats no actor in,
    /// indexed by pool slot (`0..3` party seats, `3..7` monster seats).
    ///
    /// Retail has a struct behind every pool slot, a battle's empty party
    /// seats included; each starts the fight at the origin, and the walks
    /// that skip no slot move it - the round-start and action-seed recentres
    /// take pool slots `0..3` unconditionally, the melee make-way step all
    /// seven. Those seats then weigh in the next recentre's box, so a solo
    /// or duo fight's formation depends on where they stand (a solo capture
    /// reads its two empty seats on the mirror of the lone member's pair).
    /// Reset by `World::enter_battle`.
    pub empty_seat_ground: [(i16, i16); 7],
    /// A capture seed stood the combatants on ground that already holds the
    /// action seed's formation recentre (`FUN_801EFE44`): retail ran it on
    /// the ground the fight stood on before the captured action (and every
    /// action of the round ahead of it) moved anyone, and the seed has only
    /// the ground after. The recentre's result does not depend on where the
    /// formation starts, only on its shape, so replaying it over the
    /// captured shape lands the fight somewhere retail never stood - a
    /// summon capture whose stager has walked the party forward is thrown
    /// six hundred units back - and no undrift pass can take it back. A
    /// fight seeded this way skips the seed recentre, and the round start's
    /// squash + recentre (`World::normalize_battle_formation`) for the same
    /// reason: the capture's round began on it before its strikes moved
    /// anyone. Set by
    /// `legaia_engine_capture::bar_seeds::apply_bar_seeds` whenever a seed
    /// places ground; never in play. Reset by
    /// `World::enter_battle`.
    pub seed_recentre_held: bool,
    /// The boss seat's `+0x34` / `+0x44` as the arrival module's pass found
    /// them, before its own seat stores - where its spawn records stand
    /// (`World::seat_stage_module_spawn`).
    pub arrival_spawn_anchor: Option<([i16; 3], [i16; 3])>,
    /// Capture alignment for a driven action capture: the engine slot whose
    /// action the capture holds, and the captured live pairs. The drive
    /// replays rounds the capture's history did not, and every walk and push
    /// in them moves the formation; each time that seat's action seeds
    /// (state `0x0C`, where retail recentred onto the ground the capture
    /// holds), every other combatant stands back on those pairs; the
    /// attacker keeps the ground its own walk starts from. Set by
    /// `legaia_engine_capture::bar_seeds::arm_capture_reseat`; never in play.
    pub capture_reseat: Option<CaptureReseat>,
    /// Beside [`Self::capture_reseat`]: each combatant's captured bars as
    /// the action found them - HP and MP before its hits, and the status
    /// word `+0x16E` (the seedable ailment bits) - as
    /// [`CaptureReseatBars`]. The replayed rounds deal their own damage
    /// and can land an ailment the capture's fight never did
    /// (`battle_korb2_medusa_strike`: the replay's Medusa petrified Vahn in
    /// an earlier round, retail's word reads `0`), so when that seat seeds,
    /// a combatant standing on both sides takes the captured HP and MP back
    /// and every ailment the word does not carry is stripped. Never in play.
    pub capture_reseat_bars: Vec<CaptureReseatBars>,
    /// The `rand()` word each coming melee hit's block roll draws from, as
    /// retail's recording of the same strike held it
    /// (`legaia_engine_capture::strike_deal`), with the display frame the
    /// recording read it on when the deal times it. Empty outside that
    /// oracle: the hit then draws on the world stream as it stands.
    pub capture_hit_rand: std::collections::VecDeque<(u32, Option<u64>)>,
    /// The attack camera's track coin `ctx[+0x26D]` as retail's recording of
    /// the same strike held it: `(display frame, coin)` change points, the
    /// first from the gate (`legaia_engine_capture::strike_deal`). Each
    /// `+0x87` commit's draw takes the value standing a few frames on.
    /// Empty outside that oracle.
    pub capture_track_coin: Vec<(u64, u8)>,
    /// The swing camera's yaw-seed coins as retail's recording of the same
    /// strike drew them, in order (`legaia_engine_capture::strike_deal`):
    /// each re-seed of `ctx[+0x6DA]` takes the next. Empty outside that
    /// oracle.
    pub capture_yaw_coin: std::collections::VecDeque<u8>,
    /// Capture alignment for a driven monster-melee capture
    /// ([`CaptureApproach`]): the yaw counter `ctx[+0x6DA]` the capture's
    /// attacker reached its target on.
    /// Retail's walk is a straight line onto the target's live position (the
    /// facing recompute every approach pass, `0x801E32EC..0x801E3318`) whose
    /// passes the counter clocks from the Attack arm's `0x200` rung
    /// (`0x801E2F20`), so its start lies on the ray from the target through
    /// the captured strike pair, as many root-motion steps back as the
    /// counter ran. Each time [`Self::capture_reseat`]'s seat seeds, its
    /// first walk step stands it there
    /// (`World::seat_capture_approach_start`) when it walks at the
    /// capture's target; never in play.
    pub capture_approach_yaw: Option<CaptureApproach>,
    /// The seed armed [`Self::capture_approach_yaw`]'s placement and the walk
    /// has not taken it yet.
    pub capture_approach_due: bool,
    /// The steps of the passes a capture-seated walk has still to run, oldest
    /// first (the walk-start seat's, [`CaptureApproach::ring_steps`]); each
    /// pass hands the next one on as the step of the frame it opens. A
    /// harness seat, never in play.
    pub capture_walk_steps: std::collections::VecDeque<u8>,
    /// Whether a replayed summon's band has taken its capture's pass steps
    /// ([`Self::capture_walk_steps`], `World::seat_capture_band_steps`).
    pub capture_band_seated: bool,
}

/// [`BattleState::capture_approach_yaw`]: where a driven monster-melee
/// capture's walk ended, and on which counter reading.
/// The action HUD's closing glides: what the Done band's teardown re-spawns
/// with mode `1` after it wipes the handle list.
///
/// Once the `0x51` countdown is under `0xC` the teardown resets the list
/// (`FUN_801D99BC` at `0x801E6170`) and calls `FUN_801D8DE8(id, 1)` for the
/// action's own element `ctx[+0x18]` (record 7, the readout bar, or record 6
/// with `0x4E` / `0x4F`, the roster panels), the level-up banner
/// `ctx[+0x26]`, the Spirit pair `0x0F` / `0x52` under the `ctx[+0x19]`
/// latch and the actor plaque `0x44` for every category but Run
/// (`0x801E6178..0x801E6204`). Mode `1` spawns each at seat B, where it
/// rests, and `FUN_801DB7B0` registers a glide back to seat A, off screen:
/// every element slides out over the same `ctx[+0x1C] = 0x10` vsyncs on one
/// pass. The glides outlive the action - `chitei2_kemaro_v2_pre_lava_breath`,
/// saved at the next actor's `0x0A`, holds the bar `(16, 192) -> (16, 234)`,
/// the plaque `(16, 12) -> (16, -26)` and the combo cluster at elapsed `15`
/// of `16` in its glide table `ctx[+0x11B4]`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ActionHudClose {
    /// The one closing launch every element rides (`inbound`, seat B to A).
    pub glide: legaia_engine_battle_vm::battle_commit_log::LogLaunch,
    /// The actor the plaque (record `0x44`) names.
    pub plaque: Option<u8>,
    /// The party member the readout bar (record 7) shows.
    pub bar: Option<u8>,
    /// The roster panels (records 6 / `0x4E` / `0x4F`).
    pub panels: bool,
    /// The Spirit actor whose AP bar and plate (`0x0F` / `0x52`) leave.
    pub spirit: Option<u8>,
}

impl ActionHudClose {
    /// The launch, while it is still in flight.
    pub fn in_flight(&self) -> Option<&legaia_engine_battle_vm::battle_commit_log::LogLaunch> {
        (!self.glide.settled()).then_some(&self.glide)
    }

    /// How far an element closing from `seat_b` towards `seat_a` sits from
    /// `seat_b` this frame: `FUN_801D9BBC`'s linear step on the closing
    /// launch.
    pub fn offset(&self, seat_a: i32, seat_b: i32) -> i32 {
        (seat_a - seat_b) * i32::from(self.glide.elapsed) / i32::from(self.glide.total.max(1))
    }

    /// The launch while it is drawn in flight under the smooth battle camera:
    /// [`Self::in_flight`], and on the frame it landed, still being carried
    /// in (`carry`, the share of the frame still to show).
    pub fn drawn_in_flight(&self, carry: f32) -> bool {
        !self.glide.drawn_settled(carry)
    }

    /// [`Self::offset`] as the smooth battle camera draws it, one battle frame
    /// behind on the bodies' phase. `carry` `0.0` is [`Self::offset`] exactly.
    pub fn offset_carried(&self, seat_a: i32, seat_b: i32, carry: f32) -> i32 {
        if carry <= 0.0 {
            return self.offset(seat_a, seat_b);
        }
        ((seat_a - seat_b) as f32 * self.glide.drawn_elapsed(carry)
            / f32::from(self.glide.total.max(1)))
        .round() as i32
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureApproach {
    /// The yaw counter `ctx[+0x6DA]` on the walk's last pass.
    pub arrive: u16,
    /// The engine slot of the capture's target `+0x1DD`.
    pub target: u8,
    /// The attacker's captured live pair `+0x34` / `+0x38`.
    pub strike: [i16; 2],
    /// The target's captured live pair.
    pub target_ground: [i16; 2],
    /// A strike-loop capture still on its walk: the yaw counter
    /// `ctx[+0x6DA]` it was saved at and the walk's node cursor `+0x68`
    /// there. The staged swing commits at the walk's natural end, so where
    /// the walk's cycle stands at the arrival decides how many passes it
    /// walks on into the loop.
    pub walk_phase: Option<(u16, u16)>,
    /// A strike-loop capture past its arrival: the walk's node cursor
    /// `+0x68` as the arrival pass advanced it, the pass whose bit-0 cut
    /// committed the arrival's idle. The ring `+0x17A` holds the walk's last
    /// pass and its advance; past the clip's count it is the crossing tick,
    /// whose effect-script walk fires the cycle's last record and no new
    /// cycle's first.
    pub arrival_walk: Option<u16>,
    /// The capture's last sixteen pass steps, newest first (the frame-time
    /// ring read back, `recent_pass_steps`). Retail's step changes with each
    /// frame's cost, so a walk whose passes ran on mixed steps covered its
    /// counter units in another number of vsyncs than a replay on one step:
    /// the newest passes whose yaw increments add up to the units left are
    /// the walk's, and the seat stands the attacker back by their vsyncs and
    /// runs the walk on their steps (`World::seat_capture_approach_start`).
    pub ring_steps: Option<[u8; 16]>,
}

impl CaptureApproach {
    /// `arrive:target:sx:sz:tx:tz`, then `:yaw:cursor` for a
    /// [`Self::walk_phase`] or `:a<cursor>` for a [`Self::arrival_walk`].
    pub fn to_env(&self) -> String {
        let mut s = format!(
            "{}:{}:{}:{}:{}:{}",
            self.arrive,
            self.target,
            self.strike[0],
            self.strike[1],
            self.target_ground[0],
            self.target_ground[1]
        );
        if let Some((yaw, cursor)) = self.walk_phase {
            s.push_str(&format!(":{yaw}:{cursor}"));
        } else if let Some(cursor) = self.arrival_walk {
            s.push_str(&format!(":a{cursor}"));
        }
        if let Some(steps) = self.ring_steps {
            s.push_str(":r");
            for st in steps {
                s.push(char::from(b'0' + st.min(9)));
            }
        }
        s
    }

    /// Parse [`Self::to_env`]'s form.
    pub fn from_env(v: &str) -> Option<Self> {
        let mut it = v.trim().split(':');
        let mut next = || it.next().map(str::trim);
        let arrive = next()?.parse().ok()?;
        let target = next()?.parse().ok()?;
        let strike = [next()?.parse().ok()?, next()?.parse().ok()?];
        let target_ground = [next()?.parse().ok()?, next()?.parse().ok()?];
        let mut rest: Vec<&str> = std::iter::from_fn(next).collect();
        let ring_steps = match rest.iter().position(|t| t.starts_with('r')) {
            Some(i) => {
                let digits = rest.remove(i).as_bytes()[1..].to_vec();
                if digits.len() != 16 || !digits.iter().all(u8::is_ascii_digit) {
                    return None;
                }
                Some(std::array::from_fn(|k| digits[k] - b'0'))
            }
            None => None,
        };
        let (walk_phase, arrival_walk) = match rest[..] {
            [a, ..] if a.starts_with('a') => (None, Some(a[1..].parse().ok()?)),
            [y, c, ..] => (Some((y.parse().ok()?, c.parse().ok()?)), None),
            _ => (None, None),
        };
        Some(Self {
            arrive,
            target,
            strike,
            target_ground,
            walk_phase,
            arrival_walk,
            ring_steps,
        })
    }
}

#[cfg(test)]
#[test]
fn capture_approach_env_round_trips() {
    let a = CaptureApproach {
        arrive: 656,
        target: 2,
        strike: [168, 290],
        target_ground: [0, -12],
        walk_phase: None,
        arrival_walk: None,
        ring_steps: None,
    };
    assert_eq!(CaptureApproach::from_env(&a.to_env()), Some(a));
    assert_eq!(CaptureApproach::from_env("656:2:168"), None);
    let walking = CaptureApproach {
        walk_phase: Some((638, 72)),
        ..a
    };
    assert_eq!(walking.to_env(), "656:2:168:290:0:-12:638:72");
    assert_eq!(CaptureApproach::from_env(&walking.to_env()), Some(walking));
    let arrived = CaptureApproach {
        arrival_walk: Some(200),
        ..a
    };
    assert_eq!(arrived.to_env(), "656:2:168:290:0:-12:a200");
    assert_eq!(CaptureApproach::from_env(&arrived.to_env()), Some(arrived));
    let stepped = CaptureApproach {
        ring_steps: Some([3, 3, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2]),
        ..walking
    };
    assert_eq!(
        stepped.to_env(),
        "656:2:168:290:0:-12:638:72:r3333322222222222"
    );
    assert_eq!(CaptureApproach::from_env(&stepped.to_env()), Some(stepped));
}

/// One combatant of [`BattleState::capture_reseat_bars`]: engine slot, HP,
/// MP and the seedable status bits.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CaptureReseatBars {
    pub slot: u8,
    pub hp: u16,
    pub mp: u16,
    pub status: u16,
    /// The Spirit gauge of a body whose size follows it, if any.
    pub gauge: Option<u16>,
}

/// [`BattleState::capture_reseat`]: the engine slot whose action seeds the
/// re-seat, and each combatant's `(slot, x, z)` live pair.
pub type CaptureReseat = (u8, Vec<(u8, i16, i16)>);

/// One frame's tag-`0x67` ribbon source: the `8`-byte seat vector the
/// retail call hands `FUN_801E1D98` in `$a0` (actor `+0x3C/+0x3E/+0x40`,
/// the seat `FUN_800513F0` copies verbatim from the spawn node at
/// `0x8005158C..0x80051598`) and its `$a1` trail id.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClipRibbon {
    /// Target seat, battle-world `x, y, z` (`+0x3C/+0x3E/+0x40`).
    pub seat: [i16; 3],
    /// Trail id - the `li a1,0xc` at `0x8004D224`.
    pub trail_id: u8,
}

impl BattleState {
    /// Whether `state` is the action state a film of the seeded action opens
    /// on: the Spirit band's `0x46` for a Spirit turn, a run's `0x64` (a
    /// monster's `0x68`), else the cast begin
    /// `0x28` or the item / heal flow's `0x3C`.
    pub fn film_begins_on(&self, state: u8) -> bool {
        match self.inflight_category {
            4 => state == 0x46,
            5 => matches!(state, 0x64 | 0x68),
            _ => matches!(state, 0x28 | 0x3C),
        }
    }

    /// Whether `state` is the one a film's pose and step seats land on: the
    /// opening state, but the action seed `0x0C` for a party member's run,
    /// since the seed arms the run's one camera tween itself and the band
    /// after it arms none. A harness rule.
    pub fn film_seats_on(&self, state: u8, party: bool) -> bool {
        if self.inflight_category == 5 && party {
            state == 0x0C
        } else {
            self.film_begins_on(state)
        }
    }

    pub fn new() -> Self {
        Self {
            map_id: 0,
            special_word: 0,
            attack: [0; 8],
            equip_atk: [[0; legaia_engine_battle_vm::battle_formulas::EQUIP_SLOTS]; 8],
            magic: [0; 8],
            defense: [0; 8],
            defense_split: [None; 8],
            attack_base: [0; 8],
            defense_base: [None; 8],
            speed_base: [0; 8],
            accuracy_base: [0; 8],
            speed: [0; 8],
            camera_frame_height: legaia_engine_battle_vm::battle_formulas::CAMERA_HEIGHT_MIN,
            accuracy: [0; 8],
            evasion: [0; 8],
            monster_strike_budget: 1,
            monster_strike_entries: Vec::new(),
            monster_core_clip: None,
            monster_budget_armed: None,
            prev_action_cleared: true,
            end: None,
            absorb_cue_latch: false,
            hit_fx: Vec::new(),
            hit_events: Vec::new(),
            clut_stages: Vec::new(),
            effect_spawns: Vec::new(),
            escape_timer: Default::default(),
            escape_timer_flag_word: 0,
            escape_timer_hud: None,
            escape_timer_actor: None,
            status_effects: legaia_engine_battle_vm::status_effects::StatusEffectTracker::new(),
            ap_gauges: [legaia_engine_battle::ap_gauge::ApGauge::default(); 3],
            guarding: [false; 3],
            attack_ramp: 0,
            guard_ramp: 0,
            juggle: 0,
            fury_boost: [None; 3],
            buffs: Vec::new(),
            escaped: false,
            scripted_fight: false,
            defeat_cue_cursor: 0,
            no_escape: false,
            intro: None,
            intro_effects: Vec::new(),
            intro_mode_handoff: false,
            monster_ai_state: legaia_engine_battle::monster_ai::MonsterAiState::new(),
            steal: legaia_engine_battle::battle_steal::StealBand::default(),
            steal_caption: None,
            art_turn_spirit: 0,
            move_label_closed: false,
            monster_move_label: None,
            cast_label_commit: None,
            item_move_label: None,
            spirit_cast_label: None,
            player_driven: false,
            command: None,
            item_menu: None,
            item_enemy_ring: None,
            item_cancel_hold: 0,
            spell_menu: None,
            arts_menu: None,
            arts_input: None,
            arts_input_closing: None,
            item_menu_closing: None,
            spell_menu_closing: None,
            arts_list_window: None,
            swing_costs: [[legaia_engine_battle::arts_command_input::FAVORED_COST; 4]; 3],
            flow: legaia_engine_battle_menus::battle_flow::BattleFlowState::Idle,
            round_flow: crate::round_flow::RoundFlow::default(),
            inflight_seed: None,
            inflight_art_seed: None,
            formation_seed: None,
            art_seed_ra_seru: false,
            forced_monster_cast: None,
            seed_mp_unpaid: false,
            inject_separation_held: false,
            inflight_category: 2,
            inflight_agl: [0; 3],
            inflight_variant: None,
            creature_seat_restage: false,
            summon_seat_seed: None,
            forced_monster_target: None,
            forced_monster_group: None,
            cue_clut_seed: None,
            stage_cycler_seeds: Vec::new(),
            stage_cycler_lead_step: None,
            stage_cycler_tracks: Vec::new(),
            stage_cycler_restores: Vec::new(),
            element_roll_seed: None,
            forced_monster_cast_at_prompt: false,
            forced_monster_ground: [None; INFLIGHT_GROUND_SLOTS],
            forced_ground_facing: [None; INFLIGHT_GROUND_SLOTS],
            forced_guard: [false; 3],
            combo_cluster_held: false,
            forced_steal: false,
            forced_drop: None,
            forced_melee_hits: Default::default(),
            forced_melee_total: None,
            forced_melee_own_clip: None,
            approach_hold: None,
            approach_idle_seated: false,
            fatal_hp_held: None,
            party_melee_pushes: 0,
            forced_absorb: false,
            forced_victory_seat: None,
            forced_victory_pose: None,
            commit_log_launch: None,
            action_plaque_glide: None,
            target_plaque_glide: None,
            target_plaque_close_seat: None,
            target_plaque_seat: None,
            readout_bar_glide: None,
            message_bar_glide: None,
            spirit_gauge_glide: None,
            action_panels_glide: None,
            round_prompt_glide: None,
            ring_open_glide: None,
            surface_hold_glide: None,
            surface_step: None,
            target_step_pick: None,
            surface_step_pinned: false,
            round_armed: false,
            widget_glide_return: 0,
            widget_glide_latch: 0,
            menu_gate_held: false,
            sparring_countdown_press: false,
            open_banner_group: None,
            pass_glide_live: false,
            pass_glide_gated: false,
            command_pad_buffer: None,
            ring_highlight: None,
            result_windows_glide: None,
            wipe_bark_pending: false,
            target_plate_cleared: false,
            action_hud_wiped: false,
            action_hud_close: None,
            commit_exit: None,
            counter_hud: None,
            sideband: Default::default(),
            stage_id: 0,
            arrival: Default::default(),
            backdrop_rebound: false,
            round_open_pending: false,
            backdrop_slot_1_yaw: 0,
            backdrop_spin_frame: None,
            ghost_pass_frame: None,
            stage_camera_cut: false,
            stage_fled: false,
            flee_halted: 0,
            separation_frame: None,
            separation_tint_zero: [false; 7],
            separation_nudges: Vec::new(),
            drift_nudges: Vec::new(),
            drift_frame: None,
            vram_moves: Vec::new(),
            vram_scrolls: Vec::new(),
            trail_scratch: [[[0; 3]; 3]; 16],
            trail_draw_modes: Vec::new(),
            body_draw_modes: Vec::new(),
            cell_fx: Vec::new(),
            cell_captures: Default::default(),
            cell_restores: Vec::new(),
            frame_clock: Default::default(),
            frame_stretch: None,
            cast_arm_step_on: false,
            summon_own_cost: false,
            frame_cost_ring: Default::default(),
            frame_cost_ring_before: None,
            last_push: None,
            reprice_opening_pass: false,
            film_cost_ring: None,
            frame_cost_step: crate::frame_clock::DEFAULT_BATTLE_FRAME_STEP,
            drawn_table_cost: None,
            waited_table_cost: None,
            waited_table_words: 0,
            frame_cpu_cost: 0,
            frame_cost_state: None,
            end_read: None,
            end_read_issue: false,
            frame_work: 0,
            drawn_polys: None,
            linked_polys: None,
            link_classes: None,
            floor_clip_walk: 0,
            me_decode_cycles: 0,
            uncounted_cycles: 0,
            uncounted_console_cycles: 0,
            uncounted_transfers: 0,
            selector_seek_cycles: 0,
            clip_issue_cycles: 0,
            audio_level_applied: None,
            level_change_voices: None,
            pass_open_level_cycles: 0,
            selector_seek_charged: false,
            leadin_seek_unparked: false,
            selector_seek_after_read: false,
            derived_units: None,
            hud_surfaces: None,
            price_diag: None,
            leaf_terms_diag: (-1, 0, 0),
            grounded_diag: None,
            console_diag: None,
            parts_priced: None,
            shadow_price_due: false,
            shadow_cost: 0,
            push_diag: (0, 0),
            me_decode_work: 0,
            sequencer_work: 0,
            art_commit_work: 0,
            reach_snap_polls: 0,
            part_work: Default::default(),
            part_work_priced: Default::default(),
            dark_nodes: 0,
            parts_dying: [0; 2],
            numerals_drawn: 0,
            pass_opened_on: None,
            part_births: 0,
            queue_build: None,
            cast_arm_pass: None,
            pending_frame_step: None,
            pass_frame_cost_due: None,
            pass_close_after_census: false,
            pass_close_deferred: false,
            pending_frame_step_from: 0,
            retail_step_track: None,
            pending_frame_cost: None,
            pass_own_work: None,
            late_vsyncs: 0,
            retail_frame_cost: None,
            retail_rand_track: None,
            pass_rand_in: 0,
            effect_walk_cost: 0,
            death_game_deal_seat: None,
            capture_read_until: 0,
            capture_read_frame_until: None,
            voice_seek_latch: 0,
            voice_seek_drive: legaia_engine_battle_vm::battle_cd_drive::CdDrive::at(
                legaia_engine_battle_vm::battle_cd_drive::SIDE_BAND_LBA,
            ),
            voice_seek_drive_at: 0,
            sideband_dropped_in: None,
            pass_draw_frame: None,
            sm_pass_frame: None,
            surface_pass_frame: None,
            surface_pass_due: false,
            frame_start_ticks: [None; 3],
            pass_open_score_tick: None,
            pass_open_score_cycles: 0,
            anim_pass_frame: None,
            action_fx_pass_frame: None,
            summon_fx_pass_frame: None,
            anim_pass_vsyncs: 1,
            walker_sweeps_owed: 0,
            walker_pass_sweeps: 0,
            walker_mirror_deal: None,
            anim_slot_reached: false,
            cast_tick_due: false,
            draw_spawns: Vec::new(),
            draw_flashes: 0,
            in_draw_cast_tick: false,
            cast_census_drawn: false,
            arts_banner_drawn_level: None,
            hit_commit_rewalk: Vec::new(),
            ring_pushed: Vec::new(),
            cue_slices: Vec::new(),
            ring_push_frame: Vec::new(),
            anim_slice_commits: Vec::new(),
            anim_slice_roots: Vec::new(),
            anim_slice_skipped: Vec::new(),
            node_yaw_hold: Vec::new(),
            node_place_hold: Vec::new(),
            readout_trios: Vec::new(),
            record_status: Vec::new(),
            record_alive: Vec::new(),
            readout_pairs: Vec::new(),
            frame_step_seed_from: None,
            frame_step_seed_after_accum: None,
            frame_step_seed_phase: None,
            frame_step_seed_pass_phases: (0, 0),
            frame_step_seed_phase_on_entry: false,
            frame_step_seed_in_state: false,
            frame_step_seed_until: None,
            sm_pressed: 0,
            sm_ran_state: None,
            turn_gate_seat: None,
            sm_ran_frame_height: None,
            sm_ran_camera_variant: None,
            sm_ran_target_clip: None,
            sm_ran_actor: None,
            seeded_seat: None,
            defeat_sink_frame: None,
            formation_second_cleared: false,
            vram_loads: Default::default(),
            form_transition: Default::default(),
            stage_camera: None,
            stage_banner: None,
            intro_names_frames: 0,
            intro_lead_passes: 0,
            entry_load_draws: None,
            intro_completion_style: None,
            opening_first_step: None,
            load_hold: 0,
            loader_pass: None,
            loader_walk: None,
            departing_step: 0,
            auto_combo: Default::default(),
            camera: None,
            tutorial: None,
            tutorial_script: legaia_engine_battle::battle_tutorial::BattleTutorialScript::default(),
            tutorial_boxes: std::collections::VecDeque::new(),
            tutorial_standing: None,
            tutorial_standing_wait: None,
            tutorial_boxes_due: Vec::new(),
            tutorial_rewind_due: false,
            ui_strings: legaia_ui_formats::battle_ui_strings::BattleUiStrings::default(),
            spell_anim_pairs: legaia_game_tables::spell_anim_pairs::SpellAnimPairs::default(),
            spell_cam: None,
            tutorial_pending: false,
            battle_party_restore: None,
            active_formation: None,
            last_rewards: None,
            spoils_frames: 0,
            victory: None,
            loot_applied: false,
            return_mode: SceneMode::Field,
            field_camera_reseat: false,
            clip_ribbon: None,
            clip_ribbon_view: None,
            clip_ribbon_quads: None,
            clip_ribbon_link: 0.0,
            cast_ribbons: None,
            cast_ribbon_seeds: None,
            cast_ribbon_quads: None,
            cast_ribbon_links: [0.0; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
            flight_ribbons: None,
            flight_ribbon_seeds: None,
            flight_ribbon_quads: None,
            flight_ribbon_links: [0.0; legaia_engine_cast::cast_module_camera::RIBBON_CALLS],
            move_fx_streak_quads: None,
            move_fx_streak_link: 0.0,
            burn_emit_accum: 0,
            ambient_latch_hold: None,
            dim_sweep_hold: 0,
            unhide_sweep: [0; 2],
            ambient_stored: legaia_engine_battle_vm::battle_ground_grid::GRID_FAR_BASE_NEUTRAL,
            backdrop_cue: 0,
            ground_grid_drawn: true,
            art_wash_armed: false,
            stage_registration_pending: false,
            entry_fade_white: false,
            intro_rand_state: 0,
            entry_fade: None,
            stage_outdoor: false,
            message_banner: None,
            landed_banner: None,
            entry_serial: 0,
            empty_seat_ground: [(0, 0); 7],
            seed_recentre_held: false,
            arrival_spawn_anchor: None,
            capture_reseat: None,
            capture_reseat_bars: Vec::new(),
            capture_hit_rand: std::collections::VecDeque::new(),
            capture_track_coin: Vec::new(),
            capture_yaw_coin: std::collections::VecDeque::new(),
            capture_approach_yaw: None,
            capture_approach_due: false,
            capture_walk_steps: std::collections::VecDeque::new(),
            capture_band_seated: false,
        }
    }

    /// The special-battle word's Ra-Seru bit is up for this battle (the Rim
    /// Elm ambush, monster `0xAF`; see [`Self::special_word`]). The command
    /// ring refuses the Ra-Seru press on it and the battle HUD greys and
    /// crosses out the chip.
    pub fn raseru_forbidden(&self) -> bool {
        self.special_word & legaia_engine_battle_vm::battle_formulas::SPECIAL_RASERU_FORBIDDEN != 0
    }

    /// How far the level-up window and the report (or loss) window sit below
    /// their rest rows this frame, `(level_up, report)`: the raise glide the
    /// results frame starts ([`Self::result_windows_glide`]).
    pub fn result_windows_dy(&self) -> (i32, i32) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        let g = self.result_windows_glide.as_ref();
        let (a, b) = LEVEL_UP_WINDOW_SEATS_Y;
        let (c, d) = REPORT_WINDOW_SEATS_Y;
        (LogLaunch::seat_dy(g, a, b), LogLaunch::seat_dy(g, c, d))
    }

    /// [`Self::result_windows_dy`] on the smooth battle camera's phase
    /// (`carry`, `World::battle_draw_lag`): the windows rise a little every
    /// vsync with the bodies posing behind them. `carry` `0.0` is
    /// [`Self::result_windows_dy`] exactly.
    pub fn result_windows_dy_carried(&self, carry: f32) -> (i32, i32) {
        use legaia_engine_battle_vm::battle_commit_log::LogLaunch;
        let g = self.result_windows_glide.as_ref();
        let (a, b) = LEVEL_UP_WINDOW_SEATS_Y;
        let (c, d) = REPORT_WINDOW_SEATS_Y;
        (
            LogLaunch::seat_dy_carried(g, a, b, carry),
            LogLaunch::seat_dy_carried(g, c, d, carry),
        )
    }
}

/// Seat A / seat B rows of the level-up window (records `0x45..=0x4B`:
/// `y = -24` -> `14`) and of the report / loss window (`0x41` / `0x42`),
/// off the placement table. The spawner's default tail takes two rows off
/// both seats of every record (`addiu v0,v0,-0x2` at `0x801D92F4`,
/// `0x801D9368` and `0x801D93CC`): the report's `236` -> `162` glides
/// `234` -> `160`, as a running fight's glide record holds it.
const LEVEL_UP_WINDOW_SEATS_Y: (i32, i32) = (-24, 14);

const REPORT_WINDOW_SEATS_Y: (i32, i32) = (234, 160);

impl Default for BattleState {
    fn default() -> Self {
        Self::new()
    }
}

/// One active stat buff / debuff produced by a battle Magic cast.
///
/// The applied delta is the exact change written into the per-slot scalar
/// ([`crate::battle_state::BattleState::attack`] / [`crate::battle_state::BattleState::defense`] / [`crate::battle_state::BattleState::magic`]),
/// so `World::finish_battle` (or natural expiry) can revert it precisely.
/// Stats with no live-loop scalar (Accuracy / Evasion / Speed) are tracked
/// with a zero delta so the timer still expires cleanly.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct BattleBuff {
    /// Actor-table slot the buff applies to.
    pub slot: u8,
    /// Buffed stat.
    pub stat: legaia_engine_battle::spells::BuffStat,
    /// Signed delta actually written into the per-slot scalar (`0` for stats
    /// that have no live-loop scalar).
    pub applied_delta: i16,
    /// Turns remaining before the buff expires.
    pub turns: u8,
}

/// Aggregated post-battle rewards returned by `World::apply_battle_loot`.
///
/// Engines surface this as the post-battle banner ("got X XP, Y gold, level
/// up!"). The XP / gold totals reflect what was actually credited (monster
/// ids missing from the catalog don't contribute), `level_ups` carries the
/// per-character results from `World::apply_battle_xp`, and `drops`
/// carries the item ids the loot roll surfaced from each fallen monster.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct BattleRewards {
    /// The battle's summed monster EXP, before retail's 3/4 scale.
    pub xp: u32,
    /// The EXP each living member is credited - the summed EXP scaled by 3/4
    /// and ceiling-divided among the living members
    /// ([`legaia_engine_battle_vm::battle_formulas::victory_exp_per_member`]), `0`
    /// in a no-reward fight. This is the figure the result window prints:
    /// `FUN_8004E568` stores the share `s6` into `gp+0xA04` (`0x8004F684`)
    /// and hands that word to the number draw `FUN_8003563C`, so a party of
    /// three reads a third of three quarters of the pool.
    pub xp_share: u32,
    pub gold: u32,
    pub level_ups: Vec<LevelUpResult>,
    /// Item drops the post-battle loot roll surfaced: at most one entry, the
    /// item retail's victory drop roll offers
    /// ([`legaia_engine_battle_vm::battle_formulas::victory_drop_roll`]), and none
    /// when the bag already holds 99 of it.
    pub drops: Vec<u8>,
}

impl BattleState {
    /// The battle context's words and the HUD element records this state
    /// mirrors, as battle init leaves them: zero.
    ///
    /// Battle init allocates one block per fight, points the context at
    /// `base + 0x37B4` (`sw v1,-0x42dc(at)` at `0x80055EC8`, the context
    /// pointer `0x8007BD24`) and zeroes the whole block, `0x1E8D` words from
    /// `base` (`sw zero,0x0(v1)` loop at `0x80055F14..0x80055F24`). Every
    /// context word up to `+0x4280` therefore opens a fight at zero: the
    /// melee ramps `+0x6D2` / `+0x6D4`, the juggle `+0x0A`, the defeat cue
    /// cursor `+0x09`, the part-emit accumulator `+0x328`, the glide gate
    /// `+0x6B2`, the pad buffer `+0x884`. The engine keeps these on this
    /// state, which outlives the fight, so a second fight opened on the
    /// first one's: its first hit priced with the last strike's walk-in
    /// guard, its first prompt held a pass by the last pass's glide gate,
    /// its burning-body emits on the last fight's phase. The HUD glides
    /// read `None` before their first raise, as their own records say.
    ///
    /// REF: FUN_80055B6C (`0x80055E98..0x80055F24`)
    pub fn reset_context_mirrors(&mut self) {
        self.attack_ramp = 0;
        self.guard_ramp = 0;
        self.juggle = 0;
        self.party_melee_pushes = 0;
        self.defeat_cue_cursor = 0;
        self.burn_emit_accum = 0;
        self.widget_glide_return = 0;
        self.widget_glide_latch = 0;
        self.pass_glide_live = false;
        self.pass_glide_gated = false;
        self.command_pad_buffer = None;
        self.action_plaque_glide = None;
        self.target_plaque_glide = None;
        self.target_plaque_close_seat = None;
        self.target_plaque_seat = None;
        self.action_panels_glide = None;
        self.round_prompt_glide = None;
        self.ring_open_glide = None;
        self.surface_hold_glide = None;
        self.surface_step = None;
        self.target_step_pick = None;
        self.surface_step_pinned = false;
        self.arts_input_closing = None;
        self.item_menu_closing = None;
        self.spell_menu_closing = None;
        self.action_hud_wiped = false;
        self.action_hud_close = None;
        self.target_plate_cleared = false;
        self.counter_hud = None;
        self.round_armed = false;
        self.commit_exit = None;
        self.readout_bar_glide = None;
        self.spirit_gauge_glide = None;
        self.message_bar_glide = None;
        self.message_banner = None;
        self.landed_banner = None;
    }

    /// The battle-end presentation is up: the scene is still in
    /// [`SceneMode::Battle`] but the action SM no longer runs.
    pub fn battle_end_sequence_active(&self) -> bool {
        self.victory.is_some()
    }

    /// The result windows are on screen. Hosts hide the in-fight party
    /// readout behind this (retail's results frame draws neither the card
    /// nor the pill - `noa_levelup_banner`).
    pub fn battle_result_screen_active(&self) -> bool {
        self.victory.is_some_and(|v| v.results_shown())
    }

    /// Whether the post-battle spoils panel is up this frame: from the
    /// results frame through the exit while the end-of-battle sequence runs
    /// (retail's windows come down with the battle), and for the aging window
    /// a direct `finish_battle` still arms - unless the battle opened no
    /// result window or ended in a wipe, and only with rewards to show.
    ///
    /// A special battle opens no result window (`FUN_8004E568` skips
    /// `FUN_801D8DE8(0x41)` at `0x8004F614` while `_DAT_8007BAC0 != 0`), and
    /// a wipe opens the loss window instead - `last_rewards` is never
    /// cleared, so without the cause test a wipe after a win re-showed that
    /// win's spoils over the loss. The panel's content is composed above the
    /// simulation (`legaia_engine_battle_hud::battle_spoils_banner`).
    pub fn battle_spoils_window_up(&self) -> bool {
        if self.spoils_frames == 0 && !self.battle_result_screen_active() {
            return false;
        }
        if self
            .victory
            .is_some_and(|v| !v.window_opened || v.cause != BattleEndCause::MonsterWipe)
        {
            return false;
        }
        self.last_rewards.is_some()
    }
}

/// The round's confirm leaving the screen. The `Begin` confirm on `0x6E`
/// stores `ctx[+0x06] = 0xFE` and runs sub-draw step `0x24` (`12/0 14/0
/// 2B/1 2C/1 2D/1 3F/0`) or `0x29` (`12/0 14/0 3F/0`, no member left to
/// log) at `0x801D31AC..0x801D31DC`; the flee confirm on `0x32` runs step
/// `0x25` (`12/0 14/0 40/0`) at `0x801D1144..0x801D1150`. Records `0x12` and
/// `0x14` are the confirm chips' exit twins: seat A on the chips' own seats
/// `(92, 88)` / `(180, 88)`, seat B off the left and right edges
/// (`(-56, 88)` / `(328, 88)`), the left one on the gold plate (style `2`)
/// with the record-`0x10` word (`Begin` or `Escape`), the right one blue with
/// `Reselect`. Records `0x3F` / `0x40` lift the `Begin` / `Run` tab from
/// `(16, 14)` to `(16, -24)`, and the log rows ride mode `1` from their rest
/// seat to one display width left. All of it glides on one sixteen-vsync
/// step, and the `0xFE` arm's handle reset (`FUN_801D99BC` at `0x801D31E8`)
/// drains it the pass after it lands.
///
/// REF: FUN_801D0748, FUN_801D8DE8
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CommitExit {
    /// The one glide every record rides (mode `0`, seat A to seat B).
    pub glide: legaia_engine_battle_vm::battle_commit_log::LogLaunch,
    /// The flee confirm's exit (step `0x25`): the left chip reads `Escape`
    /// and the tab `Run`.
    pub escape: bool,
}
