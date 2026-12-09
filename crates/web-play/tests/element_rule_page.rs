//! Disc-gated: the randomizer's *Elements* part in a real fight on the play
//! page. One cast off one seed runs twice, the part off and on, and its
//! damage goes where the matrix cell went: up for a better one, down for a
//! worse one, nowhere for the same.
//!
//! The cell scales the caster's roll ahead of the target's
//! (`summon_predamage`), so the damage moves by more than the cell. A roll
//! that does not clear the target's is rebuilt without it, and a weak caster's
//! hit ignores the matrix, in retail too: the casters here are strong.
//!
//! A third run plays the same fight on a disc the patcher shuffled with the
//! same seed, the part off: one seed is one game, so it deals what the run
//! rule deals, cell for cell and point for point.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_engine_mode::mode::SceneMode;
use legaia_engine_run_rules::rules::Randomizer;
use legaia_web_play::runtime::LegaiaRuntime;

/// What one cast took off the monster, and the affinity percent it met.
fn cast_damage(disc: &[u8], spell: u8, elements: bool) -> (u32, u8) {
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(disc.to_vec(), String::new()).expect("disc");
    rt.enter_field("map01").expect("enter map01");
    let _ = rt.cheat_apply("level", 70.0, "");
    let _ = rt.cheat_apply("seru", 1.0, "");
    let off = Randomizer {
        encounters: false,
        drops: false,
        steals: false,
        shops: false,
        chests: false,
        monster_stats: false,
        starting_equipment: false,
        ..Randomizer::all("ELEMENTS-1")
    };
    let world = &mut rt.scene_host.host_mut().expect("host").world;
    world.run_rules.rules.randomizer = Some(Randomizer {
        element_affinity: elements,
        ..off
    });
    let disc_matrix = world.tables.element_affinity.clone().expect("the matrix");
    assert!(rt.debug_seed_rng(0x1234_5678));
    assert!(rt.debug_seed_formation(0));
    assert!(rt.debug_seed_inflight_cast(0, spell, 3));
    assert!(rt.debug_force_battle(-1));
    let (mut start, mut pct) = (None, 100);
    for _ in 0..4000 {
        rt.frame_ticks(1, 0, 0).expect("tick");
        let w = &mut rt.scene_host.host_mut().expect("host").world;
        if w.mode != SceneMode::Battle {
            continue;
        }
        let seat = usize::from(w.party.party_count);
        let state = w.cast_pace_view().action_state.unwrap_or(0xFF);
        let casting = (0x28..=0x38).contains(&state);
        match start {
            None if state == 0x28 => {
                (w.actors[seat].battle.hp, w.actors[seat].battle.max_hp) = (30000, 30000);
                w.rng_state = 0x0BAD_5EED;
                start = Some(30000u32);
                let id = w.actors[seat].battle_monster_id.expect("a monster");
                let of = w.tables.monster_catalog.get(id).expect("its record");
                let by = &w.tables.summon_creatures[&spell];
                let m = w.tables.element_affinity.as_ref().expect("the matrix");
                assert_eq!(*m != disc_matrix, elements, "the fight's matrix");
                pct = m.affinity_pct(by.element, of.element).expect("a cell");
            }
            Some(hp) if !casting => {
                return (hp - u32::from(w.actors[seat].battle.hp), pct);
            }
            _ => {}
        }
    }
    panic!("spell {spell:#04x} never landed");
}

#[test]
fn the_elements_part_moves_a_casts_damage_with_its_cell() {
    let Some(path) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let disc = std::fs::read(path).expect("read disc");
    // The patcher's shuffle under the same seed string.
    let patched = {
        let mut p = legaia_disc_patch::disc::DiscPatcher::open(disc.clone()).expect("open disc");
        let seed = Randomizer::all("ELEMENTS-1").seed_value();
        let n = legaia_patcher::apply::randomize_element_affinity(
            &mut p,
            seed,
            legaia_randomizer::drops::DropMode::Shuffle,
        )
        .expect("patch the matrix");
        assert!(n > 0, "the seed moved no cell");
        p.into_image()
    };
    let mut moved = 0;
    // Gimard, Theeder, Gizam, Viguro, Swordie.
    for spell in [0x81, 0x82, 0x84, 0x87, 0x88] {
        let (off, a) = cast_damage(&disc, spell, false);
        let (on, b) = cast_damage(&disc, spell, true);
        let (disc_on, c) = cast_damage(&patched, spell, false);
        eprintln!("{spell:#04x}: {off} at {a}%, {on} at {b}%, patched disc {disc_on} at {c}%");
        assert_eq!(
            (disc_on, c),
            (on, b),
            "{spell:#04x}: the patched disc's fight"
        );
        assert!(off > 0 && on > 0);
        moved += usize::from(a != b);
        assert_eq!(on.cmp(&off), b.cmp(&a), "{spell:#04x}");
    }
    assert!(moved > 0, "the seed moved no cell these casts read");
}
