//! Disc-gated regression: **a contest signed up for at the `koin1` counter
//! comes back to its own scene, and the clerk signs the player up again.**
//!
//! The sign-up (`P1[9]`) raises flag `0x509` ahead of its `3E 69` warp. The
//! floor's entry script (`P1[0]` `+0x181..0x19A`) reads it on the way back,
//! clears it, and spawns the winner's and the loser's records, which gate
//! themselves on `0x50A`. The loser's plays its scene in the ring
//! (`3136, 7680`) and puts the player back at the counter.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` (CLAUDE.md convention).

use legaia_engine_minigames::muscle_dome::LegReport;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use std::path::PathBuf;

/// The sign-up clerk, `koin1` P1[9].
const CLERK: u8 = 9;
/// Where the player stands at the counter, and the ring the loser's scene
/// plays in (both read from retail RAM around a lost contest).
const COUNTER: (i16, i16) = (2774, 6618);
const RING: (i16, i16) = (3136, 7680);
/// The entry fee, from the clerk's own line.
const FEE: u32 = 100;

fn at(w: &HeadlessPlayWindow) -> (i16, i16) {
    let world = &w.session().host.world;
    let ms = &world.actors[usize::from(world.player_actor_slot.unwrap())].move_state;
    (ms.world_x, ms.world_z)
}

/// Tap Cross until the clerk has sent the player into the arena.
fn sign_up(w: &mut HeadlessPlayWindow) {
    for t in 0..4000 {
        let pad = if t % 40 < 3 {
            PadButton::Cross.mask()
        } else {
            0
        };
        w.display_frame(pad, 1);
        let world = &w.session().host.world;
        if world.mode == SceneMode::MuscleDome
            && world.minigames.muscle_hub.first_visit.is_some()
            && world.minigames.muscle_dome.is_some()
        {
            return;
        }
    }
    panic!("the clerk never opened the arena");
}

#[test]
fn a_lost_contest_plays_its_scene_and_the_clerk_takes_the_next_one() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(&disc, "koin1").unwrap();
    for t in 0..3000 {
        w.display_frame(0, 1);
        let world = &w.session().host.world;
        if t > 90 && world.field_vm.helper_contexts.is_empty() && !world.cutscene_timeline_active()
        {
            break;
        }
    }
    let world = &mut w.session_mut().host.world;
    let slot = usize::from(world.player_actor_slot.unwrap());
    let ms = &mut world.actors[slot].move_state;
    (ms.world_x, ms.world_z) = COUNTER;
    world.minigames.casino_coins = 5 * FEE;
    world.toggles.use_vm_dialogue = true;
    world.seat_player_facing_npc(CLERK);

    sign_up(&mut w);
    let world = &mut w.session_mut().host.world;
    assert_eq!(world.minigames.casino_coins, 4 * FEE);
    assert!(world.system_flag_test(0x509), "the contest's latch");

    // The first leg is lost: nothing to pay, and the loser's scene.
    world.seat_decided_muscle_leg(LegReport {
        survived: false,
        outcome: 0,
        turns_taken: 3,
    });
    // The floor comes back black: the map install's fade pair covers it
    // (`FUN_8003ADAC`) until the scene's own camera and wash have it.
    let mut ringside = false;
    for t in 0..700 {
        w.display_frame(0, 1);
        let world = &w.session().host.world;
        if t < 8 && world.mode == SceneMode::Field {
            let fades = world.screen_fade_draws();
            assert!(
                fades.iter().any(|f| (f.0, f.1) == (0xFF_FFFF, 2)),
                "lit at {t}: {fades:x?}"
            );
        }
        ringside |= at(&w) == RING;
    }
    let world = &w.session().host.world;
    assert_eq!(world.mode, SceneMode::Field);
    assert!(ringside, "the loser's record never ran");
    assert!(!world.system_flag_test(0x509), "the entry script spends it");
    assert_eq!(world.minigames.casino_coins, 4 * FEE);

    // The same Cross that reads the scene out talks to the clerk again.
    sign_up(&mut w);
    assert_eq!(at(&w), COUNTER);
    assert_eq!(w.session().host.world.minigames.casino_coins, 3 * FEE);
}
