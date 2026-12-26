//! Every intra-scene doorway of the disc, walked in and back out under both
//! movement decodes.
//!
//! A doorway inside one scene is a pair of doors: the way in lands the party
//! beside the way out, and the way out lands it back on the doorstep. Either
//! member is a script door (a `.MAP` object whose bound MAN record moves the
//! player channel) or a map door (a kind-0 trigger tile behind the timed
//! warp); see `docs/subsystems/field-locomotion.md`, "Intra-scene doorways".
//!
//! The audit enumerates both classes in every town and field scene, pairs a
//! door with the door its landing faces when that door leads back to the
//! first one's doorstep, and for each pair:
//!
//! 1. seats the party on the doorstep (the return door's landing) and holds
//!    the straight pad line into the door, when the door stands on one;
//! 2. from the landing inside, holds the straight pad line to the return
//!    door and asserts the party is carried back out.
//!
//! Both legs run through the session's tick with the play hosts' collision
//! knobs, once under retail's 8-way pad decode and once under the free-angle
//! stick (`locomotion.precise_movement`). A leg that never moves the party
//! and runs no record is a miss, and a miss fails the test.
//!
//! Structural assertions only (tiles, coordinates). Skips and passes without
//! `LEGAIA_DISC_BIN` / `extracted/`.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use legaia_engine_field::field_regions::MAP_OBJECT_TRIGGER_BITS;
use legaia_engine_field::field_warp_tile::MOVEMENT_LOCK;
use legaia_engine_field::man_field_scripts::WalkTouchEvent;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

pub(super) fn extracted_dir() -> Option<PathBuf> {
    std::env::var_os("LEGAIA_DISC_BIN")?;
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// A session standing in `scene`'s field with the play hosts' collision
/// knobs and no random fights.
pub(super) fn field_session(extracted: &Path, scene: &str) -> Option<NativeSession> {
    let cfg = BootConfig {
        scene: scene.to_string(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(extracted, &cfg).ok()?;
    s.begin_new_game();
    s.enter_field_live(scene, &FieldLiveOpts::default()).ok()?;
    let w = &mut s.host.world;
    if w.mode != SceneMode::Field || w.player_actor_slot.is_none() {
        return None;
    }
    w.locomotion.leading_edge_wall_probes = true;
    w.locomotion.vertical_settle = true;
    w.npcs.solid = true;
    // The scene's own entry beat first: it seats the party where it likes.
    for t in 0..1200u32 {
        let w = &mut s.host.world;
        if w.mode != SceneMode::Field {
            return None;
        }
        let busy = w.cutscene_timeline_active();
        if !busy && t >= 60 {
            break;
        }
        w.input.set_pad(if busy && t.is_multiple_of(2) {
            PadButton::Cross.mask()
        } else {
            0
        });
        let _ = s.tick();
    }
    let w = &s.host.world;
    if w.mode != SceneMode::Field || w.cutscene_timeline_active() {
        return None;
    }
    Some(s)
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Class {
    Script,
    Map,
}

/// One door: where its contact is, where it lands, and what carries it.
#[derive(Clone, Copy, Debug)]
pub(super) struct Door {
    pub(super) class: Class,
    /// Contact-box centre (script door) or trigger tile centre (map door).
    pub(super) src: (i16, i16),
    pub(super) land: (i16, i16),
    /// Flat MAN record (script door) or the tile packed `z << 8 | x`.
    pub(super) id: usize,
}

pub(super) fn doors(s: &NativeSession) -> Vec<Door> {
    let w = &s.host.world;
    let mut out = Vec::new();
    for (slot, &(src, event)) in &w.props.walk_touch {
        if let WalkTouchEvent::PlayerMoveTo {
            world_x, world_z, ..
        } = event
            && let Some(&record) = w.props.walk_touch_records.get(slot)
        {
            out.push(Door {
                class: Class::Script,
                src,
                land: (world_x, world_z),
                id: record,
            });
        }
    }
    let label = w.active_scene_label.clone();
    if let Ok(scene) = legaia_engine_scene::scene::Scene::load(&s.host.index, &label)
        && let Ok((primary, fallback)) = scene.field_intra_scene_teleports(&s.host.index)
    {
        let mut seen = std::collections::BTreeSet::new();
        for tp in primary.iter().chain(&fallback) {
            if !seen.insert((tp.tile_x, tp.tile_z)) {
                continue;
            }
            // The crossing looks a tile up only behind its trigger-presence
            // bits (`cell & 0x600`, `FUN_801D1EC4` at `0x801D2140`); a record
            // on a tile without them is data retail never reaches.
            let cell = w
                .terrain
                .object_cells
                .get(usize::from(tp.tile_z) * 0x80 + usize::from(tp.tile_x))
                .copied()
                .unwrap_or(MAP_OBJECT_TRIGGER_BITS);
            if cell & MAP_OBJECT_TRIGGER_BITS == 0 {
                continue;
            }
            out.push(Door {
                class: Class::Map,
                src: (
                    i16::from(tp.tile_x) * 128 + 64,
                    i16::from(tp.tile_z) * 128 + 64,
                ),
                land: tp.dest_world(),
                id: usize::from(tp.tile_z) << 8 | usize::from(tp.tile_x),
            });
        }
    }
    out
}

/// The cardinal pad line from `from` to a door at `to`, when the door stands
/// on one: within [`REACH`] along one axis and inside the door's own width
/// across it. `0` = +Z, `1` = +X, `2` = -Z, `3` = -X.
fn pad_line(from: (i16, i16), to: (i16, i16), class: Class) -> Option<u8> {
    let (dx, dz) = (
        i32::from(to.0) - i32::from(from.0),
        i32::from(to.1) - i32::from(from.1),
    );
    // A script door's box is +-80 and the body probes reach +-32 to each
    // side; a map door is its tile.
    let width = match class {
        Class::Script => 80,
        Class::Map => 64,
    };
    if dx.abs() < width && dz.abs() <= REACH && dz != 0 {
        Some(if dz > 0 { 0 } else { 2 })
    } else if dz.abs() < width && dx.abs() <= REACH && dx != 0 {
        Some(if dx > 0 { 1 } else { 3 })
    } else {
        None
    }
}

/// How far along the pad line a landing may stand from the door it faces.
const REACH: i32 = 640;

pub(super) fn player(s: &NativeSession) -> (i16, i16) {
    let w = &s.host.world;
    let m = &w.actors[w.player_actor_slot.expect("player") as usize].move_state;
    (m.world_x, m.world_z)
}

pub(super) fn seat(s: &mut NativeSession, (x, z): (i16, i16)) {
    let w = &mut s.host.world;
    let slot = w.player_actor_slot.expect("player") as usize;
    let y = w.sample_field_floor_height(i32::from(x), i32::from(z)) as i16;
    let m = &mut w.actors[slot].move_state;
    m.world_x = x;
    m.world_y = y;
    m.world_z = z;
}

/// One tick with the pad line `dir` held: the D-pad under the 8-way decode,
/// the stick at full deflection under the free-angle one. The camera azimuth
/// is pinned to the identity so pad and world agree.
pub(super) fn hold(s: &mut NativeSession, dir: u8, precise: bool, confirm: bool) {
    let w = &mut s.host.world;
    w.locomotion.precise_movement = precise;
    w.locomotion.camera_azimuth = 0;
    let (stick, button) = match dir {
        0 => ((0, -127), PadButton::Up),
        1 => ((127, 0), PadButton::Right),
        2 => ((0, 127), PadButton::Down),
        _ => ((-127, 0), PadButton::Left),
    };
    let cross = if confirm { PadButton::Cross.mask() } else { 0 };
    if precise {
        w.input.set_lstick(stick);
        w.input.set_pad(cross);
    } else {
        w.input.set_lstick((0, 0));
        w.input.set_pad(button.mask() | cross);
    }
    let _ = s.tick();
}

/// What holds a party standing at `p` from stepping along pad line `dir`.
fn blocker(s: &NativeSession, p: (i16, i16), dir: u8) -> String {
    let w = &s.host.world;
    // The probes' own direction index: 0 = -Z, 1 = -X, 2 = +Z, 3 = +X.
    let d = [2usize, 3, 0, 1][usize::from(dir & 3)];
    let mut out = Vec::new();
    if w.field_npc_dir_blocked(p.0, p.1, d) {
        out.push("a placement's body".to_string());
    }
    if w.field_actor_dir_blocked(p.0, p.1, d) {
        let nearest = w
            .props
            .colliders
            .iter()
            .filter(|c| c.solid)
            .min_by_key(|c| {
                (c.center.0 - i32::from(p.0)).abs() + (c.center.1 - i32::from(p.1)).abs()
            })
            .and_then(|c| Some((c, w.props.bank.props.get(&c.anchor?)?)));
        out.push(match nearest {
            Some((c, prop)) => format!(
                "prop record {} at {:?}{}",
                prop.record,
                c.center,
                if prop.interact_gated() {
                    " (confirm-gated)"
                } else {
                    ""
                }
            ),
            None => "a prop".to_string(),
        });
    }
    if out.is_empty() && w.field_dir_blocked(p.0, p.1, d) {
        out.push("a wall".to_string());
    }
    if out.is_empty() {
        out.push("the pad hold".to_string());
    }
    out.join(" + ")
}

#[derive(Debug, PartialEq, Eq)]
enum Leg {
    /// The party was carried more than a tile in one tick, to here.
    Carried((i16, i16)),
    /// No carry, but a record took the frame on the way (a story-gated arm).
    Record,
    /// The party reached the door's contact and nothing happened; it stands
    /// here.
    Missed((i16, i16)),
    /// The party stopped here, short of the door's contact, held by this.
    Blocked((i16, i16), String),
}

/// Whether a party standing at `p` and walking pad line `dir` is in contact
/// with `door`: on a map door's tile, or with a leading body probe inside a
/// script door's box (64 ahead, +-32 across, box half-extent 80).
fn in_contact(p: (i16, i16), dir: u8, door: &Door) -> bool {
    let (dx, dz) = (
        i32::from(door.src.0) - i32::from(p.0),
        i32::from(door.src.1) - i32::from(p.1),
    );
    match door.class {
        Class::Map => p.0 >> 7 == door.src.0 >> 7 && p.1 >> 7 == door.src.1 >> 7,
        Class::Script => {
            let (along, across) = match dir {
                0 => (dz, dx),
                1 => (dx, dz),
                2 => (-dz, dx),
                _ => (-dx, dz),
            };
            along < 80 + 64 + 2 && across.abs() < 80 + 32
        }
    }
}

/// Hold the pad line until the party is carried or `ticks` run out. A record
/// that opens a box is paged on alternate ticks.
fn walk(s: &mut NativeSession, dir: u8, precise: bool, ticks: u32, door: &Door) -> Leg {
    let mut prev = player(s);
    let mut record = false;
    let mut reached = in_contact(prev, dir, door);
    let mut stalled = 0u32;
    let mut hopped = false;
    for t in 0..ticks {
        let busy = s.host.world.cutscene_timeline_active();
        let w = &s.host.world;
        // A record took the frame at the door: a timeline or a spawned
        // context holding the player once the party is in contact, or this
        // door's own record resumed by the touch post. A latch an earlier
        // door left does not count.
        let touched = door.class == Class::Script
            && w.props
                .active_walk_touch
                .and_then(|slot| w.props.walk_touch_records.get(&slot))
                .is_some_and(|&r| r == door.id);
        record |= touched || (reached && (busy || w.script_context_engages_player()));
        // Standing against something: the confirm press a player gives a
        // door that wants one, a tick in every thirty.
        let press = if busy {
            t.is_multiple_of(2)
        } else {
            stalled > 0 && stalled.is_multiple_of(30)
        };
        hold(s, dir, precise, press);
        if s.host.world.mode != SceneMode::Field {
            return Leg::Record;
        }
        let p = player(s);
        if (i32::from(p.0) - i32::from(prev.0)).abs() > 128
            || (i32::from(p.1) - i32::from(prev.1)).abs() > 128
        {
            return Leg::Carried(p);
        }
        reached |= in_contact(p, dir, door);
        // A step made under the movement lock with no record up is a ledge
        // hop's flight. The tile compare runs through it and spends the
        // crossing (`FUN_801D1EC4`, `0x801D214C..0x801D2158`), so a door
        // tile a hop lands on does not carry.
        let w = &s.host.world;
        hopped |= p != prev
            && !record
            && w.actors[w.player_actor_slot.expect("player") as usize]
                .move_state
                .flags
                & MOVEMENT_LOCK
                != 0;
        stalled = if p == prev { stalled + 1 } else { 0 };
        prev = p;
    }
    if record {
        Leg::Record
    } else if reached && hopped && door.class == Class::Map {
        Leg::Blocked(prev, "a ledge hop that spent the crossing".to_string())
    } else if reached {
        Leg::Missed(prev)
    } else {
        let by = blocker(s, prev, dir);
        Leg::Blocked(prev, by)
    }
}

/// Let an arrival's own record and the landing hold run out.
pub(super) fn settle(s: &mut NativeSession) {
    for t in 0..600u32 {
        let w = &mut s.host.world;
        let busy = w.cutscene_timeline_active();
        if !busy && t >= 45 {
            break;
        }
        w.input.set_lstick((0, 0));
        w.input.set_pad(if busy && t.is_multiple_of(2) {
            PadButton::Cross.mask()
        } else {
            0
        });
        let _ = s.tick();
    }
}

pub(super) fn near(a: (i16, i16), b: (i16, i16), r: i32) -> bool {
    (i32::from(a.0) - i32::from(b.0)).abs() <= r && (i32::from(a.1) - i32::from(b.1)).abs() <= r
}

/// A doorway: door `a` in, door `b` back out to `a`'s doorstep.
#[derive(Clone, Copy, Debug)]
pub(super) struct Pair {
    pub(super) a: Door,
    pub(super) b: Door,
    /// The pad line from `a`'s landing to `b`.
    pub(super) out_dir: u8,
    /// The pad line from `b`'s landing into `a`, when `a` stands on one.
    pub(super) in_dir: Option<u8>,
}

pub(super) fn pairs(doors: &[Door]) -> Vec<Pair> {
    let mut out: Vec<Pair> = Vec::new();
    for a in doors {
        for b in doors {
            if (a.class, a.id) == (b.class, b.id) {
                continue;
            }
            let Some(out_dir) = pad_line(a.land, b.src, b.class) else {
                continue;
            };
            // A landing on the return door's own tile is no straight line:
            // the landing stamps the tile, and only a step off and back on
            // crosses it.
            if b.class == Class::Map
                && a.land.0 >> 7 == b.src.0 >> 7
                && a.land.1 >> 7 == b.src.1 >> 7
            {
                continue;
            }
            // The way back leads to this door's doorstep.
            if !near(b.land, a.src, REACH) {
                continue;
            }
            // One pair a (door, return door): a wide doorway's several
            // objects share a record and a landing.
            if out
                .iter()
                .any(|p| (p.a.class, p.a.id, p.b.class, p.b.id) == (a.class, a.id, b.class, b.id))
            {
                continue;
            }
            // Of a wide return door's pieces, the one nearest the line.
            let b = *doors
                .iter()
                .filter(|d| (d.class, d.id) == (b.class, b.id))
                .filter(|d| pad_line(a.land, d.src, d.class) == Some(out_dir))
                .min_by_key(|d| {
                    (i32::from(d.src.0) - i32::from(a.land.0)).abs()
                        + (i32::from(d.src.1) - i32::from(a.land.1)).abs()
                })
                .unwrap_or(b);
            out.push(Pair {
                a: *a,
                b,
                out_dir,
                in_dir: pad_line(b.land, a.src, a.class),
            });
        }
    }
    out
}

#[derive(Default)]
struct Tally {
    pairs: usize,
    carried: usize,
    record: usize,
    blocked: Vec<String>,
    missed: Vec<String>,
}

/// Walk one pair under one decode. Returns the out leg.
fn run_pair(extracted: &Path, scene: &str, p: &Pair, precise: bool, log: &mut Vec<String>) -> Leg {
    let Some(mut s) = field_session(extracted, scene) else {
        return Leg::Record;
    };
    let mode = if precise { "precise" } else { "8-way" };
    // In through the door when it stands on a pad line from the doorstep, so
    // the way out is walked from the state an arrival leaves.
    let mut arrived = false;
    if let Some(d) = p.in_dir {
        seat(&mut s, p.b.land);
        settle(&mut s);
        if near(player(&s), p.b.land, 8) {
            match walk(&mut s, d, precise, 360, &p.a) {
                Leg::Carried(at) if near(at, p.a.land, 96) => arrived = true,
                other => log.push(format!(
                    "{scene} {mode}: in-leg {:?} {} from {:?} dir {d} -> {other:?} (want {:?})",
                    p.a.class, p.a.id, p.b.land, p.a.land
                )),
            }
        }
    }
    if !arrived {
        if s.host.world.mode != SceneMode::Field {
            return Leg::Record;
        }
        seat(&mut s, p.a.land);
    }
    settle(&mut s);
    if s.host.world.mode != SceneMode::Field {
        return Leg::Record;
    }
    walk(&mut s, p.out_dir, precise, 360, &p.b)
}

#[test]
fn every_doorway_leads_back_out_under_both_decodes() {
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or extracted/ missing");
        return;
    };
    let only = std::env::var("LEGAIA_DIAG_DOOR_AUDIT_SCENE").ok();
    let db = legaia_gamedata::Database::load();
    let scenes: Vec<String> = db
        .scene_names()
        .iter()
        .filter(|s| matches!(s.category.as_str(), "town" | "field"))
        .map(|s| s.id.clone())
        .filter(|s| only.as_ref().is_none_or(|o| o.split(',').any(|x| x == s)))
        .collect();
    assert!(
        !scenes.is_empty(),
        "the scene-name table lists field scenes"
    );
    let mut table: BTreeMap<String, [Tally; 2]> = BTreeMap::new();
    let mut log = Vec::new();
    let mut held: Vec<String> = Vec::new();
    for scene in &scenes {
        let Some(mut s) = field_session(&extracted, scene) else {
            continue;
        };
        let all = doors(&s);
        // `LEGAIA_DIAG_DOOR_AUDIT_MAP=x,z`: the wall sub-cells round a spot,
        // +Z up, `#` wall, `d` a door's contact centre, `l` a landing.
        if let Some((x, z)) = std::env::var("LEGAIA_DIAG_DOOR_AUDIT_MAP")
            .ok()
            .and_then(|v| {
                let (x, z) = v.split_once(',')?;
                Some((x.parse::<i32>().ok()?, z.parse::<i32>().ok()?))
            })
        {
            for sz in (z / 64 - 10..=z / 64 + 10).rev() {
                let row: String = (x / 64 - 14..=x / 64 + 14)
                    .map(|sx| {
                        let at =
                            |p: (i16, i16)| i32::from(p.0) >> 6 == sx && i32::from(p.1) >> 6 == sz;
                        if all.iter().any(|d| at(d.src)) {
                            'd'
                        } else if all.iter().any(|d| at(d.land)) {
                            'l'
                        } else if s
                            .host
                            .world
                            .field_tile_is_wall((sx * 64 + 32) as i16, (sz * 64 + 32) as i16)
                        {
                            '#'
                        } else {
                            '.'
                        }
                    })
                    .collect();
                println!("{:>6} {row}", sz * 64);
            }
        }
        // A scene a new game cannot walk (a story state that holds the pad)
        // is listed, not walked.
        let ps = pairs(&all);
        let seats: Vec<(i16, i16)> = std::iter::once(player(&s))
            .chain(ps.iter().take(6).map(|p| p.a.land))
            .collect();
        let walks = seats.iter().any(|&at| {
            seat(&mut s, at);
            (0..4u8).any(|d| {
                (0..16).any(|_| {
                    hold(&mut s, d, false, false);
                    s.host.world.mode != SceneMode::Field || !near(player(&s), at, 0)
                })
            })
        });
        drop(s);
        if !walks {
            if !ps.is_empty() {
                held.push(scene.clone());
            }
            continue;
        }
        if ps.is_empty() {
            continue;
        }
        let row = table.entry(scene.clone()).or_default();
        for p in &ps {
            for (k, precise) in [false, true].into_iter().enumerate() {
                let t = &mut row[k];
                t.pairs += 1;
                match run_pair(&extracted, scene, p, precise, &mut log) {
                    Leg::Carried(at) if near(at, p.b.land, 96) || near(at, p.a.src, REACH) => {
                        t.carried += 1
                    }
                    Leg::Carried(at) => t.blocked.push(format!(
                        "{:?} {} at {:?} from {:?} dir {}: another door on the line carried the party to {at:?}",
                        p.b.class, p.b.id, p.b.src, p.a.land, p.out_dir
                    )),
                    Leg::Record => t.record += 1,
                    Leg::Blocked(at, by) => t.blocked.push(format!(
                        "{:?} {} at {:?} from {:?} dir {}: stopped at {at:?} by {by}",
                        p.b.class, p.b.id, p.b.src, p.a.land, p.out_dir
                    )),
                    Leg::Missed(at) => t.missed.push(format!(
                        "{:?} {} at {:?} from {:?} dir {} (in {:?} {} at {:?}): the party reached the door and stands at {at:?}, want {:?}",
                        p.b.class, p.b.id, p.b.src, p.a.land, p.out_dir,
                        p.a.class, p.a.id, p.a.src, p.b.land
                    )),
                }
            }
        }
    }
    println!(
        "scene        doorways  8-way out/record/blocked/miss  precise out/record/blocked/miss"
    );
    let mut misses = Vec::new();
    let mut blocked = Vec::new();
    for (scene, [r, p]) in &table {
        println!(
            "{scene:<12} {:>8}  {:>5}/{}/{}/{}  {:>5}/{}/{}/{}",
            r.pairs,
            r.carried,
            r.record,
            r.blocked.len(),
            r.missed.len(),
            p.carried,
            p.record,
            p.blocked.len(),
            p.missed.len()
        );
        for (mode, t) in [("8-way", r), ("precise", p)] {
            for m in &t.missed {
                misses.push(format!("{scene} {mode}: {m}"));
            }
            for m in &t.blocked {
                blocked.push(format!("{scene} {mode}: {m}"));
            }
        }
    }
    println!("pad held on a new game (not walked): {held:?}");
    for b in &blocked {
        println!("blocked: {b}");
    }
    for l in &log {
        println!("note: {l}");
    }
    let walked: usize = table.values().map(|r| r[0].carried).sum();
    if only.is_none() {
        assert!(walked > 20, "the audit walked {walked} doorways");
    }
    assert!(
        misses.is_empty(),
        "{} doorway legs never carried the party:\n{}",
        misses.len(),
        misses.join("\n")
    );
}
