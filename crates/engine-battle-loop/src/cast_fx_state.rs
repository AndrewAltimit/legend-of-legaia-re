//! Summon / cast-module / move-FX scene-graph state: the active summon scene, the cast stager and phase bytes, and the move-effect spawns and trails.
//!
//! One subsystem's state, held as a unit on the composite `World`.
//! Fields keep their retail provenance notes.

use std::sync::Arc;

use crate::cast_band::{PendingCast, SummonStager};

/// A capture arm's every-pass moves, read off a pass that held it: the seat
/// writes that store no position of their own, `(slot, dz, dy)` for the caster
/// and the victim, and the focus z drift. Retail's pass makes them once, scaled
/// by its step, ahead of the arm's gate, so the pass an arm hands over on moves
/// the whole step: PROT 0958's runs carry the caster `-8 s` a vsync through it.
/// The held pass's moves are the arm's own; the handing-over pass's writes also
/// carry its passing stores (a knockdown's shove), which do not repeat.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModulePassMoves {
    /// The module phase the arm ran on.
    pub phase: u8,
    /// `(slot, dz, dy)` of the caster's and the victim's writes.
    pub seats: [Option<(u8, i16, i16)>; 2],
    /// The arm's focus z drift.
    pub focus_z: i16,
    /// `(records, dx, dy)` of the arm's every-pass part walk
    /// (`CapturePartWrite`'s deltas on the axes it stores no position of).
    pub parts: Option<(&'static [u32], i16, i16)>,
}

/// Summon / cast-module / move-FX scene-graph state: the active summon scene, the cast stager and phase bytes, and the move-effect spawns and trails.
pub struct CastFxState {
    /// A module's stores into the monster records' size class `+0x1F`, by
    /// seat: a capture body's into its caster (`World::store_caster_reach`)
    /// and Iota's arm 9 into the row. They last the fight, as the record's
    /// byte does.
    pub size_class_stores: [Option<u8>; 8],
    /// [`Self::size_class_stores`] as Iota's arm 0 saved it, put back by arm
    /// `0xB` (`0x801F6B6C..0x801F6B74`, `0x801F7F98`).
    pub size_class_saved: [Option<u8>; 8],
    /// Active Seru-magic summon scene-graph, while one is playing. Spawned off
    /// the battle-action cast band (or `World::spawn_summon` for the debug
    /// path); ticked each frame through the move VM by `World::tick_summon`
    /// and drained when every part finishes. Rendered via
    /// `World::active_summon_part_draws`.
    pub active_summon: Option<legaia_engine_effects::summon::SummonScene>,
    /// Production cast-band request: a player Seru-magic cast (spell id
    /// `0x81..=0x8b`) sets `(spell_id, target world pos)` here - the engine
    /// equivalent of the retail cast band resolving the per-summon overlay
    /// (`FUN_8003EC70(id-0x79)`). The host (which has the PROT index) drains it
    /// via `World::take_pending_summon_spawn`, loads the summon overlay
    /// (extraction `PROT 903 + (id - 0x81)`), and calls `World::spawn_summon`. Kept as a
    /// host-fulfilled request because `World` is index-agnostic (same pattern
    /// as the capture-archive load).
    pub pending_summon_spawn: Option<(u8, [i16; 3])>,
    /// A creature seat the stager owes but has not requested yet: `(seat
    /// arm, spell id, spawn point)`. A module whose tick body seats its
    /// creature in a later arm (`cast_module_camera::module_seat_arm`) has
    /// it requested once its phase passes that arm.
    pub summon_seat_owed: Option<(u8, u8, [i16; 3])>,
    /// The **cast-effect pool**: the DATA half of the slot-B cast-module band
    /// (PROT 0903..0966), keyed by PROT entry. Both of PROT 0898's tick
    /// dispatchers resolve a cast into this band
    /// ([`legaia_engine_battle_vm::battle_cast_dispatch`]), and
    /// `World::spawn_cast_module_fx` stages the resolved module's spawn
    /// records. Installed once per host by the scene host (which holds the
    /// PROT index); `None` on a disc-free host, where every cast simply stages
    /// no module records.
    pub effect_pool: Option<Arc<legaia_overlay_images::cast_effect_pool::CastEffectPool>>,
    /// The engine's player-summon stager while a Seru cast is in the action
    /// SM's summon band - the body behind `BattleActionHost::summon_stager_tick`
    /// (see `crate::world::battle::cast_band`).
    pub summon_stager: Option<SummonStager>,
    /// Actor slot a host seated the summon creature at
    /// (`World::seat_summon_actor`); `None` while no creature is out.
    pub summon_actor_slot: Option<u8>,
    /// The module has let go and its creature waits for the settle state's
    /// exit to leave the stage (`World::release_summon_past_settle`).
    pub summon_release_due: bool,
    /// A module's store into the seated creature's per-channel model table
    /// (`*(node + 0x44) + 4 + channel * 4`) as `(channel, object)`: from then
    /// on the channel draws that object rather than its own, as PROT 0932's arm
    /// `0xC` and PROT 0931's tail have it.
    pub creature_channel_object: Option<(u8, u8)>,
    /// The seated creature's render-node size `+0x58`: its `summon.dat`
    /// actor record's byte `+0x1F << 5` (`lbu v1,0x1f(v1)` / `sll v1,v1,0x5`
    /// / `sh v1,0x58(v0)` in the seat installer `FUN_801F19EC`,
    /// `0x801F1DE4..0x801F1DF0`). Set by the host's seat; `None` while no
    /// creature record is known.
    pub summon_body_radius: Option<i16>,
    /// The seated creature's HP word `+0x14C`: its actor record's `+0x0C`,
    /// which the seat installer `FUN_801F19EC` has the monster seat loader
    /// copy into seat 7 (`jal 0x80054CB0` with `a1 = 4` at `0x801F1D1C`,
    /// the stores at `0x8005516C..0x8005517C`). No damage site reads it, but
    /// the pose decoder's queued-clip gate and the anim tick's natural-end
    /// step both test the word for zero. Set by the host's seat beside
    /// [`Self::summon_body_radius`]; `None` while no creature record is
    /// known.
    pub summon_hp_word: Option<u16>,
    /// A cast the action SM is carrying whose outcome is still owed - folded
    /// once, at retail's seam (`World::settle_cast_band` / the stager's
    /// strike).
    pub pending_cast: Option<PendingCast>,
    /// The resident slot-B module's **phase byte** (`ctx+0x279`) - the second
    /// phase space riding under battle phase `0x70`, driven by the module
    /// code kernels ([`legaia_engine_cast::cast_module_ticks`]) from
    /// `World::run_cast_module_code`. Zeroed when a cast is armed, exactly
    /// as retail's `0x801E4B1C` does.
    pub module_phase: u8,
    /// The spell and arm of a cast voice not yet raised: the head cue's call
    /// sits on one arm of the module's phase byte
    /// ([`legaia_engine_battle_vm::battle_cast_cue::module_head_cue_arm`]).
    pub module_voice_due: Option<(u8, u8)>,
    /// The CD drive as the resident module waits on it
    /// ([`legaia_engine_battle_vm::battle_cd_drive`]).
    pub drive: legaia_engine_battle_vm::battle_cd_drive::CdDrive,
    /// The resident module's seek and poll arms, and whether its seek has
    /// been issued this cast.
    pub drive_arms: Option<(
        legaia_engine_battle_vm::battle_cast_cue::ModuleDriveArms,
        bool,
    )>,
    /// The display frame the module last ran a pass with its drive arms on:
    /// a drive no module is stepping blocks nothing.
    pub drive_ticked_at: u64,
    /// The battle seek-ahead selector's seek to the caster's clip file, not
    /// issued yet: `FUN_8004DA00` sends it once the side-band applier stage
    /// `ctx[+0x276]` has dropped back to `0`, so it waits out the token.
    pub selector_seek: Option<u32>,
    /// The selector's seek has gone out in this cast: its latch
    /// `0x8007BDB0` holds the clip, which PROT 0903's seek arm tests.
    pub selector_seek_sent: bool,
    /// The world's tick runs the drive's vsyncs (`World::tick_cast_drive`),
    /// so no pass of the module runs one, however many a tick makes. Down for a
    /// module stepped without the world's tick.
    pub drive_vsync_done: bool,
    /// Vsyncs the seek arm's `CdlSetloc` has held the frame since the last
    /// pass closed (`World::cast_drive_blocks_frame`): that pass's frame ran
    /// over them, and its cost carries them.
    pub drive_held_vsyncs: u8,
    /// The cast's last seek on PCSX-Redux's drive
    /// (`WorldToggles::battle_pcsx_cast_drive`).
    pub pcsx_seek: Option<legaia_engine_battle_vm::battle_cd_drive::PcsxSeek>,
    /// CPU cycles the pass being priced has waited inside a module's
    /// `CdlSetloc` for the seek before it.
    pub drive_hold_cycles: u64,
    /// The head cue's call sits behind its arm's own gate as well as the
    /// drive poll (`battle_cast_cue::head_cue_waits_arm_gate`): it lands on
    /// the pass the arm's hold lets through.
    pub module_voice_gated: bool,
    /// The resident slot-B module's `ctx+0x278` scratch byte, written by
    /// three of the band's stagers.
    pub module_ctx_278: u8,
    /// The capture body took a branch with no damage site (PROT 0953's
    /// charge): the band's fold owes the cast nothing.
    pub module_skips_fold: bool,
    /// The cast's group list `0x801F6978` as a seat mask (bit `k` for
    /// monster seat `3 + k`): the action SM's prologue fills it for a
    /// whole-row cast with the monsters living as the cast opens, the
    /// caster's own seat excepted (`0x801E66B4..0x801E6770`). PROT 0929's
    /// wave divides a roll by three only for a seat on it.
    pub module_group_seats: u8,
    /// The status bits a module's hit loop ORs into a struck seat's `+0x16E`
    /// behind its damage call, held until the fold has rolled that damage:
    /// `(engine seat, bits)`. PROT 0906's Venom (`0x801F749C`, past
    /// `jal 0x801DD0AC` at `0x801F7370`) written first would weaken the
    /// defence of the roll that deals it.
    pub module_hit_status: Vec<(u8, u16)>,
    /// Spell XP the module's own hits have earned ahead of the fold: each
    /// wrapper roll runs the finisher's accrual tail (`0x801DE440`). Banked
    /// once, with the level check, when the cast folds or its fold is waived.
    pub module_hit_xp: u32,
    /// Spell XP a summon cast banked inside the band, waiting for the level
    /// check `FUN_801E70BC` that state `0x36` runs on the cast's way out
    /// (`World::run_summon_magic_level_check`): `(caster, spell id, gain)`.
    pub pending_level_check: Option<(u8, u8, u32)>,
    /// PROT 0939 arm 4's pace, armed by arm 3's pass.
    pub spore_gas_beat: legaia_engine_cast::cast_module_ticks::SporeGasBeat,
    /// PROT 0939's saved victim pair: arm 0 copies the victim's live
    /// `+0x34..+0x3B` into `0x801F7B00` (`0x801F6B70..0x801F6B94`) and every
    /// pass of arm 4 copies it back ahead of the hit (`0x801F7018..
    /// 0x801F703C`), so each hit's knockback lasts the pass it lands on.
    pub spore_gas_pin: Option<[i16; 3]>,
    /// The module's hit stages no reaction (PROT 0918's): the fold lands its
    /// HP and leaves the victim's clip alone.
    pub module_fold_quiet: bool,
    /// ... and stages nothing on a kill either (PROT 0918's arm `0x12`,
    /// whose roll lands straight on `+0x14C`): the fold leaves the victim's
    /// staged clip as it stood.
    pub module_fold_unstaged: bool,
    /// The module's closing hit stages the knockdown `+0x1F1` on every
    /// monster it lands on, a survivor with no get-up entry included (PROT
    /// 0934's, `0x801F9024..0x801F9044`).
    pub module_fold_knocks_down: bool,
    /// PROT 0954's module-resident words while its body runs
    /// ([`legaia_engine_cast::cast_fatal_decision`]).
    pub fatal_decision: Option<legaia_engine_cast::cast_fatal_decision::FatalDecisionState>,
    /// A confirm press PROT 0954's body saw on a tick of its pass that it
    /// does not run on, owed to the next pass's run (retail reads the pad
    /// edge the frame latched, once a pass).
    pub fatal_decision_confirm: bool,
    /// The outcome name PROT 0954's arm 9 put up in the move-name label
    /// (HUD element `0x4C`), until the band leaves. Read by
    /// `legaia_engine_battle_hud::battle_move_name`.
    pub fatal_banner: Option<String>,
    /// PROT 0904's ring-sweep angle, retail's `ctx+0x6D8`.
    ///
    /// Arm 12 grows it by the frame delta times `8` every tick
    /// (`0x801F7ADC..0x801F7AF0`) and gates each seat on lying inside a
    /// `+-0x30` cone about it, so it is a **rotating ray**, not a radius: the
    /// arm advances once it has passed `0x1000`, a full 12-bit turn. Reset
    /// when a cast is armed.
    pub module_ring_angle: u16,
    /// The band word `ctx[+0x6D8]` the action SM handed the stager call now
    /// running (`World::summon_band_word_in`), after its own drain; `None`
    /// outside a `0x34` / `0x35` stager call. A director's band-timer gate
    /// reads this rather than the context's pre-step copy.
    pub band_word_live: Option<i16>,
    /// Vsyncs left before the side-band applier drops its stage byte
    /// `ctx[+0x276]` (`BattleActionCtx::menu_open`) after the summon
    /// invoke `0x32` seeds it; `None` while no seed is being read
    /// ([`legaia_engine_battle_vm::battle_action::sideband_token_vsyncs`]).
    pub sideband_read_left: Option<u16>,
    /// A turn pick's seed walked on the applier's pass cadence
    /// ([`legaia_engine_battle_vm::battle_action::sideband_turn_slot_landed`]):
    /// `None` outside one, and for a summon invoke's seed, which keeps the
    /// vsync count above.
    pub sideband_turn_passes: Option<SidebandTurnPasses>,
    /// A capture harness seat: the first `summon.dat` slot's seek, in vsyncs,
    /// in place of the modelled drive's
    /// ([`legaia_engine_battle_vm::battle_action::SIDEBAND_FIRST_SLOT_SEEK_VSYNCS`]).
    /// A film recorded on another emulator's drive reads its own; no play path
    /// sets it.
    pub sideband_first_seek_seat: Option<u16>,
    /// The recording under replay was made on PCSX-Redux's recompiler, whose
    /// CD polls take a slightly smaller share of the time than the
    /// interpreter's (`grounded_cost::clip_poll_share_milli`). A harness
    /// seat; no play path sets it.
    pub recompiler_seat: bool,
    /// A capture harness seat: the vsyncs the recording's side-band stage
    /// stayed up after the summon invoke, plus one, in place of the modelled
    /// slot reads. The drive answers a slot up to three vsyncs later in some
    /// recordings than in others. No play path sets it.
    pub sideband_stage_seat: Option<u16>,
    /// A capture harness seat: the cast drive's every seek, in vsyncs, in
    /// place of the modelled law ([`legaia_engine_battle_vm::battle_cd_drive::CdDrive::seek_seat`]).
    /// A film recorded on another emulator's drive reads its own; no play
    /// path sets it.
    pub drive_seek_seat: Option<u16>,
    /// A capture harness seat: the passes that open on the capture band's
    /// `0x6E` poll in the recording, in place of the engine's
    /// `World::arm_capture_read_wait` vsync constant. A film recorded on another
    /// drive reads its own; no play path sets it.
    pub capture_read_seat: Option<u16>,
    /// A capture harness seat: the vsyncs the summon band's `0x32` waits on
    /// its module's read in the recording, in place of the hold modelled off
    /// the module's length (`battle_action::summon_invoke_drive_vsyncs`). The
    /// drive answers one pass later in some recordings of the same module. No
    /// play path sets it.
    pub summon_read_seat: Option<u8>,
    /// A capture harness seat: a capture child (the retail comparison's
    /// in-process seed and image child, a cast film, the real-PCM cast
    /// channel) replays a
    /// recorded fight whose seeds stand on the recording drive's short `0x6F`
    /// hold, so the band keeps it rather than the modelled seek
    /// (`World::arm_capture_read_wait`). No play path sets it.
    pub capture_seek_recorded: bool,
    /// PROT 0948's beam counter, retail's module word `0x801F8858`: arm 2
    /// zeroes it as it passes and the beam builder `FUN_801F726C` adds
    /// `step * 2` on every call.
    pub module_beam_counter: i32,
    /// The beam builder ran on this module tick (arm 3 calls it every tick
    /// it holds), so the frame draws its packets
    /// (`World::cross_beam_draw`).
    pub module_beam_live: bool,
    /// The Spikefish flute's flee, staged by PROT 0925's outcome arm from
    /// inside the action SM's stager call and applied to the action
    /// context after the step's write-back (`World::step_battle`):
    /// retail's arm stores `ctx[7] = 0x65` and `ctx[+0x6D8] = 0x3C` itself.
    pub module_flee: bool,
    /// PROT 0904's draw state: the beam trail ring and the packets its last
    /// tick drew (`World::theeder_draw`). Reset when a cast
    /// is armed.
    pub module_theeder: legaia_engine_cast::seru_magic_ticks::TheederFx,
    /// The battle camera the pass's module tick ran under, as
    /// `[pitch, yaw, tr x3, focus x3, roll]`: the view PROT 0904's packet
    /// routines project through (`World::theeder_draw_pose`). `None` outside
    /// the cast.
    pub module_theeder_pose: Option<[f32; 9]>,
    /// PROT 0912's crystal turn word `0x801F92AC`: zeroed on arm 3's pass,
    /// stepped down on each held pass of arm 4
    /// ([`legaia_engine_cast::cast_module_camera::freed_crystal_corners`]).
    pub module_freed_turn: i32,
    /// The monster poses PROT 0927's arm 0 saves (`0x801F9C9C` / `0x801F9CBC`)
    /// and arms 27 / 28 restore: `(engine slot, position, facing)`.
    pub module_saved_poses: Vec<(usize, [i16; 3], u16)>,
    /// PROT 0917's drop word `0x801F935E`: `trunc(victim[+0x3E] * 4 / 3)`,
    /// stored on arm 5's pass, the height the victim hangs off the creature.
    pub module_barra_drop: i16,
    /// The `+0x42` the summon creature's render node carries while it draws
    /// clipped (`0` = the floor row, `+0x42 = 1`): PROT 0927 raises `2`, so
    /// its creature is clipped by object-effect row 1.
    pub module_creature_clip_kind: u16,
    /// PROT 0927's camera-shake word `0x801F9C90`: raised by its stager
    /// arms 3 / 4, counted down by the tick's epilogue.
    pub module_shake: i32,
    /// The phase-chain arm whose damage site has landed this pass through
    /// it: the band folds a chain body's hit on the tick its arm first runs
    /// (`World::run_cast_module_code`), so a settle wait after it sees the
    /// victim react.
    pub module_hit_arm: Option<u8>,
    /// PROT 0962 `0xA4`'s debris ring, drawn ahead of the arm's hit as
    /// retail draws its sixteen `rand()`s, for the band to seat on the pass.
    /// A director's per-pass scatter ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::scatter`]).
    pub module_scatter: Option<(u32, u8)>,
    /// A director's per-pass trail, `(record, first index)`
    /// ([`legaia_engine_cast::cast_module_camera::CaptureCamArm::trail`]).
    pub module_trail: Option<(u32, u16)>,
    /// PROT 0935's rock pass, by its pass word, for the frame the host opens.
    pub module_rock_burst: Option<u8>,
    /// PROT 0964's Thunder spray records, for the frame the host opens.
    pub module_spray: Option<[u32; 2]>,
    /// The height of the last spray round seated (`sp+0x22`, `0x801F76F4`):
    /// the arm's `k = 5` cut hands the same stack trio to the shot builder as
    /// its focus, so the closing shot's focus height is this draw.
    pub module_spray_last_y: i16,
    /// PROT 0941's ring records and rot trio, for the frame the host opens.
    pub module_ring: Option<([u32; 3], [i16; 3])>,
    /// PROT 0957's arms 4 to 6 seat their scatter pairs this pass
    /// ([`legaia_engine_cast::cast_module_camera::capture::CaptureCamArm::scatter_pairs`]).
    pub module_scatter_pairs: bool,
    /// The level the same pass stores into every pooled part after its
    /// scatter (PROT 0957's arm 6, `0x801F78B8..0x801F78E4`): the pairs it
    /// seated ahead of that loop take it too.
    pub module_scatter_level: Option<u16>,
    /// The `y` the last scatter pair drew, the stack word PROT 0957's arm 5
    /// hands its ribbons as their height.
    pub module_scatter_y: i16,
    /// This pass's ribbons take that height.
    pub module_ribbons_on_scatter_y: bool,
    /// The pass's scatter and ribbons were already dealt ahead of the hit
    /// that lands on it (PROT 0957's arm 5 draws both before its
    /// `FUN_801DD4B0`), so the arm's later stage only takes their height.
    pub module_storm_dealt: bool,
    pub module_debris: Vec<legaia_engine_cast::cast_module_camera::ModuleSpawn>,
    /// The held arm's [`Self::module_debris`] is seated from the pass's last
    /// module tick (`CaptureCamArm::spawns_at_pass_end`).
    pub module_debris_at_pass_end: bool,
    /// The held arm's [`Self::module_debris`] is one call's spawn made with
    /// a hit (PROT 0939's burst, `0x801F70C8`), so it is seated on the tick
    /// the hit lands, whichever tick of its pass that is.
    pub module_debris_with_hit: bool,
    /// The caster height this pass's arm spawns stand on, where the arm
    /// moves the caster after its calls
    /// (`CaptureCamArm::spawn_caster_y`); taken by the pass's staging.
    pub module_spawn_caster_y: Option<i16>,
    /// PROT 0922's rumble alternation word `0x801FA0BC`, bumped by its arms
    /// 14 and 15 (`cast_module_rumble::RumbleStore::PueraAlternate`).
    pub module_rumble_alternate: u32,
    /// PROT 0929's word `0x801F9A84`: set on arm 9's pass, it turns on the
    /// tail that pans the scanline backdrop with the camera
    /// ([`legaia_engine_cast::cast_module_camera::mule_backdrop_origin`]).
    pub module_mule_backdrop_follow: bool,
    /// PROT 0928's sky words `0x801FA0D4..0x801FA0DC`, which its tick
    /// epilogue turns into the scanline wash's sample origin and the planet's
    /// roll on every pass ([`legaia_engine_cast::cast_module_camera::PalmaSky`]).
    pub module_palma_sky: legaia_engine_cast::cast_module_camera::PalmaSky,
    /// Whether PROT 0928's tick opened this module pass, so the pass's end
    /// stores the sky's origin off the camera it leaves
    /// (`World::store_palma_sky_origin`).
    pub module_palma_pass: bool,
    /// Ticks the current arm has held on its settle wait
    /// (`cast_module_ticks::ChainSettle`), bounded by
    /// `cast_fatal_decision::SETTLE_TICK_LIMIT`.
    pub module_settle_ticks: u16,
    /// PROT 0907 (Nighto)'s kill / confuse / resist verdict for the resident
    /// cast, decided **once**.
    ///
    /// Retail draws both rolls in arm `0` and parks them in the module's own
    /// words `0x801F8534` / `0x801F853C` (`0x801F6B50` / `0x801F6C28`), so the
    /// outcome is settled the frame the cast starts and arm 13 only reads it.
    /// The port keeps that shape: the band rolls on the first tick of a `0x85`
    /// cast and holds the verdict here for every later frame, instead of
    /// re-rolling per frame (which would make a resist flicker into a kill).
    /// `None` while no Nighto cast is resident.
    pub module_nighto_outcome: Option<legaia_engine_cast::seru_magic_ticks::NightoOutcome>,
    /// The target code the caster still held when its module's closing arm
    /// framed the way out, on a module that restores the byte behind the
    /// framing: PROT 0904's arm `0xFF` calls case 8 on the caster (`jal
    /// 0x801D5854` at `0x801F80E4`) with `+0x1DD` on the row code `9`, then
    /// puts the victim back (`0x801F8124`). Case 8 frames the caster alone on
    /// a row code, so the exit reads this and not the restored byte.
    pub module_exit_target: Option<u8>,
    /// What the resident cast's own call to the side-effect stager
    /// (`FUN_801F3D3C`) decided: `None` until the module makes it, then the
    /// staged kind and percent, or `Some(None)` when nothing staged. The
    /// cast's fold takes it.
    pub module_side_effect:
        Option<Option<(legaia_game_tables::seru_side_effect::SideEffectKind, u8)>>,
    /// The move VM's op-`0x20` calls a resident module's parts made since
    /// the module's last tick - `(*gp[0x714])(actor, op[1], op[2])`, the
    /// module's own `0x801F6734` stager row - as `(arm, what the stager reads
    /// off the calling part)`. The band drains them into the module's stager
    /// (`World::run_cast_module_code`); PROT 0909's phase rendezvous are two
    /// of them.
    pub module_stager_calls: Vec<(u8, legaia_engine_cast::cast_module_ticks::StagerCaller)>,
    /// How many op-`0x20` calls have reached a module's stager arm
    /// (wrapping): the ones `World::run_part_stager_calls` drains, and PROT
    /// 0925's, whose arm runs inside the calling part's step. Nothing in the
    /// engine reads it: it is the observable a reach ladder holds its casts
    /// to, since a stager arm that seats nothing new looks the same as one
    /// that never ran.
    pub stager_arm_calls_run: u32,
    /// PROT 0917's stager counter word `0x801F9364`
    /// ([`legaia_engine_cast::cast_module_ticks::BARRA_STAGER_COUNTER`]),
    /// `0` in the image the band pages in for each cast.
    pub module_barra_counter: u16,
    /// PROT 0906's record `0x801F7B80` calls into its stager with arms
    /// `0..=2` (the flash pair, the creature shown, the phase release), kept
    /// here from the part tick for the module's next tick, and the module
    /// ticks phase 5 has waited on the part's release.
    pub module_gizam_calls: Vec<u8>,
    /// The rain call this pass's draw tick owes ([`RainCall`]).
    pub module_rain_due: Option<RainCall>,
    /// The seats PROT 0966's stager sweeps hit on their caller's frame, kept
    /// for the module's next tick to report (the popups and cues come up a
    /// battle frame behind the HP write, as retail's do).
    pub module_esm_hits: Vec<legaia_engine_cast::cast_module_ticks::AoeHit>,
    pub module_gizam_waited: i32,
    /// PROT 0917's backdrop scroll words `0x801F9360` (`u`) and
    /// `0x801F9362` (`v`), which its tick epilogue turns into the scanline
    /// wash's sample origin `ctx[+0x285]` / `+0x286` on every busy pass
    /// (`World::barra_backdrop_scroll`); arm 0 zeroes both.
    pub module_barra_scroll: (u16, u16),
    /// PROT 0942 `0xAA`'s party swirl: the words `0x801F88B8` (the pull) and
    /// `0x801F88BC` (the spin), and each party seat's plane pair arm 2 copied
    /// into `0x801F88C4 + 8 * seat` (`World::dark_typhoon_party_swirl`).
    pub dark_typhoon_swirl: (i32, i32),
    pub dark_typhoon_marks: [(i16, i16); 4],
    /// The cast module whose code ran last (`World::run_cast_module_code`),
    /// whose stager an op-`0x20` call reaches; `None` until a cast's first
    /// tick.
    pub module_running_entry: Option<u32>,
    /// The capture body whose arms seat per arm, as the band last ran it
    /// (`World::capture_per_arm_entry`). Kept once the band leaves `0x70`:
    /// the stager pointer `gp[+0x714]` stays the module's until the next
    /// cast pages another image, so a part still live calls it.
    pub module_per_arm_entry: Option<u32>,
    /// PROT 0925's stager words `0x801F8014` / `0x801F8018`
    /// ([`legaia_engine_cast::cast_module_ticks::SpikefishStagerWords`]).
    pub module_spikefish_words: legaia_engine_cast::cast_module_ticks::SpikefishStagerWords,
    /// PROT 0934's stager word `0x801FA410`
    /// ([`legaia_engine_cast::cast_module_ticks::OZMA_STAGER_WORD`]).
    pub module_ozma_word: i32,
    /// PROT 0934's hit threshold `0x801FA408` on arm `0x18`.
    pub module_ozma_ladder: i32,
    /// PROT 0934's spray offsets for this pass, drawn at the arm's head
    /// (`rand() % 0x101 - 0x80`, x then y for each of its three records) and
    /// stored last first, so the ladder's rolls draw after them.
    pub module_ozma_spray: Vec<i16>,
    /// PROT 0915's spin word `0x801F8150`.
    pub module_mushura_spin: i32,
    /// The top of PROT 0919's clip row, `0x8008401E`.
    pub module_spoon_clip: i16,
    /// PROT 0922's height deal (`0x801FA0D0`), which arm 19 draws and arm 23
    /// reads again.
    pub module_puera_deal: [u8; 24],
    /// PROT 0915's chase target `0x801F8154`, an engine slot.
    pub module_mushura_target: u8,
    /// PROT 0915's chase target as retail's seat (`3..=6`), for a draw that
    /// lands on a seat the engine seats nobody in.
    pub module_mushura_retail_seat: u8,
    /// PROT 0929's row wave front `0x801F9AC8`: arm 15's pass seats it at
    /// `-0x100` and arm 16 walks it toward the row.
    pub module_mule_front: i32,
    /// PROT 0933's orbit words: the speed `0x801F93C0` and the angle
    /// `0x801F93C4`.
    pub module_terra_orbit: (i32, i32),
    /// PROT 0932's pass word `0x801F8F1C`, bumped once a pass.
    pub module_meta_tail: u32,
    /// PROT 0932's tail lift (`+0x36` off the idle creature's node cursor,
    /// `0x801F83A4..0x801F83C0`) on the pass it ran, held for the seat-pass
    /// writes: on arm 4's leaving pass the installer that seats the
    /// creature runs ahead of the tail in retail, while a host seats it
    /// after the band's pass.
    pub module_meta_lift: Option<i16>,
    /// Seats a stager arm run inside its caller's op-`0x20` step decided
    /// (PROT 0925's, which writes into its caller), for the band to seat on
    /// the module's next tick, each with whether the part walk reaches it
    /// (`SummonScene::seat_walk`).
    pub module_stager_seats: Vec<(legaia_engine_cast::cast_module_ticks::StagerSpawn, bool)>,
    /// The clocks of PROT 0909's stager-calling records the host did not
    /// seat, as `(record, stager arm, frames left)`
    /// ([`legaia_engine_cast::cast_module_camera::VIGURO_STAGER_CALLERS`]).
    /// Armed on the pass whose arm spawns the record and dropped when the
    /// record is seated as a part, which then makes the call itself.
    pub module_record_clocks: Vec<(u32, u8, u16)>,
    // --- the fourteen trampoline arms ---
    /// The `+0x1DD` value PROT 0940's split arm displaced off the caster,
    /// which the module keeps in its own image word `0x801F8658` until the
    /// `0xFF` arm puts it back
    /// ([`legaia_engine_cast::cast_arm_ticks::glare_divide_split_tick`]).
    /// `None` outside that choreography.
    pub module_split_saved_target: Option<u8>,
    /// PROT 0910 (Swordie)'s per-slash progress words, hit counter, settle
    /// countdown and `ctx[+0x6D8]` arm timer
    /// ([`legaia_engine_cast::seru_magic_ticks::SwordieSlashes`]) - the module
    /// image's own words in retail, so a fresh cast starts them at zero.
    pub module_swordie: legaia_engine_cast::seru_magic_ticks::SwordieSlashes,
    /// PROT 0920 (Slippery)'s Deadly Rain: its records, budget and colour
    /// words and the streaks its last call drew ([`ModuleRain`]).
    pub module_rain: ModuleRain,
    /// PROT 0911 (Orb)'s module words the port keeps ([`ModuleOrb`]).
    pub module_orb: ModuleOrb,
    /// The settle countdown word PROT 0909 / 0911 / 0912 / 0913 arm after
    /// their hit and drain before they write `0xFF`
    /// (`legaia_engine_cast::seru_magic_ticks::SETTLE_DRAIN_PER_TICK`).
    pub module_settle_countdown: i32,
    /// PROT 0913 (Nova)'s sixteen whirlwind-ring yaws, drawn off `rand()` on
    /// arm `0x0D`'s pass (`0x801F7BBC`) and stored into the rings once they
    /// are seated.
    pub nova_ring_yaws: Option<[i16; 16]>,
    /// The plane pairs PROT 0913's last ring jitter put the sixteen rings on,
    /// held until the rings are seated: arm `0x0E` jitters on the pass after
    /// arm `0x0D`'s seat, which the port's director hands over a tick late.
    pub nova_ring_places: Option<[(i16, i16); 16]>,
    /// The resident player-Seru module's camera-arm state: its countdown
    /// word and the creature seat as the module placed it
    /// ([`legaia_engine_cast::cast_module_camera`]). Module-image words in
    /// retail, so a fresh cast starts them at zero.
    pub module_cam: legaia_engine_cast::cast_module_camera::ModuleCamState,
    /// The resident module's presentation-hook state: the colour-wash block
    /// `ctx[+0x27A..]`, the armed wash its last tick armed, and which arm's
    /// once-per-arm calls have fired
    /// (`crate::world::battle::cast_band::presentation`). Reset when a cast
    /// is armed.
    pub module_pres: crate::module_presentation::ModulePresentation,
    /// The fade template block `0x801C9070` as the last fade spawn left it.
    /// Every battle fade writes its template there before `FUN_80024E80`,
    /// and nothing clears it, so a template word an arm does not store
    /// carries the last writer's value: PROT 0914's arm 13 stores no end
    /// blue (`0x801F7670..0x801F76D4`) and its two fades end on arm 11's
    /// `64`. `None` until a battle fade has been spawned.
    pub fade_block: Option<legaia_engine_system::fade::FadeTemplate>,
    /// The action id whose **capture-band** module is resident, i.e. the one
    /// battle phase `0x70` re-enters every frame through `FUN_801F2160`.
    ///
    /// Armed at the pager seam (`BattleActionHost::load_capture_archive`,
    /// retail's `0x6E` arm) and cleared when the band's hold ends. `None`
    /// means no capture module is paged in and
    /// `World::capture_stager_tick` reports "not busy" - which is what a
    /// disc-free host, or any cast that is not capture-class, sees.
    pub capture_spell: Option<u8>,
    /// The caster's point the pager read for a capture module whose records
    /// go in whole, seated on the band's first `0x70` tick
    /// (`World::capture_stager_tick`): the module's arms
    /// spawn them, and the first arm runs on the first `0x70` frame, never
    /// through `0x6E` / `0x6F`.
    pub capture_fx_pending: Option<[i16; 3]>,
    /// A capture body's own pass counter (PROT 0940's `0x801F8650`): bumped
    /// once a pass by the arms that spawn on it
    /// ([`legaia_engine_cast::cast_module_camera::capture_arm_counted`]).
    pub module_pass_counter: u32,
    /// The display frame a capture director last stepped a once-a-pass
    /// word on ([`legaia_engine_cast::cast_module_camera::ModuleCamState::opens_pass`]):
    /// under the frame cadence the module runs a pass's ticks back to back
    /// on one display frame, and only the first opens it.
    pub capture_pass_mark: Option<u64>,
    /// On the per-vsync cadence: the module's last tick handed its phase
    /// over, and the next arm waits for the tick that opens the next battle
    /// frame (`World::module_pass`).
    pub module_handover_waits: bool,
    /// The module tick is not the first of its pass: a pass runs a frame
    /// step of one-vsync ticks (`World::module_pass`), and what an arm does
    /// once a pass, such as a per-pass spawn call, runs on the first alone.
    pub module_pass_repeat: bool,
    /// What is left of the Spirit-gauge budget PROT 0938's Chaos Breath sweep
    /// armed (`0x32` when it hit a seat, `0x801F7880`): arm 3 spends it out of
    /// the caster's gauge as its word drains.
    pub breath_gauge_budget: u16,
    /// The camera-global drift the newest module tick wrote (each tick's
    /// own, cleared before it runs). An arm that hands over mid-pass owes the
    /// rest of the pass's drift (`World::module_pass`).
    pub module_tick_drift: Option<legaia_engine_cast::cast_module_camera::CaptureDrift>,
    /// The drift of a tick whose one-frame shot stands over it: the camera
    /// owes nothing more of it, but a backdrop origin the module's tail stores
    /// ahead of the shot reads its whole pass (`World::module_pass`).
    pub module_tick_cut_drift: Option<legaia_engine_cast::cast_module_camera::CaptureDrift>,
    /// The camera-global nudge the newest module tick wrote
    /// ([`legaia_engine_cast::cast_module_camera::ModuleNudge`], cleared
    /// before each tick): an arm whose nudge sits ahead of its gate drifts
    /// on its passing pass too, so a hand-over mid-pass owes the rest
    /// (`World::module_pass`).
    pub module_tick_nudge: Option<legaia_engine_cast::cast_module_camera::ModuleNudge>,
    /// The pitch `+0x44` the newest module tick added to the summon creature
    /// (`0` before each tick), owed the same way: PROT 0928's arms `0xB` and
    /// `0xC` tip the crystal ahead of their gates (`0x801F7C54..0x801F7C60`).
    pub module_tick_creature_pitch: u16,
    /// The newest module tick's rate part when its drift lands a stored value
    /// ([`legaia_engine_cast::cast_module_camera::ArmDirection::rest_drift`]):
    /// what the rest of a handing-over pass repeats in place of the drift.
    pub module_tick_rest: Option<Option<legaia_engine_cast::cast_module_camera::CaptureDrift>>,
    /// The standing party seats as a monster's module pass opened, which its
    /// per-seat spawns read: a hit loop seats its records on each member
    /// ahead of that member's damage (Neo Star Slash,
    /// `0x801F721C..0x801F7280`), so one the hit fells still gets them, at
    /// the heading from before it.
    pub module_pass_party: Option<[Option<legaia_engine_cast::cast_module_camera::ModuleSeat>; 3]>,
    /// A clip that carries the solo byte committed during this module pass.
    /// Retail commits behind the pass, so the bystander sweep reads every
    /// store the arm makes; the engine commits a bumped stage inside the
    /// pass and runs the sweep again at its end.
    pub module_solo_commit: bool,
    /// The newest module tick's pose stores and shot when its director runs
    /// retail's drift-first order (drift, stores, shot): the rest of a
    /// handing-over pass's drift lands ahead of them, so `World::module_pass`
    /// stores and arms them again after it.
    /// The seats (bit per slot) whose `+0x1DC` bump the newest module tick
    /// committed at once (`World::write_cast_actor_state`). Retail commits it
    /// in the anim tick after the action SM, so a rate the arm stores in the
    /// same pass still meets the commit's decay (`0x8004B080`).
    pub module_bump_commits: u8,
    /// The seats (bit per slot) whose `+0x1DC` bump waits on the anim tick:
    /// the tick skips a seat whose node colour word `+0x74` latched zero
    /// (`0x800474D4..0x800474E0`), so the bit stays up until a draw at view
    /// depth `0xA1` or deeper refreshes the word and the tick runs again
    /// (`World::write_cast_actor_state`, `World::tick_battle_animations`).
    pub module_bump_deferred: u8,
    pub module_tick_after_drift: Option<(
        Option<legaia_engine_cast::cast_module_camera::CapturePoseSet>,
        Option<legaia_engine_battle_vm::battle_cam_script::ModuleShot>,
    )>,
    /// The every-pass seat moves and focus drift of the newest module tick
    /// that held its arm ([`ModulePassMoves`]). An arm that hands over
    /// mid-pass owes the rest of the pass's moves as it owes its drift
    /// (`World::module_pass`).
    pub module_held_moves: Option<ModulePassMoves>,
    /// The caster's seat as the pass's opening module tick found it, for an
    /// arm whose case 6 frames ahead of its own seat writes
    /// (`CaptureCamArm::follow_ahead_of_writes`): the pass's later ticks run
    /// on the seat the first one turned, where retail's one call per pass
    /// never sees it.
    pub module_follow_seat: Option<legaia_engine_cast::cast_module_camera::ModuleSeat>,
    /// The caster's clip stages the resident capture-class body owes and its
    /// port does not write ([`legaia_engine_cast::cast_module_ticks::CAPTURE_CASTER_STAGES`]),
    /// replayed at the head of the band by
    /// `World::capture_stager_tick`. `None` once played out,
    /// or for a body that stages nothing on its caster.
    pub caster_stages: Option<crate::cast_band::CasterStageRun>,
    /// Production battle-FX request for a **non-summon** move: a spell cast or
    /// enemy special whose move-power record carries a spawnable effect list
    /// sets `(move_id, target world pos)` here (see `World::request_move_fx_spawn`).
    /// The host drains it via `World::take_pending_move_fx_spawn` and calls
    /// `World::spawn_move_fx` (which reads the retained PROT 0898 overlay).
    /// The sibling of [`pending_summon_spawn`](crate::cast_fx_state::CastFxState::pending_summon_spawn) for
    /// the move-FX (rather than summon-creature) render path.
    pub pending_move_fx_spawn: Option<(u8, [i16; 3])>,
    /// Active battle move-power effect-FX scene-graph, while one is playing. A
    /// move's `0x01..=0x63` on-contact / launch effect-list entries spawn the
    /// `0x801f6324` prototype records (summon-format move-VM parts) through the
    /// same machinery as a summon - `World::spawn_move_fx` seeds it,
    /// `World::tick_move_fx` advances it, `World::active_move_fx_part_draws`
    /// renders it. Separate from [`active_summon`](crate::cast_fx_state::CastFxState::active_summon) so a
    /// move's FX and a summon don't clobber each other.
    pub active_move_fx: Option<legaia_engine_effects::summon::SummonScene>,
    /// Live battle **effect-script** table-form scenes - one small
    /// `0x801F6324`-prototype scene-graph per table-form record the per-actor
    /// effect-script walk spawned (`World::spawn_action_table_effect`,
    /// retail `FUN_801DEA50` -> `FUN_80050ED4`). Retail allocates these from
    /// the same `0x60`-slot effect-actor pool as everything else; the engine
    /// keeps them in their own small list (capped) so concurrent records
    /// don't clobber [`crate::cast_fx_state::CastFxState::active_move_fx`]. Ticked by
    /// `World::tick_move_fx`; drawn through
    /// `World::active_move_fx_part_draws`.
    pub active_action_fx: Vec<legaia_engine_effects::summon::SummonScene>,
    /// Cort's **Mystic Shield** effect: the sphere `0x80078644` (part `0`,
    /// the handle retail keeps in `_DAT_8007BD84`) and its texture scroller
    /// `0x80078720` (part `1`), both SCUS-resident records PROT 0940's arm 4
    /// seats on the first monster seat. It outlives the cast that raised it
    /// (the sphere's program loops), so it has a seat of its own rather than
    /// riding [`Self::active_summon`], which the next action retires. Posed
    /// every frame and broken by `World::tick_mystic_shield`.
    pub mystic_shield_fx: Option<legaia_engine_effects::summon::SummonScene>,
    /// The boss-stage arrival's two SCUS effect trees (PROT 0968's hand-back,
    /// [`legaia_engine_battle::battle_stage_module::ARRIVAL_EFFECT_TREES`]):
    /// the flesh texel scroller and the CLUT `(32, 479)` hue cycler. Both
    /// programs loop, so like [`Self::mystic_shield_fx`] they have a seat of
    /// their own for the rest of the fight. Seated by
    /// `World::seat_stage_effect_tree`; the arrival's own
    /// in-image spawn records (PROT 0968's crystal columns, scroller and
    /// trail) seat into it ahead of them and retire by their own programs,
    /// and its draw-kind-4 parts draw with the other effect scenes'
    /// (`World::active_effect_kind4_draws`).
    pub stage_fx: Option<legaia_engine_effects::summon::SummonScene>,
    /// The trail / afterimage GP0 texpage word (`0x7700 + id`) for the active
    /// move-FX scene, set by `World::spawn_move_fx` from the move record's
    /// `+0x0b` field and cleared when the scene drains. Surfaced via
    /// [`crate::cast_fx_state::CastFxState::move_fx_trail_texpage`] for the render layer's streak
    /// pass - the trail id this carries is what
    /// `legaia_render_kernels::afterimage::build_afterimage_quad` (the ported
    /// `FUN_801e1ab0`) turns into the jittered semi-transparent quad.
    pub move_fx_trail_texpage: Option<u16>,
    /// The battle context's move-FX projection block, installed by the action
    /// effect script's terminator (`ctx[+0x1014]` / `+0x6C6` / `+0x24E` /
    /// `+0x1144`; see [`legaia_engine_effects::action_effect_script::MoveFxStreak`]). Read by
    /// [`crate::cast_fx_state::CastFxState::move_fx_streak`]; the render layer projects the afterimage
    /// streak's billboard from its launch point + half-width.
    pub move_fx_streak: legaia_engine_effects::action_effect_script::MoveFxStreak,
    /// The four homing slots the same terminator seeds and
    /// `World::tick_homing_slots` flies (`ctx[+0x24E..]` / `+0x252..` /
    /// `+0x1144..`; [`legaia_engine_effects::action_effect_script::HomingSlots`]).
    pub homing: legaia_engine_effects::action_effect_script::HomingSlots,
    /// Set by a cast's fold when it leaves the move's effect lists to the
    /// homing flight its caster's terminator is about to seed; taken by that
    /// seed (`World::seed_homing_slots`).
    pub homing_takes_lists: bool,
    /// The caster whose homing flight took the move's effect lists ahead of
    /// its cast's fold - a terminator that seeded the flight before the fold
    /// ran (an enemy Tail Fire, `battle_gimard_tail_fire_b`). The fold reads
    /// it and leaves the lists to the flight; cleared on the next action
    /// seed (`0x0C`).
    pub homing_holds_lists: Option<u8>,
    /// The text a directed summon module's arm last put up
    /// ([`legaia_engine_cast::cast_module_camera::ModuleCaption`]), cleared at
    /// the band's `0x37` exit. Read by `legaia_engine_battle_hud::battle_move_name`.
    pub module_caption: Option<legaia_engine_cast::cast_module_camera::ModuleCaption>,
    /// Pending move-FX sound cue id (`+0x0d`), set by `World::spawn_move_fx`
    /// when the move carries a non-zero cue. The host drains it via
    /// `World::take_pending_move_fx_cue` and routes it through
    /// `legaia_engine_audio::classify_cue` → the SFX ring / voice trigger
    /// (the retail `FUN_8004fcc8` dispatch). Same host-fulfilled-request shape
    /// as [`pending_summon_spawn`](crate::cast_fx_state::CastFxState::pending_summon_spawn).
    pub pending_move_fx_cue: Option<u8>,
    /// The move-VM actors the effect spawner `FUN_801DFDF0` seats ahead of
    /// effect ids `4` / `0x13` (`0x801DFE60..0x801DFE88`): the trigger record
    /// VA (`0x801F5D90` / `0x801F5CF8`), the spawn position and the angle it
    /// hands `FUN_80050ED4` as `rot[1]`. Queued by the effect host and seated
    /// by `World::flush_battle_bursts`.
    ///
    /// The last field is whether the same pass seats another part node behind
    /// the trigger ([`PendingBurst::reached`]).
    pub pending_burst_triggers: Vec<(u32, [i16; 3], u16, bool)>,
    /// The scenes of `active_action_fx` a hit's burst seated inside this
    /// tick's anim pass (`WorldToggles::battle_burst_spawn_order`). Their seat
    /// gave them the frame's part tick, so the tick's own tail passes them by.
    pub bursts_seated_in_pass: std::ops::Range<usize>,
    /// Move-VM op `0x17` calls a part made this step - the battle-overlay
    /// escape `FUN_801F30C4(actor, mode)`, with the parent's position, rotation
    /// trio and `+0x72` scale - run by `World::flush_battle_bursts`.
    pub pending_bursts: Vec<PendingBurst>,
}

/// One queued move-VM op-`0x17` call ([`CastFxState::pending_bursts`]).
/// PROT 0920's (Slippery) **Deadly Rain** state: the module's own words in
/// retail, so a fresh cast starts them at zero.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleRain {
    /// The `0x400` rain records at `*(0x801F8448)`.
    pub drops: legaia_render_kernels::cast_rain::DeadlyRain,
    /// `_DAT_8007BDC0` - the spawn odds, and the draw tick's gate on the rain
    /// routine (`0` = not called).
    pub budget: i32,
    /// `0x801F8444` - the streak colour.
    pub colour: u32,
    /// What the routine's last call drew and spawned.
    pub frame: legaia_render_kernels::cast_rain::RainFrame,
}

/// One owed call of PROT 0920's rain routine, with what it reads as the
/// module's pass leaves it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RainCall {
    /// The frame step `*(0x1F800393)`.
    pub rate: u8,
    /// The creature's heading.
    pub facing: u16,
}

/// PROT 0911 (Orb)'s words: the opening star swarm's per-star offsets
/// (`0x801F8560`, eight bytes a star) and the creature seat arm 5's pass
/// wrote, held for the tick its cut lands on. Module-image words in retail,
/// so a fresh cast starts them empty.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ModuleOrb {
    /// Star `i`'s `(x, y, z)` offset, in seating order.
    pub star_offsets: Vec<[i16; 3]>,
    /// The creature's `(x, y, z)` after arm 5's step and lift, not yet on
    /// the actor.
    pub deferred_seat: Option<[i16; 3]>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PendingBurst {
    pub mode: u32,
    pub pos: [i16; 3],
    pub rot: [i16; 3],
    pub scale: u16,
    /// Whether the frame's part-list walk had a node after the calling part
    /// when the op ran (its `ActorState::walk_successor`): the seater `FUN_80021B04`
    /// appends each child at the list's tail, so the walk reaches the twelve
    /// children on the same frame only when this is set. A trigger seated
    /// last is the tail, and its children take their first part tick a frame
    /// after the seat.
    pub reached: bool,
}

impl CastFxState {
    pub fn new() -> Self {
        Self {
            active_summon: None,
            pending_summon_spawn: None,
            summon_seat_owed: None,
            effect_pool: None,
            summon_stager: None,
            summon_actor_slot: None,
            summon_release_due: false,
            creature_channel_object: None,
            summon_body_radius: None,
            summon_hp_word: None,
            pending_cast: None,
            module_phase: 0,
            module_voice_due: None,
            drive: Default::default(),
            drive_arms: None,
            drive_ticked_at: 0,
            selector_seek: None,
            selector_seek_sent: false,
            drive_vsync_done: false,
            drive_held_vsyncs: 0,
            pcsx_seek: None,
            drive_hold_cycles: 0,
            module_voice_gated: false,
            module_ctx_278: 0,
            module_skips_fold: false,
            module_group_seats: 0,
            module_hit_status: Vec::new(),
            module_hit_xp: 0,
            pending_level_check: None,
            spore_gas_beat: Default::default(),
            spore_gas_pin: None,
            module_fold_quiet: false,
            module_fold_unstaged: false,
            module_fold_knocks_down: false,
            fatal_decision: None,
            fatal_decision_confirm: false,
            fatal_banner: None,
            module_ring_angle: 0,
            band_word_live: None,
            sideband_read_left: None,
            sideband_turn_passes: None,
            sideband_first_seek_seat: None,
            recompiler_seat: false,
            sideband_stage_seat: None,
            drive_seek_seat: None,
            capture_read_seat: None,
            summon_read_seat: None,
            capture_seek_recorded: false,
            module_beam_counter: 0,
            module_beam_live: false,
            module_flee: false,
            module_theeder: Default::default(),
            module_theeder_pose: None,
            module_freed_turn: 0,
            module_saved_poses: Vec::new(),
            module_barra_drop: 0,
            module_creature_clip_kind: 0,
            module_shake: 0,
            module_hit_arm: None,
            module_scatter: None,
            module_trail: None,
            module_rock_burst: None,
            module_spray: None,
            module_spray_last_y: 0,
            module_ring: None,
            module_scatter_pairs: false,
            module_scatter_level: None,
            module_scatter_y: 0,
            module_ribbons_on_scatter_y: false,
            module_storm_dealt: false,
            module_debris: Vec::new(),
            module_debris_at_pass_end: false,
            module_debris_with_hit: false,
            module_spawn_caster_y: None,
            module_palma_sky: Default::default(),
            module_palma_pass: false,
            module_rumble_alternate: 0,
            module_mule_backdrop_follow: false,
            module_settle_ticks: 0,
            module_nighto_outcome: None,
            module_exit_target: None,
            module_side_effect: None,
            module_stager_calls: Vec::new(),
            stager_arm_calls_run: 0,
            module_barra_counter: 0,
            module_gizam_calls: Vec::new(),
            module_rain_due: None,
            module_esm_hits: Vec::new(),
            module_gizam_waited: 0,
            module_barra_scroll: (0, 0),
            dark_typhoon_swirl: (0, 0),
            dark_typhoon_marks: [(0, 0); 4],
            module_running_entry: None,
            module_per_arm_entry: None,
            module_spikefish_words: Default::default(),
            module_ozma_word: 0,
            module_ozma_ladder: 0,
            module_ozma_spray: Vec::new(),
            module_mushura_spin: 0,
            module_spoon_clip: 0,
            module_puera_deal: [0; 24],
            module_mushura_target: 0,
            module_mushura_retail_seat: 0,
            module_mule_front: 0,
            module_terra_orbit: (0, 0),
            module_meta_tail: 0,
            module_meta_lift: None,
            module_stager_seats: Vec::new(),
            module_record_clocks: Vec::new(),
            module_split_saved_target: None,
            module_swordie: Default::default(),
            module_rain: Default::default(),
            module_orb: Default::default(),
            module_settle_countdown: 0,
            nova_ring_yaws: None,
            nova_ring_places: None,
            module_cam: Default::default(),
            module_pres: Default::default(),
            fade_block: None,
            capture_spell: None,
            capture_fx_pending: None,
            module_pass_counter: 0,
            capture_pass_mark: None,
            module_handover_waits: false,
            module_pass_repeat: false,
            breath_gauge_budget: 0,
            module_tick_drift: None,
            module_tick_cut_drift: None,
            module_tick_nudge: None,
            module_tick_creature_pitch: 0,
            module_tick_rest: None,
            module_tick_after_drift: None,
            module_follow_seat: None,
            module_bump_commits: 0,
            module_pass_party: None,
            module_solo_commit: false,
            module_bump_deferred: 0,
            module_held_moves: None,
            caster_stages: None,
            size_class_stores: [None; 8],
            size_class_saved: [None; 8],
            pending_move_fx_spawn: None,
            active_move_fx: None,
            active_action_fx: Vec::new(),
            mystic_shield_fx: None,
            stage_fx: None,
            move_fx_trail_texpage: None,
            move_fx_streak: Default::default(),
            homing: Default::default(),
            homing_takes_lists: false,
            homing_holds_lists: None,
            module_caption: None,
            pending_move_fx_cue: None,
            pending_burst_triggers: Vec::new(),
            bursts_seated_in_pass: 0..0,
            pending_bursts: Vec::new(),
        }
    }
}

impl Default for CastFxState {
    fn default() -> Self {
        Self::new()
    }
}

/// Where the side-band applier `FUN_801F12D0` stands in a turn pick's or a
/// summon invoke's seed, on battle-pass start ticks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct SidebandTurnPasses {
    /// Slots still to land, this one included.
    pub slots_left: u8,
    /// Whether a CD-XA clip held the drive word `0x8007BC20` at the start of
    /// the last pass stepped.
    pub sounding: Option<bool>,
    /// The start tick of the pass that requested the slot being read.
    pub request: u64,
    /// The start tick of a summon invoke's own pass.
    pub seed: u64,
    /// The start tick of the pass whose transfer SM issued that slot's read
    /// (the pass after the request's), once it has started. The read's
    /// commands go out in that pass's frame: over `400` recorded Done bands
    /// the frame that sends them is the second to read `0x51`.
    pub issue: Option<u64>,
    /// The start ticks of the last two passes, newest first.
    pub starts: [Option<u64>; 2],
    /// A summon invoke's seed (`0x32`), stepped at the end of each pass.
    pub summon: bool,
    /// Vsyncs the next slot's read spends seeking ahead of its sectors, on a
    /// drive that prices no distance.
    pub seek: u16,
    /// Where the head stands as the next slot's read goes out, on a drive that
    /// takes time to seek; `None` on PCSX-Redux's.
    pub head: Option<u32>,
    /// The next slot's place on the disc.
    pub lba: u32,
    /// The late vsyncs counted as the read was issued
    /// ([`crate::battle_state::BattleState::late_vsyncs`], or a step track's).
    pub issue_late: u64,
    /// The battle frame a turn seed's walk last stepped on. The command band
    /// claims no action-SM pass, so the walk keeps its own count there.
    pub frame: Option<u64>,
}
