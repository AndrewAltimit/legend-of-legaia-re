//! Unit tests for the battle-formula kernels.

use super::*;

/// Pin the spirit-damage formula on a few hand-checked points. The
/// `cap = 0x120 = 288` cap is the larger of the two ceilings observed
/// in the state machine.
#[test]
fn spirit_damage_matches_doc() {
    assert_eq!(spirit_damage(0, 288), 8); // floor at +8
    assert_eq!(spirit_damage(100, 288), 148); // 100*7/5 + 8 = 148
    assert_eq!(spirit_damage(200, 288), 288); // 200*7/5+8 = 288 = cap
    assert_eq!(spirit_damage(500, 288), 288); // overflow → cap
    assert_eq!(spirit_damage(50, 100), 78); // smaller cap (100), under
    assert_eq!(spirit_damage(150, 100), 100); // smaller cap, clipped
}

#[test]
fn mp_cost_modifier_resolves() {
    assert_eq!(
        MpCostModifier::from_ability_flags(0x00),
        MpCostModifier::Full
    );
    assert_eq!(
        MpCostModifier::from_ability_flags(0x10),
        MpCostModifier::Quarter
    );
    assert_eq!(
        MpCostModifier::from_ability_flags(0x20),
        MpCostModifier::Half
    );
    // Half wins when both bits set (matches the `if/else if` chain).
    assert_eq!(
        MpCostModifier::from_ability_flags(0x30),
        MpCostModifier::Half
    );
}

#[test]
fn mp_cost_arithmetic() {
    assert_eq!(mp_cost_after_ability_bits(40, MpCostModifier::Full), 40);
    // Half = cost - cost>>1; Quarter = cost - cost>>2 (shave 25%, not "/4").
    assert_eq!(mp_cost_after_ability_bits(40, MpCostModifier::Half), 20);
    assert_eq!(mp_cost_after_ability_bits(40, MpCostModifier::Quarter), 30);
    // Odd cost: Half rounds UP (7 - 7>>1 = 7 - 3 = 4); Quarter 7 - 1 = 6.
    assert_eq!(mp_cost_after_ability_bits(7, MpCostModifier::Half), 4);
    assert_eq!(mp_cost_after_ability_bits(7, MpCostModifier::Quarter), 6);
}

#[test]
fn accuracy_roll_zero_stats_auto_hits() {
    let mut s = 0;
    assert!(accuracy_roll(0, 0, &mut s));
}

#[test]
fn accuracy_roll_high_caster_hits_more() {
    // 100 vs 1: the roll is `rand % 101`; we need `target < roll`,
    // i.e. `1 < roll`, which is true except when `roll = 0` or `1`.
    // Two failures in 101 outcomes - over many seeds we should land
    // close to >=98% hit rate.
    let mut hits = 0;
    let mut s = 1;
    for _ in 0..1000 {
        if accuracy_roll(100, 1, &mut s) {
            hits += 1;
        }
    }
    assert!(hits > 950, "expected >95% hit rate, got {}", hits / 10);
}

#[test]
fn buff_ramp_increments_by_20pct_then_clamps() {
    assert_eq!(buff_ramp(0), 0);
    assert_eq!(buff_ramp(100), 120);
    assert_eq!(buff_ramp(50_000), 60_000);
    // Just under the clamp threshold.
    assert_eq!(buff_ramp(54_613), 65_535);
    // Over → clamp at 0xFFFF.
    assert_eq!(buff_ramp(60_000), 0xFFFF);
    assert_eq!(buff_ramp(0xFFFF), 0xFFFF);
}

#[test]
fn art_strike_damage_basic_arithmetic() {
    // attack=64, def=10, mult=16, div=16 → 64 - 10 = 54.
    assert_eq!(art_strike_damage(64, 10, 16, 16, 1), 54);
    // attack=64, def=10, mult=12 → (64 * 12) / 16 = 48; 48 - 10 = 38.
    assert_eq!(art_strike_damage(64, 10, 12, 16, 1), 38);
    // attack=64, def=10, mult=28 → (64 * 28)/16 = 112; 112-10 = 102.
    assert_eq!(art_strike_damage(64, 10, 28, 16, 1), 102);
}

#[test]
fn art_strike_damage_floor_when_def_exceeds_attack() {
    // High defense should clamp to floor, not underflow.
    assert_eq!(art_strike_damage(10, 100, 16, 16, 1), 1);
    // Custom floor.
    assert_eq!(art_strike_damage(10, 100, 16, 16, 5), 5);
}

#[test]
fn art_strike_damage_zero_divisor_returns_floor() {
    assert_eq!(art_strike_damage(64, 10, 16, 0, 1), 1);
}

#[test]
fn art_strike_damage_saturates_at_u16_max() {
    // attack=0xFFFF, mult=28, div=1 -> raw overflows u16 -> clamps.
    assert_eq!(art_strike_damage(0xFFFF, 0, 28, 1, 1), 0xFFFF);
}

#[test]
fn art_strike_damage_default_uses_div_16_floor_1() {
    assert_eq!(
        art_strike_damage_default(64, 10, 16),
        art_strike_damage(64, 10, 16, 16, 1)
    );
}

#[test]
fn damage_cap_clamps_to_party_slots() {
    let caps = [200, 250, 300, 999, 999, 999];
    assert_eq!(damage_cap_for_party_slot(&caps, 0), 200);
    assert_eq!(damage_cap_for_party_slot(&caps, 2), 300);
    // Out-of-range falls back to the last entry.
    assert_eq!(damage_cap_for_party_slot(&caps, 10), 999);
}

#[test]
fn summon_attacker_roll_matches_disasm() {
    // rand % (agl+1) + hp + caster_agl*2.
    // 5 % 21 = 5; + 200 + 16*2(=32) = 237.
    assert_eq!(summon_attacker_roll(200, 20, 16, 5), 237);
    // 25 % 21 = 4; + 200 + 32 = 236.
    assert_eq!(summon_attacker_roll(200, 20, 16, 25), 236);
    // agl = 0 -> modulus 1, rand contributes nothing (no div-by-zero).
    assert_eq!(summon_attacker_roll(50, 0, 0, 12345), 50);
}

#[test]
fn summon_defender_roll_matches_disasm() {
    let d = SummonRollActor {
        hp: 1000,
        agl: 18,
        stat_a: 64,
        stat_b: 48,
        ..Default::default()
    };
    // modulus = (18>>1)+1 = 10; 7 % 10 = 7.
    // (1000>>8)=3 + (64>>4)=4 + (48>>4)=3 + 18*2=36 = 53.
    assert_eq!(summon_defender_roll(&d, 7), 53);
}

#[test]
fn element_affinity_scales_by_percent() {
    assert_eq!(apply_element_affinity(100, 100), 100); // neutral
    assert_eq!(apply_element_affinity(100, 200), 200); // weakness (double)
    assert_eq!(apply_element_affinity(100, 50), 50); // resist
    assert_eq!(apply_element_affinity(100, 0), 0); // immune
}

#[test]
fn status_weaken_applies_bits_in_order() {
    assert_eq!(apply_status_weaken(100, 0), 100); // no bits
    assert_eq!(apply_status_weaken(100, 0x1), 90); // 9/10
    assert_eq!(apply_status_weaken(100, 0x2), 70); // 7/10
    // Both: 9/10 first (90), then 7/10 (63).
    assert_eq!(apply_status_weaken(100, 0x3), 63);
}

#[test]
fn magic_power_scales_roll() {
    assert_eq!(apply_magic_power(80, 1), 80); // power 1 = no change
    // `srl` over the signed product (`0x801DDB1C`): level 0 wraps.
    assert_eq!(apply_magic_power(80, 0), 80 + ((-80i32 as u32) >> 3));
    // power 9: 80 + (80*8 >> 3) = 80 + 80 = 160.
    assert_eq!(apply_magic_power(80, 9), 160);
}

#[test]
fn heal_summon_amount_matches_disasm() {
    // (power<<5) + 0xE0.
    assert_eq!(heal_summon_amount(0), 0xE0); // 224 floor
    assert_eq!(heal_summon_amount(10), 544); // 320 + 224
    assert_eq!(heal_summon_amount(255), 8384); // 8160 + 224
}

#[test]
fn summon_predamage_takes_bonus_when_attacker_is_weak() {
    let i = SummonPredamage {
        summon: SummonRollActor {
            hp: 200,
            agl: 20,
            ..Default::default()
        },
        caster_agl: 16,
        target: SummonRollActor {
            hp: 1000,
            agl: 18,
            stat_a: 64,
            stat_b: 48,
            ..Default::default()
        },
        element_affinity_pct: 100,
        magic_power_byte: 1,
        rng: [5, 7, 5],
    };
    // attacker initial 237, neutral affinity/status/power -> 237.
    // defender 53. 53 + 200 = 253 > 237 -> bonus re-roll:
    // 53 + (5 % 11 = 5) + 200 = 258.
    assert_eq!(summon_predamage(&i), (258, 53));
}

#[test]
fn summon_predamage_skips_bonus_on_elemental_weakness() {
    let i = SummonPredamage {
        summon: SummonRollActor {
            hp: 200,
            agl: 20,
            ..Default::default()
        },
        caster_agl: 16,
        target: SummonRollActor {
            hp: 1000,
            agl: 18,
            stat_a: 64,
            stat_b: 48,
            ..Default::default()
        },
        element_affinity_pct: 200, // double damage -> attacker dominates
        magic_power_byte: 1,
        rng: [5, 7, 5],
    };
    // attacker 237 * 200/100 = 474. defender 53. 53 + 200 = 253 <= 474 -> no bonus.
    assert_eq!(summon_predamage(&i), (474, 53));
}

#[test]
fn summon_predamage_doubles_defender_on_guard() {
    let i = SummonPredamage {
        summon: SummonRollActor {
            hp: 200,
            agl: 20,
            ..Default::default()
        },
        caster_agl: 16,
        target: SummonRollActor {
            hp: 1000,
            agl: 18,
            stat_a: 64,
            stat_b: 48,
            guard: 4, // doubles defender roll
            ..Default::default()
        },
        element_affinity_pct: 100,
        magic_power_byte: 1,
        rng: [5, 7, 5],
    };
    // defender 53 * 2 = 106. 106 + 200 = 306 > 237 -> bonus:
    // 106 + (5 % 11 = 5) + 200 = 311.
    assert_eq!(summon_predamage(&i), (311, 106));
}

#[test]
fn summon_predamage_lazy_draws_bonus_only_when_arm_fires() {
    use std::cell::Cell;

    // (a) reproduce the eager result exactly and (b) invoke the bonus
    // closure exactly when the bonus arm fires - zero times on the
    // no-bonus path (shared RNG cursor advances by two, not three) and
    // once on the bonus path, mirroring FUN_801dd0ac's in-arm rand().
    let strong_summon = SummonRollActor {
        hp: 500,
        agl: 40,
        ..Default::default()
    };
    let weak_target = SummonRollActor {
        hp: 100,
        agl: 4,
        ..Default::default()
    };
    // attacker = 0%41 + 500 + 32 = 532; defender = 0%3 + 0 + 8 = 8.
    // 8 + 500 = 508 <= 532 -> no bonus.
    let calls = Cell::new(0u32);
    let out = summon_predamage_lazy(&strong_summon, 16, &weak_target, 100, 1, [0, 0], || {
        calls.set(calls.get() + 1);
        0
    });
    assert_eq!(calls.get(), 0, "no-bonus path must not draw");
    assert_eq!(
        out,
        summon_predamage(&SummonPredamage {
            summon: strong_summon,
            caster_agl: 16,
            target: weak_target,
            element_affinity_pct: 100,
            magic_power_byte: 1,
            rng: [0, 0, 0],
        }),
        "matches the eager result"
    );

    // Bonus path: the guard-doubled defender overwhelms the attacker
    // (the summon_predamage_doubles_defender_on_guard setup).
    let summon = SummonRollActor {
        hp: 200,
        agl: 20,
        ..Default::default()
    };
    let target = SummonRollActor {
        hp: 1000,
        agl: 18,
        stat_a: 64,
        stat_b: 48,
        guard: 4,
        ..Default::default()
    };
    let calls = Cell::new(0u32);
    let out = summon_predamage_lazy(&summon, 16, &target, 100, 1, [5, 7], || {
        calls.set(calls.get() + 1);
        5
    });
    assert_eq!(calls.get(), 1, "bonus path draws exactly once");
    assert_eq!(out, (311, 106), "matches the eager bonus result");
}

#[test]
fn damage_finish_lazy_draws_floor_rand_only_when_zeroed() {
    use std::cell::Cell;

    // Non-zero damage: the floor closure must never run (retail draws no
    // RNG in FUN_801ddb30 unless mitigation zeroed the hit).
    let calls = Cell::new(0u32);
    let i = DamageFinish {
        predamage: 100,
        attacker_slot: 3,
        defender_slot: 4,
        attacker_element: 7,
        defender_resist: DefenderResist::default(),
        defender_guarding: false,
        enemy_defender_halve: false,
        bypass_party_resist: false,
        summon_power_pct: 100,
        floor_rand: 0,
    };
    let out = damage_finish_lazy(&i, || {
        calls.set(calls.get() + 1);
        4
    });
    assert_eq!(out, 100);
    assert_eq!(calls.get(), 0, "non-zero damage must not draw");

    // Zeroed damage: exactly one draw, rand%9 + 8.
    let calls = Cell::new(0u32);
    let z = DamageFinish { predamage: 0, ..i };
    let out = damage_finish_lazy(&z, || {
        calls.set(calls.get() + 1);
        13
    });
    assert_eq!(out, 13 % 9 + 8);
    assert_eq!(calls.get(), 1, "zeroed damage draws exactly once");
}

#[test]
fn arts_attacker_roll_matches_disasm() {
    // power 20, attacker hp 200 / agl 20, rng [0, 0]:
    //   rand0 % ((20>>2)+1 = 6) = 0
    // + rand1 % ((20>>1)+1 = 11) = 0
    // + (200 >> 8 = 0) + power 20 + agl*2 (40) = 60.
    assert_eq!(arts_attacker_roll(20, 200, 20, [0, 0]), 60);
    // rng [5, 7]: 5%6 (5) + 7%11 (7) + 0 + 20 + 40 = 72.
    assert_eq!(arts_attacker_roll(20, 200, 20, [5, 7]), 72);
    // power 0 -> modulus_power (0>>2)+1 = 1, rand%1 = 0; hp 0xFFFF>>8 = 0xFF.
    assert_eq!(arts_attacker_roll(0, 0xFFFF, 0, [123, 0]), 0xFF);
}

#[test]
fn arts_bonus_roll_matches_disasm() {
    // defender 30, power 10, agl 0, rng [0, 0]:
    //   30 + (10>>1 = 5) + 0%((10>>3)+1=2) + (0>>1 = 0) + 0%((0>>3)+1=1) = 35.
    assert_eq!(arts_bonus_roll(30, 10, 0, [0, 0]), 35);
    // rng [1, 0]: 30 + 5 + 1%2 (1) + 0 + 0 = 36.
    assert_eq!(arts_bonus_roll(30, 10, 0, [1, 0]), 36);
}

#[test]
fn arts_physical_predamage_skips_bonus_when_attacker_dominates() {
    let i = ArtsPredamage {
        power: 20,
        attacker: SummonRollActor {
            hp: 200,
            agl: 20,
            ..Default::default()
        },
        target: SummonRollActor {
            hp: 100,
            agl: 16,
            stat_a: 32,
            stat_b: 48,
            ..Default::default()
        },
        element_affinity_pct: 100,
        rng: [0, 0, 0, 0, 0],
    };
    // attacker 60 (see arts_attacker_roll test), defender 0%9 + 0 + 2 + 3 + 32 = 37.
    // threshold = 37 + (20>>1=10) + (20>>1=10) = 57; attacker 60 >= 57 -> no bonus.
    assert_eq!(arts_physical_predamage(&i), (60, 37));
}

#[test]
fn arts_physical_predamage_takes_bonus_when_attacker_is_weak() {
    let i = ArtsPredamage {
        power: 10,
        attacker: SummonRollActor {
            hp: 0,
            agl: 0,
            ..Default::default()
        },
        target: SummonRollActor {
            hp: 0,
            agl: 0,
            stat_a: 0xFF,
            stat_b: 0xFF,
            ..Default::default()
        },
        element_affinity_pct: 100,
        rng: [0, 0, 0, 0, 0],
    };
    // attacker = 0%3 + 0%1 + 0 + 10 + 0 = 10. defender = 0 + 0 + 15 + 15 + 0 = 30.
    // threshold = 30 + (10>>1=5) + (0>>1=0) = 35; attacker 10 < 35 -> bonus:
    //   30 + 5 + 0%2 + 0 + 0%1 = 35.
    assert_eq!(arts_physical_predamage(&i), (35, 30));
}

#[test]
fn arts_physical_predamage_lazy_draws_bonus_only_when_arm_fires() {
    use std::cell::Cell;

    // Reuses the eager tests' two setups. The lazy variant must (a) reproduce
    // the eager result exactly and (b) invoke the bonus closure exactly when
    // the bonus arm fires - zero times on the no-bonus path (so a shared RNG
    // cursor advances by three, not five) and once on the bonus path.
    let dominant_attacker = SummonRollActor {
        hp: 200,
        agl: 20,
        ..Default::default()
    };
    let dominant_target = SummonRollActor {
        hp: 100,
        agl: 16,
        stat_a: 32,
        stat_b: 48,
        ..Default::default()
    };
    let weak_attacker = SummonRollActor::default();
    let weak_target = SummonRollActor {
        stat_a: 0xFF,
        stat_b: 0xFF,
        ..Default::default()
    };

    // No-bonus path: attacker dominates, closure never runs.
    let calls = Cell::new(0u32);
    let out = arts_physical_predamage_lazy(
        20,
        &dominant_attacker,
        &dominant_target,
        100,
        [0; 3],
        || {
            calls.set(calls.get() + 1);
            [0, 0]
        },
    );
    assert_eq!(out, (60, 37), "matches the eager no-bonus result");
    assert_eq!(calls.get(), 0, "bonus pair not drawn on the no-bonus path");

    // Bonus path: weak attacker, closure runs exactly once.
    let calls = Cell::new(0u32);
    let out = arts_physical_predamage_lazy(10, &weak_attacker, &weak_target, 100, [0; 3], || {
        calls.set(calls.get() + 1);
        [0, 0]
    });
    assert_eq!(out, (35, 30), "matches the eager bonus result");
    assert_eq!(
        calls.get(),
        1,
        "bonus pair drawn exactly once when the arm fires"
    );
}

#[test]
fn arts_physical_predamage_scales_by_affinity() {
    let i = ArtsPredamage {
        power: 20,
        attacker: SummonRollActor {
            hp: 200,
            agl: 20,
            ..Default::default()
        },
        target: SummonRollActor {
            hp: 100,
            agl: 16,
            stat_a: 32,
            stat_b: 48,
            ..Default::default()
        },
        element_affinity_pct: 200, // weakness -> double the attacker roll
        rng: [0, 0, 0, 0, 0],
    };
    // attacker 60 * 200/100 = 120. defender 37. threshold 57; 120 >= 57 -> no bonus.
    assert_eq!(arts_physical_predamage(&i), (120, 37));
}

#[test]
fn victory_gold_matches_runtime_gimard() {
    // Lone Gimard: record gold 60 -> 60>>1 = 30 accumulated -> 30 - (30>>1) = 15.
    let acc = victory_gold_per_monster(60);
    assert_eq!(acc, 30);
    assert_eq!(victory_gold_finalize(acc, false), 15);
    // +25% "extra gold" bonus: 30 + (30>>2 = 7) = 37 -> 37 - (37>>1 = 18) = 19.
    assert_eq!(victory_gold_finalize(acc, true), 19);
    // Multi-enemy accumulation rounds per monster: gold 60 + 61 -> 30 + 30 = 60.
    let two = victory_gold_per_monster(60) + victory_gold_per_monster(61);
    assert_eq!(two, 60);
    assert_eq!(victory_gold_finalize(two, false), 30);
}

#[test]
fn victory_exp_per_member_scales_and_ceils() {
    // 100 exp, 3 alive: 100 - (100>>2 = 25) = 75; ceil(75/3) = 25.
    assert_eq!(victory_exp_per_member(100, 3), 25);
    // 100 exp, 1 alive: 75 -> ceil(75/1) = 75.
    assert_eq!(victory_exp_per_member(100, 1), 75);
    // Ceiling: 10 exp, 3 alive: 10 - 2 = 8; ceil(8/3) = 3 (floor would give 2).
    assert_eq!(victory_exp_per_member(10, 3), 3);
    // alive 0 -> 0 (guard).
    assert_eq!(victory_exp_per_member(100, 0), 0);
}

// -- FUN_801ddb30 finisher -------------------------------------------------

fn finish(predamage: u32) -> DamageFinish {
    DamageFinish {
        predamage,
        attacker_slot: 3, // enemy attacker
        defender_slot: 0, // party defender
        attacker_element: 0,
        defender_resist: DefenderResist::default(),
        defender_guarding: false,
        enemy_defender_halve: false,
        bypass_party_resist: false,
        summon_power_pct: 0,
        floor_rand: 0,
    }
}

#[test]
fn defender_resist_passive_index_layout() {
    // The elemental-guard passives are contiguous at ability-bit index
    // `0x1D + element` (Earth..Dark); words 0/1 of the bitfield split
    // them across the +0xF4/+0xF8 boundary exactly as FUN_801ddb30's
    // ladder reads them. All Guard (0x24) is the absorb gate.
    for element in 0..=6u8 {
        let index = 0x1D + element as u32;
        let (w0, w1) = if index < 32 {
            (1u32 << index, 0)
        } else {
            (0, 1u32 << (index - 32))
        };
        let r = DefenderResist::from_ability_words(w0, w1);
        for probe in 0..=6u8 {
            assert_eq!(
                r.resists(probe),
                probe == element,
                "guard passive 0x{index:02X} must resist element {element} only"
            );
        }
    }
    let all_guard = DefenderResist::from_ability_words(0, 1 << (0x24 - 32));
    assert_eq!(all_guard.hi & 0x10, 0x10, "All Guard = the absorb gate bit");
}

#[test]
fn damage_finish_passthrough_when_no_mitigation() {
    // No resistance, no guard, no cap: over passes through unchanged.
    assert_eq!(damage_finish(&finish(500)), 500);
}

#[test]
fn damage_finish_halves_on_matching_element_resist() {
    let mut i = finish(500);
    // Defender resists element 0 / Earth Guard (word-0 bit 0x20000000);
    // attacker is element 0.
    i.defender_resist = DefenderResist {
        lo: 0x2000_0000,
        hi: 0,
    };
    i.attacker_element = 0;
    assert_eq!(damage_finish(&i), 250);
    // A non-matching attacker element (1) is not resisted -> full damage.
    i.attacker_element = 1;
    assert_eq!(damage_finish(&i), 500);
}

#[test]
fn damage_finish_low_word_elements_and_absorb_gate() {
    let mut i = finish(800);
    // Element 3 / Wind Guard lives in the +0xF8 word bit 0x1.
    i.defender_resist = DefenderResist { lo: 0, hi: 0x1 };
    i.attacker_element = 3;
    assert_eq!(damage_finish(&i), 400);
    // All-Guard gate (hi & 0x10) set + elemental attacker -> 3/4 scale,
    // ignoring the per-element ladder: 800 * 3 >> 2 = 600.
    i.defender_resist = DefenderResist {
        lo: 0,
        hi: 0x1 | 0x10,
    };
    assert_eq!(damage_finish(&i), 600);
    // ...but a non-elemental attacker (7) bypasses the gate -> ladder runs,
    // and element 7 resists nothing -> full damage.
    i.attacker_element = 7;
    assert_eq!(damage_finish(&i), 800);
}

#[test]
fn damage_finish_guard_and_resist_stack() {
    let mut i = finish(800);
    i.defender_resist = DefenderResist {
        lo: 0x2000_0000,
        hi: 0,
    }; // element 0 resist -> /2
    i.defender_guarding = true; // -> /2 again
    // 800 -> 400 -> 200.
    assert_eq!(damage_finish(&i), 200);
}

#[test]
fn damage_finish_enemy_defender_halve() {
    let mut i = finish(500);
    i.defender_slot = 3; // enemy defender -> party-resist block skipped
    i.attacker_slot = 0; // party attacker
    i.defender_resist = DefenderResist {
        lo: 0xFFFF_FFFF,
        hi: 0xFFFF_FFFF,
    }; // ignored for enemy defender
    assert_eq!(damage_finish(&i), 500, "no halve flag -> full");
    i.enemy_defender_halve = true;
    assert_eq!(damage_finish(&i), 250);
}

#[test]
fn damage_finish_bypass_party_resist() {
    let mut i = finish(500);
    i.defender_resist = DefenderResist {
        lo: 0x2000_0000,
        hi: 0,
    };
    i.attacker_element = 0;
    i.bypass_party_resist = true; // resistance block skipped entirely
    assert_eq!(damage_finish(&i), 500);
}

#[test]
fn damage_finish_no_damage_floor_uses_rand() {
    // Mitigation reduces over to 0 -> floor rand()%9 + 8.
    let mut i = finish(1);
    i.defender_resist = DefenderResist {
        lo: 0x2000_0000,
        hi: 0,
    };
    i.attacker_element = 0; // 1 >> 1 = 0 -> floor fires
    i.floor_rand = 0; // 0 % 9 + 8 = 8
    assert_eq!(damage_finish(&i), 8);
    i.floor_rand = 17; // 17 % 9 = 8 -> 8 + 8 = 16
    assert_eq!(damage_finish(&i), 16);
    // A predamage of 0 also triggers the floor.
    assert_eq!(damage_finish(&finish(0)), 8);
}

#[test]
fn damage_finish_summon_power_scale() {
    let mut i = finish(400);
    i.attacker_slot = 7; // summon body
    i.summon_power_pct = 150; // 400 * 150 / 100 = 600
    assert_eq!(damage_finish(&i), 600);
    i.summon_power_pct = 50; // 400 * 50 / 100 = 200
    assert_eq!(damage_finish(&i), 200);
}

#[test]
fn damage_finish_caps_at_9999() {
    assert_eq!(damage_finish(&finish(50_000)), 9999);
    // Exactly 9999 passes; 10000 caps.
    assert_eq!(damage_finish(&finish(9999)), 9999);
    assert_eq!(damage_finish(&finish(10_000)), 9999);
}

#[test]
fn spirit_gauge_fill_basic_accrual() {
    // over 50 of maxhp 500 -> pct = 10; gauge 0 -> 10.
    assert_eq!(
        spirit_gauge_fill(50, 500, 0, DefenderResist::default(), true),
        10
    );
    // pct floors at 1 even for tiny hits.
    assert_eq!(
        spirit_gauge_fill(1, 500, 0, DefenderResist::default(), true),
        1
    );
    // Clamps to 100.
    assert_eq!(
        spirit_gauge_fill(500, 500, 50, DefenderResist::default(), true),
        100
    );
}

#[test]
fn spirit_gauge_fill_gain_up_bits_party_only() {
    // pct = 40 (over 200 / max 500). hi & 0x200 -> +pct>>2 (=10); base +pct.
    let resist = DefenderResist { lo: 0, hi: 0x200 };
    // 0 + 10 + 40 = 50.
    assert_eq!(spirit_gauge_fill(200, 500, 0, resist, true), 50);
    // hi & 0x100 -> +pct/10 (=4); 0 + 4 + 40 = 44.
    let resist = DefenderResist { lo: 0, hi: 0x100 };
    assert_eq!(spirit_gauge_fill(200, 500, 0, resist, true), 44);
    // Both bits: +10 +4 +40 = 54.
    let resist = DefenderResist { lo: 0, hi: 0x300 };
    assert_eq!(spirit_gauge_fill(200, 500, 0, resist, true), 54);
    // Enemy defender (not party): gain-up bits ignored -> just +pct.
    assert_eq!(spirit_gauge_fill(200, 500, 0, resist, false), 40);
}

#[test]
fn spirit_gauge_fill_zero_maxhp_guard() {
    // Retail traps; the kernel returns the (clamped) gauge unchanged.
    assert_eq!(
        spirit_gauge_fill(100, 0, 73, DefenderResist::default(), true),
        73
    );
}

// --- summon spell XP + level-up (FUN_801ddb30 tail / FUN_801e70bc) -----

#[test]
fn summon_spell_xp_gain_non_kill_is_damage_proportional() {
    // damage * 12 / max_hp single-target; * 4 group-target.
    assert_eq!(summon_spell_xp_gain(100, 500, 600, false), 2); // 1200/600
    assert_eq!(summon_spell_xp_gain(100, 500, 600, true), 0); // 400/600
    assert_eq!(summon_spell_xp_gain(300, 500, 600, true), 2); // 1200/600
    // Integer floor, exactly as the MIPS divide.
    assert_eq!(summon_spell_xp_gain(149, 500, 600, false), 2); // 1788/600
}

#[test]
fn summon_spell_xp_gain_kill_is_flat_unit() {
    // damage >= target_hp -> flat 12 (single) / 4 (group), no division.
    assert_eq!(summon_spell_xp_gain(500, 500, 600, false), 12);
    assert_eq!(summon_spell_xp_gain(9999, 2, 600, true), 4);
}

#[test]
fn summon_spell_xp_gain_low_hp_target_grants_nothing() {
    // Both retail branches gate on target_hp >= 2.
    assert_eq!(summon_spell_xp_gain(1, 1, 600, false), 0);
    assert_eq!(summon_spell_xp_gain(9999, 1, 600, false), 0);
    assert_eq!(summon_spell_xp_gain(9999, 0, 600, true), 0);
    // Zero max HP on a non-kill: retail traps, engine returns 0.
    assert_eq!(summon_spell_xp_gain(1, 500, 0, false), 0);
}

#[test]
fn summon_magic_level_threshold_default_mult_is_raw_table() {
    // mult = 2 -> (t * 2) >> 1 == t.
    let table = [17u16, 50, 92, 144, 208, 288, 392, 536];
    assert_eq!(summon_magic_level_threshold(0x81, 1, &table), Some(17));
    assert_eq!(summon_magic_level_threshold(0x81, 8, &table), Some(536));
}

#[test]
fn summon_magic_level_threshold_triple_ids_scale_1_5x() {
    // mult = 3 -> (t * 3) >> 1.
    let table = [17u16, 50, 92, 144, 208, 288, 392, 536];
    for id in SUMMON_XP_TRIPLE_THRESHOLD_IDS {
        assert_eq!(summon_magic_level_threshold(id, 1, &table), Some(25)); // 51 >> 1
        assert_eq!(summon_magic_level_threshold(id, 2, &table), Some(75)); // 150 >> 1
    }
}

#[test]
fn summon_magic_level_up_is_strict_greater_and_caps_at_9() {
    let table = [17u16, 50, 92, 144, 208, 288, 392, 536];
    // Strict: xp == threshold does NOT level.
    assert!(!summon_magic_levels_up(0x81, 1, 17, &table));
    assert!(summon_magic_levels_up(0x81, 1, 18, &table));
    // Level cap: 9 never levels (retail pre-increment `< 9` guard).
    assert!(!summon_magic_levels_up(0x81, 9, 99999, &table));
    // Level 0 reads the halfword ahead of the table, `0`: any XP levels it.
    assert!(!summon_magic_levels_up(0x81, 0, 0, &table));
    assert!(summon_magic_levels_up(0x81, 0, 1, &table));
    // Short table: level 8 needs table[7].
    assert!(!summon_magic_levels_up(0x81, 8, 99999, &table[..7]));
}

#[test]
fn escape_scores_weight_speed_and_missing_hp() {
    // Party: (SPD*3)>>1 + missing>>4. Enemy: SPD + missing>>5.
    let a = EscapeActor {
        speed: 20,
        hp: 100,
        max_hp: 260,
    };
    assert_eq!(escape_party_score(&[a]), 30 + 10); // 20*3/2 + 160/16
    assert_eq!(escape_enemy_score(&[a]), 20 + 5); // 20 + 160/32
    // A downed member still contributes (retail iterates every slot).
    let downed = EscapeActor {
        speed: 20,
        hp: 0,
        max_hp: 320,
    };
    assert_eq!(escape_party_score(&[downed]), 30 + 20);
    // Full-HP actor contributes SPD only.
    let full = EscapeActor {
        speed: 31,
        hp: 500,
        max_hp: 500,
    };
    assert_eq!(escape_party_score(&[full]), 46); // (31*3)>>1
    assert_eq!(escape_enemy_score(&[full]), 31);
}

#[test]
fn escape_roll_compare_is_roll_p_lt_roll_e() {
    // party_score 100, enemy_score 50: rand[0]=70 -> roll_p=70,
    // rand[1]=120 -> roll_e=120%50=20. 70 >= 20 -> escaped.
    let f = EscapeFlags::default();
    assert!(escape_roll(100, 50, f, [70, 120]));
    // rand[0]=10 -> roll_p=10 < 20 -> caught.
    assert!(!escape_roll(100, 50, f, [10, 120]));
    // Boundary: equal rolls escape (fail is strict `<`).
    assert!(escape_roll(100, 50, f, [20, 120]));
}

#[test]
fn escape_boost_scales_party_roll_1_5x() {
    // roll_p=14 -> boosted 14+7=21 >= roll_e=20 -> escaped where the
    // unboosted 14 < 20 would be caught.
    let mut f = EscapeFlags::default();
    assert!(!escape_roll(100, 50, f, [14, 120]));
    f.escape_boost = true;
    assert!(escape_roll(100, 50, f, [14, 120]));
}

#[test]
fn assured_escape_wins_the_compare_but_not_no_escape() {
    // Great Escape forces roll_p = roll_e: worst rand still escapes.
    let f = EscapeFlags {
        assured: true,
        ..Default::default()
    };
    assert!(escape_roll(100, 50, f, [0, 49]));
    // ...but the scripted no-escape flag still blocks it (Chicken King
    // is "assured escape (non-boss)").
    let f = EscapeFlags {
        assured: true,
        no_escape: true,
        ..Default::default()
    };
    assert!(!escape_roll(100, 50, f, [0, 49]));
    // The forced battle flag bypasses even no_escape.
    let f = EscapeFlags {
        forced: true,
        no_escape: true,
        ..Default::default()
    };
    assert!(escape_roll(100, 50, f, [0, 49]));
}

#[test]
fn escape_flags_fold_ability_word1_bits_52_and_55() {
    let mut f = EscapeFlags::default();
    f.fold_ability_word1(0);
    assert!(!f.escape_boost && !f.assured);
    f.fold_ability_word1(EscapeFlags::ESCAPE_BOOST_WORD1);
    assert!(f.escape_boost && !f.assured);
    f.fold_ability_word1(EscapeFlags::GREAT_ESCAPE_WORD1);
    assert!(f.escape_boost && f.assured);
    // OR-fold: later zero words don't clear earlier bits.
    f.fold_ability_word1(0);
    assert!(f.escape_boost && f.assured);
}

// ---------------------------------------------------------------------------
// Per-round bookkeeping (FUN_801DA780 / FUN_801D88CC / FUN_801F0348)
// ---------------------------------------------------------------------------

/// The base roll with every modifier absent: `speed + roll + 1`.
#[test]
fn seed_initiative_base_roll() {
    let a = InitiativeActor {
        speed: 40,
        hp: 100,
        max_hp: 100,
        is_party: true,
        ..Default::default()
    };
    // Undamaged: the wounded term is 0 regardless of side.
    assert_eq!(seed_initiative(&a, 0), 41);
    assert_eq!(seed_initiative(&a, 20), 61);
    // The modulus is speed/2 + 1, so it is never zero even at speed 0.
    assert_eq!(initiative_roll_modulus(0), 1);
    assert_eq!(initiative_roll_modulus(40), 21);
}

/// The wounded bonus is the term the aliased-dump reading dropped, and the
/// party's schedule is three bands deep against the monsters' flat one.
#[test]
fn wounded_bonus_party_bands_beat_monster_flat_shift() {
    let hurt = |hp: u16, is_party: bool| InitiativeActor {
        speed: 0,
        hp,
        max_hp: 1024,
        is_party,
        ..Default::default()
    };
    // Party, below max/4 (256): deficit 924 >> 4.
    assert_eq!(wounded_bonus(&hurt(100, true)), 924 >> 4);
    // Party, below max/2 (512) but not max/4: deficit 524 >> 5.
    assert_eq!(wounded_bonus(&hurt(500, true)), 524 >> 5);
    // Party, healthy band: deficit 24 >> 6 = 0.
    assert_eq!(wounded_bonus(&hurt(1000, true)), 0);
    // A monster at the same 100 HP gets >> 10 instead of >> 4 - nearly nothing.
    assert_eq!(wounded_bonus(&hurt(100, false)), 924 >> 10);
    assert!(wounded_bonus(&hurt(100, true)) > wounded_bonus(&hurt(100, false)));
    // Corrupt hp > max_hp saturates to 0 rather than wrapping huge.
    assert_eq!(
        wounded_bonus(&InitiativeActor {
            hp: 900,
            max_hp: 100,
            is_party: true,
            ..Default::default()
        }),
        0
    );
}

/// Curse (the status word exactly `0x1000`) halves the finished key; the ability bits override it outright.
#[test]
fn seed_initiative_slow_and_ability_arms() {
    let base = InitiativeActor {
        speed: 40,
        hp: 100,
        max_hp: 100,
        is_party: true,
        ..Default::default()
    };
    // Curse halves (41 >> 1 = 20).
    let slowed = InitiativeActor {
        cursed: true,
        ..base
    };
    assert_eq!(seed_initiative(&slowed, 0), 20);

    // A slow ability bit pins the key to 1 regardless of speed.
    for bit in [InitiativeAbility::SLOW_A, InitiativeAbility::SLOW_B] {
        let a = InitiativeActor {
            ability_bits: bit,
            ..base
        };
        assert_eq!(seed_initiative(&a, 0), INITIATIVE_SLOW_KEY);
    }
    // The fast bit adds 0x1000 - above any reachable rolled key.
    let fast = InitiativeActor {
        ability_bits: InitiativeAbility::FAST,
        ..base
    };
    assert_eq!(seed_initiative(&fast, 0), 41 + INITIATIVE_FAST_BONUS);
    // Both classes present: each arm is gated on the other being absent, so
    // the plain rolled key survives.
    let both = InitiativeActor {
        ability_bits: InitiativeAbility::FAST | InitiativeAbility::SLOW_A,
        ..base
    };
    assert_eq!(seed_initiative(&both, 0), 41);
}

/// The `ctx+0x290` lockout zeroes exactly one side's keys.
#[test]
fn side_lockout_zeroes_the_disadvantaged_side() {
    let seeded: [u16; 7] = [10, 11, 12, 20, 21, 22, 23];

    let mut back = seeded;
    apply_side_lockout(&mut back, FormationAdvantage::BackAttack);
    assert_eq!(back, [0, 0, 0, 20, 21, 22, 23]);

    let mut pre = seeded;
    apply_side_lockout(&mut pre, FormationAdvantage::Preemptive);
    assert_eq!(pre, [10, 11, 12, 0, 0, 0, 0]);

    let mut none = seeded;
    apply_side_lockout(&mut none, FormationAdvantage::None);
    assert_eq!(none, seeded);
}

#[test]
fn formation_advantage_byte_roundtrips_and_faces_the_loser() {
    for adv in [
        FormationAdvantage::None,
        FormationAdvantage::BackAttack,
        FormationAdvantage::Preemptive,
    ] {
        assert_eq!(FormationAdvantage::from_byte(adv.to_byte()), adv);
    }
    // Unmapped bytes decode as None.
    assert_eq!(
        FormationAdvantage::from_byte(0xFF),
        FormationAdvantage::None
    );
    // A back attack spins the party to face backwards; a pre-emptive strike
    // faces the monsters to 0.
    assert_eq!(FormationAdvantage::BackAttack.loser_facing(), Some(0x800));
    assert_eq!(FormationAdvantage::Preemptive.loser_facing(), Some(0));
    assert_eq!(FormationAdvantage::None.loser_facing(), None);
}

/// A fixed draw sequence pins the formation roll's arithmetic and draw order.
#[test]
fn roll_formation_advantage_scores_and_gates() {
    let inputs = FormationInputs::default();
    // Party mean 40, enemy mean 10. |40-10|*2 = 60 spread for `a`.
    // draws: [0] -> a = 40; then |40-10|*2 = 60 for b -> [0] -> b = 10.
    // b < a, so the pre-emptive gate draws: 0 % 16 == 0 -> Preemptive.
    let mut draws = [0u32, 0, 0].into_iter();
    let got =
        roll_formation_advantage(&[40, 40], &[10, 10], &inputs, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::Preemptive);

    // Same scores, but the rarity gate fails (1 % 16 != 0) -> None.
    let mut draws = [0u32, 0, 1].into_iter();
    let got =
        roll_formation_advantage(&[40, 40], &[10, 10], &inputs, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::None);

    // Dead-level sides: the first divide is by zero, which leaves the whole
    // draw as the spread (`a = 20 + 7`); the second is against `|27 - 20| * 2`.
    // b = 20 + 3 < a, and the gate's 1 % 16 fails it.
    let mut draws = [7u32, 3, 1].into_iter();
    let got = roll_formation_advantage(&[20], &[20], &inputs, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::None);
    assert_eq!(draws.next(), None, "all three draws are taken");
}

/// The two scripted ambushes force a back attack whatever the scores say.
#[test]
fn roll_formation_advantage_scripted_ambushes() {
    // Monster 0xA7 ambushes on any map.
    let inputs = FormationInputs {
        monster_id: 0xA7,
        ..Default::default()
    };
    let mut draws = std::iter::repeat(0u32);
    let got = roll_formation_advantage(&[99], &[1], &inputs, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::BackAttack);

    // Ids 0x3D..=0x3F ambush only on maps 0x0C / 0x15.
    let on_map = FormationInputs {
        monster_id: 0x3E,
        map_id: 0x0C,
        ..Default::default()
    };
    let mut draws = std::iter::repeat(0u32);
    let got = roll_formation_advantage(&[99], &[1], &on_map, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::BackAttack);

    // Same id on another map is not scripted - the scores decide instead.
    let off_map = FormationInputs {
        monster_id: 0x3E,
        map_id: 0x01,
        ..Default::default()
    };
    let mut draws = std::iter::repeat(0u32);
    let got = roll_formation_advantage(&[99], &[1], &off_map, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::Preemptive);
}

/// The ability bits move both the score and the rarity gate.
#[test]
fn roll_formation_advantage_ability_bits_swap_the_moduli() {
    // Preemptive bit: gate modulus drops 16 -> 2, so a draw of 4 (4 % 2 == 0)
    // now passes where it would have failed at 16.
    let inputs = FormationInputs {
        ability_bits: FormationAbility::PREEMPTIVE,
        ..Default::default()
    };
    let mut draws = [0u32, 0, 4].into_iter();
    let got = roll_formation_advantage(&[40], &[10], &inputs, &mut || draws.next().unwrap());
    assert_eq!(got, FormationAdvantage::Preemptive);
    assert_eq!(FORMATION_MOD_PREEMPTIVE, 2);
    assert_eq!(FORMATION_MOD_GUARD_BACK, 64);
    assert_eq!(FORMATION_MOD_DEFAULT, 16);
}

/// The three arms of the per-round AGL restore - including the one that does
/// nothing, which is the easiest to miss.
#[test]
fn round_reset_agility_three_arms() {
    // Spirit-charged: (base*7/5)+8, capped at 0x120.
    assert_eq!(round_reset_agility(5, 100, true, false), 148);
    assert_eq!(round_reset_agility(5, 200, true, false), SPIRIT_AGL_CAP);
    // Plain reset: straight back to base.
    assert_eq!(round_reset_agility(5, 100, false, true), 100);
    // Neither: the actor carries its spent AGL into the next round.
    assert_eq!(round_reset_agility(5, 100, false, false), 5);
    // Spirit-charged wins over plain reset when both would apply.
    assert_eq!(round_reset_agility(5, 100, true, true), 148);
}

/// The spirit arm's arithmetic, checked against values worked from the
/// disassembly rather than against a sibling port.
///
/// `FUN_801D88CC` at `0x801D8954` computes `base*7` as `(base<<3) - base`,
/// divides by 5 through the signed magic constant `0x66666667`, adds `8`, and
/// then clamps with `sltiu v0,<value>,0x121` - i.e. the value passes through
/// untouched while it is **below** `0x121`, so `0x120` itself is a legal
/// result and only `0x121+` is pulled down.
///
/// The previous form of this check asserted `round_reset_agility(0, 100, true,
/// false) == spirit_damage(100, SPIRIT_AGL_CAP)`. Both sides are ports of the
/// same `base*7/5 + 8` shape with identical bodies, so it could not fail for
/// any reason connected to retail - it only restated that two functions in this
/// crate agree with each other. The literals below are the actual oracle.
#[test]
fn round_reset_agility_spirit_arm_matches_the_retail_arithmetic() {
    // base*7/5 + 8, worked by hand.
    assert_eq!(round_reset_agility(0, 0, true, false), 8); // 0 + 8
    assert_eq!(round_reset_agility(0, 1, true, false), 9); // 7/5=1, +8
    assert_eq!(round_reset_agility(0, 5, true, false), 15); // 35/5=7, +8
    assert_eq!(round_reset_agility(0, 100, true, false), 148); // 700/5=140, +8
    assert_eq!(round_reset_agility(0, 137, true, false), 199); // 959/5=191, +8

    // The clamp boundary: `sltiu ..,0x121` lets 0x120 through untouched.
    assert_eq!(SPIRIT_AGL_CAP, 0x120);
    assert_eq!(round_reset_agility(0, 200, true, false), 0x120); // 1400/5+8 = 288 exactly
    assert_eq!(round_reset_agility(0, 201, true, false), 0x120); // 289 -> clamped
    assert_eq!(round_reset_agility(0, 1000, true, false), 0x120); // far over -> clamped

    // The `*7` is integer-truncating per step, not a float scale: 3*7/5 = 4,
    // not 4.2 rounded.
    assert_eq!(round_reset_agility(0, 3, true, false), 12); // 21/5=4, +8
}

#[test]
fn needs_retarget_on_dead_or_out_of_range_target() {
    assert!(!needs_retarget(3, 50)); // in range, alive
    assert!(needs_retarget(3, 0)); // alive slot, dead target
    assert!(needs_retarget(7, 50)); // out of the 0..=6 slot range
    assert!(needs_retarget(0xFF, 50)); // the unset sentinel
}

#[test]
fn status_0x400_waker_rolls_only_for_live_afflicted_actors() {
    // Dead / empty slot or clear bit: no roll consumed, no change.
    let mut rolls = 0u32;
    let mut rng = || {
        rolls += 1;
        0u16
    };
    assert_eq!(status_0x400_wakes(0x0400, false, &mut rng), None);
    assert_eq!(status_0x400_wakes(0x0001, true, &mut rng), None);
    assert_eq!(rolls, 0, "RNG stream untouched for skipped slots");
    // rng & 7 == 0 clears exactly bit 0x400 (andi 0xFBFF), keeping the rest.
    assert_eq!(status_0x400_wakes(0x1401, true, || 8), Some(0x1001));
    // A miss (rng & 7 != 0) leaves the word alone but consumed the roll.
    assert_eq!(status_0x400_wakes(0x0400, true, || 3), None);
}

/// The camera clamp bottoms out at its own default, so only large monsters
/// move it at all.
#[test]
fn camera_height_from_size_class_clamps() {
    assert_eq!(camera_height_from_size_class(0), 0x0C00);
    assert_eq!(camera_height_from_size_class(0x18), 0x0C00); // 0x18<<7 == floor
    assert_eq!(camera_height_from_size_class(0x20), 0x1000); // in band
    assert_eq!(camera_height_from_size_class(0x28), 0x1400); // hits the ceiling
    assert_eq!(camera_height_from_size_class(0xFF), 0x1400); // saturates
}

/// `FUN_801F0348`'s slot gating: which actor's size the shot is framed on.
#[test]
fn camera_height_for_frame_resolves_the_right_actor() {
    // Sizes: monster slots 3..=6 get distinct classes; party slots never asked.
    let size = |slot: u8| match slot {
        3 => 0x20u8, // -> 0x1000
        4 => 0x28,   // -> 0x1400
        _ => 0x1E,   // -> 0x0F00
    };

    // Party attacks a monster: framed on the target's bulk.
    assert_eq!(
        camera_height_for_frame(0, 3, RETAIL_MONSTER_SLOT_BASE, size),
        0x1000
    );
    assert_eq!(
        camera_height_for_frame(1, 4, RETAIL_MONSTER_SLOT_BASE, size),
        0x1400
    );
    // Party attacks a party member (heal / buff): neither arm runs, default.
    assert_eq!(
        camera_height_for_frame(0, 1, RETAIL_MONSTER_SLOT_BASE, size),
        CAMERA_HEIGHT_MIN
    );
    // Monster attacks a party member: the attacker arm fires on its own bulk.
    assert_eq!(
        camera_height_for_frame(4, 0, RETAIL_MONSTER_SLOT_BASE, size),
        0x1400
    );
    // Monster attacks a monster: the attacker's store clobbers the target's.
    // Slot 3 (0x1000) attacking slot 4 (0x1400) frames at 0x1000, not 0x1400.
    assert_eq!(
        camera_height_for_frame(3, 4, RETAIL_MONSTER_SLOT_BASE, size),
        0x1000
    );
}

/// The `sltiu v0,v1,0x8` outer gate at `0x801F037C` branches to the **clamp**,
/// not to the attacker arm, so an out-of-range target byte suppresses both
/// lookups - the one path where a monster attacker's own size is ignored and
/// the shot stays at the bare `0x0C00` seed.
#[test]
fn camera_height_for_frame_out_of_range_target_suppresses_both_arms() {
    let size = |_: u8| 0x28u8; // would frame at the 0x1400 ceiling
    // In range: the monster attacker pulls the camera all the way back.
    assert_eq!(
        camera_height_for_frame(4, 3, RETAIL_MONSTER_SLOT_BASE, size),
        0x1400
    );
    // Target byte 8 or above: gate shuts, default height survives.
    for target in [8u8, 9, 0x7F, 0xFF] {
        assert_eq!(
            camera_height_for_frame(4, target, RETAIL_MONSTER_SLOT_BASE, size),
            CAMERA_HEIGHT_MIN,
            "target {target:#x} must skip the attacker arm too"
        );
    }
}

// ---------------------------------------------------------------------------
// Battle-load stat init (FUN_80053CB8)
// ---------------------------------------------------------------------------

/// Equipment folds UDF / LDF / SPD and *nothing else* - the ATK and INT
/// columns of the equipment table never reach the battle actor.
#[test]
fn equip_stat_bonuses_fold_only_udf_ldf_spd() {
    let gear = EquipBonus {
        udf: 3,
        ldf: 4,
        spd: 5,
    };
    let mut slots: [Option<EquipBonus>; EQUIP_SLOTS] = Default::default();
    slots[0] = Some(gear);
    slots[2] = Some(gear);
    assert_eq!(equip_stat_bonuses(&slots), (6, 8, 10));
    // Empty loadout contributes nothing.
    assert_eq!(equip_stat_bonuses(&Default::default()), (0, 0, 0));
}

#[test]
fn init_party_battle_stats_bonuses_reach_the_working_copies() {
    let record = RecordStats {
        hp_max: 200,
        hp_cur: 150,
        mp_max: 60,
        mp_cur: 40,
        spirit: 25,
        agl: 30,
        atk: 70,
        udf: 10,
        ldf: 12,
        spd: 18,
        int: 22,
    };
    let mut slots: [Option<EquipBonus>; EQUIP_SLOTS] = Default::default();
    slots[0] = Some(EquipBonus {
        udf: 5,
        ldf: 6,
        spd: 7,
    });
    let s = init_party_battle_stats(&record, &slots);

    // Bonused stats: base AND working carry the bonus (the mirror happens
    // after the fold, not before).
    assert_eq!((s.udf_base, s.udf), (15, 15));
    assert_eq!((s.ldf_base, s.ldf), (18, 18));
    assert_eq!((s.spd_base, s.spd), (25, 25));
    // Un-bonused stats pass through untouched - notably ATK.
    assert_eq!((s.atk_base, s.atk), (70, 70));
    assert_eq!((s.agl_base, s.agl), (30, 30));
    assert_eq!((s.int_base, s.int), (22, 22));
    // HP/MP are copied, not paired, and snapshotted for the results screen.
    assert_eq!((s.hp, s.hp_max, s.hp_at_entry), (150, 200, 150));
    assert_eq!((s.mp, s.mp_max, s.mp_at_entry), (40, 60, 40));
    assert_eq!(s.spirit, 25);
    // Working == base at round zero for every paired stat.
    assert_eq!(
        [s.agl, s.atk, s.udf, s.ldf, s.spd, s.int],
        [
            s.agl_base, s.atk_base, s.udf_base, s.ldf_base, s.spd_base, s.int_base
        ]
    );
}

#[test]
fn party_reaction_map_is_the_identity_family() {
    assert_eq!(PARTY_REACTION_MAP, [2, 3, 4, 5, 0x0B]);
}

/// The victory drop roll, hand-traced against `FUN_8004E568`
/// `0x8004F478..0x8004F5A0` with scripted draws.
#[test]
fn victory_drop_roll_matches_the_retail_walk() {
    let seat = |item: u8, chance_pct: u8| VictoryDropSeat {
        item,
        chance_pct,
        captured: false,
    };
    // Draws pulled in order from a fixed list, counted.
    fn run(
        seats: &[VictoryDropSeat],
        items_up: bool,
        no_reward: bool,
        draws: &[u32],
    ) -> (u8, usize) {
        let mut i = 0;
        let item = victory_drop_roll(seats, items_up, no_reward, || {
            let d = draws[i];
            i += 1;
            d
        });
        (item, i)
    }
    // One 10% seat: 109 % 100 = 9 < 10 wins, then the 1-in-4 gate reads
    // 8 & 3 = 0 and keeps it.
    assert_eq!(run(&[seat(0x77, 10)], false, false, &[109, 8]), (0x77, 2));
    // Same win, gate 9 & 3 = 1 clears it.
    assert_eq!(run(&[seat(0x77, 10)], false, false, &[109, 9]), (0, 2));
    // 110 % 100 = 10 is not < 10: no win, but the gate is still drawn.
    assert_eq!(run(&[seat(0x77, 10)], false, false, &[110, 8]), (0, 2));
    // Items Up adds 30 to every chance (10 + 30 = 40 > 39) and skips the
    // gate draw entirely.
    assert_eq!(run(&[seat(0x77, 10)], true, false, &[39],), (0x77, 1));
    // A 100% seat anywhere skips the gate; the last winning seat's item is
    // the drop, even a zero id.
    assert_eq!(
        run(&[seat(0x11, 100), seat(0x22, 100)], false, false, &[0, 0]),
        (0x22, 2)
    );
    assert_eq!(
        run(&[seat(0x11, 100), seat(0x00, 100)], false, false, &[0, 0]),
        (0, 2)
    );
    // A captured seat still draws, but cannot supply the item.
    let caught = VictoryDropSeat {
        captured: true,
        ..seat(0x33, 100)
    };
    assert_eq!(
        run(&[seat(0x11, 100), caught], false, false, &[0, 0]),
        (0x11, 2)
    );
    // The no-reward word skips the seat walk but not the trailing gate.
    assert_eq!(run(&[seat(0x77, 100)], false, true, &[4]), (0, 1));
}

/// Thirteen melee hits read off the retail kernel `FUN_801EC3E4` mid-fight
/// (the town01 spar, breakpoints on the two rolls and on `0x801ED5CC`):
/// the inputs retail held and the `raw` / `guard` it computed, with the LCG
/// word standing after the attack roll. The port's kernel, fed the same
/// stream, lands on both sides of every hit.
///
/// REF: FUN_801EC3E4
#[test]
fn physical_rolls_match_retail_hits_with_retail_rolls() {
    // (atk, attacker hp, def, power, staged, juggle, angle, distance, guarded,
    //  word after the attack roll, raw, guard)
    type Row = (u16, u16, u16, u8, u8, u8, i16, i16, bool, u32, u32, u32);
    #[rustfmt::skip]
    const HITS: [Row; 13] = [
        (24, 180, 28, 20, 0x0c, 1, 0, 30, false, 0x596e573d, 39, 29),
        (24, 180, 28, 20, 0x0f, 2, 0, 0, false, 0x6ded9a89, 39, 30),
        (24, 180, 28, 20, 0x0f, 3, 0, 0, false, 0x213d5795, 43, 31),
        (24, 968, 16, 18, 0x0a, 1, 33, 6, false, 0xe54c1394, 30, 18),
        (24, 968, 16, 18, 0x08, 1, 0, 0, false, 0x9f039189, 33, 18),
        (24, 968, 16, 18, 0x08, 1, 50, 4, true, 0x6d0d58c9, 55, 48),
        (24, 968, 12, 18, 0x09, 1, 0, 0, true, 0xb69520db, 46, 39),
        (24, 968, 16, 18, 0x08, 1, 18, 4, false, 0xb28827bb, 30, 17),
        (24, 968, 12, 18, 0x09, 1, 0, 0, false, 0x1c0da114, 31, 13),
        (24, 968, 16, 22, 0x0b, 1, 0, 0, false, 0xffd6270e, 38, 16),
        (24, 113, 28, 20, 0x0f, 1, 16, 0, false, 0x32dbf238, 41, 31),
        (24, 113, 21, 20, 0x0e, 2, 0, 0, false, 0x1aa8bc74, 34, 23),
        (24, 113, 28, 20, 0x11, 3, 0, 0, false, 0xfafd2b39, 48, 28),
    ];
    const A: u32 = 0x41C6_4E6D;
    const C: u32 = 0x3039;
    // The multiplier's inverse mod 2^32: one step back from the captured word.
    const A_INV: u32 = 0xEEB9_EB65;
    for (i, &(atk, hp, def, power, staged, juggle, angle, dist, guarded, word, raw, guard)) in
        HITS.iter().enumerate()
    {
        let mut state = word.wrapping_sub(C).wrapping_mul(A_INV);
        let mut rand = || {
            state = state.wrapping_mul(A).wrapping_add(C);
            ((state >> 16) & 0x7FFF) as u16
        };
        let hit = PhysicalHit {
            attacker_atk: atk,
            attacker_hp: hp,
            defender_def: def,
            command_scalar: power,
            staged_anim: staged,
            affinity_pct: 100,
            defender_guarding: guarded,
            combo_scale: juggle,
            attack_ramp: angle,
            guard_ramp: dist,
            ..PhysicalHit::default()
        };
        assert_eq!(physical_rolls(&hit, &mut rand), (raw, guard), "hit {i}");
    }
}

/// Party strikes traced on retail (`cast-sequence.py --hit-trace`'s
/// `damage.csv`): Gala's Flying Knee on the Ropeway Killer Bee and Vahn's
/// chain ending in Charging Scorch on the Jou Theeder. The inputs the kernel
/// held at the attacker draw (`0x801ECE7C`: folded ATK `s0`, defence half
/// `s1`, scalar `0x801F64EC[sp+0x18]`, juggle `ctx[+0x0A]`, approach terms,
/// attacker HP, clip `+0x1D9`), the BIOS seed word there, and the two sides
/// at `0x801ED5CC`. The art arm (`+0x1D9 > 0x10`) and a non-neutral affinity
/// take the hit into the hundreds, where a one-off in the order of the scales
/// shows as a different numeral: Flying Knee's `60` / `172` and Charging
/// Scorch's `958` are what retail drew on screen.
///
/// REF: FUN_801EC3E4
#[test]
fn physical_rolls_match_traced_party_strikes() {
    // (atk, attacker hp, def, scalar, clip, juggle, angle, distance,
    //  affinity, seed word at the attacker draw, raw, guard)
    type Row = (u16, u16, u16, u8, u8, u8, i16, i16, u8, u32, u32, u32);
    #[rustfmt::skip]
    const HITS: [Row; 6] = [
        (124, 1193, 154, 20, 0x0f, 1, 156, 54, 102, 3_283_689_636, 239, 179),
        (175, 1193, 154, 22, 0x11, 1, 0, 0, 102, 562_042_205, 334, 162),
        (522, 4984, 329, 20, 0x0e, 1, 112, 33, 100, 1_774_353_938, 693, 347),
        (529, 4984, 259, 20, 0x0d, 2, 0, 0, 100, 137_953_028, 752, 288),
        (621, 4984, 259, 22, 0x11, 1, 0, 0, 100, 1_156_456_159, 1237, 279),
        (528, 4984, 259, 20, 0x0c, 1, 0, 0, 100, 1_877_951_911, 737, 278),
    ];
    for (i, &(atk, hp, def, power, clip, juggle, angle, dist, affinity, seed, raw, guard)) in
        HITS.iter().enumerate()
    {
        let mut state = seed;
        let mut rand = || {
            state = state.wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
            ((state >> 16) & 0x7FFF) as u16
        };
        let hit = PhysicalHit {
            attacker_atk: atk,
            attacker_hp: hp,
            defender_def: def,
            command_scalar: power,
            staged_anim: clip,
            affinity_pct: affinity,
            combo_scale: juggle,
            attack_ramp: angle,
            guard_ramp: dist,
            ..PhysicalHit::default()
        };
        assert_eq!(physical_rolls(&hit, &mut rand), (raw, guard), "hit {i}");
    }
}
