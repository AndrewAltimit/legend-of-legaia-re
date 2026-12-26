//! PROT 0916 (Aluru, `0x8E`) driven through the band seam: its director
//! carries the whole chain to `0xFF`, the arm-0 verdict picks the path, and
//! the bands draw on the arms that build them.

use super::*;
use legaia_engine_cast::cast_module_camera::{
    ALURU_BLAST_ARM, ALURU_ENTRY, ALURU_HIT_ARM, ALURU_SETTLE_ARM, ALURU_SPREAD_ARM,
};

const ALURU: u8 = 0x8E;

/// Engine slot 0 casting on monster slot 1, the creature in slot 9.
fn aluru_world(kill: Option<bool>) -> World {
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.casting.module_cam.kill = kill;
    world
}

type AluruRun = (Vec<u8>, Vec<Option<i16>>, Vec<u16>);

/// Run the module until it lets go, recording the phase each tick ran on,
/// the band spread each tick left, and the peak shatter word per slot.
fn run_aluru(world: &mut World) -> AluruRun {
    assert_eq!(world.cast_module_for(ALURU), Some(ALURU_ENTRY));
    let mut phases = Vec::new();
    let mut spreads = Vec::new();
    let mut peak = vec![0u16; world.actors.len()];
    for _ in 0..20_000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(ALURU, phase) else {
            break;
        };
        phases.push(phase);
        spreads.push(world.casting.module_cam.band_spread);
        for (p, a) in peak.iter_mut().zip(&world.actors) {
            *p = (*p).max(a.battle.shatter);
        }
        if !run.busy {
            break;
        }
    }
    (phases, spreads, peak)
}

/// Arm 4 lights the creature white and hands its node deformation row 1
/// (a sweep from the floor up) while its `+0x1BA` drains; arm 6's exit
/// drops `+0x21C` and the tint ease takes the word back.
#[test]
fn the_aluru_creature_reforms_white_on_row_one() {
    use legaia_engine_cast::cast_module_camera::{
        ALURU_ASSEMBLED_ARM, ALURU_ASSEMBLY_COLOUR, ALURU_SHATTER_ROW, ALURU_SHATTER_ROW_FLAGS,
        ALURU_SHATTER_ROW_OFFSET,
    };
    let mut world = aluru_world(Some(false));
    let mut seen = None;
    for _ in 0..20_000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(ALURU, phase) else {
            break;
        };
        let c = &world.actors[9].battle;
        if world.casting.module_phase == ALURU_ASSEMBLED_ARM && seen.is_none() {
            seen = Some((c.render_color, c.render_flag, c.shatter_row));
        }
        if !run.busy || phase > ALURU_ASSEMBLED_ARM {
            break;
        }
    }
    assert_eq!(
        seen,
        Some((ALURU_ASSEMBLY_COLOUR, 0xFF, Some(ALURU_SHATTER_ROW)))
    );
    let row = world.shatter_row(ALURU_SHATTER_ROW);
    assert_eq!(
        (row.off, row.h3, row.flags),
        (
            [0, 0, 0],
            ALURU_SHATTER_ROW_OFFSET[3],
            ALURU_SHATTER_ROW_FLAGS
        )
    );
    let c = &world.actors[9].battle;
    assert_eq!((c.render_flag, c.shatter_row), (0, None));
}

/// The kill path zeroes the victim's HP on arm `0x11`'s passing tick,
/// breaks it up through arm `0x13`, owes the band no fold, and leaves
/// `0x13` for the done phase without visiting arm `0x14`.
#[test]
fn the_aluru_kill_path_zeroes_and_breaks_up_the_victim() {
    let mut world = aluru_world(Some(true));
    let (phases, spreads, peak) = run_aluru(&mut world);
    assert_eq!(world.casting.module_phase, 0xFF, "reaches the done phase");
    assert!(!phases.contains(&ALURU_SETTLE_ARM));
    assert_eq!(world.actors[1].battle.hp, 0);
    assert!(world.casting.module_skips_fold);
    // `2 * scalar` a tick over arm 0x13's 160 ticks.
    assert_eq!(peak[1], 2 * 8 * 160);
    // The creature is assembled (`0x800` down to `0`) before the blast.
    assert_eq!(peak[9], 0x800);
    assert_eq!(world.actors[9].battle.shatter, 0);
    // The bands draw on arm 0x11's pass and on every 0x12 / 0x13 pass.
    let drawn = phases
        .iter()
        .zip(&spreads)
        .filter(|(_, s)| s.is_some())
        .map(|(p, _)| *p)
        .collect::<Vec<_>>();
    assert_eq!(drawn.first(), Some(&ALURU_BLAST_ARM));
    assert!(
        drawn[1..]
            .iter()
            .all(|p| *p == ALURU_HIT_ARM || *p == ALURU_SPREAD_ARM)
    );
    assert_eq!(drawn.len(), 1 + 33 + 160);
}

/// The damage path leaves the victim's HP to the band's fold and runs on
/// to arm `0x14`, which lets go once the victim has settled.
#[test]
fn the_aluru_damage_path_leaves_the_hit_to_the_fold() {
    let mut world = aluru_world(Some(false));
    let (phases, _, peak) = run_aluru(&mut world);
    assert_eq!(world.casting.module_phase, 0xFF);
    assert!(phases.contains(&ALURU_SETTLE_ARM));
    assert_eq!(world.actors[1].battle.hp, 100);
    assert!(!world.casting.module_skips_fold);
    assert_eq!(peak[1], 0, "a damaged victim is not broken up");
}

/// A kill trains the spell: arm 0's kill path adds `0xC` to the caster's XP
/// word for the cast spell (`0x801F6E7C..0x801F6E88`); a verdict that spares
/// the victim credits nothing.
#[test]
fn the_aluru_kill_verdict_credits_the_spell_xp() {
    use legaia_engine_battle::magic_xp::spell_xp;
    let mut seen = [false; 2];
    for seed in 0..64u32 {
        let mut world = aluru_world(None);
        roster_with_spell(&mut world, ALURU, 1);
        world.rng_state = seed;
        let _ = world.run_cast_module_code(ALURU, 0);
        let kill = world.casting.module_cam.kill.expect("drawn");
        let xp = spell_xp(&world.party.roster.members[0], 0);
        assert_eq!(xp, if kill { 0xC } else { 0 }, "seed {seed}");
        seen[usize::from(kill)] = true;
    }
    assert_eq!(seen, [true, true], "both verdicts reached");
}

/// The verdict is drawn once, off the world's `rand()` stream; a scripted
/// fight against a `+0x20` record skips the draw and never kills.
#[test]
fn the_aluru_verdict_skips_the_roll_on_a_scripted_boss() {
    let mut world = aluru_world(None);
    let mut def = legaia_engine_battle::monster_catalog::MonsterDef::new(1, "Boss", 300, 20);
    def.wide_texture_page = 1;
    world.tables.monster_catalog.insert(def);
    world.battle_ctx.scripted_fight = 4;
    let before = world.rng_state;
    let _ = world.run_cast_module_code(ALURU, 0);
    assert_eq!(world.casting.module_cam.kill, Some(false));
    assert_eq!(world.rng_state, before, "no draw");
    let mut world = aluru_world(None);
    let before = world.rng_state;
    let _ = world.run_cast_module_code(ALURU, 0);
    assert!(world.casting.module_cam.kill.is_some());
    assert_ne!(world.rng_state, before, "one draw");
    let held = world.rng_state;
    let _ = world.run_cast_module_code(ALURU, world.casting.module_phase);
    assert_eq!(world.rng_state, held, "drawn once per cast");
}

const JEDO: u8 = 0x9D;

/// Run PROT 0931 from its opening to the end over three living monsters
/// (engine slots 1..4), returning the peak shatter word per slot.
fn run_jedo(world: &mut World) -> Vec<u16> {
    assert_eq!(world.cast_module_for(JEDO), Some(931));
    let mut peak = vec![0u16; world.actors.len()];
    for _ in 0..20_000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(JEDO, phase) else {
            break;
        };
        for (p, a) in peak.iter_mut().zip(&world.actors) {
            *p = (*p).max(a.battle.shatter);
        }
        if !run.busy {
            break;
        }
    }
    peak
}

fn jedo_world() -> World {
    let mut world = aluru_world(Some(false));
    for i in 1..4 {
        world.actors[i].battle_monster_id = Some(1);
    }
    world.actors[4].battle_monster_id = None;
    world
}

/// On a fight that is not scripted, Jedo's arm 30 breaks every living
/// monster up and its exit kills them; the band's fold is waived.
#[test]
fn jedo_kills_the_living_row_on_an_ordinary_fight() {
    let mut world = jedo_world();
    let peak = run_jedo(&mut world);
    assert_eq!(world.casting.module_phase, 0xFF);
    for (i, p) in peak.iter().enumerate().take(4).skip(1) {
        assert_eq!(world.actors[i].battle.hp, 0, "slot {i}");
        assert!(*p > 0, "slot {i} comes apart");
    }
    assert_eq!(world.actors[0].battle.hp, 100, "the caster is spared");
    assert!(world.casting.module_skips_fold);
}

/// On a scripted fight the kill never runs: the hit is the band's fold.
#[test]
fn jedo_leaves_a_scripted_fight_to_the_fold() {
    let mut world = jedo_world();
    world.battle_ctx.scripted_fight = 1;
    let peak = run_jedo(&mut world);
    assert_eq!(world.casting.module_phase, 0xFF);
    for (i, p) in peak.iter().enumerate().take(4).skip(1) {
        assert_eq!(world.actors[i].battle.hp, 100, "slot {i}");
        assert_eq!(*p, 0);
    }
    assert!(!world.casting.module_skips_fold);
}

/// Every summon-creature module runs to its done phase through the band
/// seam with no host feed beyond the test world's.
#[test]
fn every_summon_creature_module_runs_to_done() {
    for id in [
        0x8Cu8, 0x8D, 0x8E, 0x8F, 0x93, 0x95, 0x9A, 0x9B, 0x9C, 0x9D, 0x9E, 0x9F, 0xA0,
    ] {
        let mut world = aluru_world(Some(false));
        let entry = world.cast_module_for(id).expect("a module");
        let mut ticks = 0;
        for _ in 0..20_000 {
            let phase = world.casting.module_phase;
            let run = world.run_cast_module_code(id, phase).expect("runs");
            ticks += 1;
            if !run.busy {
                break;
            }
        }
        assert_eq!(world.casting.module_phase, 0xFF, "PROT {entry} id {id:#x}");
        assert!(ticks > 200, "PROT {entry} lasts {ticks} ticks");
    }
}

/// `ctx[+1]` counts the fight's seated monsters, not the active slots: a
/// slot the last fight left active (no monster, the resting colour word no
/// defeat fade drains) is no monster seat, and the next fight's entry clears
/// it. Long unbroken sessions hung Theeder's and Gizam's arm-14 row poll on
/// such a phantom seat.
#[test]
fn a_stale_active_row_is_neither_seated_nor_counted() {
    let mut world = World::default();
    world.enter_battle(3, 3);
    for i in 3..6 {
        world.actors[i].battle_monster_id = Some(1);
        world.actors[i].battle.hp = 0;
        world.actors[i].battle.render_color =
            legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    }
    world.enter_battle(3, 2);
    assert!(
        !world.actors[5].active,
        "the row past the layout starts empty"
    );
    world.actors[3].battle_monster_id = Some(1);
    world.actors[4].battle_monster_id = Some(1);
    assert_eq!(world.cast_module_ctx().monster_count, 2);
    // A slot some other path leaves active still counts for nothing.
    world.actors[5].active = true;
    world.actors[5].battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    assert_eq!(world.cast_module_ctx().monster_count, 2);
    // A downed monster keeps its seat in the count (retail's escape divisor
    // keeps it too).
    world.actors[4].battle.hp = 0;
    world.actors[4].active = false;
    assert_eq!(world.cast_module_ctx().monster_count, 2);
}

/// The band does not stand forever on a module held by a poll the engine
/// cannot answer: PROT 0912's arm `0x13` waits for every dead monster's
/// colour word to drain, and a dead seat whose defeat fade never runs holds
/// it. The Deene fight's `0x8A` stood in the Linger phase at module phase
/// `0x13` for good; the stager lets go after
/// [`crate::world::battle::cast_band::SUMMON_LINGER_STALL_FRAMES`].
#[test]
fn the_band_lets_go_of_a_module_held_on_an_undrainable_seat() {
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, 0x8A);
    assert_eq!(world.cast_module_for(0x8A), Some(912));
    // The seat dies with its resting colour word and never enters the
    // defeat fade.
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    let mut ticks = 0u32;
    while world.summon_stager_tick() {
        ticks += 1;
        // Keep the seat undrained: nothing in the engine fades it.
        world.actors[1].battle.hp = 0;
        world.actors[1].battle.render_color =
            legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
        assert!(ticks < 20_000, "the band never let go");
    }
    assert_eq!(
        world.casting.module_phase,
        legaia_engine_cast::seru_magic_ticks::FREED_SETTLE_PHASE,
        "held on the row poll until the stager let go"
    );
}

/// Theeder's arm-14 row poll walks the seated monster row only: a phantom
/// active slot past it (no monster, a colour word nothing drains) does not
/// hold the module.
#[test]
fn theeder_finishes_beside_a_phantom_active_seat() {
    let mut world = module_code_world();
    world.party.party_count = 3;
    for i in 3..5 {
        world.actors[i].battle_monster_id = Some(1);
    }
    world.actors[0].battle.active_target = 3;
    world.actors[5].battle.hp = 0;
    world.actors[5].battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    for i in 6..8 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    assert_eq!(world.cast_module_for(0x82), Some(904));
    assert_eq!(world.cast_module_ctx().monster_count, 2);
    // From the arm-14 row poll on.
    world.casting.module_phase = 14;
    let mut done = false;
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        match world.run_cast_module_code(0x82, phase) {
            Some(r) if r.busy => {}
            _ => {
                done = true;
                break;
            }
        }
    }
    assert!(done, "held at phase {:#x}", world.casting.module_phase);
}

/// A monster standing dead and idle outside the defeat fade (a hit on a
/// frozen seat, a seat seeded dead) enters the fade, and its lanes drain -
/// what every row poll in the band waits on. The seeded `gilium_summon_mid_cast`
/// run held Gilium's arm `0x16` on such a seat until the stall guard let go.
#[test]
fn a_dead_idle_monster_enters_the_defeat_fade_and_drains() {
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.render_flag = 0;
    world.actors[1].battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    for _ in 0..600 {
        world.tick_battle_animations();
    }
    assert_eq!(
        world.actors[1].battle.render_flag,
        legaia_engine_battle_vm::battle_formulas::STATE_DEFEAT_FADE
    );
    assert_eq!(
        world.actors[1].battle.render_color & 0x00FF_FFFF,
        0,
        "the lanes drained"
    );
    // A living monster is left alone.
    assert_eq!(world.actors[2].battle.render_flag, 0);
}

/// The stand-in waits: a kill's HP lands passes before the knockdown
/// commits, and a body faded in that gap drains to black and stops ticking
/// short of the knockdown's end, losing the death arm and its cue `0x0D`.
#[test]
fn a_freshly_killed_monster_is_not_faded_before_its_knockdown() {
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[1].battle.hp = 0;
    world.actors[1].battle.render_flag = 0;
    world.actors[1].battle.render_color = legaia_engine_battle_vm::battle_formulas::TINT_NEUTRAL;
    for _ in 0..4 {
        world.tick_battle_animations();
    }
    assert_eq!(world.actors[1].battle.render_flag, 0, "still lit");
    assert_eq!(world.actors[1].battle_dead_idle_passes, 4);
}

/// Horn hides the party for its rise (arm 8), shows it again on the heal
/// (arm `0xA`), whose pass relights the creature white under the tint
/// machine's hold state rather than hiding it (`0x801F77A8..0x801F77EC`);
/// arm `0xB`'s pass hides it (`0x801F7D04..0x801F7D10`). The heal's pass
/// also raises the roster panels.
#[test]
fn horn_hides_and_shows_the_party_around_the_heal() {
    use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
    let mut world = aluru_world(Some(false));
    assert_eq!(world.cast_module_for(0x9C), Some(930));
    let run_arm = |world: &mut World, arm: u8| {
        world.casting.module_phase = arm;
        world.casting.module_cam.countdown.0 = 0;
        for _ in 0..4 {
            let phase = world.casting.module_phase;
            world.run_cast_module_code(0x9C, phase);
            if world.casting.module_phase != arm {
                break;
            }
        }
        assert_ne!(world.casting.module_phase, arm, "arm {arm} passed");
    };
    run_arm(&mut world, 8);
    assert_eq!(world.actors[0].battle.render_flag, RENDER_FLAG_HIDDEN);
    assert!(world.battle_body_hidden(0));
    assert!(world.battle.action_panels_glide.is_none());
    run_arm(&mut world, 0xA);
    // The heal's pass raises the roster panels its tally reads on
    // (`FUN_801D8DE8(6, 0)` at `0x801F7BF8`).
    assert!(world.battle.action_panels_glide.is_some());
    assert_eq!(world.actors[0].battle.render_flag, 0);
    assert!(!world.battle_body_hidden(0));
    assert!(!world.battle_body_hidden(9), "the creature stays lit");
    assert_eq!(world.actors[9].battle.render_color, 0x3FFF_FFFF);
    assert_eq!(world.actors[9].battle.render_flag, RENDER_FLAG_HIDDEN);
    assert_eq!(
        (
            world.actors[9].move_state.world_y,
            world.actors[9].move_state.world_z
        ),
        (0x480, -0x200)
    );
    run_arm(&mut world, 0xB);
    assert!(world.battle_body_hidden(9), "the creature leaves");
}

/// Palma's arm 1 shows the living monster row the band hid, on every pass
/// whether it holds or not; arm 4's pass hides it again as the creature is
/// seated.
#[test]
fn palma_shows_the_monster_row_until_its_creature_lands() {
    use legaia_engine_battle_vm::battle_target_group::RENDER_FLAG_HIDDEN;
    const PALMA: u8 = 0x9A;
    let mut world = aluru_world(Some(false));
    assert_eq!(world.cast_module_for(PALMA), Some(928));
    world.actors[1].battle.render_flag = RENDER_FLAG_HIDDEN;
    world.actors[1].battle.render_color = 0;
    assert!(world.battle_body_hidden(1));
    world.casting.module_phase = 1;
    world.run_cast_module_code(PALMA, 1);
    assert!(!world.battle_body_hidden(1), "arm 1 shows the row");
    world.casting.module_phase = 4;
    world.casting.module_cam.countdown.0 = 0;
    for _ in 0..20_000 {
        if world.casting.module_phase != 4 {
            break;
        }
        assert!(
            !world.battle_body_hidden(1),
            "held, arm 4 leaves the row up"
        );
        world.run_cast_module_code(PALMA, 4);
    }
    assert_ne!(world.casting.module_phase, 4, "arm 4 passed");
    assert!(world.battle_body_hidden(1), "arm 4's pass hides the row");
    assert!(!world.battle_body_hidden(0), "the caster is not a monster");
}

/// PROT 0934's stores on other seats, off its director's passes: arm 6 hides
/// the monster row, arm `0x11` starts the creature's blue ease at rate `2`.
#[test]
fn ozma_hides_the_row_and_tints_the_creature_on_their_arms() {
    const OZMA: u8 = 0xA0;
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, OZMA);
    let (mut hidden_at, mut tinted_at) = (None, None);
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(OZMA, phase) else {
            break;
        };
        if hidden_at.is_none() && world.actors[1].battle.render_flag == 0xFF {
            assert_eq!(world.actors[1].battle.render_color, 0);
            hidden_at = Some(phase);
        }
        if tinted_at.is_none() && world.actors[9].battle.render_flag == 4 {
            tinted_at = Some(phase);
        }
        if !run.busy {
            break;
        }
    }
    assert_eq!(hidden_at, Some(6));
    assert_eq!(tinted_at, Some(0x11));
}

/// PROT 0934's arms 5..9 hand the streak ribbon eight ground points a pass,
/// and the ribbon draws on the game's stream inside the arm, ahead of the
/// arm's two rumble words: the pass keeps each call's word as its seed, the
/// first the word the pass opened on, and an arm with no ribbon lets the
/// seeds go.
#[test]
fn ozma_deals_its_bolt_ring_off_the_world_stream() {
    const OZMA: u8 = 0xA0;
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, OZMA);
    let (mut dealt, mut released) = (0, false);
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let before = world.rng_state;
        let Some(run) = world.run_cast_module_code(OZMA, phase) else {
            break;
        };
        match (world.battle.cast_ribbons, world.battle.cast_ribbon_seeds) {
            (Some(ring), Some(seeds)) => {
                assert!((5..=9).contains(&phase), "arm {phase} dealt a ring");
                assert_eq!(ring.count, 8);
                assert_eq!(seeds[0], before, "the ring draws first in the arm");
                dealt += 1;
            }
            (None, seeds) => {
                assert!(seeds.is_none(), "arm {phase} kept seeds with no ring");
                released |= dealt > 0;
            }
            (Some(_), None) => panic!("arm {phase} drew a ring it never dealt"),
        }
        if !run.busy {
            break;
        }
    }
    assert!(dealt > 0);
    assert!(released);
}

/// PROT 0934's arm 9 rings behind its countdown gate: the pass that spends the
/// word makes no ribbon call and draws no word for one (`bgtz` at
/// `0x801F772C`). A pass here is `step` one-vsync ticks, held on its first.
#[test]
fn ozma_arm_9_makes_no_ring_on_the_pass_that_spends_its_countdown() {
    use legaia_engine_cast::cast_module_camera::ring_behind_gate;
    assert!(ring_behind_gate(934, 9));
    assert!(!ring_behind_gate(934, 8) && !ring_behind_gate(909, 12));
    const OZMA: u8 = 0xA0;
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, OZMA);
    let (mut rings_9, mut last_9_held_ring) = (0, None);
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(OZMA, phase) else {
            break;
        };
        if phase == 9 {
            let ring = world.battle.cast_ribbons.is_some();
            rings_9 += usize::from(ring);
            if world.casting.module_phase == 9 {
                last_9_held_ring = Some(ring);
            }
        }
        if world.casting.module_phase > 9 || !run.busy {
            break;
        }
    }
    assert!(rings_9 > 0, "arm 9 rings while it holds");
    assert_eq!(
        last_9_held_ring,
        Some(false),
        "the last held tick is inside the spending pass"
    );
}

/// PROT 0934's arm `0x18`: its threshold walks down from `0x60` by `0x20` as
/// the word falls past it, three steps while the arm holds; the fourth hit is
/// the band's fold, on the arm's pass.
#[test]
fn ozma_walks_its_hit_threshold_down_arm_0x18() {
    const OZMA: u8 = 0xA0;
    let mut world = module_code_world();
    world.actors[1].battle_monster_id = Some(1);
    world.actors[0].battle.active_target = 1;
    for i in 5..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, OZMA);
    let mut seen = Vec::new();
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(OZMA, phase) else {
            break;
        };
        if phase == 0x18 && seen.last() != Some(&world.casting.module_ozma_ladder) {
            seen.push(world.casting.module_ozma_ladder);
            assert_eq!(world.actors[1].battle.render_color, 0x3FF0_03FF);
        }
        if !run.busy || world.casting.module_phase > 0x18 {
            break;
        }
    }
    assert_eq!(seen, [0x60, 0x40, 0x20, 0]);
}

/// Each of PROT 0934's ladder rolls is a whole `FUN_801DD0AC(0x10, 7, seat)`,
/// and that kernel runs the finisher on every roll (`0x801DD478`): the ladder
/// trains Ozma before the fold does and fills the victim's spirit gauge, and
/// the hit it lands is the quartered roll plus `0x40 + rand() % 0x40`.
#[test]
fn ozmas_ladder_rolls_train_the_spell() {
    const OZMA: u8 = 0xA0;
    let mut world = module_code_world();
    roster_with_spell(&mut world, OZMA, 1);
    world.actors[1].battle_monster_id = Some(1);
    world.actors[1].battle.hp = 9000;
    world.actors[1].battle.max_hp = 9000;
    world.actors[0].battle.active_target = 1;
    for i in 2..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    let mut body = legaia_engine_battle::monster_catalog::MonsterDef::new(10, "Ozma", 900, 10);
    body.intel = 400;
    world.tables.summon_creatures.insert(OZMA, body);
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, OZMA);
    let mut hits = 0;
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let before = world.actors[1].battle.hp;
        let Some(run) = world.run_cast_module_code(OZMA, phase) else {
            break;
        };
        if phase == 0x18 && world.actors[1].battle.hp != before {
            hits += 1;
            assert!(before - world.actors[1].battle.hp >= 0x40);
        }
        if !run.busy || world.casting.module_phase > 0x18 {
            break;
        }
    }
    assert_eq!(hits, 3, "three ladder hits ahead of the fold");
    assert!(
        world.casting.module_hit_xp > 0,
        "the ladder's rolls ran the finisher's XP tail"
    );
}

/// PROT 0929's (Mule) arm 16 wave rolls `FUN_801DD0AC(0x10, 7, seat)` on each
/// monster it passes (`0x801F7E4C`), and that kernel runs the finisher on
/// every roll (`0x801DD478`): the wave trains the spell before the fold does.
#[test]
fn mules_wave_rolls_train_the_spell() {
    const MULE: u8 = 0x9B;
    let mut world = module_code_world();
    roster_with_spell(&mut world, MULE, 1);
    world.actors[1].battle_monster_id = Some(1);
    world.actors[1].battle.hp = 9000;
    world.actors[1].battle.max_hp = 9000;
    world.actors[1].move_state.world_z = -0x400;
    world.actors[0].battle.active_target = 1;
    for i in 2..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    let mut body = legaia_engine_battle::monster_catalog::MonsterDef::new(10, "Mule", 900, 10);
    body.intel = 400;
    world.tables.summon_creatures.insert(MULE, body);
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, MULE);
    let mut struck = false;
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let before = world.actors[1].battle.hp;
        let Some(run) = world.run_cast_module_code(MULE, phase) else {
            break;
        };
        struck |= phase == 16 && world.actors[1].battle.hp < before;
        if !run.busy || world.casting.module_phase > 16 {
            break;
        }
    }
    assert!(struck, "the wave reached the monster");
    assert!(
        world.casting.module_hit_xp > 0,
        "the wave's rolls ran the finisher's XP tail"
    );
}

/// PROT 0915 (Mushura): arm 6's pass steps the victim back a sixth of its
/// body radius (`0x801F6FB0..0x801F7000`) and arm 7's pre-hit turns it to
/// face down the lane (`sh v0,0x46(s1)`, `v0 = 0x800`, at `0x801F7254`), so
/// the reaction it stages slides it straight back along `+z`.
#[test]
fn mushura_steps_its_victim_back_and_turns_it_down_the_lane() {
    const MUSHURA: u8 = 0x8D;
    let mut world = module_code_world();
    roster_with_spell(&mut world, MUSHURA, 1);
    world.actors[1].battle_monster_id = Some(1);
    world.actors[1].battle.hp = 9000;
    world.actors[1].battle.max_hp = 9000;
    world.actors[1].battle.render_radius = Some(672);
    world.actors[1].battle.facing_angle = 0x815;
    world.actors[1].move_state.world_z = -260;
    world.actors[0].battle.active_target = 1;
    for i in 2..12 {
        world.actors[i].active = false;
        world.actors[i].battle.hp = 0;
    }
    world.tables.summon_creatures.insert(
        MUSHURA,
        legaia_engine_battle::monster_catalog::MonsterDef::new(10, "Mushura", 900, 10),
    );
    world.casting.summon_actor_slot = Some(9);
    world.actors[9].active = true;
    world.actors[9].battle.hp = 100;
    world.arm_summon_stager(0, MUSHURA);
    let mut z_after_six = None;
    for _ in 0..8000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(MUSHURA, phase) else {
            break;
        };
        if phase == 6 && world.casting.module_phase != 6 {
            z_after_six = Some(world.actors[1].move_state.world_z);
        }
        if !run.busy || world.casting.module_phase > 7 {
            break;
        }
    }
    assert_eq!(
        z_after_six,
        Some(-260 + 672 / 6),
        "arm 6 steps the victim back"
    );
    assert!(world.casting.module_phase > 7, "arm 7 passed");
    assert_eq!(
        world.actors[1].battle.facing_angle, 0x800,
        "arm 7 turns the victim"
    );
}

/// Arm 14's pass stores root speed `-16` into the creature's running clip
/// entry (`0x801F7994..0x801F79A8`), so the creature backs off along its
/// facing from arm 15 on (`aluru_summon` film: `z` `-2307` to `-3075`).
#[test]
fn aluru_arm_14_backs_the_creature_off() {
    let mut world = aluru_world(Some(false));
    let clips: Vec<Option<MonsterAnimation>> = vec![Some(
        crate::world::tests::battle_anim::pose_test_clip(0, 4, 0),
    )];
    world.set_actor_battle_action_clips(9, std::sync::Arc::new(clips));
    world.apply_battle_pose(9, legaia_engine_battle_vm::battle_action::Pose::Idle as u8);
    let speed = |w: &World| {
        w.actors[9]
            .battle_animation
            .as_ref()
            .map(|p| p.root_speed())
    };
    assert_eq!(speed(&world), Some(0), "the disc's entry carries no speed");
    for _ in 0..20_000 {
        let phase = world.casting.module_phase;
        let Some(run) = world.run_cast_module_code(ALURU, phase) else {
            break;
        };
        if phase > 14 || !run.busy {
            break;
        }
    }
    assert_eq!(speed(&world), Some(-16));
}

/// PROT 0912's arm 15 takes TR z down `4` a vsync by the whole pass's product
/// (`0x801F7DC4`), ahead of its gate and its `0x40`-frame shot, so the shot
/// opens on the last pass's whole drift whichever tick of it the arm's
/// countdown ran out on.
#[test]
fn a_summons_glide_opens_on_the_whole_pass_drift() {
    use legaia_engine_battle_vm::battle_cam_script::{BattleCamPhase, BattleCamera};
    // The arm's first pass is `first` vsyncs long, so that the countdown runs
    // out on every tick of a `step`-vsync pass in turn.
    for (step, first) in [(2u8, 1u8), (3, 1), (3, 2), (3, 3), (4, 1), (4, 2), (4, 3)] {
        let mut world = module_code_world();
        world.actors[1].battle_monster_id = Some(1);
        world.actors[0].battle.active_target = 1;
        world.casting.summon_actor_slot = Some(9);
        world.actors[9].active = true;
        world.actors[9].battle.hp = 100;
        world.battle.camera = Some(BattleCamera::new(BattleCamPhase::Menu, 0));
        world.toggles.battle_sm_frame_cadence = true;
        world.set_battle_frame_step(step);
        world.arm_summon_stager(0, 0x8A);
        let tr_z = |w: &World| w.battle.camera.as_ref().unwrap().pose().tr[2];
        let (mut opened, mut passes) = (None, 0);
        for _ in 0..20_000 {
            let (phase, before) = (world.casting.module_phase, tr_z(&world));
            let opens = phase == 0x0F && opened.is_none();
            world.set_battle_frame_step(if opens { first } else { step });
            world.clock.display_frames += u64::from(step);
            world.module_pass(|w| w.summon_stager_tick());
            // The arm's first pass still lands arm 14's cut.
            if phase == 0x0F && opened.is_some() {
                passes += 1;
                assert_eq!(
                    before - tr_z(&world),
                    4.0 * f32::from(step),
                    "step {step} after {first}, pass {passes}"
                );
            }
            if phase == 0x0F {
                opened.get_or_insert(before);
            }
            if world.casting.module_phase == 0x10 {
                break;
            }
        }
        assert!(passes > 1, "step {step}: arm 15 ran");
    }
}
