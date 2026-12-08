//! A placed object has one draw tint (`+0x74` / `+0x78` of its actor), whoever
//! writes it. Retail's `4C 81` arm works off the actor the op names
//! (`0x801E1FC4..0x801E2068`, `s5` from `FUN_8003C83C`), so a tint one script
//! puts on is the tint another takes off.
//!
//! - `korb3`, the gate maze under Sol Tower: a stone's touch body blacks out
//!   the electric arc across its gate, and the band past the gate brings it
//!   back while the gate shuts. The arc used to stay black over the shut gate:
//!   the stone's write and the band's landed in two stores.
//! - `rugi`: the system script holds the light at the wall black, and the
//!   beat `P2[71]` fades it in.
//! - `nilboa`: the shield behind the control panel starts black off its own
//!   prologue, and the lever fades it in over two seconds.
//!
//! Every check reads `World::object_draw_tints`, the table the desktop window
//! and the browser play page both draw their placed objects from
//! (`web-play/tests/play_actor_tints_disc.rs` follows it into the page).
//!
//! Disc-gated: skips without `LEGAIA_DISC_BIN` or an extracted tree.

use std::path::PathBuf;

use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

const BLACK: (u32, u16) = (0, 0x1000);

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

fn enter(scene: &str) -> Option<NativeSession> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return None;
    };
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
    let save = legaia_save::SaveFile {
        party: legaia_save::Party::zeroed(1),
        ..Default::default()
    };
    s.resume_save(save, scene, &FieldLiveOpts::default());
    assert_eq!(s.host.world.active_scene_label, scene);
    Some(s)
}

fn tick(s: &mut NativeSession, pad: u16) {
    s.host.world.set_pad(pad);
    s.tick().expect("tick");
}

fn tint(s: &NativeSession, object: usize) -> Option<(u32, u16)> {
    s.host.world.object_draw_tints().get(&object).copied()
}

fn anchor_of(s: &NativeSession, record: usize) -> (u8, u8) {
    s.host
        .world
        .props
        .bank
        .props
        .iter()
        .find(|(_, p)| p.record == record)
        .map(|(&a, _)| a)
        .unwrap_or_else(|| panic!("P0[{record}] is not placed"))
}

/// Press on through the arrival's lines until the player has the pad.
fn settle(s: &mut NativeSession) {
    let mut free = 0;
    for t in 0..3000 {
        let w = &s.host.world;
        if w.dialogue_owns_input() || w.script_context_engages_player() {
            free = 0;
        } else {
            free += 1;
        }
        if free > 60 {
            return;
        }
        let press = free == 0 && t % 10 < 2;
        tick(s, if press { PadButton::Cross.mask() } else { 0 });
    }
    panic!("the arrival never hands over the pad");
}

/// Stand where the action button reaches the object at `anchor`, facing it.
fn stand_at(s: &mut NativeSession, anchor: (u8, u8)) {
    let w = &mut s.host.world;
    let (ax, az) = (i16::from(anchor.0) * 128, i16::from(anchor.1) * 128);
    for dz in (-256..=256i16).step_by(16) {
        for dx in (-256..=256i16).step_by(16) {
            let (x, z) = (ax + dx, az + dz);
            let boxed = |d| w.field_dir_blocked(x, z, d) || w.field_actor_dir_blocked(x, z, d);
            if (0..4).all(boxed) || !w.debug_seat_player(x, z) {
                continue;
            }
            for d in 0..8 {
                w.face_player_sector(d);
                if w.field_interact_prop_anchor() == Some(anchor) {
                    return;
                }
            }
        }
    }
    panic!("no spot reaches the object at {anchor:?}");
}

/// Press on the object at `anchor` and wait its record out: the frames it
/// held the pad.
fn press_on(s: &mut NativeSession, anchor: (u8, u8)) -> usize {
    stand_at(s, anchor);
    tick(s, PadButton::Cross.mask());
    for t in 0..240 {
        if s.host.world.dialog.inline.is_none() {
            return t;
        }
        tick(s, 0);
    }
    panic!("the object at {anchor:?} never lets go of the pad");
}

struct Stone {
    record: usize,
    flag: u16,
    /// The arc across its gate (partition-0 record).
    arc: usize,
    /// A tile of the gate, and the step from it onto the band behind.
    gate: (i16, i16),
    step: (i16, i16),
}

const fn stone(record: usize, flag: u16, arc: usize, gate: (i16, i16), step: (i16, i16)) -> Stone {
    Stone {
        record,
        flag,
        arc,
        gate,
        step,
    }
}

const STONES: [Stone; 9] = [
    stone(3, 0x43E, 10, (47, 29), (0, -1)),
    stone(4, 0x43F, 11, (35, 20), (1, 0)),
    stone(5, 0x440, 12, (39, 20), (-1, 0)),
    stone(6, 0x441, 13, (26, 29), (0, 1)),
    stone(7, 0x442, 14, (26, 25), (0, -1)),
    stone(8, 0x443, 15, (47, 25), (0, 1)),
    stone(9, 0x444, 16, (29, 25), (0, -1)),
    stone(23, 0x45C, 13, (26, 29), (0, -1)),
    stone(24, 0x459, 10, (47, 29), (0, 1)),
];

fn walled(s: &NativeSession, (x, z): (i16, i16)) -> bool {
    // A painted row carries the op's `+1`.
    s.host.world.terrain.collision_grid[(z as usize + 1) * 0x80 + x as usize] >> 4 == 0xF
}

fn cross_every_gate(precise: bool) {
    let Some(mut s) = enter("korb3") else { return };
    s.host.world.locomotion.precise_movement = precise;
    settle(&mut s);
    for st in &STONES {
        let who = format!("P0[{}] (precise {precise})", st.record);
        assert_eq!(tint(&s, st.arc), None, "{who}: the arc is lit at first");
        assert!(walled(&s, st.gate), "{who}: the gate is shut at first");

        // Twice: the band winds the stone back, so it opens the gate again.
        for round in 0..2 {
            let anchor = anchor_of(&s, st.record);
            let ran = press_on(&mut s, anchor);
            assert!(ran > 20, "{who} {round}: the touch body runs ({ran})");
            assert!(s.host.world.system_flag_test(st.flag), "{who} {round}");
            assert_eq!(tint(&s, st.arc), Some(BLACK), "{who} {round}: arc off");
            assert!(!walled(&s, st.gate), "{who} {round}: the gate opens");

            // Through the gate, onto the band behind it.
            let w = &mut s.host.world;
            assert!(w.debug_seat_player(st.gate.0 * 128 + 64, st.gate.1 * 128 + 64));
            for _ in 0..4 {
                tick(&mut s, 0);
            }
            assert_eq!(tint(&s, st.arc), Some(BLACK), "{who} {round}: in the gate");
            // The maze's camera looks along +Z.
            let pad = match st.step {
                (0, 1) => PadButton::Up,
                (0, _) => PadButton::Down,
                (1, _) => PadButton::Right,
                _ => PadButton::Left,
            };
            let mut seen = Vec::new();
            for t in 0..90 {
                tick(&mut s, if t < 24 { pad.mask() } else { 0 });
                if !s.host.world.system_flag_test(st.flag) {
                    seen.push(tint(&s, st.arc).map_or(0, |t| t.1));
                }
            }
            assert!(
                !s.host.world.system_flag_test(st.flag),
                "{who} {round}: the band takes the stone's flag down"
            );
            assert!(walled(&s, st.gate), "{who} {round}: the gate shuts");
            assert_eq!(
                tint(&s, st.arc),
                None,
                "{who} {round}: the arc comes back on behind the party"
            );
            // Over the op's eight frames, not at once.
            assert!(
                seen.iter().any(|b| (1..0x1000).contains(b)) && seen.is_sorted_by(|a, b| a >= b),
                "{who} {round}: the arc fades back in: {seen:?}"
            );
            assert_eq!(
                s.host.world.props.bank.props[&anchor].anim.cursor, 0,
                "{who} {round}: the stone winds back"
            );
        }
    }
}

#[test]
fn the_arc_comes_back_on_behind_the_party() {
    cross_every_gate(true);
}

#[test]
fn the_arc_comes_back_on_in_the_eight_way_walk() {
    cross_every_gate(false);
}

/// A stone's record ends `21` · `4C 8C C6 FF` · `26 FA FF`: pressed again, it
/// starts over only while its clip stands on frame 0, which a band winds it
/// back to.
#[test]
fn a_stone_in_use_answers_a_press_with_nothing() {
    let Some(mut s) = enter("korb3") else { return };
    settle(&mut s);
    let anchor = anchor_of(&s, STONES[0].record);
    let ran = press_on(&mut s, anchor);
    for _ in 0..40 {
        tick(&mut s, 0);
    }
    let again = press_on(&mut s, anchor);
    assert!(ran > 20 && again < 8, "ran {ran} frames, then {again}");
    assert_eq!(tint(&s, STONES[0].arc), Some(BLACK));
}

/// `P2[4]`, the band at the way in, resets every stone in use at once.
#[test]
fn the_way_in_relights_every_arc() {
    let Some(mut s) = enter("korb3") else { return };
    settle(&mut s);
    for st in [&STONES[0], &STONES[1], &STONES[6]] {
        let anchor = anchor_of(&s, st.record);
        press_on(&mut s, anchor);
        assert_eq!(tint(&s, st.arc), Some(BLACK));
    }
    s.host.world.debug_seat_player(40 * 128 + 64, 41 * 128 + 64);
    for _ in 0..30 {
        tick(&mut s, 0);
    }
    for st in [&STONES[0], &STONES[1], &STONES[6]] {
        assert!(!s.host.world.system_flag_test(st.flag));
        assert_eq!(tint(&s, st.arc), None, "P0[{}]'s arc", st.record);
    }
}

/// `rugi` P1[0] blacks object 8 out on every pass until `0x560`. The second
/// of the two beats `P2[69]` plays (`0x55E` and `0x55F` both up) hands over to
/// `P2[71]`, whose `CC 08 81 .. 00 00 3C 00` fades the object in before it
/// raises `0x560`.
#[test]
fn a_beat_lights_what_the_system_script_held_dark() {
    let Some(mut s) = enter("rugi") else { return };
    settle(&mut s);
    assert_eq!(tint(&s, 8), Some(BLACK), "the system script holds it dark");
    for f in [0x55E, 0x55F, 0x562] {
        s.host.world.system_flag_set(f);
    }
    let mut seen = Vec::new();
    for _ in 0..600 {
        tick(&mut s, 0);
        seen.push(tint(&s, 8).map_or(0, |t| t.1));
    }
    assert_eq!(seen.last(), Some(&0), "the beat lights it");
    assert!(
        seen.iter().any(|b| (1..0x1000).contains(b)),
        "over the op's sixty frames"
    );
}

/// `nilboa` P0[8] blacks itself out in its bind-time prologue, and the lever
/// P0[6] fades it in over `0x78` frames: the tween starts from the blend the
/// prologue left, not from `0`.
#[test]
fn a_lever_fades_in_what_the_object_itself_blacked_out() {
    let Some(mut s) = enter("nilboa") else { return };
    settle(&mut s);
    assert_eq!(tint(&s, 8), Some(BLACK));
    let lever = anchor_of(&s, 6);
    assert!(s.host.world.start_prop_interaction(lever));
    let mut seen = Vec::new();
    for t in 0..1200 {
        tick(
            &mut s,
            if t % 20 < 2 {
                PadButton::Cross.mask()
            } else {
                0
            },
        );
        seen.push(tint(&s, 8).map_or(0, |t| t.1));
        if seen.last() == Some(&0) {
            break;
        }
    }
    assert!(s.host.world.system_flag_test(0x458), "the lever moved");
    let fading = seen.iter().filter(|b| (1..0x1000).contains(*b)).count();
    assert!(
        (100..=0x78).contains(&fading) && seen.is_sorted_by(|a, b| a >= b),
        "the shield fades in over the op's 0x78 frames, not {fading}"
    );
}
