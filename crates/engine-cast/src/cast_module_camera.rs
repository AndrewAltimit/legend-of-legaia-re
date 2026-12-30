//! The slot-B summon modules' **own camera** and the **countdown** that paces
//! their arms - the half of a player Seru-magic choreography the phase-chain
//! ports in [`crate::seru_magic_ticks`] / [`crate::seru_magic_ticks`] leave
//! out.
//!
//! From the summon band's actor freeze `0x34` on, the battle action SM calls
//! no framing case of its own: `0x35` and `0x36` only re-enter the paged
//! module through `FUN_801F1ED4` (`docs/subsystems/battle-action.md`). The
//! camera in those states is therefore whatever the module arms, and every
//! player-Seru module arms it the same way - two shared kernels, parameterised
//! per arm.
//!
//! ## The shot kernel
//!
//! Each camera arm fills three stack trios and hands them to the tween builder
//! `FUN_801D829C` ([`legaia_engine_camera::battle_camera::build_camera_angle_tween`]):
//!
//! ```text
//! sp+0x20  pitch, yaw, roll          ; roll is zeroed in the prologue
//! sp+0x28  TR x, TR y, TR z          ; TR z raw, the builder prescales it
//! sp+0x30  focus x, y, z             ; the negated world point
//! a3       duration, display frames
//! ```
//!
//! [`ModuleShot`] is that call. What varies per arm is only where the nine
//! halfwords come from: immediates, the negated position of the creature seat
//! `actor_table[7]`, a yaw folded off that seat's heading (`K - facing`), or a
//! heading taken between the caster and its victim through `FUN_80019B28`.
//!
//! ## The countdown kernel
//!
//! Each module keeps one countdown word in its own image (`0x801F7960` in
//! PROT 0903). An arm arms it as a multiple of the speed scalar
//! `*(0x1F80037D)` ([`SPEED_SCALAR`]), and every counted arm then drains it by
//! the product `*(0x1F80037D) * *(0x1F800393)` - scalar times the frame delta -
//! holding while the word is above that arm's threshold. The engine ticks once
//! per displayed frame, so its per-tick drain is [`MODULE_DRAIN_PER_TICK`]:
//! the retail product divided by the two vsyncs a retail battle frame spans.
//! [`ModuleCountdown`] carries the word and the three gate shapes the arms
//! use.
//!
//! What is here decides *when* an arm completes and *what the camera does* on
//! it; the arm's simulation writes stay in its phase-chain port, which the
//! engine calls only on the tick a gate here lets through.
//!
//! Provenance: the disassembly of each module at the slot-B base `0x801F69D8`
//! (`see ghidra/scripts/funcs/overlay_summon_<label>_<entry>_<va>.txt`).
//!
//! REF: FUN_801D829C (the tween every shot arms), FUN_80019B28 (the headings)

use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
use legaia_engine_battle_vm::battle_cam_script::ModuleShot;
use legaia_engine_system::trig::trig12;

/// `*(0x1F80037D)` in battle - the speed scalar the battle seating seeds
/// ([`legaia_engine_battle_vm::battle_anim_rate::RATE_NORMAL`]).
pub const SPEED_SCALAR: i32 = legaia_engine_battle_vm::battle_anim_rate::RATE_NORMAL as i32;

/// The countdown drain per engine tick. Retail drains `scalar * delta` per
/// battle frame, and a battle frame spans `delta` vsyncs; the engine ticks
/// once per vsync, so one tick drains the scalar alone.
pub const MODULE_DRAIN_PER_TICK: i32 = SPEED_SCALAR;

/// A seat's world position and battle heading (`+0x34`, `+0x36`, `+0x38`,
/// `+0x46`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleSeat {
    pub x: i16,
    pub y: i16,
    pub z: i16,
    pub facing: u16,
}

/// The seats a module's camera arms read, resolved the way every module's
/// prologue resolves them.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleCamSeats {
    /// `actor_table[ctx + 0x13]`.
    pub caster: ModuleSeat,
    /// `actor_table[caster + 0x1DD]`, as the cast latched it on its first
    /// pass (PROT 0908 keeps its own copy in a module word; a retarget later
    /// in the cast does not move the framing).
    pub victim: ModuleSeat,
    /// `ctx[+0x6D8]` - the summon band's own frame timer, which the actor
    /// freeze `0x34` arms and the sustain `0x35` counts down.
    pub band_timer: i32,
    /// The formation's first monster id `0x8007BD0C`, which a capture body
    /// can fork its framing on (PROT 0962's `0xA5` arm 0).
    pub first_monster: u8,
    /// The caster's own formation monster id, `0x8007BD0C[ctx+0x13 - 3]` -
    /// what PROT 0940's Glare forks its framing on (`0` for a party caster).
    pub caster_monster: u8,
    /// The caster's queued action id `+0x1DF` - which choreography a
    /// two-spell module runs (PROT 0946's Call Wave / Big Wave).
    pub action: u8,
    /// The victim's light flinch slot `+0x1EF`, which an arm can stage on it
    /// (PROT 0952 `0x5C`'s arm 3).
    pub victim_flinch: u8,
    /// `ctx[+0x6D0]`, the framing depth a capture shot can scale.
    pub depth_raw: i32,
    /// The caster's battle-scoped latch word `0x801C8FE0 + (ctx[+0x13] + 1)
    /// * 4` - the monster AI's ability cooldown `dat[m + 4]`, which PROT
    /// 0953 reads as its charge flag. `0` for a party caster.
    pub caster_latch: i32,
    /// The victim's body radius `*(victim[+0x22C]) + 0x58`, which a shot can
    /// size its depth by (PROT 0929's arm-16 exit: `10 * r`, at most
    /// `0x1800`).
    pub victim_radius: i16,
    /// The caster's model scale `*(caster[+0x22C]) + 0x72`: PROT 0938's
    /// breath seats its records at it.
    pub caster_scale: u16,
}

/// The module-resident state the camera arms carry between ticks: the
/// countdown word and the creature seat's pose as the module placed it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleCamState {
    /// The module's countdown word.
    pub countdown: ModuleCountdown,
    /// The module destroyed the move-name label's text window: an arm called
    /// `FUN_800319A8(0x21)`, and `0x21` is the window id placement records
    /// 76 / 77 open the label under (record 76's `+0x00` byte, `0x80077330`, read by
    /// `FUN_801D8DE8` for a `(0x4C, 0)` open).
    /// PROT 0957 (Death Game) does it on arm 2's face pass (`0x801F7F40`),
    /// PROT 0966 (Evil Seru Magic) on arm 10's pass (`0x801F7058`); the label
    /// stays off for the rest of the cast.
    pub move_label_closed: bool,
    /// A module's saved seats `[caster x, caster z, victim x, victim z]`, which
    /// its arms write back each pass: PROT 0952 `0x5C`'s (`0x801F7BB8`,
    /// `0x801F7BB0`), PROT 0951 `0x5B`'s (`0x801F89DC`, `0x801F89D4`); PROT
    /// 0950 keeps the victim's first.
    pub horns_pin: [i16; 4],
    /// PROT 0952 `0x5C`'s victim height (`0x801F7BB2`); PROT 0951 `0x5B`'s
    /// saved victim height (`0x801F89D6`).
    pub horns_lift: i16,
    /// PROT 0918's arm-9 part height: arm `0xE`'s pass stores
    /// `trunc(victim[+0x3E] * 4 / 3)` into the part `0x801F92CC` names
    /// (`0x801F7F5C..0x801F7F7C`), and the shots of arms 16 and 17 focus on
    /// its negation (`lhu v1,0x16(v1)` at `0x801F8280` / `0x801F83A8`).
    pub part_height: i16,
    /// Which halves of [`Self::horns_pin`] an arm has saved, where a director
    /// writes back only what it saved (PROT 0951): bit 0 the victim's, bit 1
    /// the caster's.
    pub pin_saved: u8,
    /// A module's own moving point `(x, z)` (PROT 0947's blade, `0x801F7B48`).
    pub blade: [i16; 2],
    /// PROT 0940's split point `(x, z)`, the module words `0x801F865C` /
    /// `0x801F8660`: the caster's ground pair as arm 0 saw it, the centre
    /// arm 2 shakes the caster about, and - pushed an eighth of the trig
    /// scale along the caster's side axis on the arm's passing pass - the
    /// spawn point the Divide clone is seated on. `None` before arm 0 runs.
    pub split_point: Option<[i16; 2]>,
    /// PROT 0940's shake counter, the module word `0x801F8650`: zeroed by
    /// arm 1's exit, bumped by every pass of arm 2. Its parity picks the
    /// side of each shake and of the split point's push.
    pub split_passes: u32,
    /// The creature seat `actor_table[7]` once an arm has placed it.
    pub creature: Option<ModuleSeat>,
    /// The creature's `z` ahead of the tick's advance, which PROT 0931's
    /// sparks stand on: arms 5 and 6 read `+0x38` at their head (`lhu
    /// v0,0x38(s6)` at `0x801F6F94` / `0x801F712C`) and step it behind the
    /// seat (`0x801F70AC` / `0x801F7220`).
    pub jedo_spark_z: Option<i16>,
    /// The TR y of a cut on the row's middle: `-4 * +0x3E` averaged over the
    /// living monsters (PROT 0931's arm 26, `0x801F80C8..0x801F812C`; PROT 0933's
    /// arm `0xC`, `0x801F7C70..0x801F7DA4`). The host keeps it current.
    pub row_tr_y: i16,
    /// Whether the first monster seat (`actor_table[3]`) has no HP. PROT
    /// 0928's arm 3 lifts only the living monsters and takes its TR y off that
    /// seat's height (`lw -0x6C84` / `lh 0x36` at `0x801F7154..0x801F715C`),
    /// so with it down the camera holds where a lift would climb. The host
    /// keeps it current.
    pub lead_monster_down: bool,
    /// The creature's live seat, as the host last moved it (its walk-in).
    /// Fed in by the host each tick; `None` before it is seated.
    pub creature_live: Option<ModuleSeat>,
    /// The creature's body pair `+0x3C` / `+0x40`, `(x, z)` off its live pose:
    /// what an arm's framing reads where the walk reads the ground pair
    /// `+0x34` / `+0x38`. Fed in by the host each tick.
    pub creature_body: Option<(i16, i16)>,
    /// Whether the creature's walk has reached the victim - the host's
    /// answer to the range test `FUN_8004E2F0(7, victim)` a walk arm polls.
    pub creature_arrived: bool,
    /// Whether the side-band applier stage `ctx[+0x276]` is still up - the
    /// per-turn `summon.dat` / `readef.DAT` read a module arm can wait on
    /// ([`sideband_wait_arm`]). The engine streams are resident, so play
    /// leaves it clear and the arm passes at once; a capture replay holds
    /// it for as long as retail's read held its arm.
    pub sideband_busy: bool,
    /// `ctx[+0x6DA]` as the module drives it: the yaw base the action
    /// framing it hands back to (`FUN_801D5854` case 6) subtracts the
    /// creature's heading from.
    pub yaw_base: i32,
    /// The victim seat the cast latched on its first pass.
    pub victim_slot: Option<u8>,
    /// A module-side mirror of the TR y global, for an arm that gates on the
    /// camera it is climbing (PROT 0917's arm 1).
    pub tr_y: i32,
    /// A model word an arm counts up or down as its wait
    /// ([`summon_holds::Gate::RampUp`] / [`summon_holds::Gate::RampDown`]):
    /// PROT 0918's creature record `+0x72`, PROT 0922's clip frame `+0x68`.
    pub ramp: i32,
    /// Vsyncs of the passes PROT 0929's opening cut has lived through
    /// ([`Self::land_mule_cut`]).
    pub mule_cut_vsyncs: u8,
    /// A module's own pass counter: PROT 0955's `0x801F9D30`, zeroed by Kiss
    /// of Death's arm 0 and bumped by every pass of arms 1 and 2.
    pub pass_count: u32,
    /// Whether every monster seat has settled - a living one back on idle,
    /// a dead one faded out - fed in by the host each tick for a settle
    /// gate ([`summon_holds::Gate::Settle`]).
    pub row_settled: bool,
    /// The creature seat's colour word `+0x04` still up, as the host last saw
    /// it (PROT 0915's arm `0xD` holds on it through the seat's fade).
    pub creature_word_up: bool,
    /// The creature seat's playing clip `+0x1D9`, as the host last saw it
    /// (fed each tick, like [`Self::creature_live`]). `None` before the seat
    /// exists or where the host plays no clip on it: a clip gate then
    /// passes rather than park.
    pub creature_clip: Option<u8>,
    /// The creature seat's clip loop counter `+0x21B`, as the host last saw
    /// it (fed each tick beside [`Self::creature_clip`]): the committed
    /// entry's `+0x84` count, taken off a `0xFF` sentinel the first time the
    /// cursor reaches the window's end. `None` where the host plays no clip
    /// on the seat.
    pub creature_loops: Option<u8>,
    /// The host's answer to `FUN_8004E2F0(7, victim) == 0` - the creature in
    /// reach of the cast's victim. `None` where the host cannot answer.
    pub creature_in_range: Option<bool>,
    /// `FUN_801DCEAC(9, ..)` over the drawn enemy row, as the host last
    /// measured it: the negated centroid (a focus trio's `x` / `z`) and the
    /// extent. `None` with no live monster.
    pub row_aim: Option<legaia_engine_battle_vm::battle_target_group::GroupAim>,
    /// The creature render node's `+0x42` (`creature[+0x22C] + 0x42`) as
    /// the module's arms last wrote it: `true` draws the body clipped at
    /// the stage floor (`World::battle_actor_floor_clip`), so a creature
    /// seated under the floor rises out of it. PROT 0903 raises it in arm 3
    /// and drops it on arm 5's exit, PROT 0908 in arm 4 / arm 5's exit and
    /// again on arm 11's hit.
    pub creature_floor_clip: bool,
    /// A clip id an arm staged onto the creature's `+0x1DA` on this pass
    /// while it held - a write the phase-chain body, which does not run on
    /// a held pass, cannot make. The host takes it once.
    pub creature_stage: Option<u8>,
    /// An impact selector `+0x21F` a tick body stored on the creature on the
    /// pass its installer `FUN_801F19EC` ran, behind the installer's own
    /// clear (PROT 0904's arm 4, `0x801F6EDC`). The host seats the creature
    /// after the tick, so the store waits for the seat; the host takes it
    /// once.
    pub creature_impact: Option<u8>,
    /// The colour word `+0x04` and render flag `+0x21C` a tick body stored
    /// on the creature behind its installer on the same pass (PROT 0906's
    /// arm 4 hide, `sw zero,4(s4)` / `sb 0xFF,0x21C(s4)` at
    /// `0x801F6D34..0x801F6D38`, right after `jal 0x801F19EC`). The host
    /// seats the creature after the tick, whose reset would light it again,
    /// so the stores wait for the seat; the host takes them once. Each half
    /// is carried only when the tick stored it: PROT 0904's arm 4 stores the
    /// flag alone (`sb v0,0x21c(s4)` with `v0 = 4` at `0x801F6ED0`), and its
    /// creature keeps the installer's colour word `-1` for the blue arm to
    /// ease from.
    pub creature_tint: Option<(Option<u32>, Option<u8>)>,
    /// The [`Self::creature_stage`] store came with the `+0x1DC` bump (the
    /// paired `lbu; addiu 1; sb` on both bytes), whose bit 0 cuts the
    /// playing clip at once; without it the staged byte waits for the
    /// clip's natural end. PROT 0930's arm 8 bumps both
    /// (`0x801F750C..0x801F7524`); its arm 9's store of `2` is bare
    /// (`0x801F7590`). The host takes it with the stage.
    pub creature_restage: bool,
    /// An arm cleared the creature's loop counter on this pass, held or not
    /// (`sb zero,0x21b` / `sh zero,0x176`): the park of the playing clip is
    /// released. The host takes it once.
    pub creature_loop_release: bool,
    /// `FUN_801DCEAC(caster[+0x1DD], ..)` - the same centroid and extent
    /// over the cast's own target code (a seat, or the group code `8` /
    /// `9`), as the host last measured it. PROT 0911's arms 9 and 10 frame
    /// the healed party through it.
    pub target_aim: Option<legaia_engine_battle_vm::battle_target_group::GroupAim>,
    /// The live yaw global `0x8007B792` as the host last saw it, for an arm
    /// that re-arms a shot on the yaw it has been drifting or stores a yaw
    /// straight into the global (PROT 0909 arm 13, PROT 0911 arm 10, PROT
    /// 0913 arms 3 and 4). `None` where the host has no camera.
    pub live_yaw: Option<u16>,
    /// The live pitch `0x8007B790` and TR trio `0x800840B8/BC/C0` as the
    /// host last saw them, for an arm that stores them straight before it
    /// arms a shot (PROT 0928's arm 4 exit). `None` where the host has no
    /// camera.
    pub live_pitch_tr: Option<(i32, [i32; 3])>,
    /// The live focus trio `0x80089118/1C/20` as the host last saw it: PROT
    /// 0915's arm `0xD` re-arms its framing on it every pass, so its focus
    /// stays where arm `0xC`'s last glide left it.
    pub live_focus: Option<[i32; 3]>,
    /// Module-image words a director reads that the module's ported tick
    /// body owns, fed by the host each tick: PROT 0910's hit counter
    /// `0x801F8DAC` and fourth-slash progress `0x801F8DA8`, which pick its
    /// arm-10 sway framing.
    pub module_words: [i32; 2],
    /// The victim's `+0x16E & 4` (non-targetable) as the host last read it.
    /// PROT 0908's arm 11 raises its creature's floor clip only inside the
    /// branch a targetable victim takes (`bne v0,zero,0x801F7D9C` at
    /// `0x801F7C04`).
    pub victim_untargetable: bool,
    /// A module's arm-0 kill verdict as the host drew it, held for the whole
    /// cast: `Some(true)` on the kill path. PROT 0916's word `0x801F9010`
    /// (`0` kills) picks between arm `0x11`'s instant kill and arm `0x12`'s
    /// damage. `None` until the host has drawn it.
    pub kill: Option<bool>,
    /// PROT 0944's arm-0 roll, drawn with its line and landing on arm 3.
    pub latched_hit: Option<i32>,
    /// The spread the module's inline light bands draw at on this pass
    /// (PROT 0916's arms `0x11..=0x13`), `None` on a pass that draws none.
    /// The director rewrites it every pass.
    pub band_spread: Option<i16>,
    /// The creature seat's `+0x1BA` colour word as the module's arms own it
    /// (PROT 0916 arms 4..6 assemble the creature), `None` while no arm has
    /// written it. The host mirrors it onto the seat.
    pub creature_shatter: Option<u16>,
    /// What the arm adds to the victim's `+0x1BA` on this pass (PROT 0916's
    /// arm `0x13` breaks a killed victim up). Rewritten every pass.
    pub victim_shatter_step: u16,
    /// A twice-drained arm's pass: the word its shot aims on, and whether the
    /// word holds the arm ([`Self::twice_drained_pass`]).
    pub pass_aim: i32,
    pub pass_held: bool,
    /// The module word as the pass's opening tick found it, latched by the
    /// host ([`Self::latch_pass_word`], read through [`Self::pass_word`]).
    pub pass_word_in: i32,
    /// [`Self::tr_y`] as the pass's opening tick found it, latched with
    /// [`Self::pass_word_in`] ([`Self::pass_tr_y`]).
    pub pass_tr_y_in: i32,
    /// The host's answer to a victim-settle poll (PROT 0916's arm `0x14`):
    /// a dead victim's playing clip back to `0`, a living one's tint word
    /// `+0x04` cleared.
    pub victim_settled: bool,
    /// The host's answer for the caster's own clip (`+0x1D9 == 0`, PROT 0957's
    /// arm 12).
    pub caster_settled: bool,
    /// PROT 0957 `0x76`'s module words ([`DeathGame`]).
    pub death_game: DeathGame,
    /// Every party seat's `+0x1D9` back on idle (a downed one on clip `8`),
    /// fed by the host for a capture director's row settle (PROT 0965's arm
    /// `0x0C`).
    pub party_settled: bool,
    /// A seat the caster's target code `+0x1DD` names still plays its
    /// reaction, as PROT 0956's `0x71` arm 3 walks them
    /// (`0x801F7C2C..0x801F7DA4`): a party seat (`< 3`) until its clip is idle,
    /// or `8` once dead; a monster seat (`3..8`) until idle, or its colour
    /// word `+0x04` is `0` once dead; the party (`8`) seat by seat as a party
    /// seat; the monster row (any other code) seat by seat as a monster seat.
    /// Fed by the host; `false` reads settled.
    pub target_unsettled: bool,
    /// `FUN_8004E2F0(ctx[+0x13], caster[+0x1DD])` reads zero: the caster stands
    /// in reach of its victim, the poll PROT 0941's arm 1 walks on.
    pub caster_in_reach: bool,
    /// The party seats' pairs and headings as a line-up arm found them
    /// ([`capture::CaptureCamArm::party_line_up`]), for the restore.
    pub party_saved: [Option<(i16, i16, u16)>; 3],
    /// The caster's entry of [`Self::party_saved`], where a re-seat moved a
    /// party caster: PROT 0930's arm `0xB` restores the seats before its cut
    /// reads the caster (`0x801F7D3C..0x801F7DDC`), so the director frames
    /// the restored pair.
    pub caster_saved: Option<(i16, i16, u16)>,
    /// The caster's height `+0x36` beside [`Self::caster_saved`], where a
    /// re-seat also lifts it: PROT 0966's arm 21 stands Cort at `-0x380`
    /// and arm 27 copies the saved `+0x34..+0x3B` back.
    pub caster_saved_y: Option<i16>,
    /// The end-of-clip step `+0x0E` of each party seat's action entry 5,
    /// as PROT 0966's arm 0 found it before halving it
    /// (`0x801C9360[i][5] + 0x0E`, saved at `0x801FA49C + i * 2`), for arm
    /// 27's restore.
    pub party_end_step_saved: [Option<i16>; 3],
    /// The caster's target code `+0x1DD` as the host last read it: a seat
    /// below `8`, a group code from `8` (PROT 0914 and 0929 frame a group
    /// through `FUN_801DCEAC` and a seat otherwise). `None` where the host
    /// cannot read it.
    pub target_code: Option<u8>,
    /// The creature's anim-node cursor `+0x68` in its 12.4 unit, as the host
    /// last saw it: the frame waits of PROT 0914's arms 4..6 and 8 and PROT
    /// 0931's arm 22 read it. `None` where the host plays no clip on the
    /// seat (a frame wait then passes).
    pub creature_frame: Option<u16>,
    /// An arm re-armed the creature's loop window on this pass (`sb 0xFF,
    /// 0x21B` / `sh 0xFF0, 0x176`: PROT 0914 arms `0xC` / `0xE`, PROT 0923
    /// arms 9..`0xB`, PROT 0928 arms 8 / 9). The host takes it once.
    pub creature_loop_arm: bool,
    /// A cursor store an arm made on the creature's node this pass (PROT
    /// 0928's `sh 0xF0, 0x68`). The host takes it once.
    pub creature_seek: Option<u16>,
    /// A body-radius store `+0x58` an arm made on the creature's node this
    /// pass (PROT 0910's arm 3). The host takes it once.
    pub creature_radius: Option<i16>,
    /// An anim-rate store `+0x21D` an arm made on the creature this pass
    /// (PROT 0914's arm `0xC` ramp). The host takes it once.
    pub creature_rate: Option<u8>,
    /// The arm a bounded host wait (a frame or park wait) is counting,
    /// and how many passes it has held.
    pub wait: (u8, u16),
    /// The caster's display trio `+0x3C..+0x40` and heading, fed by the host
    /// for a capture director (PROT 0959's shots focus on it).
    pub caster_body: Option<ModuleSeat>,
    /// The victim's display trio and heading, fed like [`Self::caster_body`].
    pub victim_body: Option<ModuleSeat>,
    /// The present party's first roster id `0x8007BD10[0]`, fed by the host
    /// (PROT 0959's arm `0x10` tests it against `1`).
    pub lead_roster: u8,
    /// The victim's playing clip `+0x1D9` equals its `+0x1F2` slot, fed by
    /// the host (PROT 0959's arms 9 and `0x0B` freeze it there).
    pub victim_on_gate_clip: bool,
    /// The victim's playing clip `+0x1D9` equals its knockdown slot `+0x1F1`,
    /// fed by the host (PROT 0958's arm 24 holds on it).
    pub victim_on_knockdown_clip: bool,
    /// Whether this tick opens a battle frame, fed by the host: an arm whose
    /// state steps once a pass (PROT 0959's shake toggle) steps on it.
    pub opens_pass: bool,
    /// A director's verdict taken on the tick that opened the pass, for an
    /// arm that decides once a pass on a word it steps later in the same
    /// pass (PROT 0937's arm 7 cuts on the hit count as the pass opens).
    pub pass_latch: bool,
    /// The host calls a body-paced director (PROT 0910..0913) a second
    /// time on a tick whose tick body has just let its arm through, for
    /// that arm's **pass** alone: the shot, caption and spawns retail makes
    /// after the gate on the same pass (`body_paced`). Taken by the call.
    pub body_pass_now: bool,
    /// The battle frame step `*(0x1F800393)`, fed by the host.
    pub frame_step: u8,
    /// The caster's playing clip `+0x1D9`, fed by the host for a capture
    /// director (PROT 0960's arm-5 wait). `None` where the host plays none.
    pub caster_clip: Option<u8>,
    /// The caster's anim-node cursor `+0x68` (12.4), fed like
    /// [`Self::caster_clip`].
    pub caster_frame: Option<u16>,
    /// The caster's loop counter `+0x21B`, fed like [`Self::caster_clip`].
    pub caster_loops: Option<u8>,
    /// PROT 0934's pass word `0x801FA408` and rise word `0x801FA40C`, the
    /// camera shake of its arms 5..9.
    pub ozma_shake: (u32, i32),
    /// PROT 0918's parity halfword `0x801F92F8`: arm 4 bumps it and keeps
    /// its low bit every pass its countdown is still above `scalar << 5`
    /// (`0x801F7088..0x801F70A0`), from the image's `0`. Arm 12's pass zeroes
    /// it, arm 13 latches its spawns on it, and arms `0x12` and `0x13` count
    /// the victim's quiver in it ([`kemaro_quiver`]).
    pub kemaro_shake: u16,
    /// PROT 0922's alternation word `0x801FA0BC` as its arms 14 and 15 read
    /// it for the camera: zeroed on arm 13's way out (`0x801F7988`), read
    /// for its low bit and bumped once a pass (`0x801F7A0C..0x801F7A24`,
    /// `0x801F7BDC..0x801F7BF4`). The host keeps the rumble's copy.
    pub puera_shake: u32,
    /// PROT 0934's spray point `(x, y)` the pass drew last: the third
    /// record's `rand() % 0x101 - 0x80` pair, left at `sp+0x30` / `sp+0x32`
    /// by the spray loop (`0x801F8384..0x801F8504` on arm `0x15`), which arm
    /// `0x15`'s exit cut aims at with `z = 0x400` (`sh v0,0x34(sp)` at
    /// `0x801F8534`, `a2 = sp+0x30` into `FUN_801D829C`). Fed by the host
    /// from the pass's draws; `None` before the first spray.
    pub ozma_spray_point: Option<(i16, i16)>,
    /// The victim's seat as PROT 0917's arm 4 saved it before moving the
    /// victim onto the origin (`0x801F9354..0x801F935C`), which arm `0xF`'s
    /// exit puts back and frames.
    pub saved_victim: Option<ModuleSeat>,
    /// PROT 0957's arm 6 widened its ribbon ring on this battle frame (the
    /// word was still at most `0xC0` as the pass opened), so the frame's
    /// ribbons stand for every tick of it.
    pub ring_widening: bool,
    /// PROT 0931's wash pulse on its way up: the module word `0x801F9604`,
    /// which arm 5's pass clears ([`jedo_wash_pulse`]).
    pub jedo_pulse_rising: bool,
    /// PROT 0946 arm 8: the countdown word as the current pass opened on it
    /// ([`wave_arm8_wash_alpha`]'s `drained` test).
    pub wave_pass_open_word: Option<i32>,
}

/// `FUN_801D5854(7, 6)` out of a module arm: the action SM's own case-6
/// framing aimed at the creature seat, re-armed every pass so it chases the
/// walking creature. The camera fills in the rest of case 6's inputs
/// (`ctx[+0xD]` style) from its own live context.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleFollow {
    /// The seat case 6 frames.
    pub seat: ModuleSeat,
    /// `ctx[+0x6DA]`.
    pub yaw_base: i32,
    /// `ctx[+0x6D0]` - the raw eye depth.
    pub depth_raw: i32,
    /// The framing style `ctx[+0xD]` the arm stored ahead of its case 6,
    /// when it is not the band's own (PROT 0941's Steal arm 2 zeroes it,
    /// `sb zero,0xd(s2)` at `0x801F7B44`); `None` frames on the band's.
    pub style: Option<u8>,
}

impl ModuleCamState {
    /// Latch the module word for [`Self::pass_word`]: the host calls it on
    /// every tick it feeds [`Self::opens_pass`], ahead of the director.
    pub fn latch_pass_word(&mut self) {
        if self.opens_pass || self.frame_step <= 1 {
            self.pass_word_in = self.countdown.0;
            self.pass_tr_y_in = self.tr_y;
        }
    }

    /// The module word as retail's pass tests it: an arm whose gate reads
    /// the word once, ahead of its drain (`if (word > 0) { word -= drain;
    /// <push>; busy }`), takes the branch for the whole pass on the word
    /// the pass opened on, where the port's later one-vsync ticks of the
    /// same pass would find it already spent and run the other branch -
    /// pushing nothing, or leaving the arm a pass early. At a step of one
    /// every tick is a pass.
    pub fn pass_word(&self) -> i32 {
        if self.frame_step <= 1 {
            self.countdown.0
        } else {
            self.pass_word_in
        }
    }

    /// [`Self::tr_y`] as retail's pass tests it, the way [`Self::pass_word`]
    /// reads the word (PROT 0917's climb arm).
    pub fn pass_tr_y(&self) -> i32 {
        if self.frame_step <= 1 {
            self.tr_y
        } else {
            self.pass_tr_y_in
        }
    }

    /// One pass of an arm that drains its word twice (Scythe Wind's arm 5
    /// `0x801F8044..0x801F80E4`, Bloody Horns' arm 6 `0x801F7A18..0x801F7AB0`,
    /// Rolling Flare's arm 4 `0x801F8088..0x801F80E4`): retail's pass takes
    /// `scalar * step` off the word, aims its shot on what is left, and takes
    /// the same again only while that stays positive, holding while the
    /// second leaves it positive. The port's ticks make the pass's whole
    /// arithmetic on its opening tick and repeat its answer on the rest.
    /// Returns the word the shot aims on and whether the word holds the arm.
    pub fn twice_drained_pass(&mut self) -> (i32, bool) {
        if self.opens_pass || self.frame_step <= 1 {
            let p = MODULE_DRAIN_PER_TICK * i32::from(self.frame_step.max(1));
            let first = self.countdown.0 - p;
            self.pass_aim = first;
            self.pass_held = first > 0 && first - p > 0;
            self.countdown.0 = if first > 0 { first - p } else { first };
        }
        (self.pass_aim, self.pass_held)
    }
}

/// A module's countdown word.
///
/// `.1` is the pass's rest: the one-vsync ticks of the current battle-frame
/// pass still owed after this one (`World::module_pass` sets it). Retail
/// drains the whole pass's product in the one `subu` the arm opens with, so
/// an arm that hands over on tick `i` of a pass has drained `delta` ticks'
/// worth by then, not `i + 1`: [`Self::drain_rest`] on the leaving tick, and
/// the gate shapes below apply it themselves on the tick the gate opens. The
/// re-arm that follows adds to (or stores over) the true residue.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleCountdown(pub i32, pub u8);

impl ModuleCountdown {
    /// `sw (scalar << shift), countdown` - the arming store.
    pub fn arm(&mut self, shift: u32) {
        self.0 = SPEED_SCALAR << shift;
    }

    /// `countdown += scalar * n` - the re-arm the later arms use.
    pub fn add(&mut self, n: i32) {
        self.0 += SPEED_SCALAR * n;
    }

    /// The word as the current pass's whole drain leaves it, read before
    /// this tick's drain: `word - drain * (1 + rest)`. Retail drains a pass's
    /// `scalar * step` (or `step`) in one `subu` and every compare behind it
    /// reads that stored word; the port drains a tick at a time, so a compare
    /// made once a pass, or one whose effect is a pass's, reads this.
    pub fn pass_end(&self, drain: i32) -> i32 {
        self.0 - drain * (1 + i32::from(self.1))
    }

    /// One drain.
    pub fn drain(&mut self) {
        self.0 -= MODULE_DRAIN_PER_TICK;
    }

    /// The rest of the pass's drain, on the tick an arm leaves
    /// ([`Self`], `.1`): `drain` per tick left in the pass.
    pub fn drain_rest(&mut self, drain: i32) {
        self.0 -= drain * i32::from(self.1);
    }

    /// One drain plus the rest of the pass, for an arm that always leaves on
    /// this pass (a one-drain arm with no gate).
    pub fn pass_drain(&mut self, drain: i32) {
        self.0 -= drain;
        self.drain_rest(drain);
    }

    /// `word -= drain`, then hold while the word stays above `threshold`;
    /// the tick the gate opens drains the rest of the pass.
    pub fn holds_after_drain(&mut self, drain: i32, threshold: i32) -> bool {
        self.0 -= drain;
        if self.0 > threshold {
            true
        } else {
            self.drain_rest(drain);
            false
        }
    }

    /// Drain, then report whether the word is still above `threshold` - the
    /// `subu; slt/bgtz` gate every counted arm opens with.
    pub fn drain_above(&mut self, threshold: i32) -> bool {
        self.holds_after_drain(MODULE_DRAIN_PER_TICK, threshold)
    }

    /// [`Self::drain_above`], then also hold on an unsettled seat: the arm
    /// that drains its word and then polls a seat (`subu; bgtz` and the poll
    /// behind it). A pass the poll holds is still one drain of the pass
    /// (retail's one `subu`), so the rest of the pass drains only on the tick
    /// the arm leaves.
    pub fn drain_above_or_unsettled(&mut self, threshold: i32, settled: bool) -> bool {
        self.0 -= MODULE_DRAIN_PER_TICK;
        if self.0 > threshold || !settled {
            true
        } else {
            self.drain_rest(MODULE_DRAIN_PER_TICK);
            false
        }
    }

    /// Drain, then report whether the word is still non-negative - the
    /// `subu; bgez` form of the gate (PROT 0905), which holds one pass longer
    /// than [`Self::drain_above`]`(0)` on a word that lands on zero.
    pub fn drain_non_negative(&mut self) -> bool {
        self.holds_after_drain(MODULE_DRAIN_PER_TICK, -1)
    }
}

/// What one module arm decided this tick.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ArmDirection {
    /// `true` when the arm holds: its phase-chain body must not run.
    pub hold: bool,
    /// The camera shot the arm armed, if any.
    pub shot: Option<ModuleShot>,
    /// The case-6 follow the arm re-armed, if any.
    pub follow: Option<ModuleFollow>,
    /// `true` when the arm framed the active actor through the action SM's
    /// case 8 (`FUN_801D5854(ctx[+0x13], 8)`) on this pass - the post-action
    /// framing on the caster and its target, whose dead-target arm also
    /// zeroes the yaw ladder `ctx[+0x6DA]`.
    pub end_frame: bool,
    /// The drift the arm wrote straight into the camera globals, if any.
    pub nudge: Option<ModuleNudge>,
    /// The `FUN_80021B04` calls the arm made on this pass, in call order.
    pub spawns: &'static [ModuleSpawn],
    /// The `efect.dat` pool spawns (`FUN_801DFDF0`) the arm made on this
    /// pass, after [`Self::spawns`], in call order.
    pub effects: &'static [ModuleEffect],
    /// The point and angle trio the arm built on its stack for a spawn whose
    /// anchor is [`SpawnAnchor::ArmPoint`] - an arm whose `a0` / `a1` are
    /// arithmetic over several seats and the band's own words.
    pub arm_point: Option<([i16; 3], [i16; 3])>,
    /// The `MoveImage` (`FUN_80058490`) the arm issued on this pass, if any.
    pub vram_move: Option<ModuleVramMove>,
    /// The text the arm put up on this pass (`FUN_8003541C`), if any.
    pub caption: Option<ModuleCaption>,
    /// The full-screen fades the arm spawned on this pass
    /// (`FUN_80024E80(0x801C9070, id)` over the template it wrote), in call
    /// order, each `(template, id)`.
    pub fades: &'static [(
        legaia_engine_battle_vm::battle_action::SummonFadeTemplate,
        i16,
    )],
    /// The arm killed the module's earlier fades (`ori 0x8` into each fade
    /// actor's flag word) before it spawned its own.
    pub kills_fades: bool,
    /// The phase a passing arm stores instead of `phase + 1` (a `sb` of a
    /// literal into `ctx+0x279`), for a director that owns the phase.
    pub jump: Option<u8>,
    /// The arm's direct writes into the camera globals, yaw `0x8007B792`
    /// included, folded into a shot in flight like a capture arm's
    /// ([`CaptureDrift`]): added every pass, held or not.
    pub drift: Option<CaptureDrift>,
    /// `true` when [`Self::drift`] belongs to the pass after the one that
    /// built [`Self::shot`]: a body-paced director's first tick in an arm
    /// carries the passed arm's shot and the new arm's own drift
    /// ([`body_paced`]), and retail builds that shot from the globals before
    /// the new arm drifts them. The host arms the shot first.
    pub drift_after_shot: bool,
    /// `true` when the arm's pass drifts the globals by its whole `k * delta`
    /// and only then builds [`Self::shot`] from them, the way PROT 0914's hit
    /// arm reads the yaw global back after its drift (`0x801F74F0..0x801F74FC`,
    /// read at `0x801F7630`). On a tick that hands over, the host drifts the
    /// rest of the pass and arms the shot again over it
    /// (`World::module_pass`), so a lane the shot aims at the drifted global
    /// has no gap and keeps the next arm's drift; armed off the one tick's
    /// drift, the lane walked the rest of the pass as a tween and stored its
    /// endpoint over the drift when it landed.
    pub drift_first: bool,
    /// The chained streak ribbons (`FUN_801E1D98`) the arm draws on this
    /// pass (PROT 0909's arm-11 bolt and arm-12 ring), for this tick only.
    pub ribbons: Option<capture::CastRibbonRing>,
    /// A straight store of the TR z global `0x800840C0` this pass, in the
    /// global's own (prescaled) units, landed after [`Self::shot`]. The tween
    /// builder holds its endpoints in halfwords, so a stored word past
    /// `0x7FFF` cannot ride a cut (Barra's `0xFFFF` in arms 3 and 4).
    pub tr_z_store: Option<i32>,
    /// A straight store of the roll global `0x8007B794` this pass, landed
    /// after [`Self::shot`]: no shot moves the roll, so it holds until the
    /// next store (PROT 0928's arms 3 and 4).
    pub roll_store: Option<i32>,
    /// Straight stores of the camera globals this pass, landed after
    /// [`Self::shot`] and under it: the walker task the shot (or an earlier
    /// one) armed keeps walking from the stored values on its own increments
    /// and remaining arcs ([`ModuleGlobalsStore`]).
    pub globals_store: Option<ModuleGlobalsStore>,
    /// A straight store of the yaw global and the focus pair alone, landed
    /// after [`Self::shot`] and under the task it armed ([`ModuleSeatStore`]).
    pub seat_store: Option<ModuleSeatStore>,
    /// `Some` when [`Self::drift`] lands a global on a stored value (a drift
    /// worked out of the live pose, `ModuleCamState::live_pitch_tr`): the
    /// rest of a pass that hands over on this tick repeats only this rate
    /// part (`World::module_pass`), since retail's pass stores the value once
    /// and drifts the rest by `k * delta`. `Some(None)` repeats nothing.
    pub rest_drift: Option<Option<CaptureDrift>>,
}

/// A module arm's straight stores into the camera globals: pitch
/// `0x8007B790`, yaw `0x8007B792`, TR y / z `0x800840BC` / `0x800840C0` (TR z
/// in the global's own prescaled units) and the focus pair `0x80089118` /
/// `0x80089120` (world units, un-negated). Unlike a cut, a store arms no
/// walker task and ends none: a tween still walking steps the stored globals
/// on that frame's walker pass (`FUN_8002149C`), so an angle lane with arc
/// left moves on from the stored angle, and a translation lane the store put
/// past its endpoint lands back on it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleGlobalsStore {
    pub pitch: i16,
    pub yaw: i16,
    pub tr_y: i32,
    pub tr_z: i32,
    pub focus_xz: [i16; 2],
}

/// A module arm's straight stores of the yaw global `0x8007B792` and the focus
/// pair `0x80089118` / `0x80089120` (world units, un-negated) behind a shot it
/// built on the same pass, as PROT 0917's last arm leaves them
/// (`0x801F81E4..0x801F8204` behind the builder call at `0x801F8134`). The
/// walker still steps the shot's task over the stored values that frame, so a
/// focus lane the shot moved lands back on the shot's endpoint and a lane it
/// did not move keeps the store.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleSeatStore {
    pub yaw: i16,
    pub focus_xz: [i16; 2],
}

/// A line of text a module arm prints through `FUN_8003541C(0, 0, str, x,
/// 0x96, 0, 0, 0)`: a frameless text actor at `y = 150`, centred by its
/// measured width (`FUN_80035F04`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleCaption {
    /// The cast's spell name, the spell table's `+8` pointer for the
    /// caster's `+0x1DF`.
    SpellName,
    /// The cast's attack name, the streamed actor record's `rec[0]` string
    /// (`*(0x801C9348 + 0x10)`), after `FUN_800319A8(0)` has cleared the
    /// spell name.
    AttackName,
    /// No text: the arm called `FUN_800319A8(0)` on its own, freeing the text
    /// actor it put up and printing nothing after it. Every player Seru
    /// module ends its line this way ahead of the band's exit (PROT 0903
    /// `0x801F74C8`, 0905 `0x801F802C`, 0906 `0x801F75D4`, 0908 `0x801F7BE0`, 0910
    /// `0x801F7BC4`, 0911 `0x801F7ED0`, 0913 `0x801F8460`).
    Cleared,
    /// A string in the module's own image, by slot-B VA: PROT 0927 arm 21
    /// prints `0x801F69D8`, the bytes ahead of its arm table
    /// (`lui a2,0x801F; addiu a2,a2,0x69D8` at `0x801F7708`). The host reads
    /// it off the resident image.
    ModuleString(u32),
}

/// Where a module's [`ModuleCaption`] puts its pen: the `a3` of its
/// `FUN_8003541C` call.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ModuleCaptionPen {
    /// `addiu a3,zero,C; ...; jal 0x8003541C; subu a3,a3,v0` with
    /// `v0 = FUN_80035F04(str) >> 1`: the measured string centred on `C`.
    Centred(i16),
    /// `addiu a3,zero,X` with no measure: the string's pen at a typed-in `X`.
    At(i16),
}

/// The attack-name line of PROT 0907's kill roll: centred on `0xA0`, and
/// this many rows under the `y = 0x96` every other module line is printed at
/// (`li v1,0xaa` at `0x801F79C0`, `li a3,0xa0` at `0x801F79CC`).
pub const NIGHTO_KILL_CAPTION: (ModuleCaptionPen, i16) =
    (ModuleCaptionPen::Centred(0xA0), 0xAA - 0x96);

/// The pen of the caption PROT `prot_entry` prints as `caption`.
///
/// Every module measures its spell-name line and subtracts the half-width
/// from a constant of its own, and the constant is not always `0xA0`:
/// PROT 0903 / 0905 use `0xAC` (`0x801F6FDC`, `0x801F724C` ahead of the
/// calls at `0x801F700C` / `0x801F727C`), PROT 0904 / 0924 / 0925 / 0926 /
/// 0930..0934 use `0xA6` (Theeder `addiu a3,zero,0xa6` at `0x801F704C`, call
/// `0x801F707C`). The record-name line of PROT 0966 / 0967 also centres on
/// `0xA6` (`0x801F7E10`, call `0x801F7E28`). Every other measured caption of
/// the band centres on `0xA0`.
///
/// Three module lines are not measured at all - the image's head string at
/// a literal pen: PROT 0924's "Ultimate Rave" at `0x64`
/// (`0x801F7508`), PROT 0927's attack name at `0x70` (`0x801F7710`), and
/// PROT 0907's attack name at `0x6A` (`0x801F7980`). PROT 0907 draws the
/// head string only when its init roll `rand() % 8` (`0x801F6B7C`, word
/// `0x801F8534`) is non-zero; its zero arm draws the creature record name
/// (the same text on the US disc) at [`NIGHTO_KILL_CAPTION`]'s pen and row.
pub fn module_caption_pen(prot_entry: u32, caption: ModuleCaption) -> ModuleCaptionPen {
    use ModuleCaptionPen::{At, Centred};
    match (caption, prot_entry) {
        (ModuleCaption::SpellName, 903 | 905) => Centred(0xAC),
        (ModuleCaption::SpellName, 904 | 924..=926 | 930..=934) => Centred(0xA6),
        (ModuleCaption::AttackName, 966 | 967) => Centred(0xA6),
        (ModuleCaption::AttackName, 907) => At(0x6A),
        (ModuleCaption::ModuleString(_), 924) => At(0x64),
        (ModuleCaption::ModuleString(_), 927) => At(0x70),
        _ => Centred(0xA0),
    }
}

/// Where one module spawn call seats its record (`a0` / `a1` of
/// `FUN_80021B04(pos, rot, record, 0x1000)`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnAnchor {
    /// The creature seat `actor_table[7]`: `a0 = creature + 0x34`,
    /// `a1 = creature + 0x44`.
    Creature,
    /// The creature seat's position on the arm's shot angles: `a0 =
    /// creature + 0x34`, `a1 = sp+0x20`. PROT 0919 arm 4's twenty eye parts
    /// (`0x801F70C4..0x801F71F4`), on the cut it armed just before
    /// (`0x801F705C..0x801F707C`).
    CreatureOnShot,
    /// The arm's own shot trios: `a0 = sp+0x30` (the negated focus),
    /// `a1 = sp+0x20` (the shot angles). Every record a module spawns this
    /// way is camera-relative (`+0x52 & 0x780`), so its program's own
    /// `WORLD_SET` places it and the anchor is only its seed.
    ShotFocus,
    /// [`Self::ShotFocus`] at the scale `a3`: PROT 0942 `0xAA`'s arm 0 seats
    /// its vortex records on the shot's trios at `0xA00`, `0x400` and
    /// `0x1000` (`0x801F6AF4..0x801F6C04`).
    ShotFocusScaled { scale: u16 },
    /// The arm's shot focus turned back into a world point - the stack trio
    /// `sp+0x30` / `sp+0x34` negated again (`subu v0,zero,v0`) - at the
    /// literal height `y` stored over `sp+0x32`, with the shot's yaw zeroed
    /// (`sh zero,0x22(sp)`). PROT 0905 arm 0 (`0x801F6BF4..0x801F6C1C`).
    /// `roll` is a literal the arm stored over the angle trio's `z`
    /// (`sp+0x24`) before the call, kept by every later call off the same
    /// stack: PROT 0905's fourth glow is seated a quarter of a right angle
    /// round (`li v0,0x200` / `sh v0,0x24(sp)` in the delay slot of the
    /// `jal` at `0x801F6C7C`), so its four-point star crosses the third's
    /// and the two read as one eight-point star.
    ShotPoint { y: i16, roll: Option<i16> },
    /// The cast's victim seat `actor_table[caster + 0x1DD]`:
    /// `a0 = victim + 0x34`, `a1 = victim + 0x44`.
    Victim,
    /// A point `4096 / div` units along the **victim's** heading `+0x46`
    /// from `base` - `base + trunc(sin(h) / div)` on X, the same with `cos`
    /// on Z, through the SCUS tables `0x8007B81C` / `0x8007B7F8` - at the
    /// literal height `y`, with no rotation (the arm's zeroed stack angles).
    /// PROT 0905 arms 4 (`/ 32`, `0x801F707C..0x801F710C`) and 5 (`/ 24` on
    /// the creature, `0x801F7340..0x801F7404`).
    AlongVictimHeading { base: HeadingBase, div: i16, y: i16 },
    /// The creature seat's plane pair at the literal height `y`, with no
    /// rotation: the arm copied the creature's `+0x34` / `+0x38` (or its body
    /// pair) into a zeroed stack trio and stored `y` over its middle
    /// halfword. PROT 0908 arms 4, 6 and 11.
    CreatureGround { y: i16 },
    /// The creature seat's plane pair moved by `(dx, dz)`, at the literal
    /// height `y`, on the literal angle trio `rot`: the arm copied the seat's
    /// `+0x34..+0x3B` into its stack trio (`lwl` / `lwr`), stored `y` over
    /// the middle halfword and stepped the plane pair between calls, with the
    /// angle trio its own. PROT 0912 arms 2, 4 and 12.
    CreatureOffset {
        dx: i16,
        y: i16,
        dz: i16,
        rot: [i16; 3],
    },
    /// The creature seat itself (`a0 = creature + 0x34`, `a1 = creature +
    /// 0x44`, facing kept), read before the arm's later store over its
    /// height: the plane pair the arm has just written, at the literal `y`
    /// the seat still held at the call. PROT 0903 arm 3 makes its three calls
    /// (`0x801F6E04..0x801F6E34`) after storing `+0x34` / `+0x38` / `+0x46`
    /// and before `sh 0x200,0x36(s3)` (`0x801F6E48`), so the parts sit at the
    /// height `FUN_801F19EC` seated the creature at: the caster's `+0x36`,
    /// the floor.
    CreatureBeforeHeight { y: i16 },
    /// The creature seat lifted by `dy` (`creature + 0x34` copied to the
    /// stack, `dy` added to its middle halfword), on the creature's angle
    /// trio `+0x44`. PROT 0911 arm 5's pass, `dy = -0x140`
    /// (`0x801F76B4..0x801F7700`).
    CreatureRaised { dy: i16 },
    /// The caster seat `actor_table[ctx + 0x13]` at the literal height `y`,
    /// on the caster's angle trio `+0x44`. PROT 0911 arm 2: the plane pair
    /// copied off the caster, `-0x3E8` stored over the height
    /// (`0x801F6C14..0x801F6C74`).
    Caster { y: i16 },
    /// The caster seat's display trio `+0x3C..+0x40` (the live pair plus the
    /// pose centroid) on its angle trio `+0x44`: `a0 = caster + 0x3C`,
    /// `a1 = caster + 0x44`. PROT 0946's Call Wave arm 0 (`0x801F6C38`).
    CasterBody,
    /// The creature seat's display trio `+0x3C..+0x40` on the arm's zeroed
    /// stack angles: `a0 = creature + 0x3C`, `a1 = sp+0x20`. PROT 0929 arm
    /// 14's last four calls (`0x801F79E8..0x801F7A54`) and arm 15's first
    /// (`0x801F7C00..0x801F7C40`).
    CreatureBody,
    /// The creature seat's display trio `+0x3C..+0x40` on its own angle
    /// trio `+0x44`: `a0 = creature + 0x3C`, `a1 = creature + 0x44`. PROT
    /// 0906 arm 7's spray record (`0x801F6F28..0x801F6F38`). Without a
    /// creature body it takes the creature seat.
    CreatureBodyFacing,
    /// The caster seat's `+0x34..+0x3B` copied to the stack (`lwl` / `lwr`)
    /// with `dy` / `dz` added to its height and depth halfwords, on the
    /// caster's angle trio `+0x44`: PROT 0961 arms 2 and 3
    /// (`0x801F6F34..0x801F6F70`, `0x801F7148..0x801F7184`), which lower
    /// the point by `0x200` on both in the evolved Cort's formation.
    CasterShifted { dy: i16, dz: i16 },
    /// The arm's shot focus turned back into a world point at the literal
    /// height `y`, turned to the creature's facing plus `yaw`: PROT 0911 arm
    /// 9 negates the `FUN_801DCEAC` centroid it framed (`0x801F7968..
    /// 0x801F7980`) and stores `creature[+0x46] + 0x800` as the yaw
    /// (`0x801F7984..0x801F7998`).
    ShotPointFacing { y: i16, yaw: i16 },
    /// [`Self::ShotPointFacing`] turned to `yaw` **less** the creature's
    /// facing: PROT 0919 arm 7 stores `0x800 - creature[+0x46]` as its shot's
    /// yaw (`0x801F7DF8..0x801F7E14`) and hands that same angle trio to its
    /// spawns, adding `0x400` after the second (`0x801F7E78..0x801F7E88`).
    ShotPointAgainstFacing { y: i16, yaw: i16 },
    /// A point at a literal `x` and `y` on the creature's live `z`: PROT 0917's
    /// arm `0xB` stands its records on `z = -2 * word` (`0x801F7998..0x801F79B8`),
    /// the word arm 5 took off the victim's height and arm 6 walked the creature
    /// back by.
    CreatureDepth { x: i16, y: i16 },
    /// A literal point, rotation and scale (`FUN_80050ED4`'s `a3`): a stager
    /// call that forwards its caller's `+0x72` (PROT 0911's arm `1`,
    /// `lh a3,0x72(v1)` at `0x801F8028`).
    LiteralScaled {
        pos: [i16; 3],
        rot: [i16; 3],
        scale: u16,
    },
    /// The live camera focus turned back into a world point on the floor,
    /// at the TR z global as the scale: `a0 = sp+0x30` holding
    /// `-*(0x80089118)`, the prologue's zeroed height and `-*(0x80089120)`,
    /// `a1` the zeroed angle trio, `a3 = *(0x800840C0)`. PROT 0929 arm 17's
    /// five calls (`0x801F8548..0x801F85D4`), whose spray and its rings stand
    /// under the shot and grow with its distance.
    CameraFocusTrZScaled,
    /// The caster seat's position at the literal height `y`, with the zeroed
    /// angle trio the arm's prologue left on its stack: PROT 0913 arm 2 seats
    /// its two vortex records on the creature the installer `FUN_801F19EC`
    /// has just stood on the caster (`a0 = creature + 0x34`, `a1 = sp+0x20`,
    /// `0x801F6D2C..0x801F6D54`).
    CasterUnturned { y: i16 },
    /// The creature seat turned to its facing plus `yaw` (`sh v1,0x22(sp)`
    /// of `creature[+0x46] + yaw`): PROT 0913 arm 10's cloud banks
    /// (`0x801F7824..0x801F787C`).
    CreatureYaw { yaw: i16 },
    /// A point in the creature's own frame: its plane pair less
    /// `trunc(sin(h) / div)` / `trunc(cos(h) / div)` along its heading `h`,
    /// moved `trunc(cos(h) / side)` / `-trunc(sin(h) / side)` across it
    /// (`side == 0`: not), then `trunc(sin(h) / extra)` / `trunc(cos(h) /
    /// extra)` further back (`extra == 0`: not), at the literal height `y`,
    /// on the creature's angle trio turned by `yaw`, with `roll` stored over
    /// the trio's `z` (`sp+0x24`). PROT 0910 arm 5 builds its five points
    /// this way (`0x801F71FC..0x801F7628`: `/ 64` for the ring's emitter,
    /// `/ 12` and `/ 40` for the hands, `/ 32` past them); PROT 0913 arm 8
    /// its twelve (`0x801F7310..0x801F76BC`: `/ 26`, then `/ 12` and `/ 11`
    /// each pair's last two rolled).
    CreatureFrame {
        div: i16,
        side: i16,
        extra: i16,
        y: i16,
        yaw: i16,
        roll: i16,
    },
    /// The victim seat at the framing depth `ctx[+0x6D0]` as the scale
    /// (`lh a3,0x6D0(v0)`): PROT 0913 arms 13, 18 and 19.
    VictimDepthScaled,
    /// Ring `index` of PROT 0913 arm 13's sixteen-ring whirlwind
    /// (`0x801F7B90..0x801F7C5C`): the victim's plane pair at
    /// `y = -0x40 * index`, a random yaw (`rand() % 0xFFF`, the host's to
    /// draw on the world stream), and the scale
    /// `(|cos(0x380 + 16 index)| + 0x800) * ctx[+0x6D0] >> 12` off the SCUS
    /// table `*0x8007B7F8` (`lh v0,0x700(v0)` over `index << 5`).
    VictimColumn { index: u8 },
    /// Party seat `n` (`actor_table[n]`, `a0 = seat + 0x34`, `a1 = seat +
    /// 0x44`), resolved only while the seat holds a live member
    /// (`+0x14C != 0`). PROT 0911 arm 9's loop over the party
    /// (`0x801F7A1C..0x801F7A40`).
    PartySeat(u8),
    /// A literal point and rotation the arm built on its stack: PROT 0909
    /// arm 2's two parts at `(0, -0x100, 0x600)` (`0x801F6C40..0x801F6C70`).
    Literal { pos: [i16; 3], rot: [i16; 3] },
    /// The point and angle trio the director computed for this pass
    /// ([`ArmDirection::arm_point`]): PROT 0907's arms, whose spawn points
    /// are the grid cell off the victim, a point ahead of the creature, or a
    /// point back from the victim by the band's depth.
    ArmPoint,
    /// The creature seat (`a0 = creature + 0x34`, `a1 = creature + 0x44`) at
    /// the scale `a3`: PROT 0923 arm 4's four calls (`0x801F7118..
    /// 0x801F7168`, three at `0x400`).
    CreatureScaled { scale: u16 },
    /// The victim's plane pair moved by `(dx, dz)` at the literal height `y`,
    /// with the arm's zeroed angle trio: PROT 0915 arm 3 copies the victim's
    /// `+0x34..+0x3B` (`lwl` / `lwr`), stores `-0x190` over the height and
    /// pulls `z` back `0x800` (`0x801F6D40..0x801F6D78`).
    VictimOffset { dx: i16, y: i16, dz: i16 },
    /// The victim seat's position (`a0 = victim + 0x34`) on the arm's zeroed
    /// angle trio: PROT 0917 arm 13's five calls (`0x801F7EB8..0x801F7F18`).
    VictimFlat,
    /// The victim seat's position (`a0 = victim + 0x34`) on a literal angle
    /// trio the arm left on its stack (`a1 = sp+0x20`): PROT 0918 arm 17's
    /// first two calls (`0x801F85CC..0x801F8630`) take the trio its shot was
    /// built on, yaw `0xC00` with the pitch zeroed.
    VictimRot { rot: [i16; 3] },
    /// The caster seat's position on the creature's angle trio (`a0 =
    /// caster + 0x34`, `a1 = creature + 0x44`): PROT 0914 arm `0xB`
    /// (`0x801F7300..0x801F7324`).
    CasterCreatureRot,
    /// The victim's display trio on the caster's angle trio (`a0 = victim +
    /// 0x3C`, `a1 = caster + 0x44`): PROT 0959 arm `0x0D`
    /// (`0x801F79D4..0x801F7A68`).
    VictimBodyCasterRot,
    /// The victim's display trio with its height zeroed (copied to the
    /// stack, `sh zero,0x22(sp)`), on the victim's angle trio, at the scale
    /// `a3`: PROT 0959 arm `0x0E` (`0x801F7BFC..0x801F7E18`).
    VictimBodyGround { scale: u16 },
    /// [`Self::VictimBodyGround`] on the caster's angle trio at `0x1000`:
    /// PROT 0960 arm `0x0D` (`0x801F8284..0x801F82EC`).
    VictimBodyGroundCasterRot,
    /// Point `index` of a ring of `count` about the caster's plane pair, at
    /// angle `a = (index << 12) / count`: `x + trunc(cos(a) / div)`,
    /// `z + trunc(sin(a) / div)` off the SCUS tables `*0x8007B7F8` /
    /// `*0x8007B81C`, on the floor, turned to `a`. PROT 0960 `0xA6` arm 5's
    /// ten points (`0x801F70F4..0x801F71D8`, `/ 3` by the `0x55555556`
    /// multiply-high).
    CasterRing { index: u8, count: u8, div: i16 },
}

/// The seat a [`SpawnAnchor::AlongVictimHeading`] point starts from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum HeadingBase {
    Victim,
    Creature,
}

/// The seats an anchor may name beyond the creature and the victim: the
/// caster and the live party members (`None` for an empty or dead seat).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct AnchorSeats {
    pub caster: Option<ModuleSeat>,
    /// The caster's display trio `+0x3C..+0x40`, facing its `+0x46`.
    pub caster_body: Option<ModuleSeat>,
    /// The victim's display trio, facing its `+0x46`.
    pub victim_body: Option<ModuleSeat>,
    /// The creature seat's display trio `+0x3C..+0x40`.
    pub creature_body: Option<ModuleSeat>,
    pub party: [Option<ModuleSeat>; 3],
    /// The framing depth `ctx[+0x6D0]`, the scale PROT 0913 passes.
    pub depth: i16,
    /// The camera focus pair as a world point, `-*(0x80089118)` /
    /// `-*(0x80089120)`.
    pub camera_focus_xz: [i16; 2],
    /// The TR z global `*(0x800840C0)`, in its own (prescaled) units.
    pub camera_tr_z: i32,
}

/// Resolve one spawn call's `(a0, a1)` - the position trio and the angle
/// trio `FUN_80021B04` seats the record on - from the seats the arm read and
/// the shot it armed this pass. `None` when the anchor's seat or shot is not
/// there.
pub fn spawn_anchor_point(
    anchor: SpawnAnchor,
    creature: Option<ModuleSeat>,
    victim: Option<ModuleSeat>,
    shot: Option<ModuleShot>,
) -> Option<([i16; 3], [i16; 3])> {
    spawn_anchor_point_with(anchor, creature, victim, shot, AnchorSeats::default())
}

/// [`spawn_anchor_point`] with the caster and party seats as well.
pub fn spawn_anchor_point_with(
    anchor: SpawnAnchor,
    creature: Option<ModuleSeat>,
    victim: Option<ModuleSeat>,
    shot: Option<ModuleShot>,
    seats: AnchorSeats,
) -> Option<([i16; 3], [i16; 3])> {
    let seat_at = |s: ModuleSeat| ([s.x, s.y, s.z], [0, s.facing as i16, 0]);
    Some(match anchor {
        SpawnAnchor::CreatureRaised { dy } => {
            let c = creature?;
            ([c.x, c.y.wrapping_add(dy), c.z], [0, c.facing as i16, 0])
        }
        SpawnAnchor::Caster { y } => {
            let c = seats.caster?;
            ([c.x, y, c.z], [0, c.facing as i16, 0])
        }
        SpawnAnchor::CasterBody => seat_at(seats.caster_body?),
        SpawnAnchor::CreatureBody => {
            let c = seats.creature_body?;
            ([c.x, c.y, c.z], [0; 3])
        }
        // A host with no creature body (the module run without its actor)
        // falls back on the seat the body stands on.
        SpawnAnchor::CreatureBodyFacing => seat_at(seats.creature_body.or(creature)?),
        SpawnAnchor::CasterShifted { dy, dz } => {
            let c = seats.caster?;
            (
                [c.x, c.y.wrapping_add(dy), c.z.wrapping_add(dz)],
                [0, c.facing as i16, 0],
            )
        }
        SpawnAnchor::ShotPointFacing { y, yaw } => {
            let s = shot?;
            let f = creature.map_or(0, |c| c.facing as i16);
            (
                [s.focus[0].wrapping_neg(), y, s.focus[2].wrapping_neg()],
                [0, f.wrapping_add(yaw), 0],
            )
        }
        SpawnAnchor::ShotPointAgainstFacing { y, yaw } => {
            let s = shot?;
            let f = creature.map_or(0, |c| c.facing as i16);
            (
                [s.focus[0].wrapping_neg(), y, s.focus[2].wrapping_neg()],
                [0, yaw.wrapping_sub(f), 0],
            )
        }
        SpawnAnchor::PartySeat(n) => seat_at((*seats.party.get(usize::from(n))?)?),
        SpawnAnchor::CasterRing { index, count, div } => {
            let c = seats.caster?;
            let a = ((u32::from(index) << 12) / u32::from(count.max(1))) as u16;
            let (sin, cos) = trig12(a);
            let d = i32::from(div);
            (
                [
                    (i32::from(c.x) + i32::from(cos) / d) as i16,
                    0,
                    (i32::from(c.z) + i32::from(sin) / d) as i16,
                ],
                [0, a as i16, 0],
            )
        }
        SpawnAnchor::LiteralScaled { pos, rot, .. } => (pos, rot),
        SpawnAnchor::CameraFocusTrZScaled => (
            [seats.camera_focus_xz[0], 0, seats.camera_focus_xz[1]],
            [0; 3],
        ),
        SpawnAnchor::CasterUnturned { y } => {
            let c = seats.caster?;
            ([c.x, y, c.z], [0; 3])
        }
        SpawnAnchor::CreatureYaw { yaw } => {
            let c = creature?;
            ([c.x, c.y, c.z], [0, (c.facing as i16).wrapping_add(yaw), 0])
        }
        SpawnAnchor::VictimDepthScaled => seat_at(victim?),
        SpawnAnchor::CreatureFrame {
            div,
            side,
            extra,
            y,
            yaw,
            roll,
        } => {
            let c = creature?;
            let (sin, cos) = trig12(c.facing & 0xFFF);
            let (sin, cos) = (i32::from(sin), i32::from(cos));
            let q = |v: i32, d: i16| if d == 0 { 0 } else { v / i32::from(d) };
            let x = i32::from(c.x) - q(sin, div) - q(cos, side) - q(sin, extra);
            let z = i32::from(c.z) - q(cos, div) + q(sin, side) - q(cos, extra);
            (
                [x as i16, y, z as i16],
                [0, (c.facing as i16).wrapping_add(yaw), roll],
            )
        }
        SpawnAnchor::VictimColumn { index } => {
            let v = victim?;
            (
                // The yaw is the ring's `rand() % 0xFFF`, which the host
                // draws on the world stream and stores once it is seated.
                [v.x, -0x40 * i16::from(index), v.z],
                [0, 0, 0],
            )
        }
        SpawnAnchor::CreatureDepth { x, y } => ([x, y, seats.creature_body?.z], [0; 3]),
        SpawnAnchor::Creature => seat_at(creature?),
        SpawnAnchor::CreatureOnShot => {
            let c = creature?;
            ([c.x, c.y, c.z], shot?.angles)
        }
        SpawnAnchor::Victim => seat_at(victim?),
        SpawnAnchor::ShotFocus | SpawnAnchor::ShotFocusScaled { .. } => {
            let s = shot?;
            (s.focus, s.angles)
        }
        SpawnAnchor::ShotPoint { y, roll } => {
            let s = shot?;
            (
                [s.focus[0].wrapping_neg(), y, s.focus[2].wrapping_neg()],
                [s.angles[0], 0, roll.unwrap_or(s.angles[2])],
            )
        }
        SpawnAnchor::CreatureGround { y } => {
            let c = creature?;
            ([c.x, y, c.z], [0; 3])
        }
        SpawnAnchor::CreatureOffset { dx, y, dz, rot } => {
            let c = creature?;
            ([c.x.wrapping_add(dx), y, c.z.wrapping_add(dz)], rot)
        }
        SpawnAnchor::CreatureBeforeHeight { y } => {
            let c = creature?;
            ([c.x, y, c.z], [0, c.facing as i16, 0])
        }
        SpawnAnchor::Literal { pos, rot } => (pos, rot),
        SpawnAnchor::CreatureScaled { .. } => seat_at(creature?),
        SpawnAnchor::VictimOffset { dx, y, dz } => {
            let v = victim?;
            ([v.x.wrapping_add(dx), y, v.z.wrapping_add(dz)], [0; 3])
        }
        SpawnAnchor::VictimFlat => {
            let v = victim?;
            ([v.x, v.y, v.z], [0; 3])
        }
        SpawnAnchor::VictimRot { rot } => {
            let v = victim?;
            ([v.x, v.y, v.z], rot)
        }
        SpawnAnchor::VictimBodyCasterRot => {
            let v = seats.victim_body?;
            let f = seats.caster.map_or(0, |c| c.facing as i16);
            ([v.x, v.y, v.z], [0, f, 0])
        }
        SpawnAnchor::VictimBodyGroundCasterRot => {
            let v = seats.victim_body?;
            let f = seats.caster.map_or(0, |c| c.facing as i16);
            ([v.x, 0, v.z], [0, f, 0])
        }
        SpawnAnchor::VictimBodyGround { .. } => {
            let v = seats.victim_body?;
            ([v.x, 0, v.z], [0, v.facing as i16, 0])
        }
        SpawnAnchor::CasterCreatureRot => {
            let c = seats.caster?;
            let f = creature.map_or(0, |k| k.facing as i16);
            ([c.x, c.y, c.z], [0, f, 0])
        }
        // The host resolves it from the arm's own direction.
        SpawnAnchor::ArmPoint => return None,
        SpawnAnchor::AlongVictimHeading { base, div, y } => {
            let v = victim?;
            let from = match base {
                HeadingBase::Victim => v,
                HeadingBase::Creature => creature?,
            };
            let (sin, cos) = trig12(v.facing & 0xFFF);
            let d = i32::from(div);
            (
                [
                    (i32::from(from.x) + i32::from(sin) / d) as i16,
                    y,
                    (i32::from(from.z) + i32::from(cos) / d) as i16,
                ],
                [0; 3],
            )
        }
    })
}

/// The scale one spawn call seats its record at (`a3`, stored at `+0x72` by
/// `FUN_80021B04` at `0x80021DAC`): `0x1000` at nearly every call; PROT
/// 0911 arm 9 and PROT 0919 arm 7 pass the healed group's extent
/// (`lh a3,0x2C(sp)`, the TR z of the shot they armed, as the builder left it),
/// and a [`SpawnAnchor::LiteralScaled`] call its own.
pub fn spawn_anchor_scale(
    anchor: SpawnAnchor,
    shot: Option<ModuleShot>,
    seats: AnchorSeats,
) -> u16 {
    match anchor {
        SpawnAnchor::VictimDepthScaled => seats.depth as u16,
        SpawnAnchor::VictimColumn { index } => {
            let (_, cos) = trig12(0x380 + 16 * u16::from(index));
            let k = i32::from(cos).abs() + 0x800;
            ((k * i32::from(seats.depth)) >> 12) as u16
        }
        // The tween builder rewrites the shot's stack TR z in place
        // (`(z << 8) / 0xA0`, `FUN_801D829C`) before the call reads it back.
        SpawnAnchor::ShotPointFacing { .. } | SpawnAnchor::ShotPointAgainstFacing { .. } => shot
            .map(|s| s.tr[2])
            .filter(|&z| z > 0)
            .map_or(0x1000, |z| ((i32::from(z) << 8) / 0xA0) as u16),
        SpawnAnchor::LiteralScaled { scale, .. } => scale,
        SpawnAnchor::CameraFocusTrZScaled => seats.camera_tr_z as u16,
        SpawnAnchor::ShotFocusScaled { scale } => scale,
        SpawnAnchor::CreatureScaled { scale } => scale,
        SpawnAnchor::VictimBodyGround { scale } => scale,
        _ => 0x1000,
    }
}

/// Which record one module spawn call hands `FUN_80021B04` as `a2`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SpawnRecord {
    /// A record in the module's own image, by slot-B VA (`lui`/`addiu`).
    Module(u32),
    /// A record the battle overlay (PROT 0898, slot A) points at: `a2` is
    /// loaded from the pointer word at this VA (`lw a2, lo(hi)`), an entry of
    /// the effect-prototype table `0x801F6324`.
    BattleProto(u32),
}

/// One `FUN_80021B04` call out of a module arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleSpawn {
    pub record: SpawnRecord,
    pub anchor: SpawnAnchor,
}

/// One `efect.dat` pool spawn `FUN_801DFDF0(id, point, angle)` out of a
/// module arm's tick body: effect `id` on the point `anchor` names, turned
/// `angle`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleEffect {
    pub id: u8,
    pub anchor: SpawnAnchor,
    pub angle: EffectAngle,
}

/// The `a2` a module's [`ModuleEffect`] passes the pool spawner.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectAngle {
    /// A literal the arm loads.
    Literal(i16),
    /// The heading `+0x46` of the seat the anchor stands on (`lh a2,0x46(sN)`)
    /// plus this offset.
    AnchorFacing(i16),
}

/// One `FUN_80058490(&rect, dst_x, dst_y)` - a VRAM-to-VRAM `MoveImage` - out
/// of a module arm. The rect is the four halfwords the arm builds in the
/// packet buffer `*(0x1F8003A0)`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ModuleVramMove {
    pub src: (u16, u16),
    pub size: (u16, u16),
    pub dst: (u16, u16),
}

/// A module arm's direct writes into the live camera globals - pitch
/// `0x8007B790`, TR x `0x800840B8`, TR y `0x800840BC`, TR z `0x800840C0` -
/// added every pass, held or not, on top of whatever the last shot landed.
/// The TR z delta is in the global's own (prescaled) units.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct ModuleNudge {
    pub pitch: i16,
    pub tr_x: i16,
    pub tr_y: i16,
    pub tr_z: i16,
    /// The creature seat's height `+0x36`, written beside the camera globals
    /// on the same passes (PROT 0905's arm 10 lifts Vera off the field by
    /// `p / 2`, `sh v0,0x36(s4)` at `0x801F8000`).
    pub creature_y: i16,
}

impl ArmDirection {
    pub const HOLD: Self = Self {
        hold: true,
        shot: None,
        follow: None,
        end_frame: false,
        nudge: None,
        spawns: &[],
        effects: &[],
        arm_point: None,
        vram_move: None,
        caption: None,
        fades: &[],
        kills_fades: false,
        jump: None,
        drift: None,
        drift_after_shot: false,
        drift_first: false,
        ribbons: None,
        tr_z_store: None,
        roll_store: None,
        globals_store: None,
        seat_store: None,
        rest_drift: None,
    };
    pub(super) const PASS: Self = Self {
        hold: false,
        shot: None,
        follow: None,
        end_frame: false,
        nudge: None,
        spawns: &[],
        effects: &[],
        arm_point: None,
        vram_move: None,
        caption: None,
        fades: &[],
        kills_fades: false,
        jump: None,
        drift: None,
        drift_after_shot: false,
        drift_first: false,
        ribbons: None,
        tr_z_store: None,
        roll_store: None,
        globals_store: None,
        seat_store: None,
        rest_drift: None,
    };
    pub(super) fn shot(shot: ModuleShot) -> Self {
        Self {
            shot: Some(shot),
            ..Self::PASS
        }
    }
    pub(super) fn drifted(self, drift: CaptureDrift) -> Self {
        Self {
            drift: Some(drift),
            ..self
        }
    }
    pub(super) fn nudged(self, nudge: ModuleNudge) -> Self {
        Self {
            nudge: Some(nudge),
            ..self
        }
    }
}

/// `FUN_80019B28(a.z, a.x, b.z, b.x)` - the heading from `a` to `b`.
pub fn heading(a: ModuleSeat, b: ModuleSeat) -> u16 {
    bearing_12bit_approx(a.z, a.x, b.z, b.x)
}

/// The facing a capture-class body's opening turn gives its caster: the
/// bearing `FUN_80019B28` from the caster onto its target plus a half turn,
/// `+0x46 = (bearing + 0x800) & 0xFFF`. For the party code `8` the target is
/// the row's centroid `FUN_801DCEAC(8, ..)` measures, negated off the stack
/// (`ModuleCamState::target_aim`, fed for [`CAPTURE_TARGET_AIM_BODIES`]);
/// for a seat code, the victim seat's live pair. The idiom, read off PROT
/// 0936 (`0x801F6B48..0x801F6B8C`), 0939 (`0x801F6AC4..0x801F6B18`), 0946
/// (`0x801F6B04..0x801F6B58`), 0953 (`0x801F6BB4..0x801F6C08`), 0956 and
/// 0963; PROT 0937's (`0x801F6B04..0x801F6B30`) takes the seat alone.
pub fn caster_turn_onto_target(st: &ModuleCamState, seats: ModuleCamSeats) -> u16 {
    let c = seats.caster;
    let onto = match st.target_aim.filter(|_| st.target_code == Some(8)) {
        Some(a) => bearing_12bit_approx(
            a.centroid_z.wrapping_neg(),
            a.centroid_x.wrapping_neg(),
            c.z,
            c.x,
        ),
        None => heading(seats.victim, c),
    };
    onto.wrapping_add(0x800) & 0xFFF
}

/// Half a trig sample, rounded toward zero - the `srl 0x1f; addu; sra 1`
/// idiom every placement arm uses.
pub(super) fn half(v: i16) -> i32 {
    i32::from(v) / 2
}

/// A yaw folded off a heading: `(k - heading) & 0xFFF`.
pub(super) fn yaw_from(k: i32, heading: u16) -> i16 {
    ((k - i32::from(heading)) & 0xFFF) as i16
}

/// The focus trio on a seat at floor height: `(-x, 0, -z)`.
pub(super) fn focus_on(seat: ModuleSeat) -> [i16; 3] {
    [seat.x.wrapping_neg(), 0, seat.z.wrapping_neg()]
}

mod aluru;
mod astral_slash;
mod blade_breath;
mod blazing_slash;
mod bloody_horns;
mod body_kit;
mod body_paced;
pub mod capture;
pub mod capture_countdown;
mod capture_spawns;
mod chaos_breath;
mod chaos_flare;
pub mod creature;
mod creature_spawns;
mod cross_beam;
mod curse;
mod curse_all;
mod dark_typhoon;
mod death_game;
mod doomsday;
mod earthquake;
mod element_change;
mod evil_seru_magic;
mod freed;
mod genocidal_cannon;
mod gilium_palma_horn;
mod gola_mushura_barra;
mod hyper_crush;
mod hyper_lightning;
mod jedo_iota_mule;
mod jugger_power;
mod juggernaut;
mod kemaro;
mod kiss_of_death;
mod lapis_wave;
mod megaton_press;
mod melt_spray;
mod meta_terra_ozma;
mod nighto;
mod nova;
mod orb;
mod paralyzing_wave;
mod plasma_strike;
mod power_charge;
mod power_up;
mod puera;
mod rolling_flare;
mod scythe_wind;
mod seru;
mod shadow_break;
mod spoon;
mod spore_gas;
mod steal;
mod stone_circle;
pub mod summon_holds;
mod swordie;
mod terror_scream;
mod theeder_gizam;
mod thunder_storm;
mod ultimate_rave;
mod v_windhash;
mod viguro;
mod void_accessories;
mod water_column;
mod water_crystals;
mod water_hazard;
mod white_shield;
pub use aluru::*;
pub use astral_slash::{ASTRAL_SLASH_BODY, astral_slash_camera};
pub use blade_breath::{
    BLADE_BREATH_BODY, BLADE_BREATH_STRIKE_CURSOR, CaptureVictimSettle, GIGATON_PRESS_BODY,
    GIGATON_PRESS_DEBRIS, GIGATON_PRESS_STRIKE_CURSOR, THUNDER_NEEDLE_BODY,
    THUNDER_NEEDLE_RING_SPAN, THUNDER_NEEDLE_RING_STREAKS, THUNDER_NEEDLE_RING_TRAIL,
    THUNDER_NEEDLE_STRIKE_CURSOR, THUNDER_NEEDLE_TAIL_CURSOR, WIND_UP_SHOT_FRAMES,
    blade_breath_camera, capture_approach_follows, capture_approach_reach,
    capture_approach_turns_victim, capture_approach_yaw_base, capture_victim_settle,
    gigaton_press_camera, gigaton_press_debris, gigaton_press_jump_height, thunder_needle_camera,
    thunder_needle_ring,
};
pub use blazing_slash::{
    BLAZING_SLASH_BODY, BLAZING_SLASH_COUNTDOWN, BLAZING_SLASH_READOUT_ARM, blazing_slash_camera,
    blazing_slash_hop_height,
};
pub use bloody_horns::{BLOODY_HORNS_BODY, BLOODY_HORNS_COUNTDOWN, bloody_horns_camera};
pub use capture::*;
pub use capture_countdown::{ArmCountdown, CountdownWrite, arm_countdown, capture_arm_countdowns};
pub use capture_spawns::*;
pub use chaos_breath::{CHAOS_BREATH_BODY, chaos_breath_camera};
pub use chaos_flare::{
    CHAOS_FLARE_BODY, CHAOS_FLARE_BURST_RECORDS, CHAOS_FLARE_CHARGE_RECORDS, chaos_flare_camera,
};
pub use creature::*;
pub use creature_spawns::*;
pub use cross_beam::{CROSS_BEAM_COUNTDOWN, cross_beam_camera};
pub use curse::{CURSE_BODY, CURSE_RECORDS, curse_camera};
pub use curse_all::{CURSE_ALL_BODY, CURSE_ALL_RECORDS, curse_all_camera};
pub use dark_typhoon::{DARK_TYPHOON_BODY, dark_typhoon_camera, dark_typhoon_ring};
pub use death_game::{
    CARD_BACK_RECORD, CARD_RECORDS, CARD_REVEAL_RECORDS, DEATH_GAME_BODY, DEATH_GAME_PROT,
    DeathGame, DeathGameLabel, DeathGameOutcome, DeathGamePad, DeathGameSprite,
    LABEL_FIRST_CENTRE_X, LABEL_ROWS_Y, LABEL_STEP_X, OPEN_CUE as DEATH_GAME_OPEN_CUE, PICK_RECORD,
    death_game_camera, head_string, is_card_record, label_pair,
};
pub use doomsday::{
    DOOMSDAY_BODY, DOOMSDAY_LINE_UP_X, DOOMSDAY_RING_COUNT, DOOMSDAY_RING_RECORD, doomsday_camera,
    doomsday_ring_part_words,
};
pub use earthquake::{EARTHQUAKE_COUNTDOWN, ROCK_RECORDS, earthquake_camera, rock_point};
pub use element_change::{
    ELEMENT_CHANGE_BODY, ELEMENT_CHANGE_CONE_RECORDS, ELEMENT_CHANGE_COUNTDOWN,
    ELEMENT_STRIKE_BODY, ELEMENT_STRIKE_FLUSH_SPARES, THUNDER_SPRAY_ROUNDS, element_change_camera,
    element_strike_camera,
};
pub use evil_seru_magic::*;
pub use freed::*;
pub use genocidal_cannon::{
    GENOCIDAL_CANNON_BODY, GENOCIDAL_CANNON_FLUSH_SPARES, GENOCIDAL_CANNON_WASH_ARM_STORE,
    WASH_ARM_STEP_STORES, genocidal_cannon_camera,
};
pub use gilium_palma_horn::*;
pub use gola_mushura_barra::*;
pub use hyper_crush::hyper_crush_camera;
pub use hyper_lightning::hyper_lightning_camera;
pub use jedo_iota_mule::*;
pub use jugger_power::{JUGGER_POWER_BODY, jugger_power_camera};
pub use juggernaut::*;
pub use kemaro::*;
pub use kiss_of_death::{
    KISS_OF_DEATH_ARM0_RECORDS, KISS_OF_DEATH_ARM0_SHOT_FRAMES, KISS_OF_DEATH_BODY,
    KISS_OF_DEATH_COUNTDOWN, KISS_OF_DEATH_PASS_RECORD, kiss_of_death_camera,
};
pub use lapis_wave::{LAPIS_WAVE_SEAT_RECORDS, lapis_wave_camera};
pub use megaton_press::{
    MEGATON_PRESS_BODY, MEGATON_PRESS_COUNTDOWN, megaton_press_camera, megaton_press_jump_height,
};
pub use melt_spray::{MELT_SPRAY_BODY, melt_spray_camera};
pub use meta_terra_ozma::*;
pub use nighto::*;
pub use nova::*;
pub use orb::*;
pub use paralyzing_wave::{PARALYZING_WAVE_BODY, paralyzing_wave_camera};
pub use plasma_strike::{
    NEO_STAR_SLASH_BODY, PLASMA_STRIKE_ARM5_CURSOR, PLASMA_STRIKE_BODY, PLASMA_STRIKE_BURST_CURSOR,
    PLASMA_STRIKE_COUNTDOWN, neo_star_slash_camera, plasma_strike_camera,
};
pub use power_charge::{POWER_CHARGE_BODY, POWER_CHARGE_RECORD, power_charge_camera};
pub use power_up::{POWER_UP_BODY, POWER_UP_COUNTDOWN, power_up_camera};
pub use puera::*;
pub use rolling_flare::{ROLLING_FLARE_BODY, ROLLING_FLARE_WALK_REACH, rolling_flare_camera};
pub use scythe_wind::{
    SCYTHE_WIND_BODY, SCYTHE_WIND_COUNTDOWN, scythe_wind_camera, scythe_wind_reseat_pins,
};
pub use seru::*;
pub use shadow_break::{
    SHADOW_BREAK_BLADES, SHADOW_BREAK_BODY, SHADOW_BREAK_BURST_RECORD, SHADOW_BREAK_FALL_RECORD,
    SHADOW_BREAK_OPENING_RECORD, SHADOW_BREAK_RISE, shadow_break_camera, shadow_break_ring,
};
pub use spoon::*;
pub use spore_gas::{spore_gas_camera, spore_gas_hit_spawn};
pub use steal::{STEAL_BODY, steal_camera, steal_voice};
pub use stone_circle::{
    RING_RECORDS, STONE_CIRCLE_BODY, STONE_CIRCLE_COUNTDOWN, stone_circle_camera,
};
pub use swordie::*;
pub use terror_scream::{TERROR_SCREAM_BODY, terror_scream_camera};
pub use theeder_gizam::*;
pub use thunder_storm::{
    STORM_RAY_RECORD, STORM_SCATTER_PAIRS, STORM_SCATTER_RECORDS, THUNDER_STORM_BODY,
    THUNDER_STORM_COUNTDOWN, thunder_storm_camera,
};
pub use ultimate_rave::*;
pub use v_windhash::{V_WINDHASH_COUNTDOWN, v_windhash_camera};
pub use viguro::*;
pub use void_accessories::{VOID_ACCESSORIES_BODY, VOID_RECORDS, void_accessories_camera};
pub use water_column::{WATER_COLUMN_COUNTDOWN, water_column_camera};
pub use water_crystals::{WATER_CRYSTALS_COUNTDOWN, water_crystals_camera};
pub use water_hazard::{water_hazard_camera, water_hazard_ring};
pub use white_shield::{
    WHITE_SHIELD_BODY, WHITE_SHIELD_COUNTDOWN, WHITE_SHIELD_RECORD, white_shield_camera,
};

pub(super) fn gate(hold: bool) -> ArmDirection {
    if hold {
        ArmDirection::HOLD
    } else {
        ArmDirection::PASS
    }
}

/// One directed module arm: its camera / countdown half, run before the
/// phase-chain body.
pub type ModuleDirector = fn(&mut ModuleCamState, u8, ModuleCamSeats) -> ArmDirection;

/// What the host needs to know about a directed module besides its arms.
#[derive(Debug, Clone, Copy)]
pub struct ModuleProfile {
    /// The arms.
    pub direct: ModuleDirector,
    /// The phase arm the module lands its outcome in: once the phase has
    /// passed it, the hit / restore has been applied. `None` for a director
    /// that only arms the camera over arms it does not pace: the band's
    /// length then stays the engine stager's.
    pub hit_arm: Option<u8>,
    /// The phase arm the module walks its creature in, if it walks one: the
    /// host starts the creature's walk there and reports its arrival back
    /// through [`ModuleCamState::creature_arrived`]. A module with none keeps
    /// its creature where it seated it.
    pub walk_arm: Option<u8>,
    /// Whether the director owns the module phase. `false` for a
    /// director that runs **beside** a ported tick body
    /// ([`ModuleProfile::body_paced`]): it reads the phase the body is
    /// about to run, never holds it, and only arms the camera.
    pub owns_phase: bool,
    /// Whether the director reports the module's own spawn calls per arm
    /// ([`ArmDirection::spawns`]). The host then seats each record on the
    /// pass its arm makes the call, instead of seating the module's whole
    /// record set on the stager's first tick.
    pub stages_spawns: bool,
    /// The phase arm whose pass seats the creature (`jal 0x801F19EC`,
    /// [`module_seat_arm`]). The host seats it once the module's phase
    /// reaches this arm rather than on the stager's first tick. `None` where
    /// the module seats it at once.
    pub seat_arm: Option<u8>,
    /// Whether the director **is** the module's phase chain: a module whose
    /// arms are countdown gates and camera writes, with no tick body ported
    /// beside it. The director then owns the phase (a pass advances it, or
    /// stores [`ArmDirection::jump`]), its holds hold `0x36` like a ported
    /// body's ([`Self::hit_arm`] is set), and the band runs until the phase
    /// reaches `0xFF`.
    pub director_body: bool,
}

/// The summon modules whose hit arm skips a monster in Stone whole: the loop
/// tests `+0x16E & 4` ahead of its `FUN_801DD0AC` and steps past the seat, so
/// a Stoned monster takes no roll, no reaction, no tint and no turn. The band's
/// fold of these casts leaves such a seat out. The other summon hits roll a
/// Stoned seat, whose roll the finisher zeroes (`0x801DE2DC..0x801DE2F8`), and
/// stage its reaction all the same.
///
/// | PROT | Hit arm | The test |
/// |---|---|---|
/// | 0903 Gimard | `0xB` | `0x801F7480..0x801F749C` |
/// | 0914 Gola Gola | `0xD` | `0x801F76FC..0x801F7708` |
/// | 0920 Slippery | 9 | `0x801F7828..0x801F7834` |
/// | 0921 Iota | `0xA` | `0x801F7BCC..0x801F7BD8` |
/// | 0922 Puera | `0x17` | `0x801F8E00..0x801F8E0C` |
/// | 0923 Gilium | `0x15` | `0x801F88EC..0x801F88F8` |
/// | 0928 Palma | `0x13` | `0x801F89D4..0x801F89E0` |
/// | 0929 Mule | 18 | `0x801F873C..0x801F8748` |
/// | 0934 Ozma | `0x18` | `0x801F8DE8..0x801F8DF4` |
pub const STONE_SKIPPING_HITS: [u32; 9] = [903, 914, 920, 921, 922, 923, 928, 929, 934];

/// The directed profile of a player-Seru module, by owning PROT entry.
/// `None` for a module whose camera arms are not ported: its phase chain then
/// runs ungated, as before.
pub fn module_profile(prot_entry: u32) -> Option<ModuleProfile> {
    match prot_entry {
        903 => Some(ModuleProfile {
            direct: gimard_direct,
            hit_arm: Some(GIMARD_WALK_ARM),
            walk_arm: Some(GIMARD_WALK_ARM),
            owns_phase: true,
            stages_spawns: true,
            seat_arm: module_seat_arm(903),
            director_body: false,
        }),
        // PROT 0904's director gates arms 2..6 and 14 and arms the camera
        // beside the ported tick body, which paces arms 7..13 itself
        // (`crate::seru_magic_ticks::theeder_tick`).
        904 => Some(ModuleProfile {
            direct: theeder_direct,
            // The sweep strikes when its ray reaches a seat (`0x801F7D38`):
            // the host folds on that tick's hit, and past the arm if the ray
            // met no seat.
            hit_arm: Some(crate::seru_magic_ticks::THEEDER_SWEEP_ARM),
            walk_arm: None,
            owns_phase: false,
            // Arm 3's glow and arm 7's two mouth records, each on its pass;
            // the stager's record on its callers' op `0x20`.
            stages_spawns: true,
            seat_arm: module_seat_arm(904),
            director_body: false,
        }),
        // PROT 0906's director gates every counted arm beside the ported
        // tick body; its phase-5 clock stands in for the spawned record's
        // stager call that releases the phase hole. It reports arms 4, 7
        // and 12's spawn calls.
        906 => Some(ModuleProfile {
            direct: gizam_direct,
            hit_arm: Some(crate::seru_magic_ticks::GIZAM_SWEEP_ARM),
            walk_arm: None,
            owns_phase: false,
            stages_spawns: true,
            seat_arm: module_seat_arm(906),
            director_body: false,
        }),
        905 => Some(ModuleProfile {
            direct: vera_direct,
            hit_arm: Some(VERA_RESTORE_ARM),
            walk_arm: None,
            owns_phase: true,
            stages_spawns: true,
            seat_arm: module_seat_arm(905),
            director_body: false,
        }),
        // PROT 0907's countdowns, clip gate, camera and spawn calls, beside
        // its ported tick body; the outcome lands once the fork arm has
        // passed.
        907 => Some(ModuleProfile {
            direct: nighto_direct,
            hit_arm: Some(crate::seru_magic_ticks::NIGHTO_FORK_ARM),
            walk_arm: None,
            owns_phase: true,
            stages_spawns: true,
            seat_arm: module_seat_arm(907),
            director_body: false,
        }),
        908 => Some(ModuleProfile {
            direct: zenoir_direct,
            hit_arm: Some(ZENOIR_FINISH_ARM),
            walk_arm: None,
            owns_phase: true,
            stages_spawns: true,
            seat_arm: module_seat_arm(908),
            director_body: false,
        }),
        // PROT 0909's countdowns and camera ride beside its ported tick body;
        // its two rendezvous arms are released by the stager its own parts
        // call, so the parts are seated on the arms that spawn them.
        909 => Some(ModuleProfile {
            direct: viguro_direct,
            hit_arm: Some(crate::seru_magic_ticks::VIGURO_DAMAGE_PHASE),
            walk_arm: None,
            owns_phase: true,
            stages_spawns: true,
            seat_arm: None,
            director_body: false,
        }),
        // The summon-creature modules' directors carry their whole phase
        // chain (`gola_mushura_barra`, `gilium_palma_horn`, `jedo_iota_mule`,
        // `meta_terra_ozma`): each paces the band and lands the outcome once
        // the phase passes its hit arm.
        914 => Some(
            ModuleProfile::director_body(gola_gola_direct, GOLA_GOLA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(914),
        ),
        915 => Some(
            ModuleProfile::director_body(mushura_direct, MUSHURA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(915),
        ),
        917 => Some(
            ModuleProfile::director_body(barra_direct, BARRA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(917),
        ),
        // PROT 0920's arms are countdown gates and camera writes end to end,
        // so its director carries the whole phase chain and paces the band:
        // the rain the draw tick runs between arms 5 and `0xFF` needs the
        // band to last that long.
        920 => {
            Some(ModuleProfile::director_body(slippery_direct, SLIPPERY_DAMAGE_ARM).seated_at(920))
        }
        923 => Some(
            ModuleProfile::director_body(gilium_direct, GILIUM_HIT_ARM)
                .with_staged_spawns()
                .seated_at(923),
        ),
        928 => Some(
            ModuleProfile::director_body(palma_direct, PALMA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(928),
        ),
        930 => Some(
            ModuleProfile::director_body(horn_direct, HORN_HEAL_ARM)
                .with_staged_spawns()
                .seated_at(930),
        ),
        931 => Some(
            ModuleProfile::director_body(jedo_direct, JEDO_HIT_ARM)
                .with_staged_spawns()
                .seated_at(931),
        ),
        // PROT 0916's director carries the whole chain; the damage path's
        // hit lands once the phase passes arm `0x12`, and the kill path's
        // HP store is the host's at arm `0x11`.
        916 => Some(
            ModuleProfile::director_body(aluru_direct, ALURU_HIT_ARM)
                .with_staged_spawns()
                .seated_at(916),
        ),
        921 => Some(
            ModuleProfile::director_body(iota_direct, IOTA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(921),
        ),
        929 => Some(
            ModuleProfile::director_body(mule_direct, MULE_HIT_ARM)
                .with_staged_spawns()
                .seated_at(929),
        ),
        932 => Some(
            ModuleProfile::director_body(meta_direct, META_HIT_ARM)
                .with_staged_spawns()
                .seated_at(932),
        ),
        933 => Some(
            ModuleProfile::director_body(terra_direct, TERRA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(933),
        ),
        934 => Some(
            ModuleProfile::director_body(ozma_direct, OZMA_HIT_ARM)
                .with_staged_spawns()
                .seated_at(934),
        ),
        // PROT 0910..0913's tick bodies hold their own arms (countdowns,
        // ramps and seat polls, `crate::seru_magic_ticks`), so each paces the
        // band like PROT 0904's: `0x36` holds on the body, the creature walks
        // nowhere the module does not move it, and the outcome lands once the
        // phase has passed the body's hit arm. Each director arms the camera
        // beside its body on the arm clock of `body_paced`.
        910 => Some(
            ModuleProfile::body_paced(swordie_direct, crate::seru_magic_ticks::SWORDIE_SLASH_ARM)
                .with_staged_spawns()
                .seated_at(910),
        ),
        911 => Some(
            ModuleProfile::body_paced(orb_direct, crate::seru_magic_ticks::ORB_HEAL_ARM)
                .with_staged_spawns()
                .seated_at(911),
        ),
        // PROT 0912's spawn calls are seated on the body's own passes
        // ([`freed_arm_spawns`]), not off the director.
        912 => Some(ModuleProfile {
            stages_spawns: true,
            ..ModuleProfile::body_paced(freed_direct, crate::seru_magic_ticks::FREED_DAMAGE_PHASE)
                .seated_at(912)
        }),
        913 => Some(
            ModuleProfile::body_paced(nova_direct, crate::seru_magic_ticks::NOVA_DAMAGE_PHASE)
                .with_staged_spawns()
                .seated_at(913),
        ),
        // Ported tick bodies paced by their countdown holds alone.
        918 | 919 | 922 | 924 | 925 | 927 => summon_holds::summon_hold_profile(prot_entry),
        _ => None,
    }
}

impl ModuleProfile {
    const fn director_body(direct: ModuleDirector, hit_arm: u8) -> Self {
        Self {
            direct,
            hit_arm: Some(hit_arm),
            walk_arm: None,
            owns_phase: true,
            stages_spawns: false,
            seat_arm: None,
            director_body: true,
        }
    }

    /// A director beside a ported tick body whose own holds pace the band
    /// (PROT 0904's shape): the body owns the phase, the director only arms
    /// the camera, and the outcome lands once the phase passes `hit_arm`.
    const fn body_paced(direct: ModuleDirector, hit_arm: u8) -> Self {
        Self {
            direct,
            hit_arm: Some(hit_arm),
            walk_arm: None,
            owns_phase: false,
            stages_spawns: false,
            seat_arm: None,
            director_body: false,
        }
    }

    /// The director reports its arms' spawn calls
    /// ([`ArmDirection::spawns`]), so the stager seats no record set of its
    /// own.
    const fn with_staged_spawns(mut self) -> Self {
        self.stages_spawns = true;
        self
    }

    const fn seated_at(mut self, prot_entry: u32) -> Self {
        self.seat_arm = module_seat_arm(prot_entry);
        self
    }

    /// Whether this director paces the band (the module's own tick body is
    /// ported and its holds hold `0x36`).
    pub const fn paces_band(&self) -> bool {
        self.hit_arm.is_some()
    }
}

/// The countdown an arm keeps on a pass its poll holds after its own gate let
/// go: the side-band wait or the drive poll returns busy ahead of the arm's
/// exit, so the exit's re-arm is never stored and the word keeps the gate's
/// drain alone. PROT 0923's arm 2 drains its word (`0x801F6C6C..0x801F6CAC`),
/// polls the drive (`0x801F6CB4..0x801F6CBC`, `bnez` to the busy return) and
/// only then adds `0x200` (`0x801F6CE8`): held on the poll, it arrives at its
/// next pass with the word at or under zero and passes as soon as the drive
/// is idle, one countdown in all.
///
/// `before` is the state the pass opened on and `ahead` the director's
/// would-pass from it. A would-pass that leaves the word positive has
/// re-armed it; the drain is then read off a pass of the arm on a word too
/// large to open (`direct` on `before` with the word raised), and a word the
/// gate had already spent stays where it stood.
///
/// An arm whose word is no gate keeps the would-pass word: a raised word that
/// still passes says the arm opens on something else. The body-paced
/// directors (PROT 0910..0913) count their arm clock up and pass on the body's
/// own phase, so PROT 0913's seek arm, held on the drive, keeps the clock its
/// pass re-armed; read as a drain it took the clock to `-0x0FFB_0001` and
/// the cast's camera off retail's (`nova_summon_mid_cast`).
pub fn polled_countdown(
    direct: ModuleDirector,
    before: &ModuleCamState,
    ahead: &ModuleCamState,
    phase: u8,
    seats: ModuleCamSeats,
) -> ModuleCountdown {
    // A would-pass drains the rest of its pass (`ModuleCountdown::drain_rest`)
    // as the tick that hands over; held on the poll, the pass goes on and
    // its later ticks drain their own share. The word keeps this tick's
    // drain alone: at a frame step of 2, PROT 0920's side-band arm 1 drained
    // `3 p` a pass where retail drains `2 p`, and arm 2 then ran out a pass
    // early and pushed nothing on retail's last push.
    let one_tick;
    let (before, ahead) = if before.countdown.1 > 0 {
        let mut b = *before;
        b.countdown.1 = 0;
        let mut a = b;
        direct(&mut a, phase, seats);
        one_tick = (b, a);
        (&one_tick.0, &one_tick.1)
    } else {
        (before, ahead)
    };
    if ahead.countdown.0 <= 0 {
        return ahead.countdown;
    }
    let mut kept = ahead.countdown;
    // The gate drains on the word the pass opened on (`pass_word`): a later
    // tick of a pass that opened positive drains though the word is spent.
    kept.0 = if before.pass_word() > 0 {
        const PROBE: i32 = 1 << 28;
        let mut probe = *before;
        probe.countdown.0 = PROBE;
        if !direct(&mut probe, phase, seats).hold {
            return ahead.countdown;
        }
        before.countdown.0 - (PROBE - probe.countdown.0)
    } else {
        before.countdown.0
    };
    kept
}

/// The poll arms whose TR z push sits behind a `blez` on the module word
/// that branches straight to the poll: the side-band arm 1 and the drive arm
/// 2 of PROT 0919 to 0924 (PROT 0920's `blez` at `0x801F6C18` to the side-band
/// read at `0x801F6C58`, and at `0x801F6CA0` to `jal 0x8003F2B8` at
/// `0x801F6CE4`; 0919 `0x801F6C9C` / `0x801F6D24`, 0921 `0x801F6C90` /
/// `0x801F6D1C`, 0922 `0x801F6C7C` / `0x801F6D08`, 0923 `0x801F6BF4` /
/// `0x801F6C78`, 0924 `0x801F6C28` / `0x801F6CAC`). A scan of every summon
/// image's poll sites (each `jal 0x8003F2B8` and each `lbu 0x276`) for a
/// branch landing on the poll finds no other camera store a gate skips:
/// PROT 0929's arm 1 gates its focus push on its own anchor halfword
/// (`beq` at `0x801F6D5C`), which its director already reads, and PROT
/// 0903's and 0905's gates skip module words only.
const WORD_GATED_PUSH: [(u32, u8); 12] = [
    (919, 1),
    (919, 2),
    (920, 1),
    (920, 2),
    (921, 1),
    (921, 2),
    (922, 1),
    (922, 2),
    (923, 1),
    (923, 2),
    (924, 1),
    (924, 2),
];

/// The hold a poll makes of a would-pass `d`: the arm keeps the drift and
/// nudge the director reports for the pass, since most arms make theirs ahead
/// of the poll (PROT 0914's arm 2 pushes TR z out on every pass its
/// side-band poll holds, its word spent or not). The arms of
/// [`WORD_GATED_PUSH`] make their push only while the module word is
/// positive, so once the word is spent a held pass pushes nothing.
pub fn polled_hold(
    entry: u32,
    phase: u8,
    d: ArmDirection,
    before: &ModuleCamState,
) -> ArmDirection {
    let spent = WORD_GATED_PUSH.contains(&(entry, phase)) && before.pass_word() <= 0;
    ArmDirection {
        drift: d.drift.filter(|_| !spent),
        nudge: d.nudge.filter(|_| !spent),
        ..ArmDirection::HOLD
    }
}

/// The arm of a summon module's tick body that holds on the creature
/// stream's CD read, `FUN_8003F2B8(1)` non-zero branching to the busy
/// return: PROT 0910's and 0913's arm 2 (`jal 0x8003F2B8` at `0x801F6CDC` /
/// `0x801F6D0C`, then `bne v0,zero`), behind arm 1's seek
/// `FUN_8003EAE4(0, 0xC)`. Retail spends as many vsyncs there as the drive
/// takes; the engine holds the arm on its drive model
/// (`legaia_engine_battle_vm::battle_cd_drive`, the band's
/// `World::module_drive_holds`). A capture taken on the arm is placed by the
/// arm alone (`legaia_engine_capture`'s phase gate).
///
pub const fn stream_poll_arm(prot_entry: u32) -> Option<u8> {
    match prot_entry {
        910 | 913 => Some(2),
        _ => None,
    }
}

/// Every arm of a summon module's tick body that polls the creature
/// stream's CD read `FUN_8003F2B8(1)`: [`stream_poll_arm`]'s, and PROT
/// 0905's arm 3 (`jal 0x8003F2B8` at `0x801F6E60`, then `bne v0,zero`),
/// behind arm 2's seek `FUN_8003EAE4(0, 7)`. PROT 0905's arm-1 shot walks on
/// through the wait, so a capture there stands as far into the shot as
/// retail's read lasted. Unlike PROT 0910 / 0913's, the flash's age still
/// places such a frame (`vera_summon_mid_cast`: gated on the arm alone, the
/// frame read `.971` against `.996`).
pub const fn creature_poll_arm(prot_entry: u32) -> Option<u8> {
    match prot_entry {
        905 => Some(3),
        _ => stream_poll_arm(prot_entry),
    }
}

/// The arm of a summon module's tick body that waits on the side-band
/// applier stage `ctx[+0x276]` ([`ModuleCamState::sideband_busy`]): PROT
/// 0930's arm 2 returns busy while the byte is up (`lbu v0,0x276(v0)` /
/// `bne v0,zero` at `0x801F6D60..0x801F6D68`) and, once it drops, issues its
/// creature seek `FUN_8003EAE4(0, 0xE)` and steps on. Retail spends as many
/// vsyncs there as the turn's side-band read takes -
/// `horn_summon_mid_cast` sits in it 28 vsyncs into the sustain, three
/// sparkle volleys in - while the engine's read is resident. PROT 0929's
/// arm 1 makes the same test (`0x801F6D94..0x801F6DA8`) behind its anchor
/// push, then seeks `FUN_8003EAE4(0, 0xE)`; PROT 0928's arm 1 the same
/// (`0x801F6D58..0x801F6D60`), and PROT 0931's arm 2
/// (`0x801F6D18..0x801F6D20`): `jedo_summon_mid_cast` holds that arm one
/// pass into the sustain with the byte at `8`. Every summon image makes this
/// read once ([the table](../../docs/subsystems/cast-module/notes-summon-holds.md#the-side-band-poll-arm)).
/// PROT 0923's sits on arm 1 behind that arm's drain (`lbu v0,0x276(v0)` /
/// `bne v0,zero` at `0x801F6C38..0x801F6C40`, then its seek
/// `FUN_8003EAE4(0, 0xD)`): `gilium_summon_mid_cast` stands there with the
/// word drained `56` past the `0x200` arm 0 stored. PROT 0924's arm 1
/// (the arm at `0x801F6C1C`) tests the byte behind its push (`lbu
/// v0,0x276(v0)` / `bne v0,zero` at `0x801F6C6C..0x801F6C74`), then seeks
/// `FUN_8003EAE4(0, 0x11)`.
pub const fn sideband_wait_arm(prot_entry: u32) -> Option<u8> {
    match prot_entry {
        904 | 909..=913 | 916 | 917 | 919..=925 | 927..=929 | 933 => Some(1),
        903 | 905..=908 | 914 | 915 | 918 | 930..=932 | 934 => Some(2),
        _ => None,
    }
}

/// The phase arm of a summon module's tick body that seats its creature:
/// the arm holding `jal 0x801F19EC` (which installs the streamed creature
/// as actor slot 7), read off each image's own phase dispatch at slot-B base
/// `0x801F69D8`. Where the arm also polls the stream (`FUN_8003F2B8(1)`)
/// the seat is on its first pass with the stream resident; elsewhere an
/// earlier arm polls and exits, and the seat arm runs after it. The engine's
/// stream is resident at once, so the creature appears as the module enters
/// this arm. `zenoir_summon_mid_cast` holds phase 3 with slot 7
/// still empty (`+0x14C == 0`, the seat at `(0, 0, 0)`), one arm short.
///
/// PROT 0909 (Viguro) is absent: its installer call is in arm 0 of its
/// stager `FUN_801F7AF4` (`0x801F7B2C`), which the part record `0x801F7E18`
/// that the tick body's arm 2 spawns reaches through op `0x20`.
///
/// REF: FUN_801F19EC
pub const fn module_seat_arm(prot_entry: u32) -> Option<u8> {
    Some(match prot_entry {
        903 => 3, // 0x801F6D3C
        904 => 4, // 0x801F6EC4
        905 => 5, // 0x801F7284
        906 => 4, // 0x801F6D10
        907 => 6, // 0x801F76C0
        908 => 4, // 0x801F6FC0
        910 => 2, // 0x801F6D10
        911 => 3, // 0x801F70B0
        912 => 2, // 0x801F6C34
        913 => 2, // 0x801F6D24
        914 => 3, // 0x801F6CA8
        915 => 5, // 0x801F6E5C
        916 => 4, // 0x801F7074
        917 => 3, // 0x801F6E38
        919 => 2, // 0x801F6DA8
        920 => 2, // 0x801F6CFC
        921 => 3, // 0x801F6FA4
        922 => 3, // 0x801F6DFC
        923 => 3, // 0x801F6DB0
        927 => 2, // 0x801F6D9C
        928 => 4, // 0x801F744C
        929 => 5, // 0x801F7080
        930 => 3, // 0x801F6E98
        931 => 4, // 0x801F6E28
        932 => 4, // 0x801F6EB0
        933 => 2, // 0x801F6D70
        934 => 5, // 0x801F7034
        _ => return None,
    })
}

/// The director for a player-Seru module, by owning PROT entry.
pub fn module_director(prot_entry: u32) -> Option<ModuleDirector> {
    module_profile(prot_entry).map(|p| p.direct)
}

/// The capture-class bodies whose directors frame or turn on the cast's
/// target group as `FUN_801DCEAC` measures it
/// ([`ModuleCamState::target_aim`]): every capture-class module image that
/// calls the routine (`jal 0x801DCEAC`) - Earthquake (0935), Hyper Crush
/// (0936), Mystic Circle and Chaos Breath (0938), Spore Gas (0939), Curse All
/// (0944), Call Wave / Big Wave (0946), Terio Punch (0953), Water Hazard
/// (0956) and Genocidal Cannon (0963). Each turns its caster onto the party
/// row's centroid for the target code `8` ([`caster_turn_onto_target`]); the
/// world feeds the aim to these. `capture_target_aim_sites` holds the table to
/// the module bytes on a disc.
pub const CAPTURE_TARGET_AIM_BODIES: &[u32] = &[935, 936, 938, 939, 944, 946, 953, 956, 963];

/// Whether PROT `prot_entry`'s capture-class director reads the target
/// group's aim ([`CAPTURE_TARGET_AIM_BODIES`]).
pub fn capture_body_reads_target_aim(prot_entry: u32) -> bool {
    CAPTURE_TARGET_AIM_BODIES.contains(&prot_entry)
}

#[cfg(test)]
mod tests;
