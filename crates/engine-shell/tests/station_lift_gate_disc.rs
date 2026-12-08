//! Disc-gated regression: **Octam station's lift stays shut until the
//! attendant opens it, and then runs both ways.**
//!
//! `station`'s lift bands are walk-on records with no story gate of their own:
//! P2[17] at `(119..=120, 117)` rides up, P2[18] at `(120, 86)` rides back
//! down. What keeps a player off them is the collision grid. The `.MAP` walls
//! both doorways, and the entry script (P1[0] `+0xF1`) clears them with six
//! `4C 72` paints only once `0x1D7` is up, the flag the attendant P1[8] raises
//! when it opens the lift - and P1[8] is off the map until `0x1D4` (Dohati's
//! castle). Riding up early would strand the party: the platform's only way
//! out is the band at `(120, 86)`, behind the upper doorway's wall.
//!
//! So the walls are the gate, and the walk has to hold them as retail does:
//! three probes on the leading edge (`FUN_801CFE4C`, `0x801F2214`). The
//! candidate-centre fallback is not enough. At `x = 15232` the wall read
//! (`((x + 0x3F) >> 6) - 1`) still takes the open column `118` while the
//! walk-on compare (`x >> 7`) already takes tile `119`, and a centre walked up
//! that line rides the shut lift.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;

use legaia_engine_scene_host::scene_host::SceneHost;
use legaia_engine_system::input::PadButton;

const LIFT_OPEN: u16 = 0x1D7;
/// World Z between the two rooms: the upper one is at tiles `84..=92`.
const UPPER_ROOM: i16 = 12_000;

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let d = std::env::var_os("LEGAIA_EXTRACTED_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../..")
                .join("extracted")
        });
    if d.join("PROT.DAT").is_file() {
        Some(d)
    } else {
        eprintln!("[skip] extracted/ missing - run legaia-extract first");
        None
    }
}

/// `station` as both play hosts walk it, with the lift open or shut.
fn station(extracted: &std::path::Path, open: bool, precise: bool) -> SceneHost {
    let mut host = SceneHost::open_extracted(extracted).expect("open SceneHost");
    if open {
        host.world.system_flag_set(LIFT_OPEN);
    }
    host.enter_field_scene("station", 0).expect("enter station");
    host.world.locomotion.leading_edge_wall_probes = true;
    host.world.locomotion.precise_movement = precise;
    for _ in 0..90 {
        let _ = host.tick();
    }
    host
}

fn player_xz(host: &SceneHost) -> (i16, i16) {
    let w = &host.world;
    let a = &w.actors[w.player_actor_slot.expect("player slot") as usize];
    (a.move_state.world_x, a.move_state.world_z)
}

fn seat(host: &mut SceneHost, (x, z): (i16, i16)) {
    let w = &mut host.world;
    let slot = w.player_actor_slot.expect("player slot") as usize;
    let ms = &mut w.actors[slot].move_state;
    (ms.world_x, ms.world_z) = (x, z);
}

/// Hold `pad` until a band's record takes the player, then let it finish.
/// `false` when nothing did in `frames`.
fn rides(host: &mut SceneHost, pad: u16, frames: usize) -> bool {
    for _ in 0..frames {
        host.world.set_pad(pad);
        let _ = host.tick();
        if host.world.cutscene_timeline_active() {
            host.world.set_pad(0);
            for _ in 0..900 {
                let _ = host.tick();
            }
            return true;
        }
    }
    host.world.set_pad(0);
    false
}

#[test]
fn the_shut_station_lift_takes_nobody_up() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    let [up, right, left] = [PadButton::Up, PadButton::Right, PadButton::Left].map(|b| b.mask());
    for precise in [false, true] {
        let mut host = station(&extracted, false, precise);
        // Every column of the lift room the doorway can be leant on from, the
        // boundary column `15232` among them, then along the wall both ways.
        for x in (15_104..=15_376).step_by(2) {
            seat(&mut host, (x, 14_720));
            for pad in [up, up | right, up | left] {
                assert!(
                    !rides(&mut host, pad, 40),
                    "precise {precise}: from x {x}, pad {pad:#06x} rode the shut lift to {:?}",
                    player_xz(&host)
                );
            }
        }
    }
}

#[test]
fn the_open_station_lift_runs_up_and_back_down() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    for precise in [false, true] {
        let mut host = station(&extracted, true, precise);
        seat(&mut host, (15_360, 14_720));
        assert!(rides(&mut host, PadButton::Up.mask(), 120), "no ride up");
        let top = player_xz(&host);
        assert!(top.1 < UPPER_ROOM, "the ride up ended at {top:?}");
        // The walk-off leaves the player west of the car: back in and down.
        assert!(
            rides(&mut host, PadButton::Right.mask(), 120),
            "precise {precise}: no ride down from {top:?} (now {:?})",
            player_xz(&host)
        );
        let bottom = player_xz(&host);
        assert!(bottom.1 > UPPER_ROOM, "the ride down ended at {bottom:?}");
    }
}
