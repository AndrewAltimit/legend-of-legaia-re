//! The slot-B modules' countdown-keyed tint stores read the word the pass
//! has already drained (`legaia_engine_cast::cast_module_impact`).

use super::*;
use legaia_engine_cast::cast_module_camera::SPEED_SCALAR;

/// PROT 0950's Rolling Flare (`0x5A`) on a monster caster at seat 3 and its
/// victim at seat 0.
fn rolling_flare_world() -> World {
    use legaia_game_tables::spell_names::{CAPTURE_CLASS, SpellEntry, SpellNameTable};
    let mut world = module_code_world();
    world.party.party_count = 3;
    world.battle_ctx.active_actor = 3;
    world.actors[3].battle_monster_id = Some(180);
    world.actors[3].battle.active_target = 0;
    for i in 0..8 {
        world.actors[i].battle.hp = 9000;
        world.actors[i].battle.max_hp = 9000;
    }
    let mut entries = vec![SpellEntry::default(); 0x100];
    entries[0x5A].class = CAPTURE_CLASS;
    entries[0x5A].sub_class = (950 - 935) as u8;
    world.menu.text = Some(legaia_engine_menus::pause_screens::MenuTextTables {
        spell_names: Some(SpellNameTable::from_entries(entries)),
        ..Default::default()
    });
    assert_eq!(world.cast_module_for(0x5A), Some(950));
    world
}

/// Arm 3 drains its word (`sw v1,-0x7950(s0)` at `0x801F7ED8`) and then tests
/// the drained word against `scalar * 0x60` for the soft red
/// (`0x801F7F10..0x801F7F28`) and `scalar << 6` for the burn selector
/// (`0x801F7F30..0x801F7F48`). Each store lands on the tick whose drain takes
/// the word to its threshold, not a tick later.
#[test]
fn rolling_flare_burns_on_the_tick_its_drained_word_reaches_the_threshold() {
    let mut w = rolling_flare_world();
    w.arm_capture_cast_module(0x5A);
    let mut red_at = None;
    let mut burn_at = None;
    for tick in 0..20_000 {
        w.clock.display_frames += 1;
        let phase = w.casting.module_phase;
        let before = w.casting.module_cam.countdown.0;
        let busy = w.run_cast_module_code(0x5A, phase).is_some_and(|r| r.busy);
        if phase == 3 {
            let word = w.casting.module_cam.countdown.0;
            if red_at.is_none() && w.actors[0].battle.render_flag == 7 {
                red_at = Some((tick, before, word));
            }
            if burn_at.is_none() && w.actors[0].battle.impact_state == 1 {
                burn_at = Some((tick, before, word));
            }
        }
        if !busy || burn_at.is_some() {
            break;
        }
    }
    // The store lands on the tick whose drain crosses the threshold: the
    // word opened that tick above it and the tick left it at or under it.
    let (_, red_before, red_word) = red_at.expect("arm 3 tints the victim soft red");
    let (_, burn_before, burn_word) = burn_at.expect("arm 3 burns the victim");
    let red = SPEED_SCALAR * 0x60;
    let burn = SPEED_SCALAR << 6;
    assert!(
        red_before > red && red_word <= red,
        "soft red on the tick {red_before} -> {red_word}"
    );
    assert!(
        burn_before > burn && burn_word <= burn,
        "burn on the tick {burn_before} -> {burn_word}"
    );
}

/// A module's store over the part pool's words `0x801C90F0` reaches a hit's
/// burst the flight seated through the same wrapper, and misses a part the
/// module seated straight through `FUN_80021B04`.
#[test]
fn a_modules_pool_store_reaches_the_running_bursts() {
    use legaia_engine_effects::summon::SummonScene;
    use legaia_overlay_images::summon_overlay::SummonPart;
    let part = |record_off| SummonPart {
        record_off,
        model_sel: 0,
        reserved: 0,
        bytecode: 4..8,
    };
    let bytes = [0u8; 16];
    let scene =
        |parts: &[SummonPart]| SummonScene::spawn_parts_tagged(parts, &bytes, 0, [0; 3], 0x1000);
    let mut world = World::new();
    world.casting.active_summon = Some(scene(&[part(0), part(8)]));
    world.casting.active_action_fx = vec![scene(&[part(0)])];
    for p in world.casting.pool_parts_mut(&[0x1008]) {
        p.state.field_78 = 7;
    }
    let levels =
        |s: &SummonScene| -> Vec<u16> { s.parts.iter().map(|p| p.state.field_78).collect() };
    let seated = levels(world.casting.active_summon.as_ref().unwrap());
    assert_eq!(seated.len(), 2);
    assert_eq!(seated[0], 7);
    assert_ne!(seated[1], 7, "a straight-seated part is in no pool word");
    assert_eq!(levels(&world.casting.active_action_fx[0]), [7]);
}

/// PROT 0946's arm 6 halts its own handles, however seated, and leaves a
/// hit's burst running; a pool flush takes the burst and spares the direct.
#[test]
fn a_handle_walk_and_a_pool_flush_reach_different_parts() {
    use legaia_engine_effects::summon::SummonScene;
    use legaia_overlay_images::summon_overlay::SummonPart;
    let scene = |offs: &[usize]| {
        let parts: Vec<_> = offs
            .iter()
            .map(|&record_off| SummonPart {
                record_off,
                model_sel: 0,
                reserved: 0,
                bytecode: 4..8,
            })
            .collect();
        SummonScene::spawn_parts_tagged(&parts, &[0u8; 16], 0, [0; 3], 0x1000)
    };
    let done = |s: &SummonScene| -> Vec<bool> { s.parts.iter().map(|p| p.finished).collect() };
    let run = |walk: fn(&mut World)| {
        let mut w = World::new();
        w.casting.active_summon = Some(scene(&[0, 8]));
        w.casting.active_action_fx = vec![scene(&[0])];
        walk(&mut w);
        let module = done(w.casting.active_summon.as_ref().unwrap());
        (module, done(&w.casting.active_action_fx[0]))
    };
    let handles = run(|w| w.casting.halt_module_handles(&[0x1008]));
    assert_eq!(handles, (vec![true, false], vec![false]));
    let flush = run(|w| w.casting.flush_module_part_pool_sparing(&[0x1008]));
    assert_eq!(flush, (vec![true, false], vec![true]));
}
