//! Disc-gated: a **talk proxy** placement is what the action button reaches.
//!
//! `concnow`'s gate guards P1[12] / P1[13] stand at (11520, 15232), inside
//! the wall line of the gate (collision rows 118..121, cols 88..91, which
//! their own talk paints open with `4C 70 59 73 5A 78`). Retail's facing probe
//! (`FUN_801D01B0` -> `FUN_801CF9F4`: a point 64 ahead from `DAT_801F2254`,
//! box `0x40 + 0x20 - 0x18` = 72 around a moving-class actor) cannot reach
//! them from either side of the wall: the player stops at z 15038 north of it
//! and z 15424 south of it.
//!
//! What it reaches is P1[26], an undrawn placement (`4C 40` scale `0`) at
//! (11520, 15104) whose interaction is `B1 3D 08`: the touched mark on actor
//! `0x3D` (flat index 61 = partition-1 record 13). Retail's context runner
//! then steps the guard's record, which raises `0x5F8` and opens the gate.
//!
//! Skips when `LEGAIA_DISC_BIN` / `extracted/` are missing (disc-gated).

use std::path::PathBuf;

use legaia_engine_scene_host::scene_host::SceneHost;

fn extracted_dir() -> Option<PathBuf> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    if let Some(d) = std::env::var_os("LEGAIA_EXTRACTED_DIR").map(PathBuf::from)
        && d.join("PROT.DAT").exists()
    {
        return Some(d);
    }
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .parent()
        .and_then(|p| p.parent())
        .expect("workspace root")
        .join("extracted");
    if root.join("PROT.DAT").exists() {
        Some(root)
    } else {
        eprintln!("[skip] extracted/ missing");
        None
    }
}

#[test]
fn concnow_gate_guard_is_talked_to_through_its_proxy() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_field_scene("concnow", 0).expect("enter concnow");
    for _ in 0..120 {
        let _ = host.tick();
    }
    assert_eq!(
        host.world.npcs.talk_proxies.get(&26),
        Some(&(13, (11520, 15104))),
        "P1[26] hands its interaction to guard P1[13]"
    );
    if host.world.player_actor_slot.is_none() {
        host.world.install_field_player(0);
    }
    let s = host.world.player_actor_slot.expect("player slot") as usize;
    // Where the wall stops the player north of the gate, facing it (Z+).
    host.world.actors[s].move_state.world_x = 11584;
    host.world.actors[s].move_state.world_z = 15038;
    host.world.actors[s].move_state.render_26 = 0;
    let hit = host.world.field_interact_probe_slot();
    eprintln!("[ran] concnow gate probe hits {hit:?}");
    assert_eq!(hit, Some(13), "the facing probe reaches the guard's proxy");
    // Without the proxy the guard is out of reach: the probe point lands
    // at z 15102, 130 short of the guard against a 72-unit box.
    host.world.npcs.talk_proxies.clear();
    assert_eq!(host.world.field_interact_probe_slot(), None);
}

/// `koin4`'s bakery counter: the proxy the press reaches turns the player to
/// the baker (`CC F8 85 00 00 09`), not to its own spot on the counter.
#[test]
fn koin4_bakery_counter_turns_the_player_to_the_baker() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_field_scene("koin4", 0).expect("enter koin4");
    for _ in 0..120 {
        let _ = host.tick();
    }
    assert_eq!(host.world.npcs.talk_proxy_faces.get(&9), Some(&3));
    if host.world.player_actor_slot.is_none() {
        host.world.install_field_player(0);
    }
    let s = host.world.player_actor_slot.expect("player slot") as usize;
    let ms = &mut host.world.actors[s].move_state;
    (ms.world_x, ms.world_z) = (6104, 12736);
    // Facing X+ at the counter.
    ms.render_26 = 1024;
    assert_eq!(host.world.field_interact_probe_slot(), Some(3));
    host.world.set_pad(0);
    let _ = host.tick();
    host.world
        .set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    for _ in 0..4 {
        let _ = host.tick();
    }
    let ms = &host.world.actors[s].move_state;
    let heading = ms.render_26 & 0xFFF;
    eprintln!("[ran] koin4 counter press leaves the player at heading {heading}");
    // Retail's film of the same press: the renderer yaw `2713`.
    assert_eq!((heading + 0x800) & 0xFFF, 2713);
}

/// `ropeway`'s cage guards `P1[24]` / `P1[28]` are talked to through two
/// proxies each, whose sections test the player first
/// (`CD F8 05 71 0B 72 05 00`: tiles `(5..=11, 113..=114)`). Their spawn
/// sections seat them there only while `0x1D4` is up and on the off-map tile
/// otherwise.
#[test]
fn ropeway_guards_answer_from_inside_the_box_alone() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    // The player on `at` facing the proxy at `(1216, 14656)` presses Cross.
    // Returns the actor the probe answered with and whether a talk ran.
    let press = |flag: bool, at: (i16, i16), facing: i16| {
        let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
        if flag {
            host.world.system_flag_set(0x1D4);
        }
        host.enter_field_scene("ropeway", 0).expect("enter ropeway");
        for _ in 0..120 {
            let _ = host.tick();
        }
        if host.world.player_actor_slot.is_none() {
            host.world.install_field_player(0);
        }
        let s = host.world.player_actor_slot.expect("player slot") as usize;
        let ms = &mut host.world.actors[s].move_state;
        (ms.world_x, ms.world_z) = at;
        ms.render_26 = facing;
        let hit = host.world.field_interact_probe_slot();
        host.world.dialog.last_field_interact = None;
        host.world.set_pad(0);
        let _ = host.tick();
        host.world
            .set_pad(legaia_engine_system::input::PadButton::Cross.mask());
        for _ in 0..4 {
            let _ = host.tick();
        }
        (hit, host.world.dialog.last_field_interact.map(|(_, s)| s))
    };
    // North of it on row 113, facing Z+, and south of it on row 115.
    let north = press(true, (1216, 14528), 0);
    let south = press(true, (1216, 14784), 2048);
    let away = press(false, (1216, 14528), 0);
    eprintln!("[ran] ropeway P1[22]: north {north:?}, south {south:?}, flag clear {away:?}");
    assert_eq!(north, (Some(24), Some(24)));
    assert_eq!(south, (Some(24), None), "the box test skips the hand-off");
    assert_eq!(away, (None, None), "the proxy is parked off the map");
}

/// `jiji`'s inn `P1[3]` calls its keeper to the mat and turns her
/// (`A3 0D 3F 51`, `B8 0D 84 00`) before it hands her the talk, so the player
/// speaks to someone and not to an empty mat.
#[test]
fn jiji_inn_seats_its_keeper_before_she_talks() {
    let Some(extracted) = extracted_dir() else {
        return;
    };
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    // The story arm that stands the keeper away from the mat.
    host.world.system_flag_set(0x584);
    host.enter_field_scene("jiji", 0).expect("enter jiji");
    for _ in 0..120 {
        let _ = host.tick();
    }
    let ops = host.world.npcs.talk_proxy_ops.get(&3).cloned();
    assert_eq!(ops.map(|o| o.len()), Some(2), "a seat and a turn");
    let mat = (0x3F * 0x80 + 0x40, 0x51 * 0x80 + 0x40);
    // Put the proxy where the talk films find it, on the mat.
    host.world.npcs.positions.insert(3, mat);
    assert_ne!(host.world.npcs.positions.get(&2), Some(&mat));
    if host.world.player_actor_slot.is_none() {
        host.world.install_field_player(0);
    }
    let s = host.world.player_actor_slot.expect("player slot") as usize;
    let ms = &mut host.world.actors[s].move_state;
    (ms.world_x, ms.world_z) = (mat.0 - 104, mat.1);
    ms.render_26 = 1024;
    host.world.set_pad(0);
    let _ = host.tick();
    host.world
        .set_pad(legaia_engine_system::input::PadButton::Cross.mask());
    for _ in 0..4 {
        let _ = host.tick();
    }
    eprintln!(
        "[ran] jiji's keeper stands at {:?}",
        host.world.npcs.positions.get(&2)
    );
    assert_eq!(host.world.npcs.positions.get(&2), Some(&mat));
}
