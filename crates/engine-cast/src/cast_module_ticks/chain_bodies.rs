//! The band's **phase-chain** tick bodies: fourteen choreographies whose
//! simulation footprint is their arm map, their staging and their exits,
//! carried as data and run by one interpreter.
//!
//! Every tick body in PROT 0903..0966 has the same skeleton. A head reads
//! the module phase `ctx[+0x279]` and dispatches through a `beq`/`slti`
//! chain or an `sltiu` word table; each arm runs packet and camera work,
//! stages clips through `+0x1DA` / `+0x1DC`, sets animation rates at
//! `+0x21D`, and leaves by advancing the phase, storing a literal phase, or -
//! the terminal arm - clearing the saved register the routine returns, which
//! is what lets the drive loop proceed. For the bodies here that skeleton,
//! plus one damage site whose outcome the band's fold owns, is the whole
//! simulation, so the port is one runner ([`run_chain_body`]) over one
//! descriptor per body ([`chain_bodies`]). Each descriptor carries its own
//! `PORT:` tag naming its owning image.
//!
//! **What a descriptor records** is read off the owning image's own bytes at
//! slot-B base `0x801F69D8`: every arm the head names with its phase literal
//! and landing VA, the arm's exit on the path that progresses, every
//! caster / victim / summon-seat `+0x1DA` store with its clip source and the
//! `+0x1DC` store beside it, the `+0x21D` stores, and the `ctx[+0x278]` /
//! `ctx[+0x0D]` stores.
//!
//! **Damage is the fold's.** Where a body calls `FUN_801DD0AC` /
//! `FUN_801DD4B0` / `FUN_801DD6B4`, its baked power is already the fold's
//! magnitude ([`super::CAPTURE_SITE_POWERS`]) and the band's generic fold is
//! the hit's one owner (`docs/subsystems/cast-module/damage-draws.md`, "One owner per
//! hit"). The runner writes no HP. A stage retail makes only beside the hit -
//! the victim's or each swept seat's own `+0x1F1` reaction after the clamp -
//! is recorded with [`ChainStage::on_hit`] and skipped, since the fold stages
//! the reaction of the hit it lands.
//!
//! **When an arm leaves is the band's.** The runner leaves an arm on the tick
//! it is called; the caller calls it only on the tick the arm's module
//! countdown lets through, from the per-body tables in
//! `crate::cast_module_camera::capture_countdown` (every body here but PROT
//! 0919's). The settle waits are data ([`ChainArm::settle`]) the caller
//! tests, since only it holds the seats' clip state; the clip-confirm
//! waits are not carried.
//!
//! **The fold lands on the hit arm.** The band folds a chain body's cast on
//! the tick its [`ChainArm::wrapper_site`] arm first runs, so the reaction a
//! settle wait holds on is the hit's own.
//!
//! **Not ported**, and disclosed per body: the GPU-packet and camera arms
//! (PROT 0948's beam excepted - `legaia_render_kernels::cast_beam`), and the
//! party-row presentation stores (`+0x04` tint, `+0x21C` hide/show,
//! per-seat `+0x21D` on a sweep).
//!
//! **The caster's literal stages belong to the band's pre-pass** where one
//! exists. A body with a row in [`CAPTURE_CASTER_STAGES`] has its caster
//! clips staged by the band (`World::capture_stager_tick`): at the head of
//! phase `0x70`, each to its clip's end, or on the pass of the arm the row
//! places them in ([`CasterStageRow::arms`], PROT 0961's arm 1); the runner
//! walks one arm per tick, so
//! re-staging the same literals here would restart the wind-up and cut it
//! off a few ticks later. For those bodies the runner leaves every caster
//! wind-up stage to the pre-pass ([`ChainBody::caster_stages_replayed`]); the
//! descriptor still records them, and the disc test still checks them. A
//! caster stage of clip `0` - the body sending its caster back to idle, at
//! once with a bump (PROT 0961's arm 5) or at the clip's end without - is
//! not a wind-up, and the runner makes it.
//!
//! **One rate rule.** A `+0x21D` store is carried only where the body itself
//! puts the actor back to the normal rate `8` before it ends. A body that
//! leaves its caster slowed or frozen relies on the reset outside the module
//! (the action SM's Done tail, `FUN_801E93C8`), which a chain walked on its
//! own never reaches; those stores are named in the body's docs and made by
//! the body's camera director instead (PROT 0938's `4`, PROT 0961's `3`,
//! PROT 0960's freeze). `every_chain_body_leaves_its_actors_at_the_normal_rate`
//! holds the rule. Two stores sit beside it because they reach seats the
//! runner's three views do not name: a hit arm's rate on each seat it struck
//! ([`ChainArm::hit_rate`]) and an arm's per-pass rate on the party row
//! ([`party_rate_sweep`]). The action SM's Done tail puts those seats back
//! (`FUN_801E93C8`), and PROT 0935's own `0xFF` arm does it sooner, on every
//! living seat ([`live_seat_rate_sweep`]).

use super::*;

/// Which actor an arm writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainActor {
    /// `actor_table[ctx[+0x13]]`.
    Caster,
    /// `actor_table[caster[+0x1DD]]`.
    Victim,
    /// `actor_table[7]`, the summon seat ([`SUMMON_SEAT`]).
    Seat,
}

/// Where a staged clip id comes from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainClip {
    /// An immediate (`addiu vX, zero, K; sb vX, 0x1da(...)`).
    Literal(u8),
    /// The actor's own knockdown reaction, `lbu +0x1F1`.
    Knockdown,
    /// The stepper: `lbu +0x1DA; addiu 1; sb +0x1DA`.
    Step,
    /// No `+0x1DA` store at all - only the `+0x1DC` restage beside it.
    Keep,
}

/// What happens to `+0x1DC` beside a stage.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainRestage {
    /// No `+0x1DC` store near the stage.
    Untouched,
    /// `lbu; addiu 1; sb` - the paired restage bump.
    Bump,
    /// A literal `+0x1DC = 1`.
    One,
}

/// One `+0x1DA` / `+0x1DC` store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainStage {
    /// Whose `+0x1DA`.
    pub actor: ChainActor,
    /// The clip id stored.
    pub clip: ChainClip,
    /// The `+0x1DC` store beside it.
    pub restage: ChainRestage,
    /// Retail writes it only beside a damage-wrapper hit, so the runner
    /// skips it while the fold owns that hit.
    pub on_hit: bool,
    /// Retail VA of the store.
    pub site: u32,
}

const fn stage(actor: ChainActor, clip: ChainClip, restage: ChainRestage, site: u32) -> ChainStage {
    ChainStage {
        actor,
        clip,
        restage,
        on_hit: false,
        site,
    }
}

/// A hit-side reaction stage: the swept seat's own `+0x1F1`, recorded and
/// skipped (the fold owns the hit it belongs to).
const fn reaction(restage: ChainRestage, site: u32) -> ChainStage {
    ChainStage {
        actor: ChainActor::Victim,
        clip: ChainClip::Knockdown,
        restage,
        on_hit: true,
        site,
    }
}

/// One `+0x21D` store.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainRate {
    /// Whose `+0x21D`.
    pub actor: ChainActor,
    /// The value stored.
    pub rate: u8,
    /// Retail VA of the `sb ..., 0x21d(...)`.
    pub site: u32,
}

const fn rate(actor: ChainActor, rate: u8, site: u32) -> ChainRate {
    ChainRate { actor, rate, site }
}

/// How an arm leaves on the path that progresses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainExit {
    /// `lbu; addiu 1; sb` into `ctx[+0x279]`.
    Advance,
    /// A literal phase store into `ctx[+0x279]`.
    Set(u8),
    /// A phase picked by the run's selector (PROT 0964's variant fork):
    /// selector `i` stores `table[i]`, any other selector advances.
    Select(&'static [u8]),
    /// The terminal arm: it clears the returned register and stores no
    /// phase.
    Finish,
}

/// A simulation write an arm makes beyond staging and rates.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainEffect {
    /// PROT 0956's `0x75` arm 2 on a live victim: `+0x16E |= 0x400`, then
    /// the band's turn-steal idiom ([`steal_turn`]).
    MarkAndStealTurn {
        /// The `+0x16E` bit it sets.
        flag: u16,
        /// Retail VA of the flag store.
        site: u32,
    },
}

/// The seats an arm waits on before it leaves: their clips settling after
/// the hit. Every settle loop in the band tests one seat the same way - a
/// live seat (`+0x14C != 0`) is settled once its playing clip `+0x1D9` is
/// back to `0` (idle), a downed party seat once it reads
/// [`SETTLE_DOWN_CLIP`] - and differs only in which seats it walks and
/// what settles a dead **monster**.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChainSettle {
    /// The derived victim alone; a dead one has settled on clip `8`
    /// (PROT 0937 arm 7 `0x801F77B4`, 0939 arm 5 `0x801F7428`, 0956's
    /// `0x75` arm 3 `0x801F71B4`).
    Victim,
    /// The derived victim alone; a dead one has settled on clip `8` **or**
    /// once its prim word `+0x04` reads `0` - a monster's defeat fade run out
    /// (PROT 0947 arm 5 `0x801F7774`, 0948 arm 5 `0x801F70E0`).
    VictimOrFaded,
    /// Party seats `0 .. ctx[+0x00]`, dead ones on clip `8` (PROT 0936 arm 8
    /// `0x801F7B18`, 0960's `0xA6` arm 6 `0x801F7408`).
    PartyRow,
    /// The row the caster's target `+0x1DD` named: the party row as
    /// [`Self::PartyRow`] when it is `8` or below `3`, else the monster row
    /// `3 .. 3 + ctx[+0x01]`, where a dead seat has settled once its prim
    /// word reads `0` (PROT 0935 arm 6, `0x801F7E2C..0x801F7F50`).
    TargetRow,
}

/// The playing-clip id a downed party seat settles on.
pub const SETTLE_DOWN_CLIP: u8 = 8;

/// One arm of a [`ChainBody`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainArm {
    /// The phase literal the head dispatches to this arm.
    pub phase: u8,
    /// Retail VA the head lands on.
    pub entry: u32,
    /// The arm's exit.
    pub exit: ChainExit,
    /// Its stage stores, in image order.
    pub stages: &'static [ChainStage],
    /// Its `+0x21D` stores, in image order.
    pub rates: &'static [ChainRate],
    /// A literal `ctx[+0x278]` store, if the arm makes one.
    pub ctx_278: Option<u8>,
    /// The arm zeroes `ctx[+0x0D]`.
    pub clears_0d: bool,
    /// The VA of the damage-wrapper `jal` in this arm, if it has one (the
    /// fold's hit - recorded, not applied).
    pub wrapper_site: Option<u32>,
    /// The `+0x21D` store beside each struck seat's reaction stage. It lands on
    /// the seats the fold hits, so the band's caller makes it.
    pub hit_rate: Option<u8>,
    /// The [`Self::hit_rate`] store sits past the sweep's skip label, so it
    /// lands on every party seat `0 .. ctx[+0x00]` the arm's pass walks - a
    /// fallen or stoned seat the sweep does not strike included (PROT 0963's
    /// arm `0x0E`, `0x801F7D24..0x801F7D30`).
    pub row_rate: bool,
    /// Any other simulation write.
    pub effect: Option<ChainEffect>,
    /// The seats whose clips the arm waits on before it leaves. The runner
    /// does not test it - it holds no actor clip state - so the band's
    /// caller holds the arm instead (`World`'s cast band).
    pub settle: Option<ChainSettle>,
}

/// An arm with nothing but its exit.
const fn arm(phase: u8, entry: u32, exit: ChainExit) -> ChainArm {
    ChainArm {
        phase,
        entry,
        exit,
        stages: &[],
        rates: &[],
        ctx_278: None,
        clears_0d: false,
        wrapper_site: None,
        hit_rate: None,
        row_rate: false,
        effect: None,
        settle: None,
    }
}

impl ChainArm {
    const fn stages(mut self, s: &'static [ChainStage]) -> Self {
        self.stages = s;
        self
    }
    const fn rates(mut self, r: &'static [ChainRate]) -> Self {
        self.rates = r;
        self
    }
    const fn ctx_278(mut self, v: u8) -> Self {
        self.ctx_278 = Some(v);
        self
    }
    const fn clears_0d(mut self) -> Self {
        self.clears_0d = true;
        self
    }
    const fn hit(mut self, site: u32) -> Self {
        self.wrapper_site = Some(site);
        self
    }
    const fn hit_rate(mut self, rate: u8) -> Self {
        self.hit_rate = Some(rate);
        self
    }
    const fn row_rate(mut self, rate: u8) -> Self {
        self.hit_rate = Some(rate);
        self.row_rate = true;
        self
    }

    const fn effect(mut self, e: ChainEffect) -> Self {
        self.effect = Some(e);
        self
    }
    const fn settles(mut self, s: ChainSettle) -> Self {
        self.settle = Some(s);
        self
    }
}

/// One phase-chain tick body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainBody {
    /// Extraction PROT entry of the owning image.
    pub prot_entry: u32,
    /// Retail VA of the body. Several images put a body at the same VA, so
    /// only `(prot_entry, body)` is a key.
    pub body: u32,
    /// The action ids whose casts reach it (the trampoline's arms, or the
    /// spell-table rows paging a module with no trampoline).
    pub action_ids: &'static [u8],
    /// Its arms, in phase order.
    pub arms: &'static [ChainArm],
}

impl ChainBody {
    /// The band replays this body's caster clips ahead of its arms
    /// ([`CAPTURE_CASTER_STAGES`] has a row for it), so the runner writes no
    /// caster stage of its own.
    pub fn caster_stages_replayed(&self) -> bool {
        CAPTURE_CASTER_STAGES.iter().any(|r| {
            r.prot_entry == self.prot_entry
                && (r.action_ids.is_empty()
                    || self.action_ids.iter().any(|id| r.action_ids.contains(id)))
        })
    }

    /// The arm the head dispatches `phase` to.
    pub fn arm(&self, phase: u8) -> Option<&ChainArm> {
        self.arms.iter().find(|a| a.phase == phase)
    }
}

/// What one tick of a chain body produced.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ChainTick {
    /// Busy / done.
    pub step: CastTickStep,
    /// An item a turn steal refunded (retail's `FUN_800421D4`).
    pub refund: Option<u8>,
}

/// Whether the fold of `arm`'s hit stages no reaction on `victim` (read
/// before the hit lands). PROT 0956's `0x75` arm 2 stages the victim's
/// `+0x1F1` only on its dead-or-guarded branch (`0x801F6FA0..0x801F6FB4`);
/// the branch that marks a live, unguarded victim (`0x801F6FB8..0x801F70A8`)
/// stages none, so that victim plays no reaction clip and sounds none of its
/// cues. A victim the hit downs still takes the dead branch's knockdown,
/// which the caller stages once the fold has landed.
pub fn chain_hit_stages_no_reaction(arm: &ChainArm, victim: &CastActorState) -> bool {
    matches!(arm.effect, Some(ChainEffect::MarkAndStealTurn { .. }))
        && victim.hp != 0
        && !victim.numb_guard
}

/// Run one tick of a [`ChainBody`]: the arm the phase names performs its
/// stages, rates, context stores and effect, then leaves by its
/// [`ChainExit`]. `selector` feeds [`ChainExit::Select`].
///
/// A phase the head names no arm for reports [`CastTickStep::Done`]. Retail
/// would fall out of the head with the busy register still `1` and the band
/// would park there; the port's phase is the engine's, so the answer that
/// does not softlock is the one [`run_tick`] gives too.
pub fn run_chain_body(
    body: &ChainBody,
    ctx: &mut CastModuleCtx,
    caster: &mut CastActorState,
    victim: &mut CastActorState,
    seat: &mut CastActorState,
    selector: u8,
) -> ChainTick {
    let mut out = ChainTick {
        step: CastTickStep::Busy,
        refund: None,
    };
    let Some(arm) = body.arm(ctx.phase) else {
        out.step = CastTickStep::Done;
        return out;
    };
    fn pick<'a>(
        who: ChainActor,
        c: &'a mut CastActorState,
        v: &'a mut CastActorState,
        s: &'a mut CastActorState,
    ) -> &'a mut CastActorState {
        match who {
            ChainActor::Caster => c,
            ChainActor::Victim => v,
            ChainActor::Seat => s,
        }
    }
    // The pre-pass replays the wind-up literals; a body's own stage-0 store,
    // its return to idle (cut at once with a bump), stays the runner's.
    let replayed = body.caster_stages_replayed();
    for st in arm.stages.iter().filter(|s| {
        !s.on_hit && !(replayed && s.actor == ChainActor::Caster && s.clip != ChainClip::Literal(0))
    }) {
        let a = pick(st.actor, caster, victim, seat);
        match st.clip {
            ChainClip::Literal(k) => a.staged_anim = k,
            ChainClip::Knockdown => a.staged_anim = a.knockdown_anim,
            ChainClip::Step => a.staged_anim = a.staged_anim.wrapping_add(1),
            ChainClip::Keep => {}
        }
        match st.restage {
            ChainRestage::Untouched => {}
            ChainRestage::Bump => a.restage = a.restage.wrapping_add(1),
            ChainRestage::One => a.restage = 1,
        }
    }
    for r in arm.rates {
        pick(r.actor, caster, victim, seat).anim_rate = r.rate;
    }
    if let Some(v) = arm.ctx_278 {
        ctx.ctx_278 = v;
    }
    if arm.clears_0d {
        ctx.ctx_0d = 0;
    }
    match arm.effect {
        Some(ChainEffect::MarkAndStealTurn { flag, .. })
            if victim.hp != 0 && !victim.numb_guard =>
        {
            victim.flags |= flag;
            out.refund = steal_turn(ctx, victim);
        }
        _ => {}
    }
    match arm.exit {
        ChainExit::Advance => advance_phase(ctx),
        ChainExit::Set(k) => ctx.phase = k,
        ChainExit::Select(table) => match table.get(selector as usize) {
            Some(&k) => ctx.phase = k,
            None => advance_phase(ctx),
        },
        ChainExit::Finish => out.step = CastTickStep::Done,
    }
    out
}

/// The chain body PROT `prot_entry` runs for a cast reaching tick `body`.
pub fn chain_body_for(prot_entry: u32, body: u32) -> Option<&'static ChainBody> {
    chain_bodies()
        .iter()
        .find(|b| b.prot_entry == prot_entry && b.body == body)
}

/// The chain body of a module with **no** trampoline - its tick arm calls
/// the body directly, so the entry alone names it.
pub fn direct_chain_body(prot_entry: u32) -> Option<&'static ChainBody> {
    chain_bodies()
        .iter()
        .find(|b| b.prot_entry == prot_entry && capture_trampoline_for(prot_entry).is_none())
}

use ChainActor::{Caster, Seat, Victim};
use ChainClip::{Keep, Literal, Step};
use ChainExit::{Advance, Finish, Set};
use ChainRestage::{Bump, One, Untouched};

const DONE: u8 = CHOREOGRAPHY_DONE_PHASE;

/// PROT 0919 (Spoon) tick body, `0x801F69D8..0x801F8578`, the
/// `0x801CF4EC` arm for id `0x91`.
///
/// `beq`/`slti` chain: `0..=8` and `0xFF`. Arms 1..7 each wait on the
/// countdown `0x801F8E5C` and advance; arm 8 stores `0xFF` (`0x801F853C`);
/// `0xFF` zeroes the busy word at `sp+0x38`. The creature is the summon seat
/// (`s6 = actor_table[7]`): arm 4 steps its clip with a restage bump and
/// sets its rate `1`, arms 6 and 7 set `1` and `4`.
///
/// Arm 7 is a **heal**, not a hit: no damage wrapper anywhere in the body.
/// It walks party seats with a non-zero `0x8007BD10[seat]`, adds
/// `level * 0x80 + 0x380` capped at `+0x14E - HP` straight into `+0x14C`,
/// credits the spell-EXP word, and at level 3 or above applies the cure tier
/// of `0x801F6960`. That outcome is the fold's (the cast's heal), so it is
/// recorded here and not applied.
///
/// Not ported: the packet and camera arms, arm 2's load poll
/// (`FUN_8003F2B8(1)`) and creature seating (`FUN_801F19EC`, the summon
/// band's own seat step), and the countdown gates.
///
/// PORT: FUN_801F69D8 (PROT 0919; phase chain + the summon-seat staging; packet arms unported)
pub const SPOON_CHAIN: ChainBody = ChainBody {
    prot_entry: 919,
    body: 0x801F_69D8,
    action_ids: &[0x91],
    arms: &[
        arm(0, 0x801F_6AF4, Advance),
        arm(1, 0x801F_6C90, Advance),
        arm(2, 0x801F_6D18, Advance),
        arm(3, 0x801F_6E6C, Advance),
        arm(4, 0x801F_6F8C, Advance)
            .stages(&[stage(Seat, Step, Bump, 0x801F_70A8)])
            .rates(&[rate(Seat, 1, 0x801F_70A4)]),
        arm(5, 0x801F_7334, Advance),
        arm(6, 0x801F_75BC, Advance).rates(&[rate(Seat, 1, 0x801F_77FC)]),
        arm(7, 0x801F_78A8, Advance).rates(&[rate(Seat, 4, 0x801F_7C40)]),
        arm(8, 0x801F_848C, Set(DONE)),
        arm(DONE, 0x801F_8540, Finish),
    ],
};

/// PROT 0935 (Earthquake, `0x4A`) tick body, `0x801F69D8..0x801F7FF0`.
///
/// `beq`/`slt` chain: `0..=6` and `0xFF`. Arm 0 faces the victim and stages
/// caster clip `9` with a bump; arm 1 freezes the caster (`+0x21D = 0`),
/// arm 2 restores it (`8`). Arm 5 is the hit: it clears the caster's stage
/// (`+0x1DA = 0`, no bump, `0x801F7A8C`), then sweeps the party row
/// (`FUN_801DD4B0(0x1AE)` at `0x801F7AFC`) when the caster's `+0x1DD` is
/// `8` or below `3`, else the enemy row minus the caster (`0x801F7C50`) -
/// shape A both ways, each hit seat staged with its own reaction at rate `4`.
/// Arm 6 waits for the row to settle and stores `0xFF`; `0xFF` restores every
/// live seat's rate to `8`, monsters included ([`live_seat_rate_sweep`]), and clears the busy register
/// (`0x801F7FBC`).
///
/// Not ported: the packet and camera arms, the party-row presentation
/// stores and the holds of arms 1 and 3 (caster `+0x21B`, model `+0x68`).
/// Countdowns: `capture_countdown::EARTHQUAKE`; arm 6's settle:
/// [`ChainSettle::TargetRow`].
///
/// PORT: FUN_801F69D8 (PROT 0935; phase chain + caster staging; packet arms unported)
pub const EARTHQUAKE_CHAIN: ChainBody = ChainBody {
    prot_entry: 935,
    body: 0x801F_69D8,
    action_ids: &[0x4A],
    arms: &[
        arm(0, 0x801F_6AE8, Advance).stages(&[stage(Caster, Literal(9), Bump, 0x801F_6B50)]),
        arm(1, 0x801F_6C20, Advance).rates(&[rate(Caster, 0, 0x801F_6C88)]),
        arm(2, 0x801F_6F78, Advance).rates(&[rate(Caster, 8, 0x801F_7000)]),
        arm(3, 0x801F_70BC, Advance),
        arm(4, 0x801F_737C, Advance),
        arm(5, 0x801F_7738, Advance)
            .stages(&[
                stage(Caster, Literal(0), Untouched, 0x801F_7A8C),
                reaction(One, 0x801F_7B70),
            ])
            .hit(0x801F_7AFC)
            // `0x801F7BB4` on the party sweep, `0x801F7D40` on the enemy row.
            .hit_rate(4),
        arm(6, 0x801F_7D88, Set(DONE)).settles(ChainSettle::TargetRow),
        arm(DONE, 0x801F_7F60, Finish).rates(&[rate(Caster, 8, 0x801F_7FA8)]),
    ],
};

/// The rate an arm stores on every party seat on each of its passes, ahead of
/// its own countdown test, so a clip commit's decay lasts one frame there
/// (`rugi_rogue_pre_rogue_wind`'s Vahn reads `4` for one step-`4` frame after
/// his get-up commits under arm `0x37`, then `2` again).
///
/// | Arm | Rate | Site |
/// |---|---|---|
/// | PROT 0941 `0xB9` arm 3 | `2` | `0x801F7180` |
/// | PROT 0964 `0xB0..=0xB2` arms `7`, `0x37`, `0x69` | `2` | `0x801F86B4`, `0x801F7E98`, `0x801F7648` |
/// | PROT 0963 `0xB3` arm `0x0F` | `2` | `0x801F7DB0` |
pub fn party_rate_sweep(entry: u32, body: Option<u32>, phase: u8) -> Option<u8> {
    match (entry, phase) {
        (941, 3) if body == Some(crate::cast_arm_ticks::STEAL_SWEEP_TICK) => Some(2),
        (964, 7 | 0x37 | 0x69) if body == Some(ELEMENT_STRIKE_CHAIN.body) => Some(2),
        (963, 0x0F) if body == Some(GENOCIDAL_CANNON_CHAIN.body) => Some(2),
        _ => None,
    }
}

/// The rate an arm stores on every **living** seat of the actor table's first
/// seven rows - the party row and the monster row alike, a fallen seat
/// (`+0x14C == 0`) skipped - on its pass.
///
/// | Arm | Rate | Site |
/// |---|---|---|
/// | PROT 0935 `0xFF` | `8` | `0x801F7FA8`, in the `sltiu 7` walk `0x801F7F60..0x801F7FB8` |
///
/// Earthquake's closing arm is the one: its walk also shows each living seat
/// (`+0x04 = 0x20080200`, `+0x21C = 0`), which is presentation, so a monster
/// row the cast struck at rate `4` is back at `8` when the body ends.
pub fn live_seat_rate_sweep(entry: u32, phase: u8) -> Option<u8> {
    match (entry, phase) {
        (935, DONE) => Some(8),
        _ => None,
    }
}

/// The actor-table rows [`live_seat_rate_sweep`] walks (`sltiu v0,s3,0x7`).
pub const LIVE_SEAT_SWEEP_ROWS: u8 = 7;

/// PROT 0936 (Hyper Crush, `0x4B`) tick body, `0x801F69D8..0x801F7BD0`.
///
/// `beq`/`slti` chain: `0..=8` and `0xFF`. Arm 0 stages caster clip `0x0D`,
/// arm 2 clip `0x0B` (both bumped). Arm 4 holds until its own counter
/// `0x801F817C` reaches `6`. Arm 6 is the hit: caster `+0x1DA = 0` (no bump,
/// `0x801F78B0`), then an unconditional party-row sweep
/// (`FUN_801DD4B0(0x1E4)` at `0x801F797C`, shape A), each hit seat staged
/// with its own reaction. Arm 8 waits for the row to settle and stores
/// `0xFF`; `0xFF` only clears the busy register.
///
/// The camera arms, the records and arm 4's six-pass hold are
/// `cast_module_camera::hyper_crush_camera`. Not ported: the packet arms,
/// the ribbons and the ambient stores. Countdowns:
/// `capture_countdown::HYPER_CRUSH`; arm 8's settle:
/// [`ChainSettle::PartyRow`].
///
/// PORT: FUN_801F69D8 (PROT 0936; phase chain + caster staging; packet arms unported)
pub const HYPER_CRUSH_CHAIN: ChainBody = ChainBody {
    prot_entry: 936,
    body: 0x801F_69D8,
    action_ids: &[0x4B],
    arms: &[
        arm(0, 0x801F_6B14, Advance).stages(&[stage(Caster, Literal(0x0D), Bump, 0x801F_6BA0)]),
        arm(1, 0x801F_6C20, Advance),
        arm(2, 0x801F_6E70, Advance).stages(&[stage(Caster, Literal(0x0B), Bump, 0x801F_6EB0)]),
        arm(3, 0x801F_6F30, Advance),
        arm(4, 0x801F_7228, Advance),
        arm(5, 0x801F_72F8, Advance),
        arm(6, 0x801F_7614, Advance)
            .stages(&[
                stage(Caster, Literal(0), Untouched, 0x801F_78B0),
                reaction(One, 0x801F_79F0),
            ])
            .hit(0x801F_797C),
        arm(7, 0x801F_7A54, Advance),
        arm(8, 0x801F_7AE4, Set(DONE)).settles(ChainSettle::PartyRow),
        arm(DONE, 0x801F_7BA0, Finish),
    ],
};

/// PROT 0937 (Hyper Lightning, `0x4C`) tick body, `0x801F69D8..0x801F7850`.
///
/// `beq`/`slti` chain: `0..=7` and `0xFF`. Arm 0 stages caster clip `0x0D`,
/// arm 2 clip `0x0C` (both bumped). Arm 7 is four hits on the one victim,
/// each `FUN_801DD4B0(0x26A)` at `0x801F76AC` with the roll **quartered**
/// before it applies; hits 1..3 clamp to `HP - 1` and hit 4 to HP (shape A),
/// and the victim's reaction is staged per hit. Once the counter reaches 4
/// and the victim settles the arm stores `0xFF`; `0xFF` clears the busy
/// register and the caster's stage (`+0x1DA = 0`, no bump, `0x801F7814`).
///
/// The camera arms, the seat hides and the records are
/// `cast_module_camera::hyper_lightning_camera`, which also paces arm 7's
/// hits and re-cuts to the victim on each. The four hits are the band's
/// ([`HYPER_LIGHTNING_HITS`]; the fold owes the cast nothing). Not ported: the
/// packet arms. Countdowns:
/// `capture_countdown::HYPER_LIGHTNING`, arm 7's hit cadence included.
///
/// PORT: FUN_801F69D8 (PROT 0937; phase chain + caster staging; packet arms unported)
pub const HYPER_LIGHTNING_CHAIN: ChainBody = ChainBody {
    prot_entry: 937,
    body: 0x801F_69D8,
    action_ids: &[0x4C],
    arms: &[
        arm(0, 0x801F_6AE0, Advance).stages(&[stage(Caster, Literal(0x0D), Bump, 0x801F_6B38)]),
        arm(1, 0x801F_6BB8, Advance),
        arm(2, 0x801F_6E08, Advance).stages(&[stage(Caster, Literal(0x0C), Bump, 0x801F_6E80)]),
        arm(3, 0x801F_7040, Advance),
        arm(4, 0x801F_7090, Advance),
        arm(5, 0x801F_7314, Advance),
        arm(6, 0x801F_7500, Advance),
        arm(7, 0x801F_757C, Set(DONE))
            .stages(&[reaction(One, 0x801F_775C)])
            .hit(0x801F_76AC)
            .settles(ChainSettle::Victim),
        arm(DONE, 0x801F_77F8, Finish).stages(&[stage(Caster, Literal(0), Untouched, 0x801F_7814)]),
    ],
};

/// PROT 0939 (Spore Gas, `0x4F`) tick body, `0x801F69D8..0x801F74B4`.
///
/// `beq`/`slt` chain: `0..=5` and `0xFF`. Arm 1 stages caster clip `0x0A`
/// with a bump; arm 2 clears it (`+0x1DA = 0`, no bump, every tick). Arm 4 is
/// four hits on the victim, each `FUN_801DD4B0(0x60)` at `0x801F70E0` with
/// the roll cut to a third, shape A; hits 1..3 stage `+0x1EF` / `+0x1EF` /
/// `+0x1F0` and roll the graded status bits `0x08` / `0x10` / `0x20`
/// (guarded by the character record's `+0x6BC` immunity bits), hit 4 stages
/// `+0x1F1`. Arm 5 waits for the victim to settle and stores `0xFF`; `0xFF`
/// clears the busy register (`fp`).
///
/// The four hits are the band's ([`SporeGasBeat`]; the fold owes the cast
/// nothing). Not ported: the packet arms. Countdowns:
/// `capture_countdown::SPORE_GAS`.
///
/// PORT: FUN_801F69D8 (PROT 0939; phase chain + caster staging; packet arms unported)
pub const SPORE_GAS_CHAIN: ChainBody = ChainBody {
    prot_entry: 939,
    body: 0x801F_69D8,
    action_ids: &[0x4F],
    arms: &[
        arm(0, 0x801F_6AC4, Advance),
        arm(1, 0x801F_6BC8, Advance).stages(&[stage(Caster, Literal(0x0A), Bump, 0x801F_6C54)]),
        arm(2, 0x801F_6E34, Advance).stages(&[stage(Caster, Literal(0), Untouched, 0x801F_6E3C)]),
        arm(3, 0x801F_6ED4, Advance),
        arm(4, 0x801F_6FD0, Advance)
            .stages(&[reaction(One, 0x801F_73C8)])
            .hit(0x801F_70E0),
        arm(5, 0x801F_7428, Set(DONE)).settles(ChainSettle::Victim),
        arm(DONE, 0x801F_746C, Finish),
    ],
};

/// A status roll a chain body draws ahead of its hit: `rand() & mask == 0`
/// ORs `flag` into the victim's `+0x16E`, then the arm calls the damage
/// wrapper, so the damage rolls one draw later.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PreHitRoll {
    /// The mask the draw is tested under (`andi v0,v0,mask`).
    pub mask: u32,
    /// The `+0x16E` bit a zero draw sets.
    pub flag: u16,
    /// The status that bit is.
    pub kind: legaia_engine_battle_vm::status_effects::StatusKind,
    /// Retail VA of the `jal rand`.
    pub site: u32,
}

/// The [`PreHitRoll`] a chain body's hit arm draws for a cast of
/// `action_id`, if it draws one.
///
/// PROT 0947's arm 3 forks on the caster's `+0x1DF` (`bne v1,0xA7` at
/// `0x801F73D8`): V-Windhash (`0x57`) jumps straight to the damage call, and
/// Neo Windhash (`0xA7`) falls through to `jal 0x80056798` at `0x801F73E0`,
/// `andi v0,v0,0x3` / `bne` past the store, and `+0x16E |= 0x1000` (Curse) at
/// `0x801F73F4..0x801F7400`, then `FUN_801DD4B0(0xEA)` at `0x801F7414`.
pub fn chain_pre_hit_roll(entry: u32, body: u32, action_id: u8) -> Option<PreHitRoll> {
    match (entry, body, action_id) {
        (947, 0x801F_69F0, 0xA7) => Some(PreHitRoll {
            mask: 3,
            flag: 0x1000,
            kind: legaia_engine_battle_vm::status_effects::StatusKind::Curse,
            site: 0x801F_73E0,
        }),
        _ => None,
    }
}

/// An arm no body reaches.
pub const NO_ARM: u8 = 0xFE;

/// The arm of a countdown-gated body with no chain descriptor that lands the
/// cast's one hit as it passes, and its terminal arm's settle wait: PROT 0945's
/// Water Column (`0x801F74A4`, arm 7's `0x801F7654..0x801F769C`) and PROT 0949's
/// Water Crystals (`0x801F7318`, arm 5's `0x801F7438..0x801F7480`), and PROT 0950's
/// Rolling Flare (`0x801F7F80`, arm 4's `0x801F80E0..0x801F80FC`).
///
/// [`NO_ARM`] names a half the body does not have.
pub fn gated_hit_arm(entry: u32, body: Option<u32>) -> Option<(u8, u8, ChainSettle)> {
    match (entry, body) {
        (945, Some(WATER_COLUMN_TICK)) => Some((5, 7, ChainSettle::VictimOrFaded)),
        (949, None) => Some((3, 5, ChainSettle::VictimOrFaded)),
        (950, Some(crate::cast_arm_ticks::ROLLING_FLARE_TICK)) => Some((3, 4, ChainSettle::Victim)),
        // Chaos Flare's arm 8 pass is the strike; its terminal arm waits on no clip.
        (951, Some(CHAOS_FLARE_TICK)) => Some((8, NO_ARM, ChainSettle::Victim)),
        // These land their own effect in the tick; only the last arm's wait is here:
        // the row (`0x801F799C`), the victim and the target.
        (938, Some(CHAOS_BREATH_TICK)) => Some((NO_ARM, 3, ChainSettle::PartyRow)),
        (955, Some(MELT_SPRAY_TICK)) => Some((NO_ARM, 4, ChainSettle::Victim)),
        // Kiss of Death's arm 5, past its word: a standing victim back on
        // clip `0`, a fallen one on `8` (`0x801F8E14..0x801F8E80`).
        (955, Some(KISS_OF_DEATH_TICK)) => Some((NO_ARM, 5, ChainSettle::Victim)),
        (955, Some(POWER_CHARGE_TICK)) => Some((NO_ARM, 3, ChainSettle::Victim)),
        _ => None,
    }
}

/// The pace of PROT 0939's four hits. Arm 3's pass zeroes the hit count
/// `0x801F7AF8` and seeds the word `0x801F7AF4` with `scalar << 5`
/// (`0x801F6F94..0x801F6FB8`). Every pass of arm 4 under four hits drains it by
/// the product, and a negative word counts the next hit and re-arms by
/// `scalar << 4` (`0x801F7054..0x801F7098`), with the victim alive and not
/// Stoned or not.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct SporeGasBeat {
    /// Hits counted, `0..=4`. A victim that dies stores `4` (`0x801F73D0`).
    pub hits: u8,
    word: i32,
}

impl SporeGasBeat {
    /// Arm 3's pass.
    pub const fn armed() -> Self {
        Self {
            hits: 0,
            word: crate::cast_module_camera::SPEED_SCALAR << 5,
        }
    }

    /// One pass of arm 4: the hit this pass counts, if any.
    pub fn tick(&mut self) -> Option<u8> {
        if self.hits >= 4 {
            return None;
        }
        self.word -= crate::cast_module_camera::SPEED_SCALAR;
        if self.word >= 0 {
            return None;
        }
        self.word += crate::cast_module_camera::SPEED_SCALAR << 4;
        self.hits += 1;
        Some(self.hits)
    }
}

/// PROT 0939's one wrapper site, `FUN_801DD4B0(0x60)` at `0x801F70E0`, which the
/// four hits share. It stands apart from [`CAST_DAMAGE_SHAPES`], whose rows the
/// fold's power lookup reads.
pub const SPORE_GAS_SHAPE: CastDamageShape = CastDamageShape {
    prot_entry: 939,
    routine: 0x801F_69D8,
    wrapper: CastWrapper::Respect,
    never_kills: false,
    powers: &[0x60],
};

/// PROT 0937's one wrapper site, `FUN_801DD4B0(0x26A)` at `0x801F76AC`, which
/// arm 7's four hits share.
pub const HYPER_LIGHTNING_SHAPE: CastDamageShape = CastDamageShape {
    prot_entry: 937,
    routine: 0x801F_69D8,
    wrapper: CastWrapper::Respect,
    never_kills: false,
    powers: &[0x26A],
};

/// A capture body that splits its cast into several wrapper hits on one
/// victim, each rolled for real and cut to a share: the band lands every hit
/// itself ([`split_hits_for`]) and the fold owes the cast nothing. Each hit
/// rolls the site, keeps `roll / divisor`, pushes that share as its popup
/// (`FUN_801F44A0` ahead of the clamp), clamps it to `HP - 1` on the hits
/// below [`Self::spares_below`] and to the live HP after, writes HP and the
/// bar (`+0x10`), stages the hit's reaction with `+0x1DC = 1` and turns the
/// victim onto the caster. A victim already down, or Stoned, takes nothing.
#[derive(Debug, Clone, Copy)]
pub struct SplitHits {
    pub shape: &'static CastDamageShape,
    /// The tick body the hits are in.
    pub body: u32,
    /// The roll's divisor.
    pub divisor: i32,
    /// The hit count.
    pub hits: u8,
    /// Hits numbered below this clamp to `HP - 1`; `1` clamps none.
    pub spares_below: u8,
    /// Hits numbered below this store `0` into the readout flag
    /// `0x8007B64C`, so the combo cluster stays shut until the hit at this
    /// number; `1` holds none.
    pub holds_cluster_below: u8,
    /// Each hit's reaction, an index into the `+0x1EF..=+0x1F1` trio
    /// (`2` the knockdown), hit 1 first. A hit that downs the victim stages
    /// the knockdown whatever its row says.
    pub reactions: [usize; 4],
    /// Each hit's cut of the victim's playing clip steps it by that entry's
    /// pro-rated `+0x0E`. Both bodies stage the reaction with `+0x1DC = 1`,
    /// and Hyper Lightning's recording holds the steps
    /// (`retona_songi_hyper_lightning`). Spore Gas's are undone a pass
    /// later by the module's own restore of the victim's saved pair (arm 4,
    /// `0x801F7018..0x801F703C`; `CastFxState::spore_gas_pin`): a `--watch`
    /// recording of `rugi_berserker_2_pre_spore_gas` puts the step at the
    /// cut's `sh v1,0x38(s2)` (`0x800479CC`, `-80` on hits 2 and 3) and the
    /// undo at `0x801F7030..0x801F703C`.
    pub steps_on_cut: bool,
}

impl SplitHits {
    /// The share of `roll` hit `hit` lands on a victim at `hp`, after the
    /// clamp: `roll / divisor`, at most `hp - 1` on a spared hit, at most
    /// `hp` otherwise (`0x801F76E0..0x801F7718` on PROT 0937).
    pub fn landed(&self, hit: u8, roll: i32, hp: u16) -> i32 {
        let share = roll.max(0) / self.divisor;
        let cap = if hit < self.spares_below {
            i32::from(hp) - 1
        } else {
            i32::from(hp)
        };
        share.min(cap.max(0))
    }
}

/// PROT 0937 `0x4C` arm 7: four hits a quarter of the roll each, hits 1..3
/// clamped to `HP - 1` (`sb zero,0x8007B64C` beside the cap,
/// `0x801F76E0..0x801F7700`) and hit 4 to HP; hits 1..3 stage `+0x1EF`, hit 4
/// `+0x1F1` (`0x801F7738..0x801F775C`).
pub const HYPER_LIGHTNING_HITS: SplitHits = SplitHits {
    shape: &HYPER_LIGHTNING_SHAPE,
    body: 0x801F_69D8,
    divisor: 4,
    hits: 4,
    spares_below: 4,
    holds_cluster_below: 4,
    reactions: [0, 0, 0, 2],
    steps_on_cut: true,
};

/// PROT 0939 `0x4F` arm 4: four hits a third of the roll each, none spared,
/// staging `+0x1EF`, `+0x1EF`, `+0x1F0`, `+0x1F1` ([`spore_gas_reaction`]).
/// The count is bumped ahead of the roll (`sw v1,0x7AF8(s4)` at
/// `0x801F7084`) and every hit but the fourth stores `0` into the readout
/// flag (`bne` on `4`, `sb zero,-0x49B4(v0)` at `0x801F70F4..0x801F70FC`).
pub const SPORE_GAS_HITS: SplitHits = SplitHits {
    shape: &SPORE_GAS_SHAPE,
    body: 0x801F_69D8,
    divisor: 3,
    hits: 4,
    spares_below: 1,
    holds_cluster_below: 4,
    reactions: [
        spore_gas_reaction(1),
        spore_gas_reaction(2),
        spore_gas_reaction(3),
        spore_gas_reaction(4),
    ],
    steps_on_cut: true,
};

/// The split-hit rows ([`SplitHits`]) by PROT entry and tick body; a
/// single-body module's body may be passed as
/// [`crate::cast_module_camera::SINGLE_BODY`].
pub fn split_hits_for(prot_entry: u32, body: u32) -> Option<&'static SplitHits> {
    [&HYPER_LIGHTNING_HITS, &SPORE_GAS_HITS]
        .into_iter()
        .find(|h| {
            h.shape.prot_entry == prot_entry
                && (h.body == body || body == crate::cast_module_camera::SINGLE_BODY)
        })
}

/// PROT 0939 hit `k`'s reaction: index into the `+0x1EF..=+0x1F1` trio, hits 1
/// and 2 the first, hit 3 the second, hit 4 the knockdown
/// (`0x801F71A8`, `0x801F7224`, `0x801F72BC`, `0x801F73A4`).
pub const fn spore_gas_reaction(hit: u8) -> usize {
    match hit {
        1 | 2 => 0,
        3 => 1,
        _ => 2,
    }
}

/// PROT 0939 hit `k`'s Rot roll on one `rand()`: the limb it lands, `0` left,
/// `1` right, `2` low (`+0x16E |= 8 / 0x10 / 0x20`). Hit 1 is `rand & 1`
/// (`0x801F7204`), hit 2 `rand % 3 != 0` (`0x801F7280`), hit 3 `rand & 3 != 0`
/// (`0x801F7318`). Hit 4 draws nothing, and the caller draws only behind the
/// record's two immunity bits (`+0x6BC & 0x11000000`, the sites' guards).
pub const fn spore_gas_rot(hit: u8, roll: u32) -> Option<u8> {
    match hit {
        1 if roll & 1 != 0 => Some(0),
        2 if !roll.is_multiple_of(3) => Some(1),
        3 if roll & 3 != 0 => Some(2),
        _ => None,
    }
}

/// The two bits of the victim's character record `+0x6BC` word
/// (`0x80084140 + (id - 1) * 0x414`) that turn PROT 0939's Rot roll away:
/// `0x01000000` and `0x10000000`, each its own `bne` past the draw
/// (`0x801F71E8..0x801F71FC` on hit 1, `0x801F7264..0x801F7278` on hit 2,
/// `0x801F72FC..0x801F7310` on hit 3).
pub const SPORE_GAS_ROT_GUARDS: u32 = 0x1100_0000;

/// PROT 0939 hit `hit`'s Rot roll for a victim whose record word is
/// `ability`: the limb it lands ([`spore_gas_rot`]), drawing `rand()` only
/// on hits 1..3 past both guards ([`SPORE_GAS_ROT_GUARDS`]). A limb newly set
/// clears the head byte of both Auto command strings (record `+0x76F` /
/// `+0x77F`, `0x801F7348..0x801F73A0`); the caller makes that store.
pub fn spore_gas_rot_roll(hit: u8, ability: u32, draw: impl FnOnce() -> u32) -> Option<u8> {
    if !(1..4).contains(&hit) || ability & SPORE_GAS_ROT_GUARDS != 0 {
        return None;
    }
    spore_gas_rot(hit, draw())
}

/// PROT 0942's `0xAA` tick body, `0x801F69F4..0x801F7D34`.
///
/// `sltiu 7` through the table at `0x801F69D8`: arms `0..=6`, every one but
/// the last advancing. Arm 0 writes `ctx[+0x278] = 3`, stages caster clip
/// `9` with a bump; arm 2 clears the stage (`+0x1DA = 0`, no bump); arm 3
/// bumps `+0x1DC` alone. Arm 4 is a whole-party sweep,
/// `FUN_801DD4B0(0x280)` at `0x801F774C`, shape A, each hit seat staged with
/// its own reaction. Arm 6 is terminal: `ctx[+0x0D] = 0`, busy cleared at
/// `0x801F7CFC`.
///
/// The caster's rates (`+0x21D = 4` at `0x801F6B50` and on every arm-1 pass,
/// `2` at `0x801F6DEC`, no restore in the body: the Done band's
/// `FUN_801E93C8` puts it back), its tint, its clip-9 park window
/// (`+0x84..+0x86` of the action entry) and the vortex's arm-3 / arm-4 stores
/// are `cast_module_camera::dark_typhoon_camera`, beside the camera arms, the
/// vortex's position stores and the per-arm records; the party-row moves are
/// `World::dark_typhoon_party_swirl`. Not ported: the packet arms.
/// Countdowns: `capture_countdown::POWER_UP_AA`.
///
/// PORT: FUN_801F69F4 (PROT 0942; the `0xAA` arm's phase chain + caster staging; packet arms unported)
pub const POWER_UP_AA_CHAIN: ChainBody = ChainBody {
    prot_entry: 942,
    body: 0x801F_69F4,
    action_ids: &[0xAA],
    arms: &[
        arm(0, 0x801F_6A9C, Advance)
            .stages(&[stage(Caster, Literal(9), Bump, 0x801F_6B4C)])
            .ctx_278(3),
        arm(1, 0x801F_6C9C, Advance),
        arm(2, 0x801F_6E38, Advance).stages(&[stage(Caster, Literal(0), Untouched, 0x801F_7070)]),
        arm(3, 0x801F_715C, Advance).stages(&[stage(Caster, Keep, Bump, 0x801F_7348)]),
        arm(4, 0x801F_73F8, Advance)
            .stages(&[reaction(Bump, 0x801F_77EC)])
            .hit(0x801F_774C)
            .hit_rate(4), // `0x801F7810`
        arm(5, 0x801F_7A2C, Advance),
        arm(6, 0x801F_7BAC, Finish).clears_0d(),
    ],
};

/// PROT 0947 (V-Windhash `0x57`, Neo Windhash `0xA7`) tick body,
/// `0x801F69F0..0x801F78F8`. One body for both spells; it branches on the
/// caster's `+0x1DF` for the cue, one extra spawn, and the hit.
///
/// `sltiu 6` through the table at `0x801F69D8`. Arm 0 stages caster clip
/// `0x0A` with a bump; arm 1 clears it (no bump). Arm 3 is the hit:
/// `FUN_801DD4B0` at `0x801F7414` with power `0x7B` (set in a delay slot at
/// `0x801F73DC`), or `0xEA` plus a 1-in-4 Curse `+0x16E |= 0x1000` for `0xA7` ([`chain_pre_hit_roll`]);
/// shape A, the victim staged with its reaction. Arm 5 is terminal: it waits
/// for the victim to settle, zeroes `ctx[+0x0D]` and clears the busy word.
///
/// The camera arms, the hide/show stores and the blade's records are
/// `cast_module_camera::v_windhash_camera`, whose gates run the arms; arm 5's
/// settle: [`ChainSettle::VictimOrFaded`].
///
/// PORT: FUN_801F69F0 (PROT 0947; phase chain + caster staging)
pub const V_WINDHASH_CHAIN: ChainBody = ChainBody {
    prot_entry: 947,
    body: 0x801F_69F0,
    action_ids: &[0x57, 0xA7],
    arms: &[
        arm(0, 0x801F_6AB4, Advance).stages(&[stage(Caster, Literal(0x0A), Bump, 0x801F_6B20)]),
        arm(1, 0x801F_6CFC, Advance).stages(&[stage(Caster, Literal(0), Untouched, 0x801F_6D04)]),
        arm(2, 0x801F_6DEC, Advance),
        arm(3, 0x801F_70BC, Advance)
            .stages(&[reaction(One, 0x801F_74B8)])
            .hit(0x801F_7414),
        arm(4, 0x801F_74EC, Advance),
        arm(5, 0x801F_773C, Finish)
            .clears_0d()
            .settles(ChainSettle::VictimOrFaded),
    ],
};

/// Extraction PROT entry of the Cross Beam module.
pub const CROSS_BEAM_ENTRY: u32 = 948;

/// What the beam builder `FUN_801F726C` adds to its counter per call: `step
/// * 2` (`0x801F72B8..0x801F72D4`), at the engine's one-vsync frame step.
pub const CROSS_BEAM_COUNTER_PER_TICK: i32 = 2;

/// PROT 0948 (Cross Beam, `0x58`) tick body, `0x801F69F0..0x801F726C`.
///
/// `sltiu 6` through the table at `0x801F69D8`. Arm 0 stages caster clip `8`
/// with a bump. Arm 3 calls `0x801F726C` every tick - the beam's packet
/// builder, which writes no actor or context state - then the hit,
/// `FUN_801DD4B0(0x78)` at `0x801F6FB0`, shape A, the victim staged with its
/// reaction. Arm 5 is terminal: it waits for the victim to settle, zeroes
/// `ctx[+0x0D]`, clears the caster's stage with a bump (`0x801F7238`) and the
/// busy register.
///
/// The beam is drawn: `World::run_cast_module_code` keeps the builder's
/// counter and both hosts build its packets through
/// `legaia_render_kernels::cast_beam`. The countdown gates are
/// `cast_module_camera::capture_countdown::CROSS_BEAM`, walked by
/// `cast_module_camera::cross_beam_camera`, which carries the camera shots and
/// the hide/show stores. Arm 5's settle: [`ChainSettle::VictimOrFaded`].
///
/// PORT: FUN_801F69F0 (PROT 0948; phase chain + caster staging + countdown gates; beam drawn)
pub const CROSS_BEAM_CHAIN: ChainBody = ChainBody {
    prot_entry: 948,
    body: 0x801F_69F0,
    action_ids: &[0x58],
    arms: &[
        arm(0, 0x801F_6AA4, Advance).stages(&[stage(Caster, Literal(8), Bump, 0x801F_6AD0)]),
        arm(1, 0x801F_6CC0, Advance),
        arm(2, 0x801F_6E40, Advance),
        arm(3, 0x801F_6EF4, Advance)
            .stages(&[reaction(One, 0x801F_7008)])
            .hit(0x801F_6FB0),
        arm(4, 0x801F_7048, Advance),
        arm(5, 0x801F_70A8, Finish)
            .stages(&[stage(Caster, Literal(0), Bump, 0x801F_7238)])
            .clears_0d()
            .settles(ChainSettle::VictimOrFaded),
    ],
};

/// PROT 0956's `0x75` tick body, `0x801F69D8..0x801F7298`.
///
/// `beq` chain: `0..=3` and `0xFF`. Arm 2 is the hit,
/// `FUN_801DD4B0(0x100)` at `0x801F6EF8`, shape A. A dead victim, or one
/// whose character record `+0x6BC` carries `0x08000000` / `0x10000000`, is
/// staged with its reaction and a bump (`0x801F6FAC`); any other victim gets
/// `+0x16E |= 0x400` (`0x801F6FC4`) and loses its turn - the band's
/// turn-steal idiom, with the queued item refunded (`0x801F7054..0x801F70A8`).
/// Arm 3 ramps `0x801F86A8` and stores `0xFF`; `0xFF` zeroes `ctx[+0x0D]`,
/// restores every live seat and returns zero.
///
/// The port runs the mark and the steal on a live victim without either
/// immunity bit ([`CastActorState::numb_guard`]), read after the fold has
/// landed the hit as retail reads it. The marked victim's caption (its
/// character's line into `0x800774AC`, then `FUN_801D8DE8(0x5B, 0)`,
/// `0x801F6FC8..0x801F7050`) is `World`'s.
///
/// The camera arms, the seat hides and the records are
/// `cast_module_camera::paralyzing_wave_camera`. Not ported: the packet arms.
/// Countdowns:
/// `capture_countdown::PARALYZING_WAVE`; arm 3's settle:
/// [`ChainSettle::Victim`].
///
/// PORT: FUN_801F69D8 (PROT 0956; the `0x75` arm's phase chain + the mark and turn steal; packet arms unported)
pub const WATER_HAZARD_75_CHAIN: ChainBody = ChainBody {
    prot_entry: 956,
    body: 0x801F_69D8,
    action_ids: &[0x75],
    arms: &[
        arm(0, 0x801F_6AB4, Advance),
        arm(1, 0x801F_6CB4, Advance),
        arm(2, 0x801F_6E74, Advance)
            .stages(&[reaction(Bump, 0x801F_6FAC)])
            .hit(0x801F_6EF8)
            .effect(ChainEffect::MarkAndStealTurn {
                flag: 0x0400,
                site: 0x801F_6FC4,
            }),
        arm(3, 0x801F_70E4, Set(DONE)).settles(ChainSettle::Victim),
        arm(DONE, 0x801F_7200, Finish).clears_0d(),
    ],
};

/// PROT 0959 (Megaton Press, `0x7A`) tick body, `0x801F69F0..0x801F8250`.
///
/// `beq`/`slti` chain: `0..=0x11` and `0xFF`. Arm 4 stages caster clip `0x0A`
/// with a bump and writes `ctx[+0x278] = 3`; arm 5 slows the caster to `6`
/// and bumps `+0x1DC` alone; arm 6 restores `8` with a bump; arm `0x0A`
/// steps the caster's clip. Three hits, all `FUN_801DD6B4` aimed at
/// `actor_table[0]` (`a2 = 0`, not the derived victim): `0x80` at
/// `0x801F71E8` (arm 7), `0x80` at `0x801F7A90` (arm `0x0D`, which also
/// writes `ctx[+0x278] = 0`), `0x30` at `0x801F7EBC` (arm `0x0F`, which
/// clears the caster's stage with a bump on exit). Arm `0x11` on a live
/// victim stages it `0` with a bump, puts both actors back at rate `8` and
/// stores `0xFF`; `0xFF` zeroes `ctx[+0x0D]`.
///
/// Countdowns: `capture_countdown::MEGATON_PRESS`. The camera arms, the
/// seat stores (positions, heights, hides, anim rates) and the per-arm
/// spawns are `cast_module_camera::megaton_press_camera` and its spawn
/// tables. Not ported here: arm `0x11`'s dead-victim branch (which forces
/// battle state 5) and arm `0x0F`'s per-pass hits (the fold lands them as
/// one).
///
/// PORT: FUN_801F69F0 (PROT 0959; phase chain + caster staging)
pub const MEGATON_PRESS_CHAIN: ChainBody = ChainBody {
    prot_entry: 959,
    body: 0x801F_69F0,
    action_ids: &[0x7A],
    arms: &[
        arm(0, 0x801F_6B80, Advance),
        arm(1, 0x801F_6C78, Advance),
        arm(2, 0x801F_6D60, Advance),
        arm(3, 0x801F_6DD4, Advance),
        arm(4, 0x801F_6E70, Advance)
            .stages(&[stage(Caster, Literal(0x0A), Bump, 0x801F_6F40)])
            .ctx_278(3),
        arm(5, 0x801F_6F68, Advance)
            .stages(&[stage(Caster, Keep, Bump, 0x801F_7038)])
            .rates(&[rate(Caster, 6, 0x801F_6F6C)]),
        arm(6, 0x801F_703C, Advance)
            .stages(&[stage(Caster, Keep, Bump, 0x801F_7120)])
            .rates(&[rate(Caster, 8, 0x801F_7118)]),
        arm(7, 0x801F_7144, Advance)
            .stages(&[reaction(Bump, 0x801F_7278)])
            .rates(&[rate(Caster, 8, 0x801F_7150)])
            .hit(0x801F_71E8),
        arm(8, 0x801F_7284, Advance),
        arm(9, 0x801F_7440, Advance).rates(&[rate(Caster, 0, 0x801F_74B8)]),
        arm(0x0A, 0x801F_753C, Advance).stages(&[stage(Caster, Step, Bump, 0x801F_768C)]),
        arm(0x0B, 0x801F_7698, Advance).rates(&[rate(Caster, 0, 0x801F_7858)]),
        arm(0x0C, 0x801F_7878, Advance),
        arm(0x0D, 0x801F_78D0, Advance)
            .rates(&[rate(Caster, 0, 0x801F_79F0)])
            .ctx_278(0)
            .hit(0x801F_7A90),
        arm(0x0E, 0x801F_7B04, Advance),
        arm(0x0F, 0x801F_7E28, Advance)
            .stages(&[stage(Caster, Literal(0), Bump, 0x801F_7FDC)])
            .hit(0x801F_7EBC),
        arm(0x10, 0x801F_804C, Advance),
        arm(0x11, 0x801F_8118, Set(DONE))
            .stages(&[stage(Victim, Literal(0), Bump, 0x801F_81AC)])
            .rates(&[rate(Caster, 8, 0x801F_81BC), rate(Victim, 8, 0x801F_81C0)]),
        arm(DONE, 0x801F_8210, Finish).clears_0d(),
    ],
};

/// PROT 0960's `0xA6` (Neo Star Slash) tick body, `0x801F69D8..0x801F74E4`.
/// It derives no victim: its one sweep walks the party row.
///
/// `beq`/`slti` chain: `0..=6` and `0xFF`. Arm 1 stages caster clip `0x0A`
/// with a bump and rate `4`; arm 2 keeps `4`; arm 3 restores `8`. Arm 5 is
/// the sweep: `FUN_801DD4B0(0x2C6)` at `0x801F7280` per live party seat,
/// shape A, each staged with its own reaction (`+0x1DC = 1`) - no Stone
/// guard. Arm 6 waits for the row to settle and stores `0xFF`; `0xFF` zeroes
/// `ctx[+0x0D]`.
///
/// Rate left to the director under the module's rate rule: arm 4's caster
/// `+0x21D = 0` (`0x801F6F8C`) is never restored inside the body
/// ([`crate::cast_module_camera::neo_star_slash_camera`] makes the store). Not
/// ported: the packet arms and the party-row presentation stores.
/// Countdowns: `capture_countdown`; arm 6's settle: [`ChainSettle::PartyRow`].
///
/// PORT: FUN_801F69D8 (PROT 0960; the `0xA6` arm's phase chain + caster staging; packet arms unported)
pub const NEO_STAR_SLASH_CHAIN: ChainBody = ChainBody {
    prot_entry: 960,
    body: 0x801F_69D8,
    action_ids: &[0xA6],
    arms: &[
        arm(0, 0x801F_6AC4, Advance),
        arm(1, 0x801F_6B48, Advance)
            .stages(&[stage(Caster, Literal(0x0A), Bump, 0x801F_6B98)])
            .rates(&[rate(Caster, 4, 0x801F_6BA4)]),
        arm(2, 0x801F_6BCC, Advance).rates(&[rate(Caster, 4, 0x801F_6BD4)]),
        arm(3, 0x801F_6D5C, Advance).rates(&[rate(Caster, 8, 0x801F_6DC0)]),
        arm(4, 0x801F_6EB4, Advance),
        arm(5, 0x801F_7048, Advance)
            .stages(&[reaction(One, 0x801F_72F4)])
            .hit(0x801F_7280),
        arm(6, 0x801F_73A8, Set(DONE)).settles(ChainSettle::PartyRow),
        arm(DONE, 0x801F_7490, Finish).clears_0d(),
    ],
};

/// Extraction PROT entry of the Dead End Crisis / Final Crisis module.
pub const DEAD_END_CRISIS_ENTRY: u32 = 961;

/// The first formation monster (`0x8007BD0C`) for which PROT 0961's party
/// sweep rolls its wrapper: the evolved Cort (`li v0,0xb5` /
/// `bne v1,v0` at `0x801F7394..0x801F7398`).
pub const DEAD_END_CRISIS_ROLL_FORMATION: u8 = 0xB5;

/// What PROT 0961's sweep writes per party seat in any other fight
/// (`li s0,0x270f` at `0x801F739C`), clamped to the seat's HP.
pub const DEAD_END_CRISIS_WIPE_DAMAGE: u16 = 9999;

/// PROT 0961's arm that counts the standing party on its last pass and, with
/// no one standing, freezes actor rows `0..3` (rate `0`, `0x801F76E4..0x801F770C`)
/// and raises the party-wipe end (`0x801F7734..0x801F7740`).
pub const DEAD_END_CRISIS_WIPE_ARM: u8 = 5;

/// The branch of [`DEAD_END_CRISIS_WIPE_ARM`] a standing party takes
/// (`beq a0,zero,0x801F76E4` at `0x801F761C`): it kills the held white arm 4
/// parked at `ctx[+0x102C]`, fades white out over `0x100` vsyncs, clears the
/// caster's stage and cuts the camera (`jal 0x801D829C` at `0x801F76D4`). A
/// wipe runs none of it, so the white holds to the battle's exit fade.
pub const DEAD_END_CRISIS_STANDING_BRANCH: core::ops::Range<u32> = 0x801F_7624..0x801F_76E4;

/// PROT 0961 (`0xA1` / `0xB4`) tick body, `0x801F69D8..0x801F78A4`. The
/// body never reads the caster's `+0x1DF`, so both ids run it identically;
/// it forks on the formation id `0x8007BD0C == 0xB5` instead.
///
/// `beq`/`slti` chain: `0..=6` and `0xFF`. Arm 0 writes `ctx[+0x278] = 2`.
/// Arm 1 stages caster clip `6` with a bump in formation `0xB5`
/// (`0x801F6D58`; clip `8` at `0x801F6DE8` otherwise) and writes
/// `ctx[+0x278] = 3`. Arm 3 is the party sweep: `FUN_801DD4B0(0x880)` at
/// `0x801F73AC` per seat in formation `0xB5`, shape A, each staged with its
/// own reaction. Arm 5 clears the caster's stage with a bump when a party
/// seat is still standing. Arm 6 stores `0xFF`; `0xFF` zeroes `ctx[+0x0D]`.
///
/// Both outcomes are the fold's. In formation `0xB5` it rolls the wrapper
/// power; anywhere else - Koru's round-4 finisher - arm 3 keeps the `9999`
/// it loaded in the `bne` delay slot (`0x801F739C`) and calls no wrapper, so
/// the fold lands [`DEAD_END_CRISIS_WIPE_DAMAGE`] per party seat, clamped to
/// its HP (`World::dead_end_crisis_wipes`). Arm 5's no-one-standing branch
/// (`0x801F76E4..0x801F774C`: seat rates `0`, the HUD actors retired, the
/// battle-end signal `0xFE` with cause `5`) is the party-wipe end, raised on
/// the arm's last pass ([`DEAD_END_CRISIS_WIPE_ARM`]): the frame driver runs
/// the results sequencer from the next frame, so arm 6 never ticks and the
/// fallen seats hold their fall, frozen. Rate left out under the module's rate
/// rule: arm 1's caster `+0x21D = 3` (`0x801F6D5C`). The seat line-up and its
/// restore are `cast_module_camera::dead_end_crisis_line_up` /
/// `dead_end_crisis_restore`, run by the host ahead of the arm's camera. Not
/// ported: the packet arms.
///
/// PORT: FUN_801F69D8 (PROT 0961; phase chain + caster staging, both formation paths; packet arms unported)
pub const DEAD_END_CRISIS_CHAIN: ChainBody = ChainBody {
    prot_entry: 961,
    body: 0x801F_69D8,
    action_ids: &[0xA1, 0xB4],
    arms: &[
        arm(0, 0x801F_6AC0, Advance).ctx_278(2),
        arm(1, 0x801F_6C8C, Advance)
            .stages(&[stage(Caster, Literal(6), Bump, 0x801F_6D58)])
            .ctx_278(3),
        arm(2, 0x801F_6E78, Advance),
        arm(3, 0x801F_7098, Advance)
            .stages(&[reaction(Bump, 0x801F_7370)])
            .hit(0x801F_73AC),
        arm(4, 0x801F_7440, Advance),
        arm(5, 0x801F_7520, Advance).stages(&[stage(Caster, Literal(0), Bump, 0x801F_7690)]),
        arm(6, 0x801F_7780, Set(DONE)),
        arm(DONE, 0x801F_77D4, Finish).clears_0d(),
    ],
};

/// PROT 0963 (Genocidal Cannon, `0xB3`) tick body, `0x801F6A20..0x801F81A0`.
///
/// `sltiu 0x12` through the table at `0x801F69D8`. Words 4 and 5 point at
/// the epilogue and nothing reaches them: arm 3 stores phase `6`
/// (`0x801F710C`). Arm 0 writes `ctx[+0x278] = 3`; arm 2 stages caster clip
/// `8` with a bump; arm `0x0C` writes `ctx[+0x278] = 0`; arm `0x0E` is the
/// party-row sweep, `FUN_801DD4B0(0x540)` at `0x801F7C54`, shape A, each hit
/// seat staged with its own reaction, and `ctx[+0x278] = 1`; arm `0x10`
/// clears the caster's stage (no bump). Arm `0x11` is terminal: `ctx[+0x0D]
/// = 0` (`0x801F8104`), busy cleared in the delay slot at `0x801F8120`.
///
/// The sweep puts every party seat at rate `2` on its pass, struck or not:
/// the store (`0x801F7D30`) sits past the label a fallen or stoned seat skips
/// to (`0x801F7D24`, [`ChainArm::row_rate`]). Arm `0x0F` holds the party row
/// there on every pass (`0x801F7DB0`, [`party_rate_sweep`]).
///
/// The caster's rates on arms 6..0x0B (`3` / `4`), arm `0x10`'s party
/// `+0x21D = 0` on every pass (`0x801F7EFC`) beside its hide, and arm `0x11`'s
/// restore to `8` with the row shown (`0x801F8140..0x801F8158`) are the
/// director's (`cast_module_camera::genocidal_cannon_camera`), with the camera
/// arms, the record runs and the seat hides. Not ported: the packet
/// arms and the lighting writes. Countdowns:
/// `capture_countdown::GENOCIDAL_CANNON`.
///
/// PORT: FUN_801F6A20 (PROT 0963; phase table + caster staging; packet arms unported)
pub const GENOCIDAL_CANNON_CHAIN: ChainBody = ChainBody {
    prot_entry: 963,
    body: 0x801F_6A20,
    action_ids: &[0xB3],
    arms: &[
        arm(0, 0x801F_6AD4, Advance).ctx_278(3),
        arm(1, 0x801F_6BD8, Advance),
        arm(2, 0x801F_6D00, Advance).stages(&[stage(Caster, Literal(8), Bump, 0x801F_6EC8)]),
        arm(3, 0x801F_6F4C, Set(6)),
        arm(6, 0x801F_7110, Advance),
        arm(7, 0x801F_7204, Advance),
        arm(8, 0x801F_73C0, Advance),
        arm(9, 0x801F_7464, Advance),
        arm(0x0A, 0x801F_75A8, Advance),
        arm(0x0B, 0x801F_7658, Advance),
        arm(0x0C, 0x801F_7838, Advance).ctx_278(0),
        arm(0x0D, 0x801F_799C, Advance),
        arm(0x0E, 0x801F_7A08, Advance)
            .stages(&[reaction(Bump, 0x801F_7CF0)])
            .ctx_278(1)
            .hit(0x801F_7C54)
            .row_rate(2), // `0x801F7D30`, past the skip label `0x801F7D24`
        arm(0x0F, 0x801F_7D80, Advance),
        arm(0x10, 0x801F_7ED0, Advance).stages(&[stage(
            Caster,
            Literal(0),
            Untouched,
            0x801F_8008,
        )]),
        arm(0x11, 0x801F_80AC, Finish).clears_0d(),
    ],
};

/// PROT 0964's `0xB0` / `0xB1` / `0xB2` tick body, `0x801F69D8..0x801F88EC`.
///
/// The three ids run it identically: nothing in the body reads `+0x1DF`. It
/// picks one of three six-arm variants from the word at `0x801C8FE4` - the
/// roll the module's own `0xAF` Element Change body last accepted
/// ([`element_change_tick`]) - in arm 1: selector `0` stores phase `0x32`,
/// `1` stores `0x64`, `2` advances to `2`. Each variant's arm `k` (phase
/// `2 + k`, `0x32 + k` or `0x64 + k`) does the same thing: `k = 2` sets the
/// creature seat's rate `2`, `k = 3` steps its clip with a bump and rate `4`,
/// `k = 4` clears its stage and sweeps the party row
/// (`FUN_801DD4B0(0x580)` at `0x801F853C` / `0x801F7D28` / `0x801F74CC`,
/// shape A, each hit seat staged with its own reaction at rate `2`), and
/// `k = 5` despawns the creature (its `+0x14C = 0`, not a hit) and holds the
/// party at rate `2` ([`party_rate_sweep`]). The closing arm (`8`, `0x38`,
/// `0x6A`, all at `0x801F8800`) stores `0xFF`; `0xFF` zeroes `ctx[+0x0D]`,
/// stages the seat `0` with a bump and clears the busy flag.
///
/// Not ported: the packet arms, the creature's seating (`FUN_801F19EC`),
/// its effect retire and HP zero, and the per-variant `+0x04` tints.
/// Countdowns: `capture_countdown::ELEMENT_STRIKE`.
///
/// PORT: FUN_801F69D8 (PROT 0964; the `0xB0`..`0xB2` arms' phase chain + the variant fork + seat staging; packet arms unported)
pub const ELEMENT_STRIKE_CHAIN: ChainBody = ChainBody {
    prot_entry: 964,
    body: 0x801F_69D8,
    action_ids: &[0xB0, 0xB1, 0xB2],
    arms: &[
        arm(0, 0x801F_6BCC, Advance),
        arm(1, 0x801F_6D8C, ChainExit::Select(&[0x32, 0x64])),
        // Selector 2.
        arm(2, 0x801F_7F88, Advance),
        arm(3, 0x801F_8020, Advance),
        arm(4, 0x801F_8104, Advance).rates(&[rate(Seat, 2, 0x801F_816C)]),
        arm(5, 0x801F_8170, Advance)
            .stages(&[stage(Seat, Step, Bump, 0x801F_81D0)])
            .rates(&[rate(Seat, 4, 0x801F_81F4)]),
        arm(6, 0x801F_82B4, Advance)
            .stages(&[
                stage(Seat, Literal(0), Untouched, 0x801F_8378),
                reaction(Bump, 0x801F_85DC),
            ])
            .hit(0x801F_853C)
            .hit_rate(2), // `0x801F8600`
        arm(7, 0x801F_8664, Advance),
        arm(8, 0x801F_8800, Set(DONE)),
        // Selector 0.
        arm(0x32, 0x801F_77D0, Advance),
        arm(0x33, 0x801F_785C, Advance),
        arm(0x34, 0x801F_7924, Advance).rates(&[rate(Seat, 2, 0x801F_79AC)]),
        arm(0x35, 0x801F_79B0, Advance)
            .stages(&[stage(Seat, Step, Bump, 0x801F_7A10)])
            .rates(&[rate(Seat, 4, 0x801F_7A34)]),
        arm(0x36, 0x801F_7AD4, Advance)
            .stages(&[
                stage(Seat, Literal(0), Untouched, 0x801F_7B78),
                reaction(Bump, 0x801F_7DC8),
            ])
            .hit(0x801F_7D28)
            .hit_rate(2), // `0x801F7DEC`
        arm(0x37, 0x801F_7E44, Advance),
        arm(0x38, 0x801F_8800, Set(DONE)),
        // Selector 1.
        arm(0x64, 0x801F_6F04, Advance),
        arm(0x65, 0x801F_6F98, Advance),
        arm(0x66, 0x801F_707C, Advance).rates(&[rate(Seat, 2, 0x801F_70EC)]),
        arm(0x67, 0x801F_70F0, Advance)
            .stages(&[stage(Seat, Step, Bump, 0x801F_714C)])
            .rates(&[rate(Seat, 4, 0x801F_7170)]),
        arm(0x68, 0x801F_721C, Advance)
            .stages(&[
                stage(Seat, Literal(0), Untouched, 0x801F_72E4),
                reaction(Bump, 0x801F_756C),
            ])
            .hit(0x801F_74CC)
            .hit_rate(2), // `0x801F7590`
        arm(0x69, 0x801F_75F8, Advance),
        arm(0x6A, 0x801F_8800, Set(DONE)),
        arm(DONE, 0x801F_8854, Finish)
            .stages(&[stage(Seat, Literal(0), Bump, 0x801F_8880)])
            .clears_0d(),
    ],
};

/// Every phase-chain body, keyed `(prot_entry, body)`.
///
/// A function rather than a `const` table so each descriptor's `PORT:` tag
/// is referenced from a reachable function body, which is what the port
/// catalog's liveness reading keys on.
pub fn chain_bodies() -> &'static [ChainBody] {
    static ALL: [ChainBody; 14] = [
        SPOON_CHAIN,
        EARTHQUAKE_CHAIN,
        HYPER_CRUSH_CHAIN,
        HYPER_LIGHTNING_CHAIN,
        SPORE_GAS_CHAIN,
        POWER_UP_AA_CHAIN,
        V_WINDHASH_CHAIN,
        CROSS_BEAM_CHAIN,
        WATER_HAZARD_75_CHAIN,
        MEGATON_PRESS_CHAIN,
        NEO_STAR_SLASH_CHAIN,
        DEAD_END_CRISIS_CHAIN,
        GENOCIDAL_CANNON_CHAIN,
        ELEMENT_STRIKE_CHAIN,
    ];
    &ALL
}

#[cfg(test)]
mod chain_tests {
    use super::*;

    fn actor() -> CastActorState {
        CastActorState {
            hp: 500,
            anim_rate: ANIM_RATE_NORMAL,
            knockdown_anim: 0x0B,
            ..Default::default()
        }
    }

    /// Walk a body from phase 0 to its terminal arm; returns the ticks taken
    /// and the three actors as they end.
    fn walk(
        b: &ChainBody,
        selector: u8,
    ) -> (usize, CastActorState, CastActorState, CastActorState) {
        let mut ctx = CastModuleCtx {
            party_count: 3,
            ctx_0d: 1,
            ..Default::default()
        };
        let (mut c, mut v, mut s) = (actor(), actor(), actor());
        for n in 1..=0x200 {
            let t = run_chain_body(b, &mut ctx, &mut c, &mut v, &mut s, selector);
            if t.step == CastTickStep::Done {
                return (n, c, v, s);
            }
        }
        panic!("PROT {:04} never finished", b.prot_entry);
    }

    /// Every body reaches its own terminal arm from phase 0 - through named
    /// arms only - rather than falling off the head.
    #[test]
    fn every_chain_body_walks_to_its_terminal_arm() {
        for b in chain_bodies() {
            for sel in 0..3 {
                let mut ctx = CastModuleCtx::default();
                let (mut c, mut v, mut s) = (actor(), actor(), actor());
                loop {
                    let arm = b.arm(ctx.phase).unwrap_or_else(|| {
                        panic!(
                            "PROT {:04}: phase {:#x} names no arm",
                            b.prot_entry, ctx.phase
                        )
                    });
                    let finish = arm.exit == ChainExit::Finish;
                    let t = run_chain_body(b, &mut ctx, &mut c, &mut v, &mut s, sel);
                    assert_eq!(t.step == CastTickStep::Done, finish);
                    if finish {
                        break;
                    }
                }
            }
        }
    }

    /// `vozz_gizam_water_column`'s arm lengths on the game clock read `64`, `128`,
    /// an ungated pass, `64`, `128`, `96`, then the settle; the tables hold them.
    #[test]
    fn the_water_bodies_land_one_hit_and_settle() {
        use crate::cast_module_camera::{SINGLE_BODY, capture_arm_countdowns};
        let col = capture_arm_countdowns(945, WATER_COLUMN_TICK).unwrap();
        assert!(!col.iter().any(|a| a.arm == 3), "arm 3 runs ungated");
        assert!(capture_arm_countdowns(949, SINGLE_BODY).is_some());
        assert_eq!(
            gated_hit_arm(945, Some(WATER_COLUMN_TICK)).map(|g| (g.0, g.1)),
            Some((5, 7))
        );
        assert_eq!(
            gated_hit_arm(950, Some(crate::cast_arm_ticks::ROLLING_FLARE_TICK)),
            Some((3, 4, ChainSettle::Victim))
        );
        assert_eq!(gated_hit_arm(949, None).map(|g| (g.0, g.1)), Some((3, 5)));
        let (mut c, mut k, mut v) = (
            CastModuleCtx::default(),
            CastActorState::default(),
            CastActorState::default(),
        );
        k.anim_rate = 8;
        v.anim_rate = 8;
        for _ in 0..6 {
            water_column_tick(&mut c, &mut k, &mut v, None, 0);
        }
        assert_eq!((k.anim_rate, v.anim_rate), (4, 4));
        c.phase = 7;
        water_column_tick(&mut c, &mut k, &mut v, None, 0);
        assert_eq!((k.anim_rate, v.anim_rate), (8, 8));
    }

    /// `teien_berserker_pre_spore_gas`: hits 33, 49, 65 and 81 passes into arm 4
    /// (retail's cues sound `36`, `52`, `68`, `84` vsyncs in on a `3`-vsync lag).
    #[test]
    fn spore_gas_lands_four_hits_on_its_beat() {
        let mut beat = SporeGasBeat::armed();
        let hits: Vec<(u32, u8)> = (1..=200u32)
            .filter_map(|pass| beat.tick().map(|k| (pass, k)))
            .collect();
        assert_eq!(hits, [(33, 1), (49, 2), (65, 3), (81, 4)]);
        assert_eq!(
            [1, 2, 3, 4].map(spore_gas_reaction),
            [0, 0, 1, 2],
            "the trio's indices"
        );
        assert_eq!(spore_gas_rot(1, 2), None);
        assert_eq!(spore_gas_rot(1, 3), Some(0));
        assert_eq!(spore_gas_rot(2, 3), None);
        assert_eq!(spore_gas_rot(3, 4), None);
        assert_eq!(spore_gas_rot(3, 5), Some(2));
    }

    /// The struck seats' rates and the party-row stores the measured reactions
    /// pace on: `nilboa_rock_lizard_pre_earthquake` holds the party at `4`,
    /// `rugi_rogue_pre_rogue_wind` at `2` through its get-ups.
    #[test]
    fn hit_rates_and_party_sweeps_name_their_arms() {
        assert_eq!(EARTHQUAKE_CHAIN.arm(5).unwrap().hit_rate, Some(4));
        for phase in [6, 0x36, 0x68] {
            assert_eq!(ELEMENT_STRIKE_CHAIN.arm(phase).unwrap().hit_rate, Some(2));
        }
        let strike = Some(ELEMENT_STRIKE_CHAIN.body);
        for phase in [7, 0x37, 0x69] {
            assert_eq!(party_rate_sweep(964, strike, phase), Some(2));
        }
        assert_eq!(party_rate_sweep(964, strike, 6), None);
        assert_eq!(party_rate_sweep(964, Some(0x801F_0000), 7), None);
        assert_eq!(party_rate_sweep(935, None, DONE), None);
        assert_eq!(live_seat_rate_sweep(935, DONE), Some(8));
        assert_eq!(live_seat_rate_sweep(935, 5), None);
        assert_eq!(
            party_rate_sweep(941, Some(crate::cast_arm_ticks::STEAL_SWEEP_TICK), 3),
            Some(2)
        );
    }

    /// The module's rate rule: no body leaves its caster or victim off the
    /// normal rate, since the port has no reset outside the module.
    #[test]
    fn every_chain_body_leaves_its_actors_at_the_normal_rate() {
        for b in chain_bodies() {
            for sel in 0..3 {
                let (_, c, v, _) = walk(b, sel);
                assert_eq!(
                    c.anim_rate, ANIM_RATE_NORMAL,
                    "PROT {:04} caster",
                    b.prot_entry
                );
                assert_eq!(
                    v.anim_rate, ANIM_RATE_NORMAL,
                    "PROT {:04} victim",
                    b.prot_entry
                );
            }
        }
    }

    /// The fold owns every hit: no body writes HP, and no hit-side reaction
    /// stage runs.
    #[test]
    fn no_chain_body_writes_hp() {
        for b in chain_bodies() {
            let (_, c, v, s) = walk(b, 0);
            for a in [c, v, s] {
                assert_eq!(a.hp, 500, "PROT {:04}", b.prot_entry);
                assert_eq!(a.hp_bar_delta, 0, "PROT {:04}", b.prot_entry);
            }
        }
    }

    /// A body whose caster clips the band replays stages no wind-up on the
    /// caster itself, only its returns to idle; one without such a row
    /// stages them all.
    #[test]
    fn caster_stages_go_to_the_pre_pass_where_it_has_a_row() {
        for b in chain_bodies() {
            let (_, c, _, _) = walk(b, 0);
            let caster_stages = || {
                b.arms
                    .iter()
                    .flat_map(|a| a.stages)
                    .filter(|s| s.actor == ChainActor::Caster && !s.on_hit)
            };
            let stages_caster = caster_stages().count() > 0;
            if b.caster_stages_replayed() {
                let idle_bumps = caster_stages()
                    .filter(|s| s.clip == Literal(0) && s.restage == Bump)
                    .count();
                assert_eq!(
                    usize::from(c.restage),
                    idle_bumps,
                    "PROT {:04}",
                    b.prot_entry
                );
                assert!(
                    c.staged_anim == 0 || !caster_stages().any(|s| s.clip == Literal(0)),
                    "PROT {:04}",
                    b.prot_entry
                );
            } else if stages_caster {
                assert_ne!(c.restage, 0, "PROT {:04}", b.prot_entry);
            }
        }
        assert!(EARTHQUAKE_CHAIN.caster_stages_replayed());
        assert!(!POWER_UP_AA_CHAIN.caster_stages_replayed());
        assert!(!MEGATON_PRESS_CHAIN.caster_stages_replayed());
    }

    /// PROT 0964's arm 1 forks on the last Element Change roll.
    #[test]
    fn element_strike_forks_on_the_selector() {
        let b = &ELEMENT_STRIKE_CHAIN;
        for (sel, next) in [(0u8, 0x32u8), (1, 0x64), (2, 2)] {
            let mut ctx = CastModuleCtx {
                phase: 1,
                ..Default::default()
            };
            let (mut c, mut v, mut s) = (actor(), actor(), actor());
            run_chain_body(b, &mut ctx, &mut c, &mut v, &mut s, sel);
            assert_eq!(ctx.phase, next, "selector {sel}");
        }
    }

    /// PROT 0956's `0x75` steals a live victim's turn and refunds its item.
    #[test]
    fn water_hazard_75_marks_and_steals_the_turn() {
        let b = &WATER_HAZARD_75_CHAIN;
        let mut ctx = CastModuleCtx {
            phase: 2,
            ..Default::default()
        };
        let (mut c, mut s) = (actor(), actor());
        let mut v = CastActorState {
            init_key: 5,
            action_category: ACTION_CATEGORY_ITEM,
            queued_action: 0x21,
            ..actor()
        };
        let t = run_chain_body(b, &mut ctx, &mut c, &mut v, &mut s, 0);
        assert_eq!(t.refund, Some(0x21));
        assert_eq!(v.flags & 0x0400, 0x0400);
        assert_eq!(v.init_key, 0);
        assert_eq!(ctx.turn_cursor, 1);
        assert_eq!(ctx.phase, 3);
    }

    /// ... but not one carrying Numb Guard or Master Guard
    /// (`0x801F6F80..0x801F6F98`): `battle_jou_iota_v3_paralyzing_wave_mid_cast`'s
    /// party all wear `0x10000000`, and retail marks no one.
    #[test]
    fn water_hazard_75_spares_a_guarded_victim() {
        let mut ctx = CastModuleCtx {
            phase: 2,
            ..Default::default()
        };
        let (mut c, mut s) = (actor(), actor());
        let mut v = CastActorState {
            init_key: 5,
            numb_guard: true,
            ..actor()
        };
        let t = run_chain_body(&WATER_HAZARD_75_CHAIN, &mut ctx, &mut c, &mut v, &mut s, 0);
        assert_eq!(t.refund, None);
        assert_eq!(v.flags & 0x0400, 0);
        assert_eq!(v.init_key, 5);
        assert_eq!(ctx.phase, 3);
    }

    /// Only the marking leg drops the reaction: retail's `battle_deroa_iota_v2_paralyzing_wave_mid_cast`
    /// marks Noa and keys no cue, `battle_jou_iota_v3_..`'s Master-Guarded Noa
    /// plays her reaction and its three cues. A downed victim takes the dead
    /// branch's knockdown, and no other arm is touched.
    #[test]
    fn paralyzing_wave_marking_leg_stages_no_reaction() {
        let hit = WATER_HAZARD_75_CHAIN.arm(2).expect("arm 2");
        let live = CastActorState { hp: 100, ..actor() };
        assert!(chain_hit_stages_no_reaction(hit, &live));
        let guarded = CastActorState {
            numb_guard: true,
            ..live
        };
        assert!(!chain_hit_stages_no_reaction(hit, &guarded));
        let down = CastActorState { hp: 0, ..live };
        assert!(!chain_hit_stages_no_reaction(hit, &down));
        let other = MEGATON_PRESS_CHAIN.arm(7).expect("arm 7");
        assert!(!chain_hit_stages_no_reaction(other, &live));
    }

    /// PROT 0937's four quarters: hits 1..3 leave the victim a point, the
    /// fourth may down it; PROT 0939 spares no hit.
    #[test]
    fn split_hits_cut_and_clamp_each_share() {
        let h = &HYPER_LIGHTNING_HITS;
        assert_eq!(h.landed(1, 400, 9999), 100);
        assert_eq!(h.landed(1, 400, 50), 49);
        assert_eq!(h.landed(3, 400, 1), 0);
        assert_eq!(h.landed(4, 400, 50), 50);
        assert_eq!(SPORE_GAS_HITS.landed(1, 300, 50), 50);
        assert_eq!(SPORE_GAS_HITS.landed(2, 300, 9999), 100);
        assert_eq!(split_hits_for(937, 0x801F_69D8).map(|h| h.divisor), Some(4));
        assert_eq!(split_hits_for(939, 0).map(|h| h.divisor), Some(3));
        assert!(split_hits_for(936, 0x801F_69D8).is_none());
    }

    /// Bodies are keyed by `(entry, body)`: six images share `0x801F69D8`.
    #[test]
    fn keys_are_unique_and_disjoint_from_the_other_ports() {
        for (i, a) in chain_bodies().iter().enumerate() {
            for b in &chain_bodies()[i + 1..] {
                assert!((a.prot_entry, a.body) != (b.prot_entry, b.body));
            }
            if capture_trampoline_for(a.prot_entry).is_some() {
                for id in a.action_ids {
                    assert_eq!(capture_tick_body(a.prot_entry, *id), Some(a.body));
                }
            }
        }
        assert!(chain_body_for(960, PLASMA_STRIKE_TICK).is_none());
        assert!(chain_body_for(965, DOOMSDAY_TICK).is_none());
        assert_eq!(direct_chain_body(935).map(|b| b.body), Some(0x801F_69D8));
        assert!(direct_chain_body(960).is_none());
    }
}
