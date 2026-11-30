//! The action effect script stepper `FUN_801DEA50` against `step_effect_script`:
//! generated records at every frame gate, with the direct and table forms, the
//! offset scale and facing rotation, the terminator's move-power pick and the
//! launch point. The two spawners are hooked and their positions compared in
//! order; an actor mid-tween is out of scope.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_effects::action_effect_script::{
    EffectScriptActor, FOLLOW_HANDLE_CODES, RECORD_BASE, RECORD_STRIDE, TABLE_ART_SLOT,
    TABLE_CLUT_GATE, follow_reseat, step_effect_script, table_effect_code,
};
use legaia_engine_system::rotation_lut::retail_rotation_lut;
use psx_retail_exec::{A0, A1, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const STEP: u32 = 0x801D_EA50;
const DIRECT: u32 = 0x801D_FDF0;
const TABLE: u32 = 0x8005_0ED4;
const APPROACH: u32 = 0x801D_F570;
const BEARING: u32 = 0x8001_9B28;
const MOVE_IMAGE: u32 = 0x8005_8490;
const OVERLAY_BASE: u32 = 0x801C_E818;
const MOVE_MAP: u32 = 0x801F_4E64;
const POWER_TABLE: u32 = 0x801F_4F5C;
const CTX_PTR: u32 = 0x8007_BD24;
const CTX: u32 = 0x8012_0000;
const ACTORS: u32 = 0x801C_9370;
const ACTOR: u32 = 0x8013_0000;
const NODE: u32 = 0x8014_0000;
const SCRIPT: u32 = 0x8015_0000;
const SIN_PTR: u32 = 0x8007_B81C;
const COS_PTR: u32 = 0x8007_B7F8;
const SIN: u32 = 0x8016_0000;
const COS: u32 = 0x8016_4000;

#[derive(Clone, Copy, PartialEq, Debug)]
enum Call {
    Direct(i16, i16, i16),
    /// The position, then the prototype pointer `a2` and the scale `a3`.
    Table(i16, i16, i16, u32, i16),
    /// The CLUT stage's `MoveImage` source x.
    Clut(u16),
}

#[test]
fn the_effect_stepper_is_retails() {
    differential!(prot(898, STEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let lut = retail_rotation_lut();
    let overlay = disc.read_entry(898).expect("PROT 0898");
    let aux = legaia_game_tables::move_power::EffectAuxTables::parse(&overlay).expect("aux tables");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    let map: Vec<u8> = cpu.mem.read(MOVE_MAP, 0x100);
    cpu.mem.wr32(CTX_PTR, CTX);
    cpu.mem.wr32(SIN_PTR, SIN);
    cpu.mem.wr32(COS_PTR, COS);
    use legaia_engine_system::rotation_lut::RotationLut;
    for a in 0..0x1000 {
        cpu.mem.wr16(SIN + a as u32 * 2, lut.b(a) as u16);
        cpu.mem.wr16(COS + a as u32 * 2, lut.a(a) as u16);
    }
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        cpu.mem.wr32(ACTOR + s * 0x400 + 0x22C, NODE + s * 0x100);
        cpu.mem.wr16(ACTOR + s * 0x400 + 0x14C, 0);
    }
    // The approach clamp `FUN_801DF570` runs live for the `0x93` / `0x84`
    // records (its own differential is `approach_clamp`); the bearing it
    // takes is the port's `bearing_12bit_approx`, as everywhere it is
    // compared.
    cpu.hook(BEARING, |r, _| {
        r.r[2] = u32::from(
            legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
                r.r[4] as i16,
                r.r[5] as i16,
                r.r[6] as i16,
                r.r[7] as i16,
            ),
        );
    });
    let calls: Rc<RefCell<Vec<Call>>> = Rc::default();
    {
        let c = calls.clone();
        cpu.hook(MOVE_IMAGE, move |r, m| {
            c.borrow_mut().push(Call::Clut(m.rd16(r.r[A0])));
        });
        let c = calls.clone();
        cpu.hook(DIRECT, move |r, m| {
            let a = r.r[A1];
            c.borrow_mut().push(Call::Direct(
                m.rd16(a) as i16,
                m.rd16(a + 2) as i16,
                m.rd16(a + 4) as i16,
            ));
        });
        let c = calls.clone();
        cpu.hook(TABLE, move |r, m| {
            let a = r.r[A0];
            c.borrow_mut().push(Call::Table(
                m.rd16(a) as i16,
                m.rd16(a + 2) as i16,
                m.rd16(a + 4) as i16,
                r.r[6],
                r.r[7] as i16,
            ));
            r.r[2] = 0;
        });
    }
    let mut rng = Rng(0x4546_4658);
    let (mut spawned, mut terminators, mut failures) = (0u32, 0u32, Vec::new());
    let (mut substituted, mut clamped) = (0u32, 0u32);
    for round in 0..50_000 {
        let n = 1 + rng.below(8) as usize;
        // The scope byte first: a single target (`3`) lets the clamped
        // records run against its seat pair.
        let scope = [3u8, 8, 9, 0xFF][rng.below(4) as usize];
        let mut block = vec![0u8; RECORD_BASE + 8 * RECORD_STRIDE];
        for i in 0..n {
            let o = RECORD_BASE + i * RECORD_STRIDE;
            let frame = 1 + rng.below(14) as u8;
            let effect = match rng.below(8) {
                0 => 0x7F,
                1 => 0xFF,
                2 => 0x80 | rng.below(0x70) as u8,
                _ => rng.below(0x40) as u8,
            };
            let effect = match rng.below(10) {
                0 if scope == 3 => [0x84, 0x93][rng.below(2) as usize],
                _ if matches!(effect, 0x84 | 0x93) && scope != 3 => 0x85,
                _ => effect,
            };
            clamped += u32::from(matches!(effect, 0x84 | 0x93));
            let mut c = || (rng.below(0x801) as i32 - 0x400) as i16;
            let (x, y, z) = (c(), c(), c());
            block[o] = frame;
            block[o + 1] = effect;
            block[o + 2..o + 4].copy_from_slice(&x.to_le_bytes());
            block[o + 4..o + 6].copy_from_slice(&y.to_le_bytes());
            block[o + 6..o + 8].copy_from_slice(&z.to_le_bytes());
        }
        let cursor = rng.below(n as u32 + 1) as u8;
        let frame = rng.below(0x12) as u8;
        let slot = rng.below(4);
        let scale = 0x800 + rng.below(0x1000) as u16;
        let facing = rng.below(0x1000) as u16;
        let world = (
            rng.below(0x801) as i16 - 0x400,
            -(rng.below(0x100) as i16),
            rng.below(0x801) as i16 - 0x400,
        );
        let action = 1 + rng.below(0x60) as u8;
        let target = ACTOR + 3 * 0x400;
        let seat = (
            rng.below(0x801) as i16 - 0x400,
            rng.below(0x801) as i16 - 0x400,
        );
        cpu.mem.wr8(CTX + 0x13, slot as u8);
        cpu.mem.wr32(CTX + 0x1028, 0);
        for slot in 0..4u32 {
            cpu.mem.wr8(CTX + 0x24E + slot, 0);
            for b in 0..8 {
                cpu.mem.wr8(CTX + 0x1144 + slot * 8 + b, 0x5A);
            }
        }
        let a = ACTOR + slot * 0x400;
        cpu.mem.wr8(a + 0x1F5, cursor);
        // `+0x1DC` bit `0x8` (the death arm's latch) on one round in
        // sixteen: the walk leaves at its first record (`0x801DECDC`).
        let suppressed = rng.below(16) == 0;
        cpu.mem.wr8(a + 0x1DC, if suppressed { 0x08 } else { 0 });
        // The committed anim: now and then the art slot, which turns a
        // table-form code `0` into `9`.
        let anim = if rng.below(4) == 0 { TABLE_ART_SLOT } else { 1 };
        cpu.mem.wr8(a + 0x1D9, anim);
        cpu.mem.wr16(a + 0x34, world.0 as u16);
        cpu.mem.wr16(a + 0x36, world.1 as u16);
        cpu.mem.wr16(a + 0x38, world.2 as u16);
        cpu.mem.wr16(a + 0x46, facing);
        cpu.mem.wr16(target + 0x3C, seat.0 as u16);
        cpu.mem.wr16(target + 0x40, seat.1 as u16);
        cpu.mem.wr8(a + 0x1DF, action);
        cpu.mem.wr8(a + 0x1DD, scope);
        cpu.mem.wr16(NODE + slot * 0x100 + 0x72, scale);
        cpu.mem.wr16(NODE + slot * 0x100 + 0x58, 0x80);
        cpu.mem.load(SCRIPT, &block);
        calls.borrow_mut().clear();
        cpu.mem.wr32(CTX + 0x1014, POWER_TABLE);
        assert_eq!(
            cpu.call(STEP, &[slot, SCRIPT, u32::from(frame)]),
            Stop::Returned,
            "round {round}"
        );

        let actor = EffectScriptActor {
            cursor,
            facing,
            world: (i32::from(world.0), i32::from(world.1), i32::from(world.2)),
            scale,
            scope,
            action,
            suppressed,
            approach: (scope == 3).then(|| {
                // The target's seat pair, read after the attacker's live
                // pair is written (slot 3 is its own target).
                let mut t = |o| cpu.mem.rd16(target + o) as i16;
                legaia_engine_battle_vm::battle_approach::ApproachPose {
                    x: world.0,
                    z: world.2,
                    ref_x: t(0x3C),
                    ref_z: t(0x40),
                }
            }),
        };
        let step = step_effect_script(lut, &block, actor, frame, &map);
        let retail_cursor = cpu.mem.rd8(a + 0x1F5);
        // The CLUT stages, in order, against the drain's gate over the
        // substituted codes; the spawns go on without them.
        let all = calls.borrow().clone();
        let cluts: Vec<u16> = all
            .iter()
            .filter_map(|c| match c {
                Call::Clut(x) => Some(*x),
                _ => None,
            })
            .collect();
        let mut got = all
            .into_iter()
            .filter(|c| !matches!(c, Call::Clut(_)))
            .collect::<Vec<_>>()
            .into_iter();
        let mut port_cluts = Vec::new();
        let mut wrong = None;
        if retail_cursor != step.cursor {
            wrong = Some(format!(
                "cursor retail {retail_cursor} port {}",
                step.cursor
            ));
        }
        let mut spawns = step.spawns.iter();
        for i in usize::from(cursor)..usize::from(step.cursor) {
            let effect = block[RECORD_BASE + i * RECORD_STRIDE + 1];
            if effect & 0x7F == 0x7F {
                // A table-form terminator walks its move-power record's
                // zero-ended effect list at `+0xE`, one spawn each.
                if effect == 0x7F
                    && let Some(off) = step.move_power_offset
                {
                    let mut k = POWER_TABLE + off as u32 + 0xE;
                    while cpu.mem.rd8(k) != 0 {
                        // Each list entry's own CLUT stage, as the drain
                        // gates the flight spawns it queues.
                        let byte = cpu.mem.rd8(k);
                        if byte & 0x80 == 0
                            && byte < TABLE_CLUT_GATE
                            && let Some(x) = aux.effect_clut_x(byte).filter(|&x| x != 0)
                        {
                            port_cluts.push(u16::from(x));
                        }
                        got.next();
                        k += 1;
                    }
                }
                continue;
            }
            let Some(s) = spawns.next() else { break };
            spawned += 1;
            let want = (s.at.0 as i16, s.at.1 as i16, s.at.2 as i16);
            let next = got.next();
            let code = table_effect_code(s.effect & 0x7F, anim);
            let (kind_ok, pos) = match next {
                Some(Call::Direct(x, y, z)) => (s.direct, (x, y, z)),
                Some(Call::Table(x, y, z, proto, scale_arg)) => {
                    // The prototype and the scale the substituted code picks.
                    let want_proto = aux.effect_proto(code).unwrap_or(0);
                    let want_scale = s.table_scale as i16;
                    if (proto, scale_arg) != (want_proto, want_scale) {
                        wrong = Some(format!(
                            "table spawn at cursor {} code {code:#x}: retail proto {proto:#x} scale \
                             {scale_arg:#x} port {want_proto:#x} {want_scale:#x}",
                            s.cursor
                        ));
                    }
                    (!s.direct, (x, y, z))
                }
                _ => (false, (0, 0, 0)),
            };
            if !s.direct
                && code < TABLE_CLUT_GATE
                && let Some(x) = aux.effect_clut_x(code).filter(|&x| x != 0)
            {
                port_cluts.push(u16::from(x));
            }
            substituted += u32::from(!s.direct && code != s.effect & 0x7F);
            if !kind_ok || pos != want {
                wrong = Some(format!(
                    "spawn at cursor {}: retail {next:?} port {:?} direct {}",
                    s.cursor, want, s.direct
                ));
                break;
            }
            // Floor part, scale-arm twin and flame calls each take their own
            // spawn on retail's side: skip what the same record adds.
            let e = s.effect & 0x7F;
            if s.direct && (0x81..=0x83).contains(&(0x80 | e)) {
                got.next();
            }
            if !s.direct && (4..=6).contains(&e) {
                got.next();
                got.next();
            }
        }
        if cluts != port_cluts && wrong.is_none() {
            wrong = Some(format!(
                "CLUT stages retail {cluts:x?} port {port_cluts:x?}"
            ));
        }
        if let Some(launch) = step.launch {
            terminators += 1;
            let want = (launch.0 as i16, launch.1 as i16, launch.2 as i16);
            // The seed loop (`0x801DF294..0x801DF2DC`) raises all four
            // homing slots' `+0x24E` byte and copies the launch quad into
            // each `+0x1144 + slot * 8`.
            for slot in 0..4u32 {
                let q = CTX + 0x1144 + slot * 8;
                let seeded = (
                    cpu.mem.rd16(q) as i16,
                    cpu.mem.rd16(q + 2) as i16,
                    cpu.mem.rd16(q + 4) as i16,
                );
                let raised = cpu.mem.rd8(CTX + 0x24E + slot);
                if (seeded, raised) != (want, 1) && wrong.is_none() {
                    wrong = Some(format!(
                        "homing slot {slot}: retail launch {seeded:?} raised {raised} port {want:?}"
                    ));
                }
            }
            let retail_launch = (
                cpu.mem.rd16(CTX + 0x1144) as i16,
                cpu.mem.rd16(CTX + 0x1146) as i16,
                cpu.mem.rd16(CTX + 0x1148) as i16,
            );
            let retail_off = cpu.mem.rd32(CTX + 0x1014).wrapping_sub(POWER_TABLE) as usize;
            if retail_launch != want || Some(retail_off) != step.move_power_offset {
                wrong = Some(format!(
                    "terminator: retail {retail_launch:?} off {retail_off:#x} \
                     port {want:?} {:x?}",
                    step.move_power_offset
                ));
            }
        }
        if let Some(w) = wrong
            && failures.len() < 14
        {
            failures.push(format!(
                "round {round} cursor {cursor} frame {frame} action {action:#x} n {n}: {w}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        spawned > 30_000 && terminators > 3000 && substituted > 100 && clamped > 3000,
        "{spawned} {terminators} {substituted} {clamped}"
    );
}

/// The stepper's follow handle `ctx[+0x1028]` against `follow_reseat` and the
/// port's install rule: the prologue (`0x801DEA50..0x801DEBEC`) drops a
/// retired handle and re-seats a live one at the active actor; the table arm
/// (`0x801DF198..0x801DF1E8`) makes a follow code's spawn the handle and
/// stashes the record's raw legs at `ctx[+0x1184..+0x1188]`.
#[test]
fn the_effect_stepper_follow_handle_is_retails() {
    differential!(prot(898, STEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const HANDLE: u32 = 0x8017_0000;
    const SPAWNED: u32 = 0x8017_1000;
    let lut = retail_rotation_lut();
    let overlay = disc.read_entry(898).expect("PROT 0898");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.mem.wr32(CTX_PTR, CTX);
    cpu.mem.wr32(SIN_PTR, SIN);
    cpu.mem.wr32(COS_PTR, COS);
    use legaia_engine_system::rotation_lut::RotationLut;
    for a in 0..0x1000 {
        cpu.mem.wr16(SIN + a as u32 * 2, lut.b(a) as u16);
        cpu.mem.wr16(COS + a as u32 * 2, lut.a(a) as u16);
    }
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        cpu.mem.wr32(ACTOR + s * 0x400 + 0x22C, NODE + s * 0x100);
        cpu.mem.wr16(NODE + s * 0x100 + 0x72, 0x1000);
    }
    cpu.stub(APPROACH, 0);
    cpu.stub(BEARING, 0);
    cpu.stub(MOVE_IMAGE, 0);
    cpu.stub(DIRECT, 0);
    cpu.hook(TABLE, |r, _| r.r[2] = SPAWNED);
    let mut rng = Rng(0x464F_4C4C);
    let (mut reseated, mut dropped, mut installed, mut failures) = (0u32, 0u32, 0u32, Vec::new());
    for round in 0..20_000 {
        let slot = rng.below(4);
        let active = if rng.below(4) == 0 {
            (slot + 1) % 4
        } else {
            slot
        };
        let retired = rng.below(5) == 0;
        let c = |rng: &mut Rng| (rng.below(0x801) as i32 - 0x400) as i16;
        let legs = [c(&mut rng), c(&mut rng), c(&mut rng)];
        let world = (c(&mut rng), c(&mut rng), c(&mut rng));
        let facing = rng.below(0x1000) as u16;
        // One table record now and then, its code a follow code or not.
        let code = match rng.below(4) {
            0 => FOLLOW_HANDLE_CODES[rng.below(3) as usize],
            1 => rng.below(0x30) as u8,
            _ => 0,
        };
        let rec_legs = [c(&mut rng), c(&mut rng), c(&mut rng)];
        let mut block = vec![0u8; RECORD_BASE + 2 * RECORD_STRIDE];
        if code != 0 {
            let o = RECORD_BASE;
            block[o] = 1;
            block[o + 1] = code;
            for (k, v) in rec_legs.iter().enumerate() {
                block[o + 2 + 2 * k..o + 4 + 2 * k].copy_from_slice(&v.to_le_bytes());
            }
        }
        cpu.mem.load(SCRIPT, &block);
        cpu.mem.wr8(CTX + 0x13, active as u8);
        cpu.mem.wr8(CTX + 0x263, 0);
        cpu.mem.wr32(CTX + 0x1028, HANDLE);
        cpu.mem.wr16(CTX + 0x1184, legs[0] as u16);
        cpu.mem.wr16(CTX + 0x1186, legs[1] as u16);
        cpu.mem.wr16(CTX + 0x1188, legs[2] as u16);
        cpu.mem.wr32(HANDLE + 0x10, if retired { 0x8 } else { 0 });
        for o in [0x14, 0x16, 0x18] {
            cpu.mem.wr16(HANDLE + o, 0x5A5A);
        }
        let a = ACTOR + slot * 0x400;
        cpu.mem.wr8(a + 0x1F5, 0);
        cpu.mem.wr8(a + 0x1D9, 1);
        cpu.mem.wr16(a + 0x34, world.0 as u16);
        cpu.mem.wr16(a + 0x36, world.1 as u16);
        cpu.mem.wr16(a + 0x38, world.2 as u16);
        cpu.mem.wr16(a + 0x46, facing);
        assert_eq!(
            cpu.call(STEP, &[slot, SCRIPT, 2]),
            Stop::Returned,
            "round {round}"
        );

        let handle = cpu.mem.rd32(CTX + 0x1028);
        let pos = [
            cpu.mem.rd16(HANDLE + 0x14) as i16,
            cpu.mem.rd16(HANDLE + 0x16) as i16,
            cpu.mem.rd16(HANDLE + 0x18) as i16,
        ];
        let stashed = [
            cpu.mem.rd16(CTX + 0x1184) as i16,
            cpu.mem.rd16(CTX + 0x1186) as i16,
            cpu.mem.rd16(CTX + 0x1188) as i16,
        ];
        // The port: a retired handle drops; a live one re-seats when the
        // stepped actor is the active one; a follow code's spawn replaces
        // it with the record's raw legs.
        let world32 = (i32::from(world.0), i32::from(world.1), i32::from(world.2));
        let follow = FOLLOW_HANDLE_CODES.contains(&code);
        let want_pos = if !retired && slot == active {
            follow_reseat(lut, world32, facing, legs)
        } else {
            [0x5A5A; 3]
        };
        let (want_handle, want_legs) = if follow {
            (SPAWNED, rec_legs)
        } else if retired {
            (0, legs)
        } else {
            (HANDLE, legs)
        };
        reseated += u32::from(!retired && slot == active);
        dropped += u32::from(retired && !follow);
        installed += u32::from(follow);
        if (pos, handle, stashed) != (want_pos, want_handle, want_legs) && failures.len() < 14 {
            failures.push(format!(
                "round {round} slot {slot} active {active} retired {retired} code {code:#x}: \
                 retail {pos:?} {handle:#x} {stashed:?} port {want_pos:?} {want_handle:#x} \
                 {want_legs:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        reseated > 5000 && dropped > 2000 && installed > 2000,
        "{reseated} {dropped} {installed}"
    );
}

/// The terminator's homing seed and `+0x0E` launch run (`0x801DF248..
/// 0x801DF508`) run from a seated `World`: party and monster seats, live and
/// felled, the caster and the context's active actor apart now and then,
/// every scope the action reaches (one seat, the party side `8`, the monster
/// side `9`). Retail steps the script with the bearing `FUN_80019B28` live;
/// the port steps it through `World::drive_step_actor_effect_script`.
/// Compared whole per slot: the phase `+0x24E`, the launch quad `+0x1144`,
/// the child byte `+0x252` (retail seat plus one, against the engine actor's
/// seat) and, on a slot with a child, the bearing `+0x1166`; then the
/// installed record `+0x1014` and its counter `+0x6C6`, and the launch run's
/// spawns in order (form, code, position, heading).
#[test]
fn the_terminator_seeds_the_worlds_homing_slots() {
    use legaia_engine_battle_vm::battle_slot::SeatMap;
    use legaia_engine_core::world::World;
    differential!(prot(898, STEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let lut = retail_rotation_lut();
    let overlay = disc.read_entry(898).expect("PROT 0898");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.mem.wr32(CTX_PTR, CTX);
    cpu.mem.wr32(SIN_PTR, SIN);
    cpu.mem.wr32(COS_PTR, COS);
    use legaia_engine_system::rotation_lut::RotationLut;
    for a in 0..0x1000 {
        cpu.mem.wr16(SIN + a as u32 * 2, lut.b(a) as u16);
        cpu.mem.wr16(COS + a as u32 * 2, lut.a(a) as u16);
    }
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        cpu.mem.wr32(ACTOR + s * 0x400 + 0x22C, NODE + s * 0x100);
    }
    // (direct, code or prototype, position, heading)
    type Spawn = (bool, u32, [i16; 3], i16);
    let spawns: Rc<RefCell<Vec<Spawn>>> = Rc::default();
    {
        let s = spawns.clone();
        cpu.hook(DIRECT, move |r, m| {
            let a = r.r[A1];
            let pos = [m.rd16(a) as i16, m.rd16(a + 2) as i16, m.rd16(a + 4) as i16];
            s.borrow_mut()
                .push((true, r.r[4] & 0xFF, pos, r.r[6] as i16));
        });
        let s = spawns.clone();
        cpu.hook(TABLE, move |r, m| {
            let a = r.r[A0];
            let pos = [m.rd16(a) as i16, m.rd16(a + 2) as i16, m.rd16(a + 4) as i16];
            // A table spawn is keyed by its prototype (`0x801F6324 + code * 4`).
            s.borrow_mut().push((false, r.r[6], pos, 0));
            r.r[2] = 0;
        });
    }
    cpu.stub(MOVE_IMAGE, 0);
    let protos: Vec<u32> = (0..0x80u32)
        .map(|c| cpu.mem.rd32(0x801F_6324 + c * 4))
        .collect();
    let catalog = legaia_engine_battle::move_power::MovePowerCatalog::from_overlay_0898(&overlay);
    let mut rng = Rng(0x484F_5345);
    let mut failures: Vec<String> = Vec::new();
    let (mut seeded, mut aimed, mut skipped_dead, mut skipped_active, mut runs) =
        (0u32, 0u32, 0u32, 0u32, 0u32);
    for round in 0..20_000 {
        let party = 1 + rng.below(3) as u8;
        let monsters = 1 + rng.below(4) as u8;
        let seats = SeatMap::new(party);
        let count = party + monsters;
        let caster = rng.below(u32::from(count)) as u8;
        let active = if rng.below(4) == 0 {
            rng.below(u32::from(count)) as u8
        } else {
            caster
        };
        let retail_of = |e: u8| seats.retail(e).get();
        // The scope: one seat (an engine actor; retail holds its seat), or a
        // side.
        let (scope_engine, scope_retail) = match rng.below(3) {
            0 => {
                let t = rng.below(u32::from(count)) as u8;
                (t, retail_of(t))
            }
            1 => (8, 8),
            _ => (9, 9),
        };
        let action = 1 + rng.below(0x60) as u8;
        let terminator = [0x7Fu8, 0xFF][rng.below(2) as usize];
        let mut block = vec![0u8; RECORD_BASE + 2 * RECORD_STRIDE];
        let c = |rng: &mut Rng| (rng.below(0x401) as i32 - 0x200) as i16;
        block[RECORD_BASE] = 1;
        block[RECORD_BASE + 1] = terminator;
        for k in 0..3 {
            let v = c(&mut rng);
            block[RECORD_BASE + 2 + 2 * k..RECORD_BASE + 4 + 2 * k]
                .copy_from_slice(&v.to_le_bytes());
        }
        let facing = rng.below(0x1000) as u16;

        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(party, monsters);
        w.tables.move_power = catalog.clone();
        w.battle_ctx.active_actor = active;
        for s in 0..8u32 {
            let a = ACTOR + s * 0x400;
            for o in (0..0x400).step_by(4) {
                cpu.mem.wr32(a + o, 0);
            }
            cpu.mem.wr32(a + 0x22C, NODE + s * 0x100);
            cpu.mem.wr16(NODE + s * 0x100 + 0x72, 0x1000);
            cpu.mem.wr16(NODE + s * 0x100 + 0x58, 0x80);
        }
        let mut pos = Vec::new();
        for e in 0..count {
            let p = (c(&mut rng) * 4, -(rng.below(0x100) as i16), c(&mut rng) * 4);
            let hp = if rng.below(3) == 0 {
                0
            } else {
                1 + rng.below(999) as u16
            };
            pos.push(p);
            let a = ACTOR + u32::from(retail_of(e)) * 0x400;
            cpu.mem.wr16(a + 0x34, p.0 as u16);
            cpu.mem.wr16(a + 0x36, p.1 as u16);
            cpu.mem.wr16(a + 0x38, p.2 as u16);
            cpu.mem.wr16(a + 0x14C, hp);
            let act = &mut w.actors[usize::from(e)];
            act.move_state.world_x = p.0;
            act.move_state.world_y = p.1;
            act.move_state.world_z = p.2;
            act.battle.hp = hp;
        }
        let r = u32::from(retail_of(caster));
        let a = ACTOR + r * 0x400;
        cpu.mem.wr8(a + 0x1D9, 1);
        cpu.mem.wr16(a + 0x46, facing);
        cpu.mem.wr8(a + 0x1DF, action);
        cpu.mem.wr8(a + 0x1DD, scope_retail);
        cpu.mem.wr8(CTX + 0x13, retail_of(active));
        cpu.mem.wr32(CTX + 0x1028, 0);
        for k in 0..4u32 {
            cpu.mem.wr8(CTX + 0x24E + k, 0);
            cpu.mem.wr8(CTX + 0x252 + k, 0);
            cpu.mem.wr16(CTX + 0x1166 + k * 8, 0);
        }
        cpu.mem.load(SCRIPT, &block);
        spawns.borrow_mut().clear();
        assert_eq!(
            cpu.call(STEP, &[r, SCRIPT, 2]),
            Stop::Returned,
            "round {round}"
        );
        {
            let act = &mut w.actors[usize::from(caster)];
            act.battle_effect_script = Some(block.clone());
            act.battle_effect_cursor = 0;
            act.battle.facing_angle = facing;
            act.battle.render_scale = None;
            act.battle.active_target = scope_engine;
            act.battle.params[0] = action;
        }
        w.battle.effect_spawns.clear();
        w.drive_step_actor_effect_script(usize::from(caster), 2);

        let at = format!(
            "round {round} party {party} monsters {monsters} caster {caster} active {active} \
             scope {scope_engine}/{scope_retail} action {action:#x} term {terminator:#x}"
        );
        let mut check = |what: &str, retail: String, port: String| {
            if retail != port && failures.len() < 14 {
                failures.push(format!("{what}: retail {retail} port {port}, {at}"));
            }
        };
        let homing = &w.casting.homing;
        let phases: Vec<u8> = (0..4).map(|k| cpu.mem.rd8(CTX + 0x24E + k)).collect();
        if phases.iter().all(|&p| p == 0) {
            check(
                "seeded",
                "false".into(),
                format!("{}", homing.record.is_some()),
            );
            continue;
        }
        seeded += 1;
        for (k, &phase) in phases.iter().enumerate() {
            let ku = k as u32;
            let q = CTX + 0x1144 + ku * 8;
            let r_pos = [
                cpu.mem.rd16(q) as i16 as i32,
                cpu.mem.rd16(q + 2) as i16 as i32,
                cpu.mem.rd16(q + 4) as i16 as i32,
            ];
            let s = homing.slots[k];
            let r_child = cpu.mem.rd8(CTX + 0x252 + ku);
            let p_child = if s.child == 0 {
                0
            } else {
                retail_of(s.child - 1) + 1
            };
            check(
                &format!("slot {k} phase / launch / child"),
                format!("{:?}", (phase, r_pos, r_child)),
                format!("{:?}", (s.phase, s.pos, p_child)),
            );
            if r_child != 0 {
                aimed += 1;
                check(
                    &format!("slot {k} bearing"),
                    format!("{:#x}", cpu.mem.rd16(CTX + 0x1166 + ku * 8)),
                    format!("{:#x}", s.heading),
                );
            }
        }
        // What the seed skipped, for the tallies.
        let band: Vec<u8> = match scope_retail {
            8 => (0..=2).collect(),
            9 => (3..=6).collect(),
            s => vec![s],
        };
        for &seat in &band {
            let a = ACTOR + u32::from(seat) * 0x400;
            if cpu.mem.rd16(a + 0x14C) == 0 && seats.engine(seat).is_some() {
                skipped_dead += 1;
            } else if seat == retail_of(active) && cpu.mem.rd16(a + 0x14C) != 0 {
                skipped_active += 1;
            }
        }
        let off = cpu.mem.rd32(CTX + 0x1014).wrapping_sub(POWER_TABLE) as usize;
        check(
            "record / counter",
            format!("{:?}", (Some(off / 26), cpu.mem.rd16(CTX + 0x6C6))),
            format!(
                "{:?}",
                (
                    homing.record,
                    homing
                        .record
                        .and_then(|i| w.tables.move_power.as_ref()?.record_at_index(i))
                        .map_or(0, |r| r.counter_init())
                )
            ),
        );
        let retail_run: Vec<_> = spawns.borrow().clone();
        let port_run: Vec<_> = w
            .battle
            .effect_spawns
            .iter()
            .filter(|s| s.homing_slot.is_some())
            .map(|s| {
                let key = if s.direct {
                    u32::from(s.effect)
                } else {
                    protos.get(usize::from(s.effect)).copied().unwrap_or(0)
                };
                (
                    s.direct,
                    key,
                    [s.at.0 as i16, s.at.1 as i16, s.at.2 as i16],
                    if s.direct { s.facing as i16 } else { 0 },
                )
            })
            .collect();
        runs += u32::from(!retail_run.is_empty());
        check(
            "launch run",
            format!("{retail_run:?}"),
            format!("{port_run:?}"),
        );
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        seeded > 5000 && aimed > 5000 && skipped_dead > 1000 && skipped_active > 300 && runs > 500,
        "seeded {seeded} aimed {aimed} dead {skipped_dead} active {skipped_active} runs {runs}"
    );
}

/// The direct arm's floor part (codes `0x81..=0x83`) and the controller
/// jolt after it (`0x801DEF10..0x801DEF54`), from a seated `World`, with the
/// Battles vibration row both ways (`0x800845C8`, `0` = On): retail stores
/// both motor words `0x80`, both decay rates `0xC` and a zero hold only
/// while the row is On. Compared: the motor words `0x8007B92C` /
/// `0x8007B930`, the rates `gp+0xA30` / `gp+0xA34` and the hold `gp+0xA1C`
/// against the World's rumble block after
/// `World::drive_step_actor_effect_script`.
#[test]
fn the_floor_part_jolts_the_pad_as_the_world_does() {
    use legaia_engine_core::world::World;
    differential!(prot(898, STEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const OPTION: u32 = 0x8008_45C8;
    const MOTORS: u32 = 0x8007_B92C;
    const RATES: u32 = 0x8007_BD48;
    const HOLD: u32 = 0x8007_BD34;
    let lut = retail_rotation_lut();
    let overlay = disc.read_entry(898).expect("PROT 0898");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.mem.wr32(CTX_PTR, CTX);
    cpu.mem.wr32(SIN_PTR, SIN);
    cpu.mem.wr32(COS_PTR, COS);
    use legaia_engine_system::rotation_lut::RotationLut;
    for a in 0..0x1000 {
        cpu.mem.wr16(SIN + a as u32 * 2, lut.b(a) as u16);
        cpu.mem.wr16(COS + a as u32 * 2, lut.a(a) as u16);
    }
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        cpu.mem.wr32(ACTOR + s * 0x400 + 0x22C, NODE + s * 0x100);
        cpu.mem.wr16(NODE + s * 0x100 + 0x72, 0x1000);
        cpu.mem.wr16(NODE + s * 0x100 + 0x58, 0x80);
    }
    cpu.stub(MOVE_IMAGE, 0);
    cpu.stub(DIRECT, 0);
    cpu.hook(TABLE, |r, _| r.r[2] = 0);
    let mut rng = Rng(0x4A4F_4C54);
    let (mut failures, mut jolted, mut held_off) = (Vec::new(), 0u32, 0u32);
    for round in 0..4000 {
        let party = 1 + rng.below(3) as u8;
        let monsters = 1 + rng.below(4) as u8;
        let seats = legaia_engine_battle_vm::battle_slot::SeatMap::new(party);
        let e = rng.below(u32::from(party + monsters)) as u8;
        let r = u32::from(seats.retail(e).get());
        let off = u32::from(rng.below(2) == 0);
        let code = 0x81 + rng.below(4) as u8;
        let mut block = vec![0u8; RECORD_BASE + 2 * RECORD_STRIDE];
        block[RECORD_BASE] = 1;
        block[RECORD_BASE + 1] = code;
        let before = (
            rng.below(0x100) as i32,
            rng.below(0x100) as i32,
            rng.below(0x20) as i32,
            rng.below(0x20) as i32,
            rng.below(3) as i32,
        );
        cpu.mem.wr32(OPTION, off);
        cpu.mem.wr32(MOTORS, before.0 as u32);
        cpu.mem.wr32(MOTORS + 4, before.1 as u32);
        cpu.mem.wr32(RATES, before.2 as u32);
        cpu.mem.wr32(RATES + 4, before.3 as u32);
        cpu.mem.wr32(HOLD, before.4 as u32);
        let a = ACTOR + r * 0x400;
        cpu.mem.wr8(a + 0x1F5, 0);
        cpu.mem.wr8(a + 0x1DC, 0);
        cpu.mem.wr8(a + 0x1D9, 1);
        cpu.mem.wr8(a + 0x1DD, 9);
        cpu.mem.wr8(CTX + 0x13, r as u8);
        cpu.mem.wr32(CTX + 0x1028, 0);
        cpu.mem.load(SCRIPT, &block);
        assert_eq!(
            cpu.call(STEP, &[r, SCRIPT, 2]),
            Stop::Returned,
            "round {round}"
        );

        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(party, monsters);
        w.battle_ctx.active_actor = e;
        w.toggles.retail_options.vibration_battles = off as u8;
        w.rumble.motors.pulse = before.0;
        w.rumble.motors.level = before.1;
        w.rumble.battle_decay.pulse_rate = before.2;
        w.rumble.battle_decay.level_rate = before.3;
        w.rumble.battle_decay.hold = before.4;
        {
            let act = &mut w.actors[usize::from(e)];
            act.battle_effect_script = Some(block.clone());
            act.battle_effect_cursor = 0;
            act.battle.active_target = 9;
        }
        w.drive_step_actor_effect_script(usize::from(e), 2);
        let retail = (
            cpu.mem.rd32(MOTORS) as i32,
            cpu.mem.rd32(MOTORS + 4) as i32,
            cpu.mem.rd32(RATES) as i32,
            cpu.mem.rd32(RATES + 4) as i32,
            cpu.mem.rd32(HOLD) as i32,
        );
        let d = w.rumble.battle_decay;
        let port = (
            w.rumble.motors.pulse,
            w.rumble.motors.level,
            d.pulse_rate,
            d.level_rate,
            d.hold,
        );
        jolted += u32::from(retail != before);
        held_off += u32::from(off != 0 && code != 0x84);
        if retail != port && failures.len() < 8 {
            failures.push(format!(
                "round {round} seat {e} code {code:#x} off {off}: retail {retail:?} port {port:?}"
            ));
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(jolted > 1000 && held_off > 1000, "{jolted} {held_off}");
}

/// The skip arm (`0x801DEBF4..0x801DEC48`): with the strobe `ctx[+0x263]`
/// up, the stepper clears it, bumps the stepped actor's effect cursor
/// `+0x1F5` and cue cursor `+0x1F6` and walks nothing. The port consumes the
/// strobe on the struck actor at the hit (`World::consume_effect_skip_strobe`,
/// the actor whose step follows the kernel's in retail's anim tick); run
/// from a seated `World` on the same seat, the two leave the same cursors.
#[test]
fn the_skip_strobe_steps_the_cursors_as_the_world_does() {
    use legaia_engine_core::world::World;
    differential!(prot(898, STEP));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = disc.read_entry(898).expect("PROT 0898");
    cpu.mem.load(OVERLAY_BASE, &overlay);
    cpu.mem.wr32(CTX_PTR, CTX);
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + s * 4, ACTOR + s * 0x400);
        cpu.mem.wr32(ACTOR + s * 0x400 + 0x22C, NODE + s * 0x100);
    }
    cpu.stub(DIRECT, 0);
    cpu.stub(TABLE, 0);
    cpu.stub(MOVE_IMAGE, 0);
    let mut rng = Rng(0x534B_4950);
    let (mut failures, mut skipped) = (Vec::new(), 0u32);
    for round in 0..4000 {
        let seat = rng.below(7);
        let strobe = rng.below(2) as u8;
        let (cursor, cue) = (rng.below(7) as u8, rng.below(0x20) as u8);
        let a = ACTOR + seat * 0x400;
        cpu.mem.wr8(CTX + 0x13, seat as u8);
        cpu.mem.wr8(CTX + 0x263, strobe);
        cpu.mem.wr32(CTX + 0x1028, 0);
        cpu.mem.wr8(a + 0x1F5, cursor);
        cpu.mem.wr8(a + 0x1F6, cue);
        cpu.mem.wr8(a + 0x1DC, 0);
        // An empty script: with the strobe down the walk ends at once.
        cpu.mem
            .load(SCRIPT, &[0u8; RECORD_BASE + 2 * RECORD_STRIDE]);
        assert_eq!(
            cpu.call(STEP, &[seat, SCRIPT, 2]),
            Stop::Returned,
            "round {round}"
        );
        let mut w = World::new();
        w.load_party(legaia_save::Party::zeroed(3));
        w.enter_battle(3, 4);
        w.battle_ctx.effect_skip_strobe = strobe;
        let e = seat as usize;
        w.actors[e].battle_effect_cursor = cursor;
        w.actors[e].battle_anim_cue_cursor = cue;
        w.drive_consume_effect_skip_strobe(e);
        let retail = (
            cpu.mem.rd8(CTX + 0x263),
            cpu.mem.rd8(a + 0x1F5),
            cpu.mem.rd8(a + 0x1F6),
        );
        let port = (
            w.battle_ctx.effect_skip_strobe,
            w.actors[e].battle_effect_cursor,
            w.actors[e].battle_anim_cue_cursor,
        );
        if retail != port && failures.len() < 8 {
            failures.push(format!(
                "round {round} seat {seat} strobe {strobe}: retail {retail:?} port {port:?}"
            ));
        }
        skipped += u32::from(strobe != 0);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(skipped > 1000, "{skipped}");
}
