//! The field interact probe `FUN_801CF9F4` (PROT 0897) as the touch dispatch
//! calls it (`jal` at `0x801D0854`, extents `0x20`): crowds of actors around
//! the probe point, both axes at and either side of the box edge, coordinates
//! near the `i16` ends.
//!
//! The first test pins the rule rather than a port kernel: the box is the
//! port's (`FIELD_INTERACT_BOX_HALF`, strict on both sides, the probe point
//! wrapping as a halfword), and on overlapping boxes the **last** hit in
//! actor-list order wins, which `World::field_interact_probe_hit` follows by
//! ranking a hit by its placement index. The second holds the placed-object
//! box to `collision_footprint_offset` and the wall bit to
//! `World::field_tile_is_wall`.

use crate::common::{Rng, disc, scus_cpu};
use psx_retail_exec::{Stop, V0};

#[derive(Debug, Clone, Copy)]
struct ProbeActor {
    id: u8,
    x: i16,
    z: i16,
    half_x: i32,
    half_z: i32,
}

/// The walk's rule: every hit overwrites the caller's `+0x98` link
/// (`sw t3,0x98(t6)` at `0x801CFB40`), so the last one in list order stands.
fn interact_probe_hit(
    px: i16,
    pz: i16,
    actors: impl IntoIterator<Item = ProbeActor>,
) -> Option<u8> {
    let (px, pz) = (i32::from(px), i32::from(pz));
    let mut hit = None;
    for a in actors {
        let (cx, cz) = (i32::from(a.x), i32::from(a.z));
        if px < cx + a.half_x && cx - a.half_x < px && pz < cz + a.half_z && cz - a.half_z < pz {
            hit = Some(a.id);
        }
    }
    hit
}

const PROBE: u32 = 0x801C_F9F4;
const OVERLAY_BASE: u32 = 0x801C_E818;
const MAP_PTR: u32 = 0x1F80_03EC;
const MAP: u32 = 0x8014_0000;
const PLAYER: u32 = 0x8013_0000;
const HEAD: u32 = 0x8013_0800;
const ACTORS: u32 = 0x8013_1000;
const STRIDE: u32 = 0x100;
/// `sp` at entry: the fifth and sixth arguments sit at `+0x10` / `+0x14`.
const STACK: u32 = 0x801F_FF00;
const HALF: i32 = 0x40 + 0x20 - 0x18;

#[test]
fn the_interact_probe_talks_to_the_actor_retail_does() {
    differential!(prot(897, PROBE));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(897).expect("PROT 0897"));
    cpu.mem.wr32(MAP_PTR, MAP);
    let mut rng = Rng(0x5441_4C4B);
    let (mut overlapped, mut hits, mut misses) = (0, 0, 0);
    for round in 0..40_000 {
        // A cleared map: the trailing tile test reads it and finds no wall.
        for i in 0..0x80 {
            cpu.mem.wr32(MAP + 0x4000 + i * 4, 0);
        }
        let base: i32 = [0, 4000, -4000, 32700, -32700][rng.below(5) as usize];
        let px = (base + rng.below(200) as i32 - 100) as i16;
        let pz = (base + rng.below(200) as i32 - 100) as i16;
        let (dx, dz) = [(0i16, 64i16), (-64, 64), (-64, 0), (64, -64)][rng.below(4) as usize];
        cpu.mem.wr16(PLAYER + 0x14, px as u16);
        cpu.mem.wr16(PLAYER + 0x18, pz as u16);
        cpu.mem.wr32(PLAYER + 0x98, 0);
        let (qx, qz) = (px.wrapping_add(dx), pz.wrapping_sub(dz));
        let n = rng.below(6);
        let mut list = Vec::new();
        cpu.mem.wr32(HEAD, if n == 0 { 0 } else { ACTORS });
        for k in 0..n {
            let a = ACTORS + k * STRIDE;
            let near = |rng: &mut Rng, q: i16| {
                let off = match rng.below(3) {
                    0 => [HALF - 1, HALF, HALF + 1, -HALF + 1, -HALF, -HALF - 1]
                        [rng.below(6) as usize],
                    _ => rng.below(2 * HALF as u32 + 40) as i32 - HALF - 20,
                };
                (i32::from(q) + off) as i16
            };
            let (x, z) = (near(&mut rng, qx), near(&mut rng, qz));
            cpu.mem.wr32(a, if k + 1 == n { 0 } else { a + STRIDE });
            cpu.mem.wr32(a + 0x10, 0x0002_0000);
            cpu.mem.wr16(a + 0x14, x as u16);
            cpu.mem.wr16(a + 0x18, z as u16);
            list.push(ProbeActor {
                id: k as u8,
                x,
                z,
                half_x: HALF,
                half_z: HALF,
            });
        }
        cpu.mem.wr32(STACK + 0x10, 0x20);
        cpu.mem.wr32(STACK + 0x14, 0x20);
        assert_eq!(
            cpu.call(PROBE, &[PLAYER, HEAD, dx as u16 as u32, dz as u16 as u32]),
            Stop::Returned,
            "round {round}"
        );
        let bits = cpu.regs.r[V0];
        let link = cpu.mem.rd32(PLAYER + 0x98);
        let retail = (link != 0).then(|| ((link - ACTORS) / STRIDE) as u8);
        let port = interact_probe_hit(qx, qz, list.iter().copied());
        assert_eq!(retail, port, "round {round}: probe ({qx}, {qz}) {list:?}");
        assert_eq!(bits & 1 != 0, retail.is_some());
        let inside = list
            .iter()
            .filter(|a| interact_probe_hit(qx, qz, [**a]).is_some())
            .count();
        overlapped += i32::from(inside > 1);
        if retail.is_some() {
            hits += 1;
        } else {
            misses += 1;
        }
    }
    assert!(
        overlapped > 1000 && hits > 5000 && misses > 5000,
        "{overlapped} {hits} {misses}"
    );
}

/// The probe's other box class and its return word. An actor with neither
/// `0x20000` nor `0x1000000` in `+0x10` is a placed object: its box is
/// `0x40 + 0x10` either side of its position plus the footprint offset its
/// object record names (`+0x60` indexes the records at `*0x1F8003EC`; the
/// `+0x52 & 8` arm at `0x801CFAA4` takes the record's own offsets back out),
/// against `collision_footprint_offset`. An actor with a bit of `+0x10 & 3`
/// is passed over (`0x801CFA50`). Every hit overwrites the link; the word
/// returned ORs `1` for a hit whose actor carries `0x40020000` and `4` for
/// any other (`0x801CFB4C..0x801CFB60`), and `2` when the probe point's
/// quarter-tile wall nibble has its quadrant's bit (`0x801CFB6C..0x801CFC34`).
/// The caller posts a touch on bit `1` alone, to whatever the link holds
/// (`0x801D085C..0x801D086C`).
#[test]
fn the_probe_boxes_placed_objects_where_their_records_put_them() {
    differential!(prot(897, PROBE));
    use legaia_scene_formats::field_objects::{
        FLAG_COLLIDER_CORRECTION, ObjectRecord, collision_footprint_offset,
    };
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(897).expect("PROT 0897"));
    cpu.mem.wr32(MAP_PTR, MAP);
    /// The placed-object box (`World`'s `FIELD_PROP_BOX_HALF`).
    const OBJECT_HALF: i32 = 0x40 + 0x10;
    let mut world = legaia_engine_core::world::World::new();
    let mut rng = Rng(0x4F42_4A53);
    let (mut objects, mut corrected, mut skipped, mut walls, mut mixed, mut stolen) =
        (0u32, 0u32, 0u32, 0u32, 0u32, 0u32);
    for round in 0..40_000 {
        // The wall grid: quarter-tile nibbles at `MAP + 0x4000`, dealt.
        let mut grid = vec![0u8; 0x4000];
        if rng.below(2) == 0 {
            for b in grid.iter_mut() {
                *b = rng.next() as u8;
            }
        }
        cpu.mem.load(MAP + 0x4000, &grid);
        let base: i32 = [2000, 4000, 9000, 300][rng.below(4) as usize];
        let px = (base + rng.below(200) as i32 - 100) as i16;
        let pz = (base + rng.below(200) as i32 - 100) as i16;
        let (dx, dz) = [(0i16, 64i16), (-64, 64), (-64, 0), (64, -64)][rng.below(4) as usize];
        cpu.mem.wr16(PLAYER + 0x14, px as u16);
        cpu.mem.wr16(PLAYER + 0x18, pz as u16);
        cpu.mem.wr32(PLAYER + 0x98, 0);
        let (qx, qz) = (px.wrapping_add(dx), pz.wrapping_sub(dz));
        let n = 1 + rng.below(5);
        let mut records = vec![0u8; 0x20 * 8];
        cpu.mem.wr32(HEAD, ACTORS);
        // What the walk leaves: the link and the word's actor bits.
        let (mut link, mut bits) = (None, 0u32);
        let mut classes = 0u32;
        for k in 0..n {
            let a = ACTORS + k * STRIDE;
            let class = [0u32, 0, 0x4000_0000, 0x0002_0000, 0x0100_0000][rng.below(5) as usize];
            let hidden = if rng.below(8) == 0 {
                1 + rng.below(3)
            } else {
                0
            };
            let moving = class & 0x0102_0000 != 0;
            // The record: small offsets, the correction flag on a third.
            let r = &mut records[k as usize * 0x20..][..0x20];
            let x_off = rng.below(96) as i16 - 48;
            let z_off = rng.below(96) as i16 - 48;
            r[0..2].copy_from_slice(&x_off.to_le_bytes());
            r[4..6].copy_from_slice(&z_off.to_le_bytes());
            r[6] = (rng.below(3) as i8 - 1) as u8;
            r[7] = (rng.below(3) as i8 - 1) as u8;
            r[0xE] = (rng.below(9) as i8 - 4) as u8;
            r[0xF] = (rng.below(9) as i8 - 4) as u8;
            let correct = rng.below(3) == 0;
            let flags = if correct { FLAG_COLLIDER_CORRECTION } else { 0 };
            r[0x12..0x14].copy_from_slice(&flags.to_le_bytes());
            let rec = ObjectRecord::parse(&records, k as usize).expect("a record");
            let (ox, oz) = if moving {
                (0, 0)
            } else {
                collision_footprint_offset(&rec)
            };
            let half = if moving { HALF } else { OBJECT_HALF };
            // The box centre near the probe point, edges included.
            let near = |rng: &mut Rng, q: i16, off: i32| {
                let d = match rng.below(3) {
                    0 => [half - 1, half, half + 1, -half + 1, -half, -half - 1]
                        [rng.below(6) as usize],
                    _ => rng.below(2 * half as u32 + 40) as i32 - half - 20,
                };
                (i32::from(q) + d - off) as i16
            };
            let (x, z) = (near(&mut rng, qx, ox), near(&mut rng, qz, oz));
            cpu.mem.load(a, &[0u8; 0x100]);
            cpu.mem.wr32(a, if k + 1 == n { 0 } else { a + STRIDE });
            cpu.mem.wr32(a + 0x10, class | hidden);
            cpu.mem.wr16(a + 0x14, x as u16);
            cpu.mem.wr16(a + 0x18, z as u16);
            cpu.mem.wr16(a + 0x60, k as u16);
            // The spawner's copy of the record's flag word.
            cpu.mem.wr16(a + 0x52, flags);
            let (cx, cz) = (i32::from(x) + ox, i32::from(z) + oz);
            let (qx, qz) = (i32::from(qx), i32::from(qz));
            let inside = qx < cx + half && cx - half < qx && qz < cz + half && cz - half < qz;
            if hidden != 0 {
                skipped += u32::from(inside);
                continue;
            }
            if inside {
                link = Some(k);
                bits |= if class & 0x4002_0000 != 0 { 1 } else { 4 };
                classes |= 1 << u32::from(class & 0x4002_0000 != 0);
                objects += u32::from(!moving);
                corrected += u32::from(!moving && correct);
            }
        }
        cpu.mem.load(MAP, &records);
        cpu.mem.wr32(STACK + 0x10, 0x20);
        cpu.mem.wr32(STACK + 0x14, 0x20);
        assert_eq!(
            cpu.call(PROBE, &[PLAYER, HEAD, dx as i32 as u32, dz as i32 as u32]),
            Stop::Returned,
            "round {round}"
        );
        let word = cpu.regs.r[V0];
        let got = cpu.mem.rd32(PLAYER + 0x98);
        let got = (got != 0).then(|| (got - ACTORS) / STRIDE);
        let what = format!("round {round}: probe ({qx}, {qz})");
        assert_eq!(got, link, "{what}: the link");
        assert_eq!(word & 5, bits, "{what}: the actor bits");
        // The wall bit, by the port's quarter-tile read of the same grid.
        world.terrain.collision_grid = grid;
        let wall = world.field_tile_is_wall(qx, qz);
        assert_eq!(word & 2 != 0, wall, "{what}: the wall bit");
        walls += u32::from(wall);
        mixed += u32::from(classes == 3);
        // A touch-class hit earlier in the list and another class after
        // it: the word keeps bit 1 and the link is the later actor.
        if let Some(last) = link.filter(|_| bits & 1 != 0) {
            let a = ACTORS + last * STRIDE;
            stolen += u32::from(cpu.mem.rd32(a + 0x10) & 0x4002_0000 == 0);
        }
    }
    assert!(
        objects > 5000
            && corrected > 1500
            && skipped > 500
            && walls > 2000
            && mixed > 300
            && stolen > 100,
        "{objects} {corrected} {skipped} {walls} {mixed} {stolen}"
    );
}

/// The whole press, list against `World`: people and placed objects around
/// one probe point, in retail's list order (the partition-1 placements by
/// index, the placed objects after them), with the caller's rule over the
/// walk - a touch is posted only when the word carries bit `1`, and on the
/// link, the last actor boxed (`0x801D085C..0x801D086C`). Held to
/// `World::field_interact_link`: a placed object boxed after a person takes
/// the post from them, of the touch class or not; among objects the last
/// placed answers; an object alone answers only when it is of the touch
/// class; a touch-exempt object neither answers nor shadows.
#[test]
fn a_press_posts_on_the_last_actor_the_probe_boxed() {
    differential!(prot(897, PROBE));
    use legaia_engine_core::world::{FieldInteractLink, FieldPropCollider, World};
    use legaia_scene_formats::field_objects::{ObjectRecord, collision_footprint_offset};
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(897).expect("PROT 0897"));
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.load(MAP + 0x4000, &vec![0u8; 0x4000]);
    const OBJECT_HALF: i32 = 0x40 + 0x10;
    // The compass points of the caller's table `0x801F2254`, by the facing's
    // top three bits (`0x801D0810..0x801D0848`).
    let compass = |cpu: &mut psx_retail_exec::Cpu, sector: u32| {
        let at = 0x801F_2254 + sector * 4;
        (cpu.mem.rd16(at) as i16, cpu.mem.rd16(at + 2) as i16)
    };
    let mut rng = Rng(0x5052_4553);
    // a person alone, an object over a person, an object of the other class
    // over a person, an object of the touch class alone, the other class
    // alone (no post), the last of several objects
    let mut reached = [0u32; 6];
    for round in 0..40_000 {
        let mut w = World::new();
        let base: i32 = [2000, 4000, 9000, 300][rng.below(4) as usize];
        let px = (base + rng.below(200) as i32 - 100) as i16;
        let pz = (base + rng.below(200) as i32 - 100) as i16;
        // The retail facing, a `0x200` step; the port's heading is the
        // half-turn of it.
        let sector = rng.below(8);
        let (dx, dz) = compass(&mut cpu, sector);
        w.player_actor_slot = Some(0);
        w.actors[0].active = true;
        {
            let ms = &mut w.actors[0].move_state;
            ms.world_x = px;
            ms.world_z = pz;
            ms.render_26 = ((sector as i16) * 0x200 + 0x800) & 0xFFF;
        }
        cpu.mem.wr16(PLAYER + 0x14, px as u16);
        cpu.mem.wr16(PLAYER + 0x18, pz as u16);
        cpu.mem.wr32(PLAYER + 0x98, 0);
        let (qx, qz) = (px.wrapping_add(dx), pz.wrapping_sub(dz));
        let near = |rng: &mut Rng, q: i16, half: i32, off: i32| {
            let d = match rng.below(4) {
                0 => [half - 1, half, half + 1, -half + 1, -half, -half - 1][rng.below(6) as usize],
                1 => rng.below(2 * half as u32 + 400) as i32 - half - 200,
                _ => rng.below(2 * half as u32 + 40) as i32 - half - 20,
            };
            (i32::from(q) + d - off) as i16
        };
        // The list: people first, by slot.
        let people = rng.below(4);
        let objects = rng.below(4);
        let total = people + objects;
        cpu.mem.wr32(HEAD, if total == 0 { 0 } else { ACTORS });
        let mut next = 0u32;
        let mut link_actor = |cpu: &mut psx_retail_exec::Cpu, flags: u32, x: i16, z: i16| {
            let a = ACTORS + next * STRIDE;
            cpu.mem.load(a, &[0u8; 0x100]);
            cpu.mem
                .wr32(a, if next + 1 == total { 0 } else { a + STRIDE });
            cpu.mem.wr32(a + 0x10, flags);
            cpu.mem.wr16(a + 0x14, x as u16);
            cpu.mem.wr16(a + 0x18, z as u16);
            next += 1;
            a
        };
        let mut slots = Vec::new();
        for k in 0..people {
            let (x, z) = (near(&mut rng, qx, HALF, 0), near(&mut rng, qz, HALF, 0));
            link_actor(&mut cpu, 0x0002_0000, x, z);
            let slot = 10 + k as u8 * 3;
            w.npcs.positions.insert(slot, (x, z));
            slots.push(slot);
        }
        let mut records = vec![0u8; 0x20 * 8];
        let mut colliders = Vec::new();
        for k in 0..objects {
            let class = [0u32, 0, 0x4000_0000, 0x4000_0000, 0x0100_0000][rng.below(5) as usize];
            let hidden = if rng.below(8) == 0 {
                1 + rng.below(3)
            } else {
                0
            };
            let moving = class & 0x0102_0000 != 0;
            let r = &mut records[k as usize * 0x20..][..0x20];
            r[6] = (rng.below(3) as i8 - 1) as u8;
            r[7] = (rng.below(3) as i8 - 1) as u8;
            r[0xE] = (rng.below(9) as i8 - 4) as u8;
            r[0xF] = (rng.below(9) as i8 - 4) as u8;
            let rec = ObjectRecord::parse(&records, k as usize).expect("a record");
            let (ox, oz) = collision_footprint_offset(&rec);
            let (half, off) = if moving {
                (HALF, (0, 0))
            } else {
                (OBJECT_HALF, (ox, oz))
            };
            let (x, z) = (
                near(&mut rng, qx, half, off.0),
                near(&mut rng, qz, half, off.1),
            );
            let a = link_actor(&mut cpu, class | hidden, x, z);
            cpu.mem.wr16(a + 0x60, k as u16);
            colliders.push(FieldPropCollider {
                anchor: None,
                center: (i32::from(x) + ox, i32::from(z) + oz),
                live: (i32::from(x), i32::from(z)),
                moving_box: moving,
                interact: class & 0x4002_0000 != 0,
                solid: hidden == 0,
            });
        }
        cpu.mem.load(MAP, &records);
        w.props.colliders = colliders;
        cpu.mem.wr32(STACK + 0x10, 0x20);
        cpu.mem.wr32(STACK + 0x14, 0x20);
        assert_eq!(
            cpu.call(PROBE, &[PLAYER, HEAD, dx as i32 as u32, dz as i32 as u32]),
            Stop::Returned,
            "round {round}"
        );
        let word = cpu.regs.r[V0];
        let link = cpu.mem.rd32(PLAYER + 0x98);
        // The caller's rule: bit 1, then the link.
        let retail = (word & 1 != 0).then(|| (link - ACTORS) / STRIDE);
        let port = w.field_interact_link().map(|l| match l {
            FieldInteractLink::Placement { slot, .. } => slots
                .iter()
                .position(|&s| s == slot)
                .expect("a seated slot")
                as u32,
            FieldInteractLink::Object(i) => people + i as u32,
        });
        assert_eq!(
            port, retail,
            "round {round}: probe ({qx}, {qz}) word {word:#x}, {people} people {:?}",
            w.props.colliders
        );
        let person_boxed = w.field_interact_probe_hit().is_some();
        let boxed: Vec<&FieldPropCollider> = w
            .props
            .colliders
            .iter()
            .filter(|c| {
                let ((cx, cz), half) = if c.moving_box {
                    (c.live, HALF)
                } else {
                    (c.center, OBJECT_HALF)
                };
                c.solid && (i32::from(qx) - cx).abs() < half && (i32::from(qz) - cz).abs() < half
            })
            .collect();
        let arm = match (person_boxed, boxed.last()) {
            (true, None) => Some(0),
            (true, Some(c)) if c.interact => Some(1),
            (true, Some(_)) => Some(2),
            (false, Some(c)) if c.interact && boxed.len() == 1 => Some(3),
            (false, Some(_)) if boxed.iter().all(|c| !c.interact) => Some(4),
            (false, Some(_)) => Some(5),
            (false, None) => None,
        };
        if let Some(arm) = arm {
            reached[arm] += 1;
        }
    }
    assert!(reached.iter().all(|&n| n > 200), "arms reached {reached:?}");
}
