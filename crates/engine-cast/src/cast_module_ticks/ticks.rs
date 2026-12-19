//! The six tick bodies, plus PROT 0942 Power Up and PROT 0964 Element Change.

use super::*;

// ---------------------------------------------------------------------------
// The six tick bodies (`0x801CF4EC` / `0x801CF56C` arm, via the trampoline)
// ---------------------------------------------------------------------------

/// One tick body's phase-machine shape, recovered from its dispatch head.
#[derive(Debug, Clone, Copy)]
pub struct CastTickShape {
    /// Extraction PROT entry of the owning image.
    pub prot_entry: u32,
    /// Retail VA of the tick body.
    pub routine: u32,
    /// Phase values the dispatch accepts. A table head bounds with `sltiu`;
    /// a `beq`/`slti` chain head bounds with its widest `slti`.
    pub phase_arms: u16,
    /// `true` when the head is a `jr`-through-table (`sltiu` + word table),
    /// `false` when it is a `beq`/`slti` chain.
    pub table_head: bool,
}

/// The six tick bodies' dispatch shapes, read off each routine's own head.
pub const CAST_TICK_SHAPES: [CastTickShape; 6] = [
    // `sltiu v1, 5` at 0x801F6A98, table at 0x801F69D8.
    CastTickShape {
        prot_entry: 952,
        routine: 0x801F_6A0C,
        phase_arms: 5,
        table_head: true,
    },
    // `beq`/`slti` chain from 0x801F6A98; widest compare `slti v1, 4` plus
    // the `beq v1, 7` head test.
    CastTickShape {
        prot_entry: 957,
        routine: 0x801F_6A14,
        phase_arms: 8,
        table_head: false,
    },
    // `beq`/`slti` chain from 0x801F7A20; widest compare `slti v1, 8`.
    CastTickShape {
        prot_entry: 957,
        routine: 0x801F_798C,
        phase_arms: 8,
        table_head: false,
    },
    // `sltiu v1, 0x100` at 0x801F6E70, 256-word table at 0x801F69D8,
    // default arm 0x801F8CFC.
    CastTickShape {
        prot_entry: 958,
        routine: 0x801F_6DD8,
        phase_arms: 0x100,
        table_head: true,
    },
    // `sltiu v1, 8` at 0x801F6F68, table at 0x801F69D8.
    CastTickShape {
        prot_entry: 945,
        routine: 0x801F_6EDC,
        phase_arms: 8,
        table_head: true,
    },
    // `beq`/`slti` chain from 0x801F7578; widest compare `slti v1, 9`.
    CastTickShape {
        prot_entry: 960,
        routine: 0x801F_74E4,
        phase_arms: 9,
        table_head: false,
    },
];

/// The tick shape of the routine at `routine`, if it is one of the six.
pub fn tick_shape_for(routine: u32) -> Option<&'static CastTickShape> {
    CAST_TICK_SHAPES.iter().find(|s| s.routine == routine)
}

/// The shared body every tick in this band runs once per frame: bound the
/// module phase against the routine's own dispatch, run the arm, and advance
/// the phase exactly once unless the arm held.
///
/// `arm` returns `true` when the taken arm holds the phase (retail's
/// confirm-gated arms fall out of the dispatch without reaching an advance).
///
/// **The out-of-bound answer here is not retail's, deliberately.** Every one
/// of the bodies below opens by seeding a saved register with `1`, returns
/// that register, and lets **only** a terminal arm zero it - and the
/// out-of-range branch is aimed one instruction *past* that zeroing store, at
/// the return-value materialisation. So a phase past the `sltiu` bound
/// returns **Busy** in retail, and retail's drive loop (which advances only
/// on a zero return) would park there. The eleven bodies on this helper are
/// uniform in that shape; the seed / bound / latch / landing sites are, in
/// image order:
///
/// | PROT | routine | seed | bound | Done latch | out-of-range lands at |
/// |---|---|---|---|---|---|
/// | 0952 | `0x801F6A0C` | `0x801F6A58` | `0x801F6A98` `sltiu 5` | `0x801F70DC` | `0x801F70EC` |
/// | 0957 | `0x801F6A14` | `0x801F6A54` | chain from `0x801F6A98` | `0x801F7954` | `0x801F7958` |
/// | 0957 | `0x801F798C` | `0x801F79E0` | chain from `0x801F7A18` | `0x801F99BC` | `0x801F99C0` |
/// | 0958 | `0x801F6DD8` | `0x801F6E2C` | `0x801F6E70` `sltiu 0x100` | `0x801F8CF4` | `0x801F8CFC` |
/// | 0945 | `0x801F6EDC` | `0x801F6F38` | `0x801F6F68` `sltiu 8` | `0x801F769C` | `0x801F76C8` |
/// | 0960 | `0x801F74E4` | `0x801F7530` | chain from `0x801F7570` | `0x801F85F4` | `0x801F75B4` |
/// | 0925 | `0x801F6A00` | `0x801F6A70` | `0x801F6A68` `sltiu 0xA` | `0x801F7AA0` | `0x801F7ABC` |
/// | 0924 | `0x801F6A18` | `0x801F6A64` | `0x801F6AA8` `sltiu 0xC` | `0x801F77D0` | `0x801F77EC` |
/// | 0922 | `0x801F6A3C` | `0x801F6AA4` | `0x801F6AB4` `sltiu 0x19` | `0x801F90AC` | `0x801F90B0` |
/// | 0927 | `0x801F6A84` | `0x801F6A9C` | `0x801F6B04` `sltiu 0x1D` | `0x801F82D0` | `0x801F82D4` |
/// | 0949 | `0x801F6A10` | `0x801F6A70` | `0x801F6AA0` `sltiu 6` | `0x801F7588` | `0x801F758C` |
///
/// The port answers [`CastTickStep::Done`] instead, because the phase here is
/// the *engine's* (`World::run_cast_module_code` advances it) and a body that
/// walks past its own arms would otherwise hold the band's phase forever -
/// a softlock, not a fidelity gain. [`run_tick_latched`] is the helper whose
/// reported step **is** the register's, for the bodies whose terminal arms
/// are named.
///
/// REF: FUN_801F6A10 (`0x801F6AA4` the branch, `0x801F7588` the latch it
/// skips - the exemplar for all eleven)
pub(super) fn run_tick(
    ctx: &mut CastModuleCtx,
    arms: u16,
    arm: impl FnOnce(&mut CastModuleCtx) -> bool,
) -> CastTickStep {
    if u16::from(ctx.phase) >= arms {
        return CastTickStep::Done;
    }
    if !arm(ctx) {
        advance_phase(ctx);
    }
    CastTickStep::Busy
}

/// PROT 0952's terminal phase arm - the one arm that does not advance.
pub const ASTRAL_SLASH_TERMINAL_ARM: u8 = 4;
/// The clip PROT 0952's arm 2 stages (`addiu v0,zero,0xa; sb v0,0x1da(s0)`
/// at `0x801F6D88`).
pub const ASTRAL_SLASH_ARM2_CLIP: u8 = 0x0A;
/// The walk clip PROT 0952's arm 0 stages out of reach: a literal `1`
/// (`li v1,0x1` at `0x801F6B7C`), not a step of the caster's current clip.
pub const ASTRAL_SLASH_WALK_CLIP: u8 = 1;

/// The PROT 0952 arm that parks the battle's strike cursor: arm 2 stores
/// `ctx[+0x15] = 0xFF` (`li v0,0xff` / `sb v0,0x15(v1)` at
/// `0x801F6E74..0x801F6E78`) as it stages clip `0x0A`. With the cursor
/// parked, the melee kernel `FUN_801EC3E4` writes the accumulated total into
/// live HP on the clip's last listed beat (`0x801EE9A4..0x801EE9EC`), so the
/// cast's damage lands mid-swing, not at the band's exit.
pub const ASTRAL_SLASH_STRIKE_PARK_ARM: u8 = 2;

/// The party byte arm 3 tests before it raises the victim's rate: Noa.
pub const ASTRAL_SLASH_RATE_CHARACTER: u8 = 2;

/// PROT 0952 (Astral Slash) tick body.
///
/// Five phase arms behind `sltiu v1, 5` through the head table at
/// `0x801F69D8` (arm targets `0x801F6AC4`, `6C28`, `6D08`, `6E98`, `6FF4`).
/// It carries **no** damage-wrapper call and no HP store: the cast's damage
/// is the clip arm 2 stages, rolled by the melee kernel `FUN_801EC3E4` on
/// each of its beats (the host's job - `World::tick_battle_hit_events`), with
/// the strike cursor arm 2 parks ([`ASTRAL_SLASH_STRIKE_PARK_ARM`]) landing
/// the total on the last one. Its simulation footprint here is staging and
/// the phase walk, all through `$s4 = ctx + 0x279` materialised at
/// `0x801F6AA0`:
///
/// * arm `0` draws `rand()` (`jal 0x80056798` at `0x801F6AC4`) into
///   `ctx[+0x0D] = rand % 4` (`0x801F6AEC`) and advances the phase
///   unconditionally (`0x801F6AFC..0x801F6B08`), then polls the range metric
///   `FUN_8004E2F0(ctx[+0x13], caster[+0x1DD])` (`0x801F6B6C`). In reach
///   (zero, `bne v0,zero` at `0x801F6B78` not taken) it runs the 0x20
///   `FUN_80050BB8` separation nudges and advances **again**
///   (`0x801F6BA4..0x801F6BB4`), straight to arm 2; out of reach it stages
///   the walk clip literal `1` (`li v1,0x1` in the delay slot at
///   `0x801F6B7C`, `sb v1,0x1da(s0)` at `0x801F6BBC`) with a `+0x1DC` bump;
/// * arm `1` re-polls the metric (`0x801F6C90`) and advances only once it
///   reads zero (`0x801F6CC8..0x801F6CD4`); out of reach it holds and
///   stages nothing;
/// * arm `2` stages clip `0x0A` with a bump, and writes `+0x21D = 1` on both
///   the caster and the victim - the slow-motion the move is known for;
/// * arm `3` writes `+0x1DA = 0` **without** a `+0x1DC` bump (`0x801F6EA4`),
///   restores the caster to `+0x21D = 8`, and puts the victim on `2` when
///   `0x8007BD10[victim] == 2` (`0x801F6FAC..0x801F6FC8`): Noa alone, every
///   other member staying on arm 2's `1` until the first hit;
/// * arm `4` is terminal - it advances nothing, and it is the arm that
///   **ends** the module: it drains the module countdown `0x801F7BA8` by the
///   scratchpad frame-step product and, once the word is `<= 0`
///   (`bgtz v0,0x801F70F0` at `0x801F70CC`), clears the busy register
///   (`clear s6` at `0x801F70DC`, returned by `move v0,s6` at `0x801F70EC`)
///   and zeroes `ctx[+0x0D]`. The port does not model the countdown, so the
///   arm reports [`CastTickStep::Done`] on its first tick - the convention
///   every other unported countdown in the band follows. Holding it instead
///   parked battle phase `0x70` on the boss's Astral Slash.
///
/// `docs/subsystems/cast-module.md`'s verdict cell lists only "writes staged
/// `+0x1DA`, restage `+0x1DC`"; the routine also advances the module phase
/// (five sites) and writes the animation rate `+0x21D` (four sites).
///
/// Not ported: the packet arms and the `FUN_80050BB8` / `FUN_801D5854` /
/// `FUN_80058490` calls.
///
/// Wired: `World::run_cast_module_code`.
///
/// `arrived` is the host's answer to the range poll (`FUN_8004E2F0 == 0`),
/// read by arms 0 and 1; `arm0_rand` is the `rand()` arm 0 draws (the host
/// draws it only on that arm, so the shared stream moves as retail's);
/// `victim_character` is the party byte `0x8007BD10[victim]`, `0` for a
/// victim outside the party.
///
/// PORT: FUN_801F6A0C (phase machine + staging; packet arms unported)
pub fn astral_slash_tick(
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    victim: &mut CastActorState,
    arrived: bool,
    arm0_rand: u16,
    victim_character: u8,
) -> CastTickStep {
    if ctx.phase == ASTRAL_SLASH_TERMINAL_ARM {
        ctx.ctx_0d = 0;
        return CastTickStep::Done;
    }
    run_tick(ctx, 5, |c| {
        match c.phase {
            0 => {
                c.ctx_0d = (arm0_rand % 4) as u8;
                if arrived {
                    // The unconditional advance, then the in-reach one.
                    advance_phase(c);
                } else {
                    stage_clip(caster, ASTRAL_SLASH_WALK_CLIP);
                }
            }
            // Out of reach: hold, nothing staged.
            1 if !arrived => return true,
            2 => {
                stage_clip(caster, ASTRAL_SLASH_ARM2_CLIP);
                caster.anim_rate = 1;
                victim.anim_rate = 1;
            }
            3 => {
                // The unpaired `+0x1DA` store: no restage bump here.
                caster.staged_anim = 0;
                caster.anim_rate = ANIM_RATE_NORMAL;
                if victim_character == ASTRAL_SLASH_RATE_CHARACTER {
                    victim.anim_rate = 2;
                }
            }
            _ => {}
        }
        false
    })
}

/// The action id PROT 0957's trampoline `0x801F9BA8` sends to
/// [`crate::cast_module_camera::death_game_camera`] (`beq v1, 0x76` at `0x801F9BDC`).
pub const SUMMON_EFFECT_TICK_B_ID: u8 = 0x76;
/// The action id the same trampoline sends to tick body A, Thunder Storm
/// ([`crate::cast_module_camera::thunder_storm_camera`], `beq v1, 0x77` at
/// `0x801F9BE4`). Any other id falls through to the
/// epilogue and ticks nothing.
pub const SUMMON_EFFECT_TICK_A_ID: u8 = 0x77;

/// PROT 0958's last chained arm: once its countdown at `0x801F8BF8..
/// 0x801F8C04` runs out it stores `0xFF` to the phase (`addiu v0,zero,0xff;
/// sb v0,0x0(s6)`, `s6 = ctx + 0x279`, at `0x801F8CB0..0x801F8CB8`) instead
/// of advancing it.
pub const BLAZING_SLASH_LAST_ARM: u8 = 25;
/// PROT 0958's terminal arm, table slot `0xFF` (`0x801F8CBC`): it clears the
/// return register (`sw zero,0x28(sp)` at `0x801F8CF4`), the module's one
/// Done.
pub const BLAZING_SLASH_TERMINAL_ARM: u8 = 0xFF;

/// PROT 0958 (Blazing Slash, Gi Delilas) tick body.
///
/// The table filling file `0x0..0x400` has 256 slots behind `sltiu v1,
/// 0x100`, but only arms `0..=25` and `0xFF` are real; the other 229 slots
/// point at the default exit `0x801F8CFC`, which returns Busy without
/// advancing. Arm 25 jumps the phase to [`BLAZING_SLASH_TERMINAL_ARM`], and
/// that arm is the Done. The bound is the full byte range, so the phase can
/// never fall past it: a body that only advanced spun the phase through the
/// wrap forever and held state `0x70` with it (Gi Delilas' cast in
/// `nilboa`'s Three Tunnels). Six `FUN_801DD6B4` sites, powers
/// [`BLAZING_SLASH_POWERS`], each followed by the shape-A clamp against
/// `actor_table[0]` - the seat-0 hardcode the module docs name.
///
/// `hit` names which of the six sites fires this frame; the caller supplies
/// the roll so the RNG cursor stays retail's.
///
/// The camera arms, the countdown gates that pace the arms, the seat stores
/// and the per-arm spawns are
/// [`crate::cast_module_camera::blazing_slash_camera`], which holds this
/// body off while an arm's gate is shut.
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F6DD8 (phase machine + damage/staging)
pub fn blazing_slash_tick(
    ctx: &mut CastModuleCtx,
    victim: &mut CastActorState,
    hit: Option<(usize, i32)>,
) -> CastTickStep {
    if ctx.phase == BLAZING_SLASH_TERMINAL_ARM {
        return CastTickStep::Done;
    }
    let last = ctx.phase == BLAZING_SLASH_LAST_ARM;
    let step = run_tick(ctx, 0x100, |_| {
        if let Some((site, roll)) = hit
            && site < BLAZING_SLASH_POWERS.len()
        {
            apply_hit_floor_zero(victim, roll);
            let knockdown = victim.knockdown_anim;
            stage_clip(victim, knockdown);
        }
        false
    });
    if last {
        ctx.phase = BLAZING_SLASH_TERMINAL_ARM;
    }
    step
}

/// PROT 0945 (Water Column) tick body.
///
/// Eight phase arms behind `sltiu v1, 8` through the head table at
/// `0x801F69D8` (arm targets `0x801F6F94`, `7084`, `7140`, `7200`, `72A0`,
/// `7418`, `75AC`, `7604`). One `FUN_801DD4B0` site at `0x801F74A4`, power
/// `0x30`, shape-A clamp at `0x801F74C0`. It is the one tick body that writes
/// the flag word `+0x16E` (one store paired with one load).
///
/// It halves the caster's rate in arm 0 (`0x801F6FCC`) and the victim's beside
/// the hit in arm 5 (`0x801F7490`), and doubles both back in arm 7
/// (`0x801F76AC`, `0x801F76BC`), so the knockdown runs at half speed.
///
/// Arm 7 is terminal: its passing path clears the busy register
/// (`clear s6` at `0x801F769C`) and stores no phase, so the tick returns `0`
/// on that pass. Advanced to an eighth phase instead, the band ran a pass
/// more than retail's and the Done band framed a step off.
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F6EDC (phase machine + damage/staging; packet arms unported)
pub fn water_column_tick(
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    victim: &mut CastActorState,
    hit: Option<i32>,
    flags_set: u16,
) -> CastTickStep {
    let terminal = ctx.phase == WATER_COLUMN_TERMINAL_ARM;
    let step = run_tick(ctx, 8, |c| {
        match c.phase {
            0 => caster.anim_rate >>= 1,
            5 => victim.anim_rate >>= 1,
            7 => {
                caster.anim_rate = caster.anim_rate.wrapping_shl(1);
                victim.anim_rate = victim.anim_rate.wrapping_shl(1);
            }
            _ => {}
        }
        if let Some(roll) = hit {
            apply_hit_floor_zero(victim, roll);
            victim.flags |= flags_set;
            let knockdown = victim.knockdown_anim;
            stage_clip(victim, knockdown);
        }
        terminal
    });
    if terminal { CastTickStep::Done } else { step }
}

/// PROT 0945 Water Column's last arm, which returns `0` itself.
pub const WATER_COLUMN_TERMINAL_ARM: u8 = 7;

/// PROT 0960's confirm-gated phase (`ctx+0x279 == 5`).
pub const PLASMA_STRIKE_CONFIRM_PHASE: u8 = 5;
/// The clip id that arm stages and then waits for (`0x0D`, compared against
/// `caster[+0x1D9]` at `0x801F7B64`).
pub const PLASMA_STRIKE_CONFIRM_CLIP: u8 = 0x0D;

/// PROT 0960's arm that lands the flurry (`ctx+0x279 == 0x0C`,
/// `0x801F801C..0x801F80C8`).
pub const PLASMA_STRIKE_LAND_ARM: u8 = 0x0C;
/// PROT 0960's burst arm (`ctx+0x279 == 0x0D`, `0x801F80CC`): the baked
/// `0x1C0` roll, then the caster's closing clip and the victim's knockdown.
pub const PLASMA_STRIKE_BURST_ARM: u8 = 0x0D;
/// The caster's closing clip the burst arm stages (`li v0,0xF` /
/// `sb v0,0x1da(s2)` at `0x801F8214`).
pub const PLASMA_STRIKE_CLOSE_CLIP: u8 = 0x0F;
/// Phase arms the head dispatches on: `0..=0x10`, then the terminal `0xFF`
/// (`0x801F85E4`, the only arm that returns `0`). Arm `0x10` stores `0xFF`
/// (`0x801F8584` / `0x801F85C0`), so the band runs `0x11` arms before it
/// reports done.
pub const PLASMA_STRIKE_ARMS: u16 = 0x11;
/// PROT 0960's closing arm (`0x801F84E4`).
pub const PLASMA_STRIKE_CLOSE_ARM: u8 = 0x10;
/// The terminal phase the closing arm stores (`0x801F8584`), whose own arm
/// zeroes the busy register (`move fp,zero` at `0x801F85F4`).
pub const PLASMA_STRIKE_TERMINAL_PHASE: u8 = 0xFF;

/// PROT 0960 (Plasma Strike, Lu Delilas) tick body.
///
/// The head is a `beq`/`slti` tree over `ctx+0x279` (`0x801F7570..
/// 0x801F7648`) whose arms run `0..=0x10` plus the terminal `0xFF`; every arm
/// but `0xFF` returns busy. Lu's chain stages `0x0E` (arm 0), `0x0C` (arm 4),
/// `0x0D` (arm 5) and closes on `0x0F` (arm `0x0D`).
///
/// * Arm 5 is the documented paired stage/confirm gate: it stages id `0x0D`
///   every tick and holds until `caster[+0x1D9]` equals the same literal,
///   ANDed with a progress check - so that arm does **not** advance the phase
///   until the confirm passes. An edit that remaps the stage without the
///   compare stalls phase 5 forever, which is the softlock the module docs
///   record.
/// * Arm `0x0C` lands the flurry. The flurry clips' hit events only
///   accumulate (the action's strike cursor is not parked during a cast), so
///   the victim's combo total `+0x00` is clamped to live HP, subtracted from
///   `+0x14C` and zeroed here (`lw a0,0x0(s3)` .. `sh v0,0x14c(s3)` at
///   `0x801F8098..0x801F80C8`). Without it the bar drains the flurry while HP
///   keeps it, and the action SM's `0x51` settle gate (`FUN_801E7250`,
///   `+0x14C != +0x172`) never opens.
/// * Arm `0x0D` is the `FUN_801DD6B4(0x1C0)` burst at `0x801F8168` with the
///   shape-A clamp at `0x801F818C`, then the caster's close
///   ([`PLASMA_STRIKE_CLOSE_CLIP`], staged with no `+0x1DC` bump, so it goes
///   in at the end of the playing `0x0D`) and the victim's knockdown from its
///   reaction map. `hit` is that roll; the engine folds the cast's outcome at
///   the band seam instead and passes `None`.
///
/// The per-arm countdowns (`0x801F8E50`), the clip gates of arms 5, 6 and
/// `0x0D`, the camera arms, the seat stores and the part spawns are
/// `cast_module_camera::plasma_strike_camera`, which holds this body off a
/// held pass. Arm `0x0C` also holds while the caster's clip still has hits to
/// fire ([`CastActorState::hits_pending`]).
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F74E4 (phase machine + damage/staging + the phase-5 confirm
/// gate + the arm-`0x0C` combo landing)
pub fn plasma_strike_tick(
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    victim: &mut CastActorState,
    hit: Option<i32>,
) -> CastTickStep {
    run_tick(ctx, PLASMA_STRIKE_ARMS, |c| match c.phase {
        PLASMA_STRIKE_CONFIRM_PHASE => {
            // `li v0,0xD; sb v0,0x1da(s2)` at `0x801F7ADC`: the byte alone, no
            // `+0x1DC` bump, so the clip goes in at the playing clip's end.
            caster.staged_anim = PLASMA_STRIKE_CONFIRM_CLIP;
            // Hold the phase until the commit mirrors the id into `+0x1D9`.
            caster.playing_anim != PLASMA_STRIKE_CONFIRM_CLIP
        }
        // Held while the flurry clip still has hits to fire (see above):
        // landing mid-flurry would strand the later hits on the bar.
        PLASMA_STRIKE_LAND_ARM if caster.hits_pending => true,
        PLASMA_STRIKE_LAND_ARM => {
            let total = victim.combo_total.min(u32::from(victim.hp));
            victim.combo_total = 0;
            victim.hp -= total as u16;
            false
        }
        PLASMA_STRIKE_BURST_ARM => {
            if let Some(roll) = hit {
                apply_hit_floor_zero(victim, roll);
            }
            let knockdown = victim.knockdown_anim;
            stage_clip(victim, knockdown);
            // `li v0,0xF; sb v0,0x1da(s2)` at `0x801F820C..0x801F8214`: the
            // byte alone - the `+0x1DC` bump at `0x801F8208` is the victim's
            // (`s3`) - so Lu plays `0x0D` out to its end before the close.
            caster.staged_anim = PLASMA_STRIKE_CLOSE_CLIP;
            false
        }
        // The closing arm leaves on one of two phases. With the victim
        // standing (`lhu v0,0x14c(s3)` / `bnez` at `0x801F8514..0x801F851C`)
        // it stores the terminal `0xFF` (`j 0x801f85c0` / `li v0,0xff` at
        // `0x801F8580..0x801F8584`); a downed victim takes the same way out
        // when bit `0x80` of its character record's `+0xF8` word is set, the
        // Lost Grail's Final Heal (`lw v0,0x6c0(v0)` / `andi v0,v0,0x80` on
        // `0x80084140 + id*0x414`, `0x801F8524..0x801F8560`), which the cast
        // view does not carry.
        // Otherwise the arm arms the duel's lost ending and steps to `0x11`
        // (`0x801F8588..0x801F85C0`).
        PLASMA_STRIKE_CLOSE_ARM if victim.hp != 0 => {
            c.phase = PLASMA_STRIKE_TERMINAL_PHASE;
            true
        }
        _ => false,
    })
}

// ---------------------------------------------------------------------------
// PROT 0942 Power Up and PROT 0964 Element Change
// ---------------------------------------------------------------------------

/// The arm PROT 0942's Power Up commits its buff on (`ctx+0x279 == 3`, the
/// `beq v1, 3` at `0x801F7DC4`).
pub const POWER_UP_COMMIT_ARM: u8 = 3;

/// The render flag PROT 0942's arm 1 puts on the caster (`addiu v0, zero, 7`
/// then `sb v0, 0x21c(s0)` at `0x801F7F4C`/`0x801F7F58`); arm 2 clears it
/// again (`sb zero, 0x21c(s0)` at `0x801F7FF8`).
pub const POWER_UP_CHARGE_RENDER_FLAG: u8 = 7;

/// PROT 0942 (Power Up) tick body - the buff `battle-formulas.md` names as
/// the one that prints *"agility increased!"*.
///
/// Four `ctx+0x279` arms, reached through the `beq v1,1` / `slti v1,2` /
/// `beq v1,2` / `beq v1,3` chain at `0x801F7D94..0x801F7DC8`; anything else
/// falls to the epilogue with the seeded `1`. The module is reached from its
/// own trampoline `0x801F80A0`, action id `0x52`.
///
/// What it writes:
///
/// * arm `0` (`0x801F7DD4`) - spawns the charge effect, seeds the module's
///   own countdown at `0x801F88B4`, cue `0x5B` into `ctx+0x18`, advances;
/// * arm `1` (`0x801F7EB8`) - caster `+0x21C` =
///   [`POWER_UP_CHARGE_RENDER_FLAG`], advances;
/// * arm `2` (`0x801F7F5C`) - caster `+0x21C` = `0`, advances;
/// * arm `3` (`0x801F8010`) - the buff: caster `+0x156` (**AGL base**) =
///   `record[+0x0E] * 3 / 2`, read through the monster-record table
///   `0x801C9348[ctx[+0x13] - 3]` (`lhu v1,0xe(v0)` then `sll`/`addu`/`sra 1`
///   at `0x801F8060..0x801F8074`), then `ctx+0x0D = 0` and `s4 = 0`, so this
///   arm and only this arm reports done.
///
/// Only the **base** half moves: there is no `+0x154` store anywhere in the
/// routine, so the working gauge picks the buff up at the next round reset
/// (`battle_formulas::round_reset_agility`), not mid-round.
///
/// `agl_record` is the record's `+0x0E`; the caller supplies it because the
/// record table is the host's, not the kernel's. The per-arm countdown gate
/// (`0x801F88B4`) and the camera arms are
/// `cast_module_camera::power_up_camera`.
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F7D34 (phase machine + the AGL-base buff)
pub fn power_up_tick(
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    agl_record: u16,
) -> CastTickStep {
    if u16::from(ctx.phase) >= 4 {
        return CastTickStep::Done;
    }
    run_tick_latched(ctx, |c| match c.phase {
        1 => {
            caster.render_flag = POWER_UP_CHARGE_RENDER_FLAG;
            CastArmStep::Advance
        }
        2 => {
            caster.render_flag = 0;
            CastArmStep::Advance
        }
        POWER_UP_COMMIT_ARM => {
            caster.agl_base = power_up_agl(agl_record);
            c.ctx_0d = 0;
            CastArmStep::Finish
        }
        _ => CastArmStep::Advance,
    })
}

/// The Power Up arithmetic on its own: `(x * 3) >> 1`, an arithmetic shift on
/// a value the routine loaded with `lhu`, so it never sees a negative.
pub fn power_up_agl(agl_record: u16) -> u16 {
    let x = u32::from(agl_record);
    ((x * 3) >> 1) as u16
}

/// The arm PROT 0945's `0xBA` body runs its buff on (`ctx+0x279 == 2`, the
/// `beq v1, 2` at `0x801F6A90`).
pub const ALL_STATS_SURGE_ARM: u8 = 2;

/// PROT 0945's **second** choreography - action id `0xBA` off the trampoline
/// `0x801F76F4`, in the same image as Water Column.
///
/// Four `ctx+0x279` arms (`0x801F6AA8`, `0x801F6BCC`, `0x801F6D24`,
/// `0x801F6E6C`) on the same chain shape PROT 0942 uses. Arm `2` is the buff
/// and it is the widest stat write in the band: **all ten** halfwords of the
/// five `(working, base)` pairs get `x + (x >> 2)` - a `+25%`, the same shape
/// as PROT 0955's Power Charge but over the whole block instead of the ATK
/// pair - and then `+0x156` (**AGL base**) takes the same
/// `record[+0x0E] * 3 / 2` PROT 0942's Power Up writes, off the same
/// `0x801C9348` record table. The stores run `0x801F6DA8..0x801F6E44`.
///
/// The shift is `srl`, and every operand is an `lhu`, so nothing here is
/// signed: a stat at `0xFFFF` wraps rather than saturating, which is retail's
/// behaviour and the port's.
///
/// Arm `3` (`0x801F6E6C`) is terminal: `ctx+0x0D = 0`, `ctx[+0x6DA] = 0x780`
/// and the return register is zeroed, so only that arm reports done.
///
/// PROT 0955's four bodies were once read as the band's only writers of the
/// actor stat block. They are not: this body, PROT 0942's `0x801F7D34`, PROT
/// 0954's `0x801F6A58` and PROT 0940's `0x801F78B8` write it too, and an
/// exhaustive `sh`-immediate sweep of all 64 band images finds stores in
/// eight of them (`docs/subsystems/cast-module.md`).
///
/// The camera arms, the seat hides, the records and the per-arm countdown
/// gates (word `0x801F7E5C`) are
/// [`crate::cast_module_camera::jugger_power_camera`]'s.
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F69F8, overlay_cast_water_column_0945_801f69f8 (phase machine + the ten-halfword surge and the AGL-base write; packet arms unported)
pub fn all_stats_surge_tick(
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    agl_record: u16,
) -> CastTickStep {
    if u16::from(ctx.phase) >= 4 {
        return CastTickStep::Done;
    }
    run_tick_latched(ctx, |c| match c.phase {
        ALL_STATS_SURGE_ARM => {
            for stat in [
                &mut caster.atk,
                &mut caster.atk_base,
                &mut caster.udf,
                &mut caster.udf_base,
                &mut caster.ldf,
                &mut caster.ldf_base,
                &mut caster.spd,
                &mut caster.spd_base,
                &mut caster.intel,
                &mut caster.intel_base,
            ] {
                *stat = stat.wrapping_add(*stat >> 2);
            }
            caster.agl_base = power_up_agl(agl_record);
            CastArmStep::Advance
        }
        3 => {
            c.ctx_0d = 0;
            CastArmStep::Finish
        }
        _ => CastArmStep::Advance,
    })
}

/// The three element ids PROT 0964's Element Change rolls between, read out
/// of its own image at `0x801F9B70` (file `+0x3198`): `03 04 02` - the
/// monster record's `+0x1D` id space.
pub const ELEMENT_CHANGE_ELEMENTS: [u8; 3] = [0x03, 0x04, 0x02];

/// The bias the same roll gets before it lands in the record's `+0x1C` group
/// byte (`addiu v0, v0, 0x13` at `0x801F8AAC`).
pub const ELEMENT_CHANGE_GROUP_BASE: u8 = 0x13;

/// The render flag PROT 0964's arm 1 puts on **every** seat
/// (`addiu a1, zero, 0xff` at `0x801F8B14`, stored `sb a1, 0x21c(v0)`).
pub const ELEMENT_CHANGE_HIDE_RENDER_FLAG: u8 = 0xFF;

/// How many rerolls the port allows before it accepts a repeat. Retail's loop
/// at `0x801F8A3C..0x801F8A64` is unbounded (`beq a3, a0` back to the draw);
/// an engine that inherits that spins forever on a degenerate RNG, so the
/// port bounds it. Any real RNG clears it on the first or second draw.
pub const ELEMENT_CHANGE_MAX_REROLLS: usize = 32;

/// What one Element Change commit resolved to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ElementChangeOutcome {
    /// The accepted `rand() % 3`, which retail keeps at `0x801C8FE4`.
    pub roll: u8,
    /// The monster record's new `+0x1D` element id.
    pub element: u8,
    /// The monster record's new `+0x1C` group byte.
    pub group: u8,
}

/// PROT 0964 (Element Change) tick body, action id `0xAF` off its trampoline
/// `0x801F8E3C`.
///
/// Three `ctx+0x279` arms (`beq v1,1` / `slti v1,2` / `beq v1,2` at
/// `0x801F8954..0x801F8988`):
///
/// * arm `0` (`0x801F8990`) - cue `0x1C7`, the effect spawn, then the roll:
///   `rand() % 3` (the `0x55555556` multiply-high divide at
///   `0x801F89F8..0x801F8A28`) **re-drawn while it equals** the word at
///   `0x801C8FE4`, which is then rewritten with the accepted draw. The draw
///   indexes the module's own three-byte table at `0x801F9B70` into the
///   monster record's element `+0x1D` (`sb v0,0x1d(t0)` at `0x801F8AA0`) and
///   the raw draw `+ 0x13` into the record's group byte `+0x1C`
///   (`sb v0,0x1c(v1)` at `0x801F8AB4`). The record is `0x801C9348[0]` - the
///   **first monster seat**, not the caster and not the target.
/// * arm `1` (`0x801F8AC0`) - hides every seat in `ctx[+0]`: `+0x21C = 0xFF`
///   and the actor word `+4 = 0` (`0x801F8B20..0x801F8B50`).
/// * arm `2` (`0x801F8B94`) - `ctx+0x0D = 0`, `ctx[+0x6DA] = 0x780` and
///   `s4 = 0`: the only arm that reports done.
///
/// `last_roll` stands in for `0x801C8FE4`. The engine derives it from the
/// enemy's current element rather than carrying a second global - the word's
/// only job is "do not repeat what the last commit set", and the element the
/// last commit set is exactly what the record now holds. A value outside
/// `0..3` (a monster whose element is none of the three) matches nothing and
/// the first draw is accepted, which is what a fresh `0x801C8FE4` does too.
///
/// Not ported: the packet / camera arms, the per-arm countdown gate at
/// `0x801F9B74`, the `ctx[+0x6DA]` write and the actor word `+4`.
///
/// Wired: `World::run_cast_module_code`.
///
/// PORT: FUN_801F88EC (phase machine + the element re-roll and the whole-row hide; packet arms unported)
pub fn element_change_tick(
    ctx: &mut CastModuleCtx,
    seats: &mut [CastActorState],
    last_roll: u8,
    mut rand: impl FnMut() -> u32,
) -> (CastTickStep, Option<ElementChangeOutcome>) {
    if u16::from(ctx.phase) >= 3 {
        return (CastTickStep::Done, None);
    }
    let mut outcome = None;
    let step = run_tick_latched(ctx, |c| match c.phase {
        0 => {
            let mut roll = (rand() % 3) as u8;
            for _ in 0..ELEMENT_CHANGE_MAX_REROLLS {
                if roll != last_roll {
                    break;
                }
                roll = (rand() % 3) as u8;
            }
            outcome = Some(ElementChangeOutcome {
                roll,
                element: ELEMENT_CHANGE_ELEMENTS[roll as usize % 3],
                group: roll.wrapping_add(ELEMENT_CHANGE_GROUP_BASE),
            });
            CastArmStep::Advance
        }
        1 => {
            let count = usize::from(c.party_count).min(seats.len());
            for seat in seats.iter_mut().take(count) {
                seat.render_flag = ELEMENT_CHANGE_HIDE_RENDER_FLAG;
            }
            CastArmStep::Advance
        }
        _ => {
            c.ctx_0d = 0;
            CastArmStep::Finish
        }
    });
    (step, outcome)
}
