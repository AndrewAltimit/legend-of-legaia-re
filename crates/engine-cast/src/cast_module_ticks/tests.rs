use super::*;

fn actor(hp: u16) -> CastActorState {
    CastActorState {
        hp,
        anim_rate: ANIM_RATE_NORMAL,
        knockdown_anim: 0x11,
        ..Default::default()
    }
}

// --- the two clamp shapes -------------------------------------------

#[test]
fn shape_a_clamps_to_hp_and_floors_at_zero() {
    let mut v = actor(100);
    assert_eq!(apply_hit_floor_zero(&mut v, 40), 40);
    assert_eq!(v.hp, 60);
    assert_eq!(v.hp_bar_delta, 40);
    // Over-damage is clamped to the remaining HP, so HP lands exactly 0.
    assert_eq!(apply_hit_floor_zero(&mut v, 1000), 60);
    assert_eq!(v.hp, 0);
    assert_eq!(v.hp_bar_delta, 100);
}

#[test]
fn shape_a_treats_a_negative_roll_as_a_kill() {
    // `sltu` is unsigned, so a negative wrapper return compares above any
    // HP and the clamp rewrites it to the whole bar. This is retail.
    let mut v = actor(250);
    assert_eq!(apply_hit_floor_zero(&mut v, -5), 250);
    assert_eq!(v.hp, 0);
}

#[test]
fn shape_b_never_kills() {
    let mut v = actor(100);
    assert_eq!(apply_hit_floor_one(&mut v, 1000), 99);
    assert_eq!(v.hp, 1, "the HP-1 cap leaves the victim alive");
    // ... and at 1 HP the cap is 0, so a further hit does nothing.
    assert_eq!(apply_hit_floor_one(&mut v, 1000), 0);
    assert_eq!(v.hp, 1);
}

#[test]
fn shape_b_heals_on_a_negative_roll() {
    // `slt` is signed, so a negative roll passes the cap unclamped and
    // the subtract raises HP - the opposite of shape A.
    let mut v = actor(100);
    assert_eq!(apply_hit_floor_one(&mut v, -20), -20);
    assert_eq!(v.hp, 120);
}

// --- the phase discipline -------------------------------------------

#[test]
fn a_tick_advances_the_phase_exactly_once_and_the_terminal_arm_ends_the_module() {
    let mut ctx = CastModuleCtx::default();
    let mut caster = actor(100);
    let mut victim = actor(500);
    // In reach, arm 0 advances twice (`0x801F6AFC` and `0x801F6BA4`), so
    // the chain runs 0 -> 2 -> 3 -> 4.
    for expect in [2, 3, ASTRAL_SLASH_TERMINAL_ARM] {
        assert_eq!(
            astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2),
            CastTickStep::Busy
        );
        assert_eq!(ctx.phase, expect);
    }
    // Arm 4 advances nothing and clears the busy register (retail's
    // countdown expiry, `clear s6` at `0x801F70DC`): the module is done and
    // the phase stays where it is.
    assert_eq!(
        astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2),
        CastTickStep::Done
    );
    assert_eq!(ctx.phase, ASTRAL_SLASH_TERMINAL_ARM);
}

#[test]
fn a_phase_past_the_bound_falls_through_and_writes_nothing() {
    let mut ctx = CastModuleCtx {
        phase: 5,
        ..Default::default()
    };
    let mut caster = actor(100);
    let mut victim = actor(500);
    let before = (caster, victim, ctx);
    assert_eq!(
        astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2),
        CastTickStep::Done
    );
    assert_eq!((caster, victim, ctx), before);
}

#[test]
fn astral_slash_drops_and_restores_the_animation_rate() {
    let mut ctx = CastModuleCtx {
        phase: 2,
        ..Default::default()
    };
    let mut caster = actor(100);
    let mut victim = actor(500);
    astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2);
    assert_eq!(caster.staged_anim, ASTRAL_SLASH_ARM2_CLIP);
    assert_eq!(caster.restage, 1);
    assert_eq!((caster.anim_rate, victim.anim_rate), (1, 1));
    // Arm 3 restores the caster and leaves the victim slowed.
    astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2);
    assert_eq!(caster.staged_anim, 0);
    assert_eq!(caster.restage, 1, "arm 3's `+0x1DA` store is unpaired");
    assert_eq!((caster.anim_rate, victim.anim_rate), (ANIM_RATE_NORMAL, 2));
    // Any other member stays on arm 2's rate.
    ctx.phase = 3;
    victim.anim_rate = 1;
    astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 1);
    assert_eq!(victim.anim_rate, 1);
}

/// PROT 0960's closing arm stores the terminal `0xFF` over a standing
/// victim (`0x801F8584`) and steps to `0x11` over a downed one
/// (`0x801F85B4..0x801F85C0`); either way the next call reports done.
#[test]
fn plasma_strikes_closing_arm_stores_the_terminal_phase() {
    for (hp, left_on) in [(500u16, PLASMA_STRIKE_TERMINAL_PHASE), (0, 0x11)] {
        let mut ctx = CastModuleCtx {
            phase: PLASMA_STRIKE_CLOSE_ARM,
            ..Default::default()
        };
        let mut caster = actor(100);
        let mut victim = actor(hp);
        assert_eq!(
            plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
            CastTickStep::Busy
        );
        assert_eq!(ctx.phase, left_on);
        assert_eq!(
            plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
            CastTickStep::Done
        );
    }
}

#[test]
fn the_confirm_gate_holds_the_phase_until_the_clip_plays() {
    let mut ctx = CastModuleCtx {
        phase: PLASMA_STRIKE_CONFIRM_PHASE,
        ..Default::default()
    };
    let mut caster = actor(100);
    let mut victim = actor(500);
    for _ in 0..4 {
        assert_eq!(
            plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
            CastTickStep::Busy
        );
        assert_eq!(ctx.phase, PLASMA_STRIKE_CONFIRM_PHASE);
        assert_eq!(caster.staged_anim, PLASMA_STRIKE_CONFIRM_CLIP);
        // The store alone (`0x801F7ADC`): no `+0x1DC` bump, which would cut
        // the playing clip on every pass.
        assert_eq!(caster.restage, 0);
    }
    // Once the commit mirrors the id into `+0x1D9` the gate passes.
    caster.playing_anim = PLASMA_STRIKE_CONFIRM_CLIP;
    assert_eq!(
        plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
        CastTickStep::Busy
    );
    assert_eq!(ctx.phase, PLASMA_STRIKE_CONFIRM_PHASE + 1);
}

#[test]
fn a_bypass_hit_lands_through_the_tick_and_clamps_at_zero() {
    let mut ctx = CastModuleCtx::default();
    let mut victim = actor(200);
    blazing_slash_tick(&mut ctx, &mut victim, Some((0, 90)));
    assert_eq!(victim.hp, 110);
    assert_eq!(victim.staged_anim, 0x11, "the victim's own +0x1F1 reaction");
    // A site index past the six baked powers stages nothing.
    blazing_slash_tick(&mut ctx, &mut victim, Some((9, 90)));
    assert_eq!(victim.hp, 110);
}

// --- the seven stagers ----------------------------------------------

#[test]
fn the_water_crystals_ramp_pairs_speed_with_rate() {
    // The literal arms as disassembled, not the implementation's own
    // formula restated: `(slot, +0x0C, +0x21D)` for table slots 0..7 at
    // `0x801F761C` / `7630` / `7644` / `7658` / `766C` / `7680` / `7694` /
    // `76A8`.
    const ARMS: [(u8, i32, u8); 8] = [
        (0, 0x200, 7),
        (1, 0x400, 6),
        (2, 0x600, 5),
        (3, 0x800, 4),
        (4, 0xA00, 3),
        (5, 0xC00, 2),
        (6, 0xE00, 1),
        (7, 0x1000, 0),
    ];
    for (arm, speed, rate) in ARMS {
        let mut v = actor(100);
        water_crystals_stager(&mut v, arm);
        assert_eq!(v.root_speed, speed, "arm {arm} +0x0C");
        assert_eq!(v.anim_rate, rate, "arm {arm} +0x21D");
    }
    // Arm 8 is past `sltiu a1, 8` and writes nothing.
    let mut v = actor(100);
    let before = v;
    water_crystals_stager(&mut v, 8);
    assert_eq!(v, before);
}

#[test]
fn the_puera_stager_is_arm_zero_only() {
    let mut ctx = CastModuleCtx::default();
    puera_stager(&mut ctx, 1);
    assert_eq!(ctx.ctx_278, 0, "`bnez a1` skips the whole body");
    puera_stager(&mut ctx, 0);
    assert_eq!(ctx.ctx_278, 3);
}

#[test]
fn puera_arm_23_puts_the_stage_back_as_it_passes() {
    let mut ctx = CastModuleCtx::default();
    puera_stager(&mut ctx, 0);
    ctx.ctx_27a = 0x80;
    ctx.phase = PUERA_STAGE_BACK_ARM - 1;
    let mut v = actor(100);
    puera_tick(&mut ctx, &mut v, None);
    assert_eq!(ctx.ctx_278, 3, "arm 22 leaves the stager's stage byte");
    assert_eq!(ctx.phase, PUERA_STAGE_BACK_ARM);
    puera_tick(&mut ctx, &mut v, None);
    assert_eq!((ctx.ctx_278, ctx.ctx_27a), (0, 0));
    assert_eq!(ctx.phase, PUERA_TERMINAL_ARM);
}

#[test]
fn the_gilium_stager_writes_ctx_278_on_arm_zero() {
    let mut ctx = CastModuleCtx::default();
    gilium_stager(&mut ctx, 2);
    assert_eq!(ctx.ctx_278, 0);
    gilium_stager(&mut ctx, 0);
    assert_eq!(ctx.ctx_278, 3);
}

/// `FUN_801F8B90`: arm 0 seats the bowl on its caller at unit scale, arm 2
/// `0x801FA414` at the caller's own `+0x72`, and arm 1 seats nothing.
#[test]
fn the_gilium_stager_seats_the_bowl_and_the_scaled_record() {
    let caller = StagerCaller {
        pos: [0, 0, 0x400],
        rot: [0, 0x100, 0],
        scale: 0x600,
        ..Default::default()
    };
    let arm0 = gilium_stager_spawns(0, caller);
    assert_eq!(arm0.len(), 1);
    assert_eq!(
        (arm0[0].record, arm0[0].pos, arm0[0].rot, arm0[0].scale),
        (GILIUM_BOWL_RECORD, caller.pos, caller.rot, 0x1000)
    );
    assert!(gilium_stager_spawns(1, caller).is_empty());
    let arm2 = gilium_stager_spawns(2, caller);
    assert_eq!((arm2[0].record, arm2[0].scale), (0x801F_A414, 0x600));
}

#[test]
fn the_gizam_stager_splits_the_pose_and_the_advance() {
    let mut ctx = CastModuleCtx::default();
    let mut seat = CastActorState {
        render_flag: 0xFF,
        ..actor(1)
    };
    gizam_stager(&mut ctx, &mut seat, 1);
    assert_eq!((seat.render_flag, seat.root_speed), (0, 0x1000));
    assert_eq!(ctx.phase, 0, "arm 1 poses only");
    gizam_stager(&mut ctx, &mut seat, 2);
    assert_eq!(ctx.phase, 1, "arm 2 is the advance");
}

#[test]
fn the_viguro_stager_retargets_the_summon_seat() {
    let mut ctx = CastModuleCtx::default();
    let mut seat = CastActorState {
        target_code: 2,
        render_flag: 0xFF,
        ..actor(1)
    };
    assert_eq!(viguro_stager(&mut ctx, &mut seat, 0), Some(2));
    assert_eq!(seat.target_code, TARGET_CODE_ENEMY_ROW);
    assert_eq!(seat.render_flag, 0);
    assert_eq!(seat.root_speed, 0x1000);
    assert_eq!(ctx.phase, 1);
    assert_eq!(seat.render_21f, VIGURO_SEAT_BURN_SELECTOR);
    assert_eq!(seat.present_04, 0);
    // Any other arm leaves the seat alone.
    assert_eq!(viguro_stager(&mut ctx, &mut seat, 3), None);
    // Arm 1 stops the sparks.
    assert_eq!(viguro_stager(&mut ctx, &mut seat, 1), None);
    assert_eq!(seat.render_21f, 0);
}

#[test]
fn the_esm_sweep_covers_the_whole_table_and_leaves_everyone_alive() {
    let ctx = CastModuleCtx {
        party_count: 5,
        caster_seat: 3,
        ..Default::default()
    };
    let mut seats = vec![actor(100), actor(100), actor(0), actor(100), actor(100)];
    // Seat 3 is non-targetable, seat 2 is dead: both are skipped.
    seats[3].flags = FLAG_NON_TARGETABLE;
    let hits = evil_seru_magic_stager(&ctx, &mut seats, 4, |_| 9999);
    assert_eq!(
        hits.iter().map(|h| h.seat).collect::<Vec<_>>(),
        vec![0, 1, 4]
    );
    for seat in [0usize, 1, 4] {
        assert_eq!(seats[seat].hp, 1, "the HP-1 cap");
        assert_eq!(seats[seat].staged_anim, 0x11, "its own +0x1F1 reaction");
        assert_eq!(seats[seat].restage, 1);
        assert_eq!(seats[seat].anim_rate, 2);
    }
    assert_eq!(seats[2].hp, 0, "a dead seat is untouched");
    assert_eq!(seats[3].hp, 100, "a non-targetable seat is untouched");
    // Arm 9 is past `sltiu a1, 9`.
    let mut fresh = vec![actor(100); 5];
    assert!(evil_seru_magic_stager(&ctx, &mut fresh, 9, |_| 50).is_empty());
    assert_eq!(fresh[0].hp, 100);
}

#[test]
fn the_juggernaut_sweep_starts_at_seat_three() {
    let ctx = CastModuleCtx {
        monster_count: 2,
        ..Default::default()
    };
    let mut seats = vec![actor(100); 6];
    let hits = juggernaut_stager(&ctx, &mut seats, 0, |_| 50);
    assert_eq!(hits.iter().map(|h| h.seat).collect::<Vec<_>>(), vec![3, 4]);
    for seat in seats.iter().take(3) {
        assert_eq!(seat.hp, 100, "the party row is not swept");
    }
    assert_eq!(seats[3].hp, 50);
    assert_eq!(seats[4].hp, 50);
    assert_eq!(seats[5].hp, 100, "bounded by ctx[+1]");
    // Unlike ESM, Juggernaut stages no reaction clip.
    assert_eq!(seats[3].staged_anim, 0);
    assert_eq!(seats[3].anim_rate, ANIM_RATE_NORMAL);
}

// --- the tables ------------------------------------------------------

#[test]
fn every_damage_shape_names_a_band_entry_and_at_least_one_power() {
    for s in CAST_DAMAGE_SHAPES {
        assert!((903..=966).contains(&s.prot_entry), "{s:?}");
        assert!(!s.powers.is_empty(), "{s:?}");
        assert!(s.routine >= CAST_MODULE_LINK_BASE, "{s:?}");
    }
    assert_eq!(baked_power_for(960), Some(0x1C0), "Plasma Strike's burst");
    assert_eq!(capture_site_power(960, 0xA6), Some(0x2C6), "Neo Star Slash");
    assert_eq!(
        capture_site_power(960, 0x7B),
        None,
        "Plasma Strike's is the shape's"
    );
    // PROT 0947 bakes one power per action: V-Windhash's `0x7B` rides the
    // branch's delay slot, Neo Windhash loads `0xEA` after its Curse roll.
    assert_eq!(capture_site_power(947, 0x57), Some(0x7B), "V-Windhash");
    assert_eq!(capture_site_power(947, 0xA7), Some(0xEA), "Neo Windhash");
    // Megaton Press: three bypass-wrapper sites, `0x80 / 0x80 / 0x30`,
    // the first being the seed a single-hit fold uses.
    assert_eq!(baked_power_for(959), Some(0x80));
    assert_eq!(damage_shape_for(959).unwrap().powers, &MEGATON_PRESS_POWERS);
    assert!(!damage_shape_for(959).unwrap().never_kills);
    assert_eq!(baked_power_for(958), Some(0x30));
    assert_eq!(damage_shape_for(958).unwrap().powers, &BLAZING_SLASH_POWERS);
    assert_eq!(baked_power_for(903), None, "not a PORT row");
    // Only the two AoE stagers use the never-kill clamp.
    let never: Vec<u32> = CAST_DAMAGE_SHAPES
        .iter()
        .filter(|s| s.never_kills)
        .map(|s| s.prot_entry)
        .collect();
    assert_eq!(never, vec![927, 966]);
}

#[test]
fn every_tick_shape_names_a_band_entry() {
    for s in CAST_TICK_SHAPES {
        assert!((903..=966).contains(&s.prot_entry), "{s:?}");
        assert!(s.phase_arms > 0, "{s:?}");
    }
    assert_eq!(tick_shape_for(0x801F_6DD8).unwrap().phase_arms, 0x100);
    assert!(tick_shape_for(0x801F_6DD8).unwrap().table_head);
    assert!(!tick_shape_for(0x801F_74E4).unwrap().table_head);
    assert!(tick_shape_for(0x801F_9999).is_none());
}

/// A self-targeted cast hands the tick two views of one actor. Folding each
/// view's writes keeps both: the caster's phase-5 stage of PROT 0960 and a
/// knockdown staged on the victim view land together, and an untouched view
/// changes nothing.
#[test]
fn fold_writes_keeps_both_views_of_an_aliased_actor() {
    let orig = actor(500);
    let mut caster = orig;
    let mut victim = orig;
    let mut ctx = CastModuleCtx {
        phase: PLASMA_STRIKE_CONFIRM_PHASE,
        ..Default::default()
    };
    assert_eq!(
        plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
        CastTickStep::Busy
    );
    victim.hp = 420;
    let mut live = orig;
    live.fold_writes(&orig, &caster);
    live.fold_writes(&orig, &victim);
    assert_eq!(
        live.staged_anim, PLASMA_STRIKE_CONFIRM_CLIP,
        "caster's stage kept"
    );
    assert_eq!(live.hp, 420, "victim's write kept");

    // A stale whole-view copy would have undone the stage; a fold of an
    // unchanged view is a no-op.
    let before = live;
    live.fold_writes(&orig, &orig);
    assert_eq!(live, before);
}

/// PROT 0960 runs arms `0..=0x10` (the terminal `0xFF` is the only done
/// return), and arm `0x0C` lands the flurry's combo total on live HP - the
/// write that brings `+0x14C` down to the bar the flurry's hit events
/// already drained.
#[test]
fn plasma_strike_lands_the_flurry_total_and_runs_to_arm_0x10() {
    let mut caster = actor(9500);
    let mut victim = actor(972);
    victim.combo_total = 61;
    let mut ctx = CastModuleCtx {
        phase: 9,
        ..Default::default()
    };
    // Arms 9..=0x0B have no modelled writes and advance.
    for _ in 0..3 {
        assert_eq!(
            plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
            CastTickStep::Busy
        );
    }
    assert_eq!(ctx.phase, PLASMA_STRIKE_LAND_ARM);
    // Held while the flurry clip still has hits to fire.
    caster.hits_pending = true;
    plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None);
    assert_eq!((ctx.phase, victim.hp), (PLASMA_STRIKE_LAND_ARM, 972));
    caster.hits_pending = false;
    plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None);
    assert_eq!(victim.hp, 911);
    assert_eq!(victim.combo_total, 0);

    // The burst arm closes the caster and knocks the victim down.
    assert_eq!(ctx.phase, PLASMA_STRIKE_BURST_ARM);
    let caster_bump = caster.restage;
    plasma_strike_tick(&mut ctx, &mut caster, &mut victim, Some(100));
    assert_eq!(victim.hp, 811);
    assert_eq!(caster.staged_anim, PLASMA_STRIKE_CLOSE_CLIP);
    // The close is the byte alone: no bump, so `0x0D` plays out first.
    assert_eq!(caster.restage, caster_bump);
    assert_eq!(victim.staged_anim, victim.knockdown_anim);

    // Arms 0x0E..=0x10 still busy; the band reports done past them.
    for _ in 0x0E..=0x10 {
        assert_eq!(
            plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
            CastTickStep::Busy
        );
    }
    assert_eq!(
        plasma_strike_tick(&mut ctx, &mut caster, &mut victim, None),
        CastTickStep::Done
    );

    // The landing clamps an over-large total to live HP.
    let mut v = actor(30);
    v.combo_total = 500;
    let mut ctx = CastModuleCtx {
        phase: PLASMA_STRIKE_LAND_ARM,
        ..Default::default()
    };
    plasma_strike_tick(&mut ctx, &mut caster, &mut v, None);
    assert_eq!(v.hp, 0);
}

/// PROT 0958 walks arms `0..=25`, jumps to the terminal slot `0xFF` and is
/// Done there; it never spins the phase through the byte's wrap.
#[test]
fn blazing_slash_ends_on_its_terminal_arm() {
    let mut ctx = CastModuleCtx::default();
    let mut victim = CastActorState::default();
    let mut steps = 0;
    while blazing_slash_tick(&mut ctx, &mut victim, None) == CastTickStep::Busy {
        steps += 1;
        assert!(steps < 300, "the phase never reached the terminal arm");
    }
    assert_eq!(steps, usize::from(BLAZING_SLASH_LAST_ARM) + 1);
    assert_eq!(ctx.phase, BLAZING_SLASH_TERMINAL_ARM);
}

/// PROT 0952 arms 0 and 1 out of reach: arm 0 advances once and stages the
/// walk literal `1` with a bump (`0x801F6B7C` / `0x801F6BBC`), whatever the
/// caster's current clip; arm 1 holds without staging until the range poll
/// reads zero, then advances to arm 2. `ctx[+0x0D]` takes `rand % 4`.
#[test]
fn astral_slash_walks_in_on_the_literal_walk_clip_and_waits_for_reach() {
    let mut ctx = CastModuleCtx::default();
    let mut caster = actor(100);
    caster.staged_anim = 6;
    let mut victim = actor(500);
    astral_slash_tick(&mut ctx, &mut caster, &mut victim, false, 7, 2);
    assert_eq!(ctx.phase, 1);
    assert_eq!(ctx.ctx_0d, 3);
    assert_eq!(caster.staged_anim, ASTRAL_SLASH_WALK_CLIP);
    assert_eq!(caster.restage, 1);
    for _ in 0..3 {
        assert_eq!(
            astral_slash_tick(&mut ctx, &mut caster, &mut victim, false, 0, 2),
            CastTickStep::Busy
        );
        assert_eq!(ctx.phase, 1, "arm 1 holds out of reach");
        assert_eq!(caster.restage, 1, "arm 1 stages nothing");
    }
    astral_slash_tick(&mut ctx, &mut caster, &mut victim, true, 0, 2);
    assert_eq!(ctx.phase, 2);
}

/// PROT 0924 (Ultimate Rave) kills only on arm 0's one-in-128 roll, and
/// only on arm 10's pass: off the kill path the victim keeps its HP.
#[test]
fn ultimate_rave_kills_on_its_roll_alone_and_on_arm_10() {
    assert!(ultimate_rave_kill_verdict(0x100));
    assert!(!ultimate_rave_kill_verdict(0x101));
    assert_eq!(
        (0..0x8000u32)
            .filter(|&r| ultimate_rave_kill_verdict(r))
            .count(),
        0x8000 / 128
    );
    for kill in [false, true] {
        let mut caster = actor(100);
        let mut victim = actor(500);
        let mut ctx = CastModuleCtx::default();
        while ctx.phase < ULTIMATE_RAVE_FINALE_ARM {
            ultimate_rave_tick(&mut ctx, &mut caster, &mut victim, kill);
            assert_eq!(victim.hp, 500, "no arm before 10 touches the HP");
        }
        ultimate_rave_tick(&mut ctx, &mut caster, &mut victim, kill);
        assert_eq!(victim.hp == 0, kill);
    }
    assert_eq!(ultimate_rave_cue(true), 0x189);
    assert_eq!(ultimate_rave_cue(false), 0x18A);
}

/// No action id sits in two trampolines, so an id names its body alone.
#[test]
fn capture_body_for_action_is_unique_per_id() {
    let mut seen = std::collections::HashSet::new();
    for t in CAPTURE_TRAMPOLINES.iter() {
        for (id, _) in t.arms {
            assert!(seen.insert(*id), "action {id:#04X} in two trampolines");
        }
    }
    assert_eq!(
        capture_body_for_action(0x5C),
        Some((952, BLOODY_HORNS_TICK))
    );
    assert_eq!(
        capture_body_for_action(0x60),
        Some((955, WHITE_SHIELD_TICK))
    );
    assert_eq!(capture_body_for_action(0x5B), Some((951, SCYTHE_WIND_TICK)));
}

#[test]
fn theeder_and_viguro_shrink_the_effect_sprites_and_restore_them() {
    assert_eq!(effect_sprite_scale_store(904, 0), Some(0x400));
    assert_eq!(effect_sprite_scale_store(909, 0), Some(0x600));
    assert_eq!(
        effect_sprite_scale_store(904, 0xFF),
        Some(DEFAULT_SPRITE_SCALE)
    );
    assert_eq!(
        effect_sprite_scale_store(909, 0xFF),
        Some(DEFAULT_SPRITE_SCALE)
    );
    assert_eq!(effect_sprite_scale_store(909, 5), None);
    assert_eq!(effect_sprite_scale_store(903, 0), None);
}
