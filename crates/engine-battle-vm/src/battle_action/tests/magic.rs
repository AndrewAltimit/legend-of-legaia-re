//! The magic cast-begin band and the full magic flow.

use super::*;

#[test]
fn magic_cast_begin_capture_spell_routes_to_capture_branch() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].params[0] = 0x42;
    host.capture_spells.insert(0x42);
    let out = step(&mut host, &mut ctx);
    assert!(matches!(
        out,
        StepOutcome::Transition {
            to,
            ..
        } if to == ActionState::MagicCaptureBranch.as_byte()
    ));
    let events = host.take();
    assert!(events.contains(&Event::LoadCapture(0x42)));
    // `jal 0x8003EC70` at `0x801E44EC`: the capture route pages its module.
    assert!(events.contains(&Event::ModulePager));
}

/// A plain cast pages no module.
#[test]
fn magic_cast_begin_plain_spell_pages_no_module() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].params[0] = 0x42;
    step(&mut host, &mut ctx);
    assert!(!host.take().contains(&Event::ModulePager));
}

/// The capture route raises the action-in-progress marker `ctx[+0x243]`
/// (`sb v0,0x243(v1)` at `0x801E44FC`) that dims the stage through the
/// capture band; a plain cast leaves it alone.
#[test]
fn magic_cast_begin_capture_spell_raises_the_action_marker() {
    let marker = |capture: bool| {
        let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
        ctx.action_state = ActionState::MagicCastBegin.as_byte();
        host.actors[1].params[0] = 0x42;
        if capture {
            host.capture_spells.insert(0x42);
        }
        step(&mut host, &mut ctx);
        ctx.gauge_rearm_latch
    };
    assert_eq!(marker(true), 1);
    assert_eq!(marker(false), 0);
}

/// Retail's capture route (`ctx[7] = 0x6E` at `0x801E4490`) falls through
/// into the MP debit at `0x801E4500`: a capture-class cast pays its MP.
#[test]
fn magic_cast_begin_capture_spell_still_pays_its_mp() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].mp = 1000;
    host.actors[1].params[0] = 0xB7;
    host.capture_spells.insert(0xB7);
    host.spell_costs.insert(0xB7, 100);
    let out = step(&mut host, &mut ctx);
    assert!(matches!(
        out,
        StepOutcome::Transition { to, .. } if to == ActionState::MagicCaptureBranch.as_byte()
    ));
    assert_eq!(host.actors[1].mp, 900);
    assert_eq!(host.actors[1].last_mp_cost, 100);
}

#[test]
fn magic_cast_begin_subtracts_mp_with_ability_bits() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].mp = 50;
    host.actors[1].params[0] = 0x10;
    host.spell_costs.insert(0x10, 20);
    host.ability_bits.insert(1, 0x20); // half cost
    step(&mut host, &mut ctx);
    // 50 - 10 = 40
    assert_eq!(host.actors[1].mp, 40);
    assert_eq!(host.actors[1].last_mp_cost, 10);
}

/// The debit is a halfword `subu` with no floor (`0x801E458C`): a cast past
/// the caster's MP wraps, as a Seru cast seated past the command menu reads
/// `65518` in retail.
#[test]
fn magic_cast_begin_debit_wraps_past_the_casters_mp() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].mp = 27;
    host.actors[1].params[0] = 0x10;
    host.spell_costs.insert(0x10, 45);
    step(&mut host, &mut ctx);
    assert_eq!(host.actors[1].mp, 65518);
    assert_eq!(host.actors[1].last_mp_cost, 45);
}

#[test]
fn magic_cast_begin_quarter_cost_with_bit_10() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].mp = 50;
    host.actors[1].params[0] = 0x10;
    host.spell_costs.insert(0x10, 20);
    host.ability_bits.insert(1, 0x10); // quarter (shave 25%: cost - cost>>2)
    step(&mut host, &mut ctx);
    // cost 20 -> 20 - (20>>2) = 15; 50 - 15 = 35
    assert_eq!(host.actors[1].mp, 35);
}

#[test]
fn magic_pre_cast_wait_summon_route() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicPreCastWait.as_byte();
    ctx.frame_timer = 1;
    host.actors[1].sub_route = 9;
    // First step: timer goes to 0 (still positive). Stay.
    assert_eq!(step(&mut host, &mut ctx), StepOutcome::Stay);
    // Second step: timer crosses 0 → next state.
    let out = step(&mut host, &mut ctx);
    assert!(matches!(
        out,
        StepOutcome::Transition {
            to,
            ..
        } if to == ActionState::SummonInvoke.as_byte()
    ));
    // `jal 0x8003EC70` at `0x801E463C`: the summon route pages its module.
    assert!(host.take().contains(&Event::ModulePager));
}

/// Full magic-spell flow walking from `MagicCastBegin` all the way to
/// `EndOfAction`, asserting each band transition. Mirrors the attack-flow
/// round-trip but exercises the magic dispatch table - `magic_cast_begin`
/// → `magic_pre_cast_wait` (with a cleared sub-route so we don't divert
/// to summon) → `magic_anim_chain` → `magic_sustain` → `magic_hit_loop`
/// → `magic_recovery` → `magic_exit` → `done_cleanup` → `done_fade_down`
/// → `end_of_action`.
#[test]
fn full_magic_flow_round_trips() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();

    // Set spell ID + MP cost so MagicCastBegin doesn't crash on division.
    host.actors[1].params[0] = 0x10;
    // One `(clip, shot)` pair, as every retail stream carries them.
    host.actors[1].params[1] = 0x21; // first chain anim
    host.actors[1].params[2] = 0x07; // its shot
    host.actors[1].params[3] = 0xFF; // chain terminator
    host.actors[1].mp = 100;
    host.spell_costs.insert(0x10, 20);
    host.actors[1].sub_route = 0; // not summon
    host.actors[1].current_anim = 0;
    host.actors[1].hit_count_bound = 0;

    // MagicCastBegin → MagicPreCastWait (no capture spell).
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::MagicPreCastWait.as_byte());
    assert_eq!(host.actors[1].mp, 80); // 100 - 20

    // MagicPreCastWait gates on frame_timer; it was set to 0x14 by the
    // previous step. Tick until the timer fires the transition.
    let mut iters = 0;
    while ctx.action_state == ActionState::MagicPreCastWait.as_byte() {
        step(&mut host, &mut ctx);
        iters += 1;
        assert!(iters < 1000, "stuck in MagicPreCastWait");
    }
    assert_eq!(ctx.action_state, ActionState::MagicAnimChain.as_byte());
    // The wait's exit bumped the cursor past the spell id and staged the
    // first anim byte (`0x801E4644..0x801E4664`): `params[1] = 0x21` is on
    // the stage, and for a non-Seru id the second bump parked the cursor on
    // the terminator. The spell id itself is never staged as a clip.
    assert_eq!(host.actors[1].queued_anim, 0x21, "0x29 stages params[1]");
    assert_eq!(host.actors[1].strike_index, 2);

    // MagicAnimChain looks one past the cursor (`params[3]`): the
    // terminator, so the chain transitions on its first step.
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::MagicSustain.as_byte());

    // MagicSustain holds while spell_iter != 0; we need to clear it.
    host.actors[1].spell_iter = 0;
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::MagicHitLoop.as_byte());

    // MagicHitLoop exits when current_anim == 0 (default).
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::MagicRecovery.as_byte());

    // MagicRecovery stays unless gate is 0 (default 0).
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::MagicExit.as_byte());

    // MagicExit similarly stays unless gate is 0 (default 0).
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::DoneCleanup.as_byte());

    // DoneCleanup → DoneFadeDown.
    step(&mut host, &mut ctx);
    assert_eq!(ctx.action_state, ActionState::DoneFadeDown.as_byte());

    // Drain DoneFadeDown's frame timer. Should land on EndOfAction.
    let mut tick_count = 0;
    while ctx.action_state == ActionState::DoneFadeDown.as_byte() {
        step(&mut host, &mut ctx);
        tick_count += 1;
        assert!(tick_count < 1000, "stuck in DoneFadeDown");
    }
    assert_eq!(ctx.action_state, ActionState::EndOfAction.as_byte());
}

/// `MagicCastBegin` with both `bits & 0x10` and `bits & 0x20` set - verifies
/// the cost path picks the **Half** (`0x20`) branch over Quarter (`0x10`).
/// Dump-confirmed against the retail state-`0x28` block (`FUN_801E295C`
/// `0x801E3D0C`): `andi 0x20; bne <half>` short-circuits the `0x10` test.
#[test]
fn magic_cast_begin_half_takes_priority_over_quarter() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    ctx.action_state = ActionState::MagicCastBegin.as_byte();
    host.actors[1].mp = 100;
    host.actors[1].params[0] = 0x10;
    host.spell_costs.insert(0x10, 40);
    // Both bits set - retail applies Half (0x20) and skips the 0x10 test.
    host.ability_bits.insert(1, 0x10 | 0x20);
    step(&mut host, &mut ctx);
    // Half: 40 - (40>>1) = 20; 100 - 20 = 80.
    assert_eq!(host.actors[1].mp, 80);
    assert_eq!(host.actors[1].last_mp_cost, 20);
}

/// `FUN_801DC0A0`'s arms that read `ctx[+0x6D0]` run the target-size framing
/// first, on the byte `0x28` has by then rewritten: a group code seeds at the
/// floor, and the lone survivor's slot gives the caster's own bulk from the
/// first such pass on. The arms that never read the depth leave it alone.
#[test]
fn the_cast_driver_reframes_the_depth_on_the_rewritten_target() {
    let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
    host.party_count = 1;
    host.size_classes.insert(1, 0x2E);
    host.actors[1].active_target = 0;
    ctx.active_actor = 1;
    ctx.camera_frame_height = 0xC00;
    host.actors[1].params[0] = 0x25;
    host.actors[1].params[1] = 9;
    host.actors[1].params[2] = 8;
    host.actors[1].params[3] = 0xFF;
    host.actors[1].strike_index = 2;
    ctx.action_state = ActionState::MagicSustain.as_byte();
    step(&mut host, &mut ctx);
    assert_eq!(ctx.camera_frame_height, 0xC00, "arm 8 reads no depth");

    host.actors[1].params[2] = 0xA;
    ctx.action_state = ActionState::MagicSustain.as_byte();
    step(&mut host, &mut ctx);
    assert_eq!(ctx.camera_frame_height, 0x1400);

    // On a group code the same run floors it: the outer gate at `0x801F037C`.
    host.actors[1].active_target = 8;
    ctx.action_state = ActionState::MagicSustain.as_byte();
    step(&mut host, &mut ctx);
    assert_eq!(ctx.camera_frame_height, 0xC00);
}

/// Case `1` of the cast-effect driver stores `ctx[+0x24C] = 0xFD`
/// (`0x801DC2F4..0x801DC31C`) for a bound below `0xFE`, and that word against a
/// non-zero bound ends the hit loop (`0x801E4898..0x801E48B0`) with the clip
/// still playing. State `0x28` clears the word (`0x801E43CC`).
#[test]
fn case_one_settles_a_bounded_hit_loop() {
    for (case, bound, word, state) in [
        (1u8, 8u8, 0xFDu8, ActionState::MagicRecovery),
        // A park holds: the same case leaves the word and the loop alone.
        (1, 0xFF, 0, ActionState::MagicHitLoop),
        // Another case holds a bounded loop too.
        (2, 8, 0, ActionState::MagicHitLoop),
    ] {
        let (mut ctx, mut host) = fresh(ActionCategory::Magic, 1);
        ctx.action_state = ActionState::MagicHitLoop.as_byte();
        host.actors[1].strike_index = 2;
        host.actors[1].params[2] = case;
        host.actors[1].current_anim = 0x21;
        host.actors[1].hit_count_bound = bound;
        step(&mut host, &mut ctx);
        assert_eq!(ctx.hit_counter, word, "case {case} bound {bound}");
        assert_eq!(
            ctx.action_state,
            state.as_byte(),
            "case {case} bound {bound}"
        );
    }
}
