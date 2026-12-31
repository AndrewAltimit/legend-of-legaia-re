//! The Rim Elm opening (`town01`), played from a New Game through the native
//! play window's own frame path (`HeadlessPlayWindow`), with one regression
//! per defect a player of the native build met there:
//!
//! - Mei's front door swings open as she walks out in the Genesis Tree beat
//!   (`P2[4]`) and closes behind her: the record's `CC 01 A0 00 05 00` skips
//!   the `JmpRel` over the close sequence while the door is open, and the
//!   close's `CC 01 8C 18 00` reads the door's clip cursor.
//! - The panoramic map on the blackboard in the Genesis Tree garden
//!   (`P1[51]`) waits on the staged mode switch (`4C 53`, `4C 54`) on its way
//!   into the overview and back out; the talk parks on those polls rather
//!   than ending on them, so the screen comes back. The tour parks the
//!   villagers around the map in the hide box (`CC <id> 51 7F 7F ..`) and
//!   re-seats them (`CC <id> C3`) on the way out.
//! - Mei, seated in Vahn's house for the measuring beat (`P2[5]`), stands on
//!   the floor there, not at the height she had at her own front door.
//! - Vahn's front door (`P0[0]`) blocks and swings open on the touch the
//!   night the hunters come home, after an earlier visit opened it: the
//!   records that shut it (`P2[15]`, `P2[6]`) write its `+0x10` / `+0x62`
//!   through the extended prefix, which has to see the door's own `31 00`.
//! - The walk to Tetsu by pad alone - down the stairs out of Vahn's house,
//!   across the village and down the stone stairs onto his plaza - stays on
//!   the walk mesh under both the retail decode and free-angle movement, and
//!   a free-angle press toward him talks to him.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::path::PathBuf;

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;

use super::native_new_game_save_continue::{
    FACING_PROBES, PadLog, ScratchDir, free_roam, mask, new_game_to_free_roam, scratch_dir,
};

/// Mei's front door: the `.MAP` object whose record is `P0[1]`.
const MEI_DOOR_RECORD: usize = 1;
/// Mei's placement (`P1[34]`).
const MEI_SLOT: u8 = 34;
/// The blackboard carrying the panoramic map (`P1[51]`).
const BLACKBOARD_SLOT: u8 = 51;
/// The actors the panorama parks while it tours (`+0x14E..+0x17F`) and
/// re-seats behind it (`+0x409..+0x41E`), by their `+0x50` ids.
const BLACKBOARD_PARKED: [u8; 7] = [0x31, 0x32, 0x41, 0x42, 0x33, 0x34, 0x35];
/// `(127, 127)`'s tile centre: the off-map hide box.
const HIDE_BOX: (i16, i16) = (0x3FC0, 0x3FC0);
/// The `P2[5]` measuring beat.
pub(super) const MEASURING_RECORD: usize = 5;

fn disc() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from)
}

/// A New Game played to free roam in the Genesis Tree garden, and the save directory its
/// window is open on.
pub(super) fn new_game(
    disc: &std::path::Path,
    tag: &str,
) -> (ScratchDir, HeadlessPlayWindow, PadLog) {
    let save_dir = scratch_dir(&format!("rimelm-{tag}"));
    let mut w = HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, &save_dir)
        .expect("open the boot-UI window");
    let mut log = PadLog::default();
    new_game_to_free_roam(&mut w, &mut log);
    (save_dir, w, log)
}

/// Mash Cross through whatever holds the pad until free roam is back, up to
/// `frames` frames. `true` once it is.
pub(super) fn play_out(w: &mut HeadlessPlayWindow, log: &mut PadLog, frames: u32) -> bool {
    let mut settled = 0;
    for f in 0..frames {
        if free_roam(w) {
            settled += 1;
            if settled > 30 {
                return true;
            }
            log.frame(w, 0);
            continue;
        }
        settled = 0;
        let pad = if f % 8 < 2 { mask(PadButton::Cross) } else { 0 };
        log.frame(w, pad);
    }
    false
}

/// Play the Genesis Tree beat (`P2[4]`): the player stepped onto its walk-on
/// band below the garden gate, the beat played out.
pub(super) fn play_mei_beat(w: &mut HeadlessPlayWindow, log: &mut PadLog) {
    w.session_mut().host.world.seat_player_at_tile(20, 28);
    log.frame(w, 0);
    w.session_mut().host.world.seat_player_at_tile(20, 26);
    assert!(
        play_out(w, log, 4000),
        "the Genesis Tree beat never handed the pad back"
    );
    assert!(
        w.session().host.world.system_flag_test(0x226),
        "the Genesis Tree beat did not raise 0x226"
    );
}

/// A seat into the village latches the village's region box: the New Game's
/// first box is Vahn's house, and kept, it culled every village placement
/// out of the collision candidates (`FUN_801D79E8`), so a test seated beside
/// Tetsu walked through him.
#[test]
fn a_seat_into_the_village_latches_its_region_box() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_dir, mut w, mut log) = new_game(&disc, "seat-box");
    play_mei_beat(&mut w, &mut log);
    // Two tiles below Tetsu, on his plaza.
    let (tx, tz) = w.session().host.world.npcs.positions[&TETSU_SLOT];
    w.session_mut()
        .host
        .world
        .seat_player_at_tile((tx >> 7) as u8, ((tz >> 7) + 2) as u8);
    for _ in 0..4 {
        log.frame(&mut w, 0);
    }
    let world = &w.session().host.world;
    assert!(
        !world.field_npc_culled(tx, tz),
        "Tetsu is culled after the seat: the region box is {:?}",
        world.npcs.cull_view.map(|v| v.attr_box)
    );
    assert!(
        world
            .field_moving_actor_centres()
            .any(|c| c == (i32::from(tx), i32::from(tz))),
        "Tetsu is not a collision candidate after the seat"
    );
}

/// Stand the player facing placement `slot`, close enough that the action
/// button's probe answers with it.
pub(super) fn seat_facing(w: &mut HeadlessPlayWindow, slot: u8) -> bool {
    let world = &mut w.session_mut().host.world;
    let Some(&(ax, az)) = world.npcs.positions.get(&slot) else {
        return false;
    };
    let Some(player) = world.player_actor_slot.map(usize::from) else {
        return false;
    };
    for q in [8i16, 7, 6, 5, 4] {
        for sector in [4usize, 0, 2, 6, 1, 3, 5, 7] {
            let (dx, dz) = FACING_PROBES[sector];
            let (sx, sz) = (ax - dx * q / 4, az + dz * q / 4);
            // The garden is a small walk component of its own.
            if world.field_walk_component_size(sx, sz) < 4 {
                continue;
            }
            let sy = world.sample_field_floor_height(sx as i32, sz as i32) as i16;
            let m = &mut world.actors[player].move_state;
            m.world_x = sx;
            m.world_y = sy;
            m.world_z = sz;
            m.render_26 = (((sector as i16) << 9) + 0x800) & 0x0FFF;
            if world.field_interact_probe_slot() == Some(slot) {
                return true;
            }
        }
    }
    false
}

/// Mei's door's clip state (`+0x62` control, `+0x68` cursor on retail's
/// actor).
fn door_clip(w: &HeadlessPlayWindow) -> legaia_engine_scene::field_env::PropAnim {
    w.session()
        .host
        .world
        .props
        .bank
        .props
        .values()
        .find(|p| p.record == MEI_DOOR_RECORD)
        .map(|p| p.anim)
        .expect("Mei's door has a prop")
}

#[test]
fn mei_closes_her_door_behind_her() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_dir, mut w, mut log) = new_game(&disc, "door");
    assert_eq!(door_clip(&w).cursor, 0, "Mei's door starts shut");
    play_mei_beat(&mut w, &mut log);
    // The beat swings the door open (`B1 01 00`, the clip forward to its
    // clamp), Mei walks out, and the close sequence plays the clip back to
    // its first frame: reverse (`AB 01 07`), and the cursor home.
    let door = door_clip(&w);
    assert_eq!(
        door.cursor, 0,
        "the door stands open behind Mei (cursor {}, control {:#x})",
        door.cursor, door.flags
    );
    assert_ne!(
        door.flags & legaia_engine_scene::field_env::ANIM_REVERSE,
        0,
        "the close sequence never ran (control {:#x})",
        door.flags
    );
}

#[test]
fn garden_blackboard_panorama_returns_the_view() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_dir, mut w, mut log) = new_game(&disc, "board");
    assert!(
        seat_facing(&mut w, BLACKBOARD_SLOT),
        "no seat faces the blackboard"
    );
    // Talk; Cross through the question and its Yes; at the overview's
    // picker, three Downs onto "Forget it" and Cross.
    let slots: Vec<u8> = {
        let world = &w.session().host.world;
        let view = world.channel_view();
        BLACKBOARD_PARKED
            .iter()
            .filter_map(|&t| legaia_engine_field::field_channels::resolve_target(view, t))
            .filter_map(|ci| u8::try_from(view[ci].placement_index).ok())
            .collect()
    };
    assert!(
        !slots.is_empty(),
        "no villager the panorama parks is placed"
    );
    let parked = |w: &HeadlessPlayWindow| {
        slots
            .iter()
            .filter(|s| w.session().host.world.npcs.positions.get(s) == Some(&HIDE_BOX))
            .count()
    };
    let mut hid_all = false;
    let mut overview = false;
    let mut picked: Option<u32> = None;
    let mut ended = false;
    for f in 0..3000u32 {
        if overview && parked(&w) == slots.len() {
            hid_all = true;
        }
        let (pc, four_way) =
            w.session()
                .host
                .world
                .dialog
                .inline
                .as_ref()
                .map_or((None, false), |i| {
                    (
                        Some(i.pc),
                        i.panel
                            .as_ref()
                            .and_then(|p| p.picker())
                            .is_some_and(|p| p.n == 4),
                    )
                });
        // The overview's question (`+0x1A4` on the NTSC-U script) is the
        // talk's one four-way picker; the earlier Yes / No is two-way. Told
        // apart by its arity rather than its offset, which a translated
        // script moves.
        if four_way {
            overview = true;
            if picked.is_none() {
                picked = Some(f);
            }
        }
        if f > 4 && pc.is_none() {
            ended = true;
            break;
        }
        let pad = match picked {
            Some(p0) => match f - p0 {
                22 | 62 | 250 => mask(PadButton::Cross),
                150 | 180 | 210 => mask(PadButton::Down),
                _ => 0,
            },
            None if f % 40 == 0 => mask(PadButton::Cross),
            None => 0,
        };
        log.frame(&mut w, pad);
    }
    assert!(
        overview,
        "the talk never reached the overview: it ended at the mode-switch poll"
    );
    assert!(ended, "the talk never ended");
    assert!(
        hid_all,
        "the tour never parked the villagers {slots:?} in the hide box"
    );
    assert_eq!(parked(&w), 0, "the tour left villagers in the hide box");
    let world = &w.session().host.world;
    // The way out runs whole: the switch back to the field view (`4C 54`)
    // and the player re-seated in the garden the overview took him from.
    assert_eq!(
        world.dialog.mode_switch.target, 0,
        "the view never switched back from the overview"
    );
    let p = world.player_actor_slot.expect("a player") as usize;
    let m = &world.actors[p].move_state;
    assert_eq!(
        (m.world_x >> 7, m.world_z >> 7),
        (33, 94),
        "the player was not seated back in the garden"
    );
}

#[test]
fn mei_stands_on_the_floor_in_vahns_house() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_dir, mut w, mut log) = new_game(&disc, "mei");
    play_mei_beat(&mut w, &mut log);
    // The measuring beat, as Vahn's front door spawns it (`P0[29]`'s
    // `44 5E` once `0x226` is up).
    {
        let host = &mut w.session_mut().host;
        let man = host
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&host.index).ok().flatten())
            .expect("town01 MAN");
        let mf = legaia_scene_formats::man_section::parse(&man).expect("parse the MAN");
        assert!(
            host.world
                .install_gated_p2_record(&mf, &man, MEASURING_RECORD),
            "the measuring beat did not install"
        );
    }
    let mut checked = 0;
    for f in 0..1200u32 {
        let pad = if f % 30 == 0 {
            mask(PadButton::Cross)
        } else {
            0
        };
        log.frame(&mut w, pad);
        let world = &w.session().host.world;
        let Some(&(x, z)) = world.npcs.positions.get(&MEI_SLOT) else {
            continue;
        };
        // Inside Vahn's house: `CC 46 51 62 8E ..` seats her at (98, 14.5).
        if (x >> 7, z >> 7) != (98, 15) {
            continue;
        }
        let y = world.field_npc_render_y(MEI_SLOT, x, z);
        let floor = world.sample_field_floor_height(i32::from(x), i32::from(z));
        assert_eq!(y, floor, "f{f}: Mei hangs at {y} over the floor at {floor}");
        checked += 1;
    }
    assert!(checked > 0, "Mei never sat down in Vahn's house");
}

/// Tetsu's placement (`P1[10]`).
const TETSU_SLOT: u8 = 10;

/// Talk to Tetsu and take answer `choice` of his four, then play out what it
/// starts - the spar included, fought with the ladder's battle hand - until
/// the pad is back.
fn ask_tetsu(w: &mut HeadlessPlayWindow, log: &mut PadLog, choice: usize) {
    assert!(seat_facing(w, TETSU_SLOT), "no seat faces Tetsu");
    log.frame(w, mask(PadButton::Cross));
    let mut chose = false;
    let mut since = 0u32;
    let mut settled = 0;
    for f in 0..20_000u32 {
        let world = &w.session().host.world;
        if std::env::var_os("TETSU_TRACE").is_some() && f % 100 == 0 {
            eprintln!(
                "[tetsu] f{f} mode {:?} inline {:?} free {} 0x20B {} tl {} {:?}",
                world.mode,
                world
                    .dialog
                    .inline
                    .as_ref()
                    .map(|i| (i.pc, i.panel.is_some())),
                free_roam(w),
                world.system_flag_test(0x20B),
                world.cutscene_timeline_active(),
                world.cutscene.timeline.as_ref().map(|t| (
                    t.pc,
                    t.bytecode.get(t.pc).copied(),
                    t.dialog.is_some(),
                    t.player_wait,
                    t.channel_wait.map(|c| (c.target_id, c.bit))
                ))
            );
        }
        if world.mode == legaia_engine_mode::mode::SceneMode::Battle {
            let pad = super::full_game_ladder::fight_turn::fight_pad(w.session());
            log.frame(w, if f % 4 < 2 { pad } else { 0 });
            continue;
        }
        if free_roam(w) && f > 30 {
            settled += 1;
            if settled > 300 {
                return;
            }
            log.frame(w, 0);
            continue;
        }
        settled = 0;
        // The talk's box, or - after the spar, whose return resumes the talk
        // as a cutscene record - the timeline's.
        let picker = world
            .dialog
            .inline
            .as_ref()
            .and_then(|i| i.panel.as_ref())
            .or_else(|| {
                world
                    .cutscene
                    .timeline
                    .as_ref()
                    .and_then(|t| t.dialog.as_ref())
            })
            .and_then(|p| {
                p.picker_takes_input()
                    .then(|| (p.picker_cursor(), p.picker_labels().len()))
            });
        let pad = match picker {
            Some((cursor, _)) if !chose => {
                since += 1;
                if !since.is_multiple_of(30) {
                    0
                } else if cursor < choice {
                    mask(PadButton::Down)
                } else {
                    chose = true;
                    mask(PadButton::Cross)
                }
            }
            // After the answer, Tetsu's own four-way picker is closed on its
            // last row, "Nothing in particular"; any other on its default.
            Some((cursor, rows)) => {
                since += 1;
                if !since.is_multiple_of(30) {
                    0
                } else if rows == 4 && cursor < 3 {
                    mask(PadButton::Down)
                } else {
                    mask(PadButton::Cross)
                }
            }
            None => {
                since = 0;
                if f % 8 < 2 { mask(PadButton::Cross) } else { 0 }
            }
        };
        log.frame(w, pad);
    }
    panic!("Tetsu's talk never handed the pad back");
}

/// The order a player can take that retail never recovers from: the spar
/// with Tetsu after Mei's beat and before the measuring, then the measuring,
/// then Tetsu's "Nothing in particular". Returns whether the hunters came
/// home (`0x22E`).
fn spar_before_the_measuring(disc: &std::path::Path, fix: bool) -> bool {
    let (_dir, mut w, mut log) = new_game(disc, if fix { "spar-fix" } else { "spar-retail" });
    w.session_mut().host.world.toggles.tetsu_spar_fix = fix;
    play_mei_beat(&mut w, &mut log);
    ask_tetsu(&mut w, &mut log, 2);
    let f = |w: &HeadlessPlayWindow, n| w.session().host.world.system_flag_test(n);
    assert!(f(&w, 0x20B), "the spar was not fought");
    assert!(
        !f(&w, 0x20C),
        "a spar before the measuring does not count in retail's bank"
    );
    {
        let host = &mut w.session_mut().host;
        let man = host
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&host.index).ok().flatten())
            .expect("town01 MAN");
        let mf = legaia_scene_formats::man_section::parse(&man).expect("parse the MAN");
        assert!(
            host.world
                .install_gated_p2_record(&mf, &man, MEASURING_RECORD)
        );
    }
    assert!(
        play_out(&mut w, &mut log, 6000),
        "the measuring never ended"
    );
    assert!(f(&w, 0x227), "the measuring did not raise 0x227");
    // "Nothing in particular" twice: what a stuck player would try.
    ask_tetsu(&mut w, &mut log, 3);
    ask_tetsu(&mut w, &mut log, 3);
    f(&w, 0x22E)
}

/// Retail: a spar fought before the measuring never counts, and the hunters'
/// return can never start. With the Tetsu spar order fix (the default) it
/// starts on Tetsu's next "Nothing in particular".
#[test]
fn tetsu_spar_before_the_measuring() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert!(
        !spar_before_the_measuring(&disc, false),
        "retail order: the hunters returned without the fix"
    );
    assert!(
        spar_before_the_measuring(&disc, true),
        "with the fix the hunters never returned"
    );
}

/// Vahn's front door: the `.MAP` object at `(37, 24)` whose record is `P0[0]`.
const VAHN_DOOR: (u8, u8) = (37, 24);
/// The street in front of it, where the house's exit teleport (`(97, 9)`)
/// lands, and a seat facing the door from there.
const VAHN_DOOR_FRONT: (i16, i16) = (4772, 3040);
/// Inside the house, just above the exit teleport cell `(97, 9)`.
const VAHN_HOUSE_INSIDE: (i16, i16) = (12480, 1400);
const VAHN_HOUSE_EXIT: (i16, i16) = (12480, 1150);

fn player_xz(w: &HeadlessPlayWindow) -> (i16, i16) {
    let world = &w.session().host.world;
    let m = &world.actors[world.player_actor_slot.expect("player") as usize].move_state;
    (m.world_x, m.world_z)
}

fn seat_player(w: &mut HeadlessPlayWindow, (x, z): (i16, i16)) {
    let world = &mut w.session_mut().host.world;
    let slot = world.player_actor_slot.expect("player") as usize;
    let m = &mut world.actors[slot].move_state;
    m.world_x = x;
    m.world_z = z;
}

fn vahn_door(w: &HeadlessPlayWindow) -> legaia_engine_scene::field_env::PropAnimState {
    w.session().host.world.props.bank.props[&VAHN_DOOR].clone()
}

/// Walk toward `goal` on the pad for up to `frames` frames, stopping early
/// once `done` holds. The pad is camera-relative, so each of the eight
/// directions is tried first and the one that last moved the player most
/// nearly at the goal is held.
fn walk_toward(
    w: &mut HeadlessPlayWindow,
    log: &mut PadLog,
    goal: (i16, i16),
    frames: u32,
    done: impl Fn(&HeadlessPlayWindow) -> bool,
) {
    let (u, d, l, r) = (
        mask(PadButton::Up),
        mask(PadButton::Down),
        mask(PadButton::Left),
        mask(PadButton::Right),
    );
    let dirs = [u, d, l, r, u | l, u | r, d | l, d | r];
    let mut moved = [(0i32, 0i32); 8];
    for (k, &m) in dirs.iter().enumerate() {
        for _ in 0..8 {
            log.frame(w, m);
        }
        let a = player_xz(w);
        for _ in 0..4 {
            log.frame(w, m);
        }
        let b = player_xz(w);
        moved[k] = (i32::from(b.0 - a.0), i32::from(b.1 - a.1));
        if done(w) {
            return;
        }
    }
    for _ in 0..frames {
        if done(w) {
            return;
        }
        let p = player_xz(w);
        let (dx, dz) = (i32::from(goal.0 - p.0), i32::from(goal.1 - p.1));
        let k = (0..8)
            .max_by_key(|&k| {
                let (ax, az) = moved[k];
                let n = f64::from(ax * ax + az * az).sqrt().max(1.0);
                (f64::from(ax * dx + az * dz) / n * 1000.0) as i64
            })
            .expect("eight directions");
        log.frame(w, dirs[k]);
    }
}

/// Walk into Vahn's front door from the street: the door must block and
/// swing open on the touch (`P0[0]`'s `2C 07 / 2C 01 / 2B 03 / 31 00`), and
/// the doorway's `P0[29]` must then carry the player inside.
pub(super) fn enter_vahns_house(w: &mut HeadlessPlayWindow, log: &mut PadLog, when: &str) {
    seat_player(w, VAHN_DOOR_FRONT);
    log.frame(w, 0);
    let door = vahn_door(w);
    assert_eq!(
        door.cflags & 3,
        0,
        "{when}: Vahn's door is walk-through before it is touched (+0x10 {:#x})",
        door.cflags
    );
    assert!(
        w.session().host.world.field_actor_point_blocked(4832, 3168),
        "{when}: Vahn's door does not block"
    );
    let mut opened = false;
    let inside = |w: &HeadlessPlayWindow| player_xz(w).0 > 83 * 128;
    // Aim at the door's own box (the point asserted solid above), not past
    // it: the seat teleports the player, and the touch must come from the
    // walk into the door, not from whatever the step before the seat left
    // in the leading probes.
    for _ in 0..4 {
        walk_toward(w, log, (4832, 3168), 200, |w| {
            vahn_door(w).cflags & 1 != 0 || inside(w)
        });
        let door = vahn_door(w);
        if door.cflags & 1 != 0 {
            opened = true;
            break;
        }
        assert!(
            !inside(w),
            "{when}: walked into the house through a shut door"
        );
    }
    assert!(opened, "{when}: the door's touch never fired");
    // The swing plays, and the doorway carries the player in.
    for _ in 0..600 {
        if inside(w) {
            break;
        }
        let pad = if free_roam(w) { mask(PadButton::Up) } else { 0 };
        log.frame(w, pad);
        if free_roam(w) && !inside(w) {
            walk_toward(w, log, (4772, 3300), 60, inside);
        }
    }
    assert!(inside(w), "{when}: the doorway never carried the player in");
    assert!(vahn_door(w).anim.cursor > 0, "{when}: the door never swung");
    assert!(play_out(w, log, 6000));
}

/// Leave Vahn's house by its exit teleport: the walk-on record behind it
/// (`P2[15]`) plays the door shut (`AB 00 07`) and makes it solid again
/// (`B2 00 00`).
pub(super) fn leave_vahns_house(w: &mut HeadlessPlayWindow, log: &mut PadLog) {
    seat_player(w, VAHN_HOUSE_INSIDE);
    walk_toward(w, log, VAHN_HOUSE_EXIT, 300, |w| player_xz(w).0 < 83 * 128);
    assert!(
        player_xz(w).0 < 83 * 128,
        "the house exit never carried the player out"
    );
    assert!(play_out(w, log, 6000));
    for _ in 0..120 {
        log.frame(w, 0);
    }
    let door = vahn_door(w);
    assert_eq!(
        door.cflags & 3,
        0,
        "the door stayed walk-through behind the player"
    );
    assert_eq!(door.anim.cursor, 0, "the door stayed drawn open");
}

/// The night after the hunters come home: Vahn goes back to his own house to
/// sleep, and its front door must still block and swing open on the touch.
///
/// The door opened on an earlier visit raised its own `+0x10` bit 0 (`31 00`)
/// on the prop alone, so the `B2 00 00` that shuts it again - `P2[15]` behind
/// the house exit, and the hunters' return (`P2[6]`) as it ends - cleared a
/// bit the object's channel never had and moved nothing. The door drew shut
/// and stood walk-through, its touch skipped by the `+0x10 & 3` filter
/// (`FUN_801CF754`, `0x801CFA4C`), and the player walked through it into the
/// house with no swing.
#[test]
fn vahns_door_blocks_and_opens_the_night_the_hunters_return() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let (_dir, mut w, mut log) = new_game(&disc, "night-door");
    play_mei_beat(&mut w, &mut log);
    {
        let host = &mut w.session_mut().host;
        let man = host
            .scene
            .as_ref()
            .and_then(|s| s.field_man_payload(&host.index).ok().flatten())
            .expect("town01 MAN");
        let mf = legaia_scene_formats::man_section::parse(&man).expect("parse the MAN");
        assert!(
            host.world
                .install_gated_p2_record(&mf, &man, MEASURING_RECORD)
        );
    }
    assert!(
        play_out(&mut w, &mut log, 6000),
        "the measuring never ended"
    );
    // A visit before the hunters come home: in through the door, out by
    // the exit, and the door shuts behind.
    enter_vahns_house(&mut w, &mut log, "the day");
    leave_vahns_house(&mut w, &mut log);
    // The spar, then the hunters' return.
    ask_tetsu(&mut w, &mut log, 2);
    let f = |w: &HeadlessPlayWindow, n| w.session().host.world.system_flag_test(n);
    if !f(&w, 0x22E) {
        ask_tetsu(&mut w, &mut log, 3);
    }
    assert!(f(&w, 0x22E), "the hunters never came home");
    assert!(
        play_out(&mut w, &mut log, 20_000),
        "the hunters' return never handed the pad back"
    );
    // Night: the door is shut and solid, and opens on the touch.
    enter_vahns_house(&mut w, &mut log, "the night");
}

/// Whether sub-cell `(sx, sz)`'s centre is clear of the collision grid's
/// wall bits.
fn subcell_clear(world: &legaia_engine_core::world::World, (sx, sz): (i32, i32)) -> bool {
    (0..256).contains(&sx)
        && (0..256).contains(&sz)
        && !world.field_tile_is_wall((sx * 64 + 32) as i16, (sz * 64 + 32) as i16)
}

/// A 4-connected sub-cell route from `from` to `to` whose every step the
/// walk's own leading-edge wall probes allow from the cell centre.
fn walk_route(
    world: &legaia_engine_core::world::World,
    from: (i32, i32),
    to: (i32, i32),
) -> Vec<(f32, f32)> {
    use std::collections::{HashMap, VecDeque};
    let mut prev = HashMap::from([(from, from)]);
    let mut queue = VecDeque::from([from]);
    while let Some(c) = queue.pop_front() {
        if c == to {
            break;
        }
        for (dx, dz, dir) in [(1, 0, 3usize), (-1, 0, 1), (0, 1, 2), (0, -1, 0)] {
            let n = (c.0 + dx, c.1 + dz);
            let centre = ((c.0 * 64 + 32) as i16, (c.1 * 64 + 32) as i16);
            if prev.contains_key(&n)
                || !subcell_clear(world, n)
                || world.field_dir_blocked(centre.0, centre.1, dir)
            {
                continue;
            }
            prev.insert(n, c);
            queue.push_back(n);
        }
    }
    let mut out = vec![to];
    let mut c = to;
    while c != from {
        c = *prev.get(&c).expect("no walkable route");
        out.push(c);
    }
    out.reverse();
    out.into_iter()
        .map(|(x, z)| ((x * 64 + 32) as f32, (z * 64 + 32) as f32))
        .collect()
}

fn player_xyz(w: &HeadlessPlayWindow) -> (i16, i16, i16) {
    let world = &w.session().host.world;
    let m = &world.actors[world.player_actor_slot.expect("player") as usize].move_state;
    (m.world_x, m.world_y, m.world_z)
}

/// The d-pad press (of the eight) whose world direction under the live
/// decode - the eighth-turn ring, or the free-angle rotation - lies nearest
/// `(vx, vz)`.
fn pad_toward(w: &HeadlessPlayWindow, vx: f32, vz: f32) -> u16 {
    let world = &w.session().host.world;
    let az = world.locomotion.camera_azimuth;
    let mut best = (f32::MIN, 0u16);
    for sy in -1..=1i32 {
        for sx in -1..=1i32 {
            if sx == 0 && sy == 0 {
                continue;
            }
            let (wx, wz) = if world.locomotion.precise_movement {
                let (sin, cos) = (f32::from(az) / 4096.0 * std::f32::consts::TAU).sin_cos();
                let (sx, sy) = (sx as f32, sy as f32);
                (sx * cos + sy * sin, -sx * sin + sy * cos)
            } else {
                let mut held = 0u16;
                held |= [0x4000, 0, 0x1000][(sy + 1) as usize];
                held |= [0x8000, 0, 0x2000][(sx + 1) as usize];
                let r = legaia_engine_core::world::World::remap_pad_direction(
                    held,
                    (u32::from(az).wrapping_add(0x100) >> 9) & 7,
                );
                let bit = |b: u16| f32::from(u8::from(r & b != 0));
                (bit(0x2000) - bit(0x8000), bit(0x1000) - bit(0x4000))
            };
            let dot = (wx * vx + wz * vz) / (wx * wx + wz * wz).sqrt();
            if dot > best.0 {
                let mut pad = [mask(PadButton::Down), 0, mask(PadButton::Up)][(sy + 1) as usize];
                pad |= [mask(PadButton::Left), 0, mask(PadButton::Right)][(sx + 1) as usize];
                best = (dot, pad);
            }
        }
    }
    best.1
}

/// Walk `goal` (a sub-cell) by pad over [`walk_route`], playing out any
/// beat a walk-on band starts and routing again behind it. Every frame the
/// player must stand clear of the wall bits, its height must follow the
/// floor (a hop's arc excepted), and it must keep moving; a corner the
/// free-angle walk presses into is leaned off sideways, as a player steers.
fn walk_to(w: &mut HeadlessPlayWindow, log: &mut PadLog, goal: (i32, i32), tag: &str) {
    'route: for _ in 0..4 {
        let (px, _, pz) = player_xyz(w);
        let from = (i32::from(px) >> 6, i32::from(pz) >> 6);
        let route = walk_route(&w.session().host.world, from, goal);
        let mut next = 0usize;
        let (mut still, mut off_floor) = (0u32, 0u32);
        let mut anchor = (px, pz);
        for f in 0..4000u32 {
            let (x, _, z) = player_xyz(w);
            while next < route.len()
                && (route[next].0 - f32::from(x)).abs() < 24.0
                && (route[next].1 - f32::from(z)).abs() < 24.0
            {
                next += 1;
            }
            if next == route.len() {
                return;
            }
            if !free_roam(w) {
                assert!(
                    play_out(w, log, 6000),
                    "{tag}: a beat on the way never ended"
                );
                continue 'route;
            }
            let (mut vx, mut vz) = (route[next].0 - f32::from(x), route[next].1 - f32::from(z));
            if still >= 15 {
                let side = if (still / 20) % 2 == 0 { 0.8 } else { -0.8 };
                (vx, vz) = (vx - vz * side, vz + vx * side);
            }
            let pad = pad_toward(w, vx, vz);
            log.frame(w, pad);
            let (x, y, z) = player_xyz(w);
            let world = &w.session().host.world;
            assert!(
                !world.field_tile_is_wall(x, z),
                "{tag} f{f}: the player stands inside a wall at ({x}, {y}, {z})"
            );
            let floor = world.sample_field_floor_height(i32::from(x), i32::from(z));
            if (i32::from(y) - floor).abs() > 24 && world.locomotion.ledge_hop.is_none() {
                off_floor += 1;
            } else {
                off_floor = 0;
            }
            assert!(
                off_floor < 40,
                "{tag} f{f}: the player hangs at {y} over the floor at {floor} ({x}, {z})"
            );
            if (x - anchor.0).abs() <= 4 && (z - anchor.1).abs() <= 4 {
                still += 1;
                assert!(
                    still < 200,
                    "{tag} f{f}: the player is stuck at ({x}, {y}, {z})"
                );
            } else {
                still = 0;
                anchor = (x, z);
            }
        }
        panic!("{tag}: the walk to {goal:?} ran out of frames");
    }
    panic!("{tag}: the walk to {goal:?} never settled");
}

/// A New Game walked to Tetsu by pad, then the d-pad press toward him and
/// the action button. `true` once his talk opened.
fn walk_down_to_tetsu(disc: &std::path::Path, precise: bool) -> bool {
    let tag = if precise { "free-angle" } else { "retail" };
    let (_dir, mut w, mut log) = new_game(disc, &format!("tetsu-walk-{tag}"));
    w.options_mut().precise_movement = precise;
    // Vahn's house: north down its stairs to the door, whose warp lands on
    // the village side (z drops from ~11800 to ~3500).
    for _ in 0..600 {
        let (x, _, z) = player_xyz(&w);
        if z < 5000 && free_roam(&w) {
            break;
        }
        let pad = if free_roam(&w) {
            pad_toward(&w, 4160.0 - f32::from(x), -1000.0)
        } else {
            0
        };
        log.frame(&mut w, pad);
    }
    assert!(
        player_xyz(&w).2 < 5000,
        "{tag}: the house door never landed"
    );
    let (tx, tz) = w.session().host.world.npcs.positions[&TETSU_SLOT];
    // Two sub-cells below him, on his plaza: the route climbs the village,
    // crosses the terrace and comes down the stone stairs east of it.
    walk_to(
        &mut w,
        &mut log,
        (i32::from(tx) >> 6, (i32::from(tz) >> 6) + 2),
        tag,
    );
    // The one d-pad press that walks nearest toward him, held until his
    // body stops the walk.
    let (x, _, z) = player_xyz(&w);
    let press = pad_toward(&w, f32::from(tx - x), f32::from(tz - z));
    for _ in 0..30 {
        log.frame(&mut w, press);
    }
    log.frame(&mut w, 0);
    let world = &w.session().host.world;
    let heading = world.actors[world.player_actor_slot.expect("player") as usize]
        .move_state
        .render_26;
    if precise {
        assert_ne!(
            heading & 0x1FF,
            0,
            "the free-angle press did not leave the eight-way grid; the case is not exercised"
        );
    }
    log.frame(&mut w, mask(PadButton::Cross));
    (0..30).any(|_| {
        log.frame(&mut w, 0);
        let world = &w.session().host.world;
        world.dialog.inline.is_some() || world.dialog.current.is_some()
    })
}

/// The walk down to Tetsu: on the walk mesh the whole way, and his talk
/// opens on the press, under both movement decodes.
#[test]
fn the_walk_down_to_tetsu_stays_on_the_mesh_and_talks() {
    let Some(disc) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    for precise in [false, true] {
        assert!(
            walk_down_to_tetsu(&disc, precise),
            "precise {precise}: pressing toward Tetsu opened no talk"
        );
    }
}
