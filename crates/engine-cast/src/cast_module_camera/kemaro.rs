//! PROT 0918 (Kemaro, `0x90`)'s director, beside its ported tick body
//! (`crate::cast_module_ticks::kemaro_tick`): the countdown holds of
//! [`super::summon_holds::KEMARO`] plus the camera, drift, spawn and caption
//! writes of the body `FUN_801F6C70`; its fades are the presentation hook's
//! (`cast_band::presentation`), decoded off the image.
//!
//! Every drift is the speed scalar `*(0x1F80037D)` times the frame step
//! `*(0x1F800393)` a battle frame, so `scalar * k` a tick here
//! ([`SPEED_SCALAR`]).
//!
//! Provenance: `ghidra/scripts/funcs/overlay_summon_kemaro_0918_801f6c70.txt`
//! (the image at slot-B base `0x801F69D8`; a `beq`/`slti` chain head from
//! `0x801F6D08`).

use super::summon_holds::{KEMARO, hold_step};
use super::*;

const fn rec(va: u32, anchor: SpawnAnchor) -> ModuleSpawn {
    ModuleSpawn {
        record: SpawnRecord::Module(va),
        anchor,
    }
}

const fn lit(pos: [i16; 3], rot: [i16; 3]) -> SpawnAnchor {
    SpawnAnchor::Literal { pos, rot }
}

/// PROT 0918 arm 3's four calls on its pass (`0x801F6FA4..0x801F6FEC`), on
/// the stack trio with `-0xC00` stored over its `z` in the first call's
/// delay slot: the rock wall behind the creature's seat.
pub const KEMARO_ARM3_SPAWNS: [ModuleSpawn; 4] = [
    rec(0x801F_8B88, lit([0, 0, -0xC00], [0; 3])),
    rec(0x801F_8C90, lit([0, 0, -0xC00], [0; 3])),
    rec(0x801F_8CE4, lit([0, 0, -0xC00], [0; 3])),
    rec(0x801F_8D38, lit([0, 0, -0xC00], [0; 3])),
];

/// PROT 0918 arm 5's call on its pass (`0x801F7300`), on the creature.
pub const KEMARO_ARM5_SPAWNS: [ModuleSpawn; 1] = [rec(0x801F_8D84, SpawnAnchor::Creature)];

/// PROT 0918 arm 7's call on its pass (`0x801F74EC`): the zeroed stack
/// point on the creature's angle trio, which arm 6 left at `0` (its spin is
/// `+0x72 * 6`, and `+0x72` stops on `0x1000`).
pub const KEMARO_ARM7_SPAWNS: [ModuleSpawn; 1] = [rec(0x801F_8E88, lit([0; 3], [0; 3]))];

/// PROT 0918 arm 9's three calls on its pass (`0x801F787C..0x801F78BC`),
/// on the creature: the spear whose handles arms 13..17 walk.
pub const KEMARO_ARM9_SPAWNS: [ModuleSpawn; 3] = [
    rec(0x801F_8ED8, SpawnAnchor::Creature),
    rec(0x801F_8F48, SpawnAnchor::Creature),
    rec(0x801F_8FB8, SpawnAnchor::Creature),
];

/// PROT 0918 arm 13's three calls (`0x801F7D08..0x801F7D38`), made once on
/// the first held pass with the countdown at or below `scalar << 5` (the
/// latch `0x801F92F8`), on the creature's display trio (`addiu s1,s3,0x3c`
/// at `0x801F7CF0`, where arm 9 passes `+0x34`): the bite's ring and cross
/// stand at the jaws, not on the floor under them.
pub const KEMARO_ARM13_SPAWNS: [ModuleSpawn; 3] = [
    rec(0x801F_9028, SpawnAnchor::CreatureBodyFacing),
    rec(0x801F_907C, SpawnAnchor::CreatureBodyFacing),
    rec(0x801F_90D0, SpawnAnchor::CreatureBodyFacing),
];

/// PROT 0918 arm 17's five calls (`0x801F8608..0x801F8688`): two on the
/// victim, three on `(0, 0, 0x400)`, all on the angle trio `(0, 0xC00, 0)`
/// the arm's shot left with its pitch zeroed.
pub const KEMARO_ARM17_SPAWNS: [ModuleSpawn; 5] = [
    rec(0x801F_911C, SpawnAnchor::VictimRot { rot: [0, 0xC00, 0] }),
    rec(0x801F_9160, SpawnAnchor::VictimRot { rot: [0, 0xC00, 0] }),
    rec(0x801F_91A4, lit([0, 0, 0x400], [0, 0xC00, 0])),
    rec(0x801F_9204, lit([0, 0, 0x400], [0, 0xC00, 0])),
    rec(0x801F_9264, lit([0, 0, 0x400], [0, 0xC00, 0])),
];

/// PROT 0918 arm 8's pool spawn on its pass: the arm grounds the creature
/// (`sh zero,0x36(s3)`, `sh zero,0x44(s3)`) and spawns effect `1` on its
/// `+0x34` trio at angle `0` (`li a0,0x1; addiu a1,s3,0x34; clear a2;
/// jal 0x801DFDF0` at `0x801F773C..0x801F774C`).
pub const KEMARO_ARM8_EFFECTS: [ModuleEffect; 1] = [ModuleEffect {
    id: 1,
    anchor: SpawnAnchor::CreatureGround { y: 0 },
    angle: EffectAngle::Literal(0),
}];

/// A cut on the focus trio `(0, fy, fz)`.
fn cut(angles: [i16; 2], tr: [i16; 3], fy: i16, fz: i16, frames: u16) -> ModuleShot {
    ModuleShot {
        angles: [angles[0], angles[1], 0],
        tr,
        focus: [0, fy, fz],
        frames,
    }
}

fn drift(pitch: i32, yaw: i32, tr_y: i32, tr_z: i32) -> CaptureDrift {
    CaptureDrift {
        pitch: pitch as i16,
        yaw: yaw as i16,
        tr_y: tr_y as i16,
        tr_z: tr_z as i16,
        tr_x: 0,
    }
}

/// The drift arm `phase` writes on every pass, held or not; `drained` is
/// the countdown after this pass's drain (arm 4 drifts only while it is
/// above `scalar << 5`).
pub fn kemaro_drift(phase: u8, drained: i32) -> Option<CaptureDrift> {
    let p = SPEED_SCALAR;
    Some(match phase {
        // `0x801F6F04..0x801F6F10`: TR z `+ 2 * scalar * step`.
        1 => drift(0, 0, 0, 2 * p),
        // `0x801F70C8..0x801F711C`: TR z `-= 2 * product` (`0x800840C0`),
        // pitch `-= product / 4` (the halfword `0x8007B790`, `lhu v0,-0x4870`).
        4 if drained > p << 5 => drift(-(p / 4), 0, 0, -2 * p),
        // `0x801F76DC..0x801F7728`, `0x801F77A0..0x801F77EC`.
        8 | 9 => drift(0, -(p / 2), 0, -(p / 8)),
        // `0x801F7930..0x801F79B4`.
        10 => drift(p / 8, p / 4, -(p / 2), 2 * p),
        // `0x801F7A14..0x801F7A80`.
        11 => drift(-(p / 8), p / 4, 0, p),
        // `0x801F7B0C..0x801F7B7C`.
        12 => drift(p / 4, -(p / 2), 0, 4 * p),
        // `0x801F7C10..0x801F7C20`.
        13 => drift(0, -(p / 8), 0, 0),
        _ => return None,
    })
}

/// PROT 0918 (Kemaro).
///
/// | arm | on pass |
/// |---|---|
/// | 0 (`0x801F6E9C`) | cut pitch `0`, yaw `0x800`, TR `(0, 0x600, 0x800)`, focus z `0x400` |
/// | 3 | [`KEMARO_ARM3_SPAWNS`] |
/// | 4 (`0x801F71D8`) | a `0x80`-frame shot pitch `-0xC0`, yaw `0x800`, TR `(0, 0x1900, -0x1200)`, focus z `0x400` |
/// | 5 | [`KEMARO_ARM5_SPAWNS`] |
/// | 6 (`0x801F7448`) | the spell name, once the creature's scale reaches `0x1000` |
/// | 7 (`0x801F754C`, `0x801F7590`) | [`KEMARO_ARM7_SPAWNS`], the attack-record name; cut pitch `-0x20`, yaw `-0x80`, TR `(0, 0x500, 0x1C00)`, focus z `0x400` |
/// | 8 (`0x801F773C`) | [`KEMARO_ARM8_EFFECTS`], the pool's effect `1` on the grounded creature |
/// | 9 (`0x801F785C`) | [`KEMARO_ARM9_SPAWNS`]; cut pitch `-0x40`, yaw `-0x200`, TR `(0, 0x400, 0x780)` on the creature's `z` |
/// | 11 (`0x801F7ACC`) | cut pitch `0x40`, yaw `-0x700`, TR `(0, 0x400, 0x800)` on the creature's `z` |
/// | 13 (`0x801F7DFC`) | cut pitch `0`, yaw `0`, TR `(0, 0x400, 0)` on the victim's `z` |
/// | 14 (`0x801F7EE8`) | cut pitch `0x80`, yaw `0x900`, TR `(0, 0x500, ctx[+0x6D0])` on the victim's `z` |
/// | 15 (`0x801F810C`) | a held white fade (the presentation hook's) |
/// | 16 (`0x801F82CC`) | cut pitch `-0x20`, yaw `0xC00`, TR `(0, 0x200, ctx[+0x6D0] / 4)` on the victim's `z` at the first arm-9 part's height |
/// | 17 (`0x801F8400`, no gate) | a `0x60`-frame shot pitch `-0x20`, yaw `0xC00`, TR `(0, 0x200, ctx[+0x6D0] * 3 / 2)` on the victim's `z`; [`KEMARO_ARM17_SPAWNS`] |
/// | `0x13` (`0x801F8A4C`) | the line cleared |
///
/// The drifts are [`kemaro_drift`]'s, arm 4's TR y shake
/// [`kemaro_arm4_shake`]'s. Not carried: arm 12's absolute pose store
/// (`0x801F7B90..0x801F7BAC`). The walk arms 13..17 make of the arm-9 parts
/// by handle is the host's (`World::kemaro_spear_writes`).
///
/// PORT: overlay_summon_kemaro_0918_801f6c70 (PROT 0918; camera arms 0, 4, 7, 9, 11, 13, 14, 16 and 17, the drifts of arms 1, 4 and 8..13, arm 4's TR y store, the spawn calls of arms 3, 5, 7, 9, 13 and 17, arm 8's pool spawn and the captions of arms 6, 7 and 0x13)
pub fn kemaro_direct(st: &mut ModuleCamState, phase: u8, seats: ModuleCamSeats) -> ArmDirection {
    let drained = st.countdown.0 - SPEED_SCALAR;
    // The word as the pass opened on it, ahead of the pass's drain.
    let pass_word = st.pass_word();
    let ramp_before = st.ramp;
    let held = hold_step(KEMARO, st, phase);
    let mut base = if held {
        ArmDirection::HOLD
    } else {
        kemaro_pass(phase, seats, st)
    };
    // Arm 9's exit stages clip 1 bare (`0x801F782C`) and zeroes the node's
    // cursor beside it (`sh zero,0x68(v1)` at `0x801F7830`): the appear clip
    // plays through once more from its first frame, the staged clip commits
    // at its end, and its cue reaches the screen on arm 17.
    if phase == 9 && !held {
        st.creature_stage = Some(1);
        st.creature_seek = Some(0);
    }
    // Arm `0xE`'s pass stands the first arm-9 part at four thirds of the
    // victim's display height (`0x801F7F5C..0x801F7F7C`), which the shots of
    // arms 16 and 17 then focus on.
    if phase == 14 && !held {
        let y = i32::from(st.victim_body.unwrap_or(seats.victim).y);
        st.part_height = (y * 4 / 3) as i16;
    }
    // Arm 12's pass zeroes the halfword arm 13 latches on
    // (`sh zero,-0x6D08(v0)` at `0x801F7BB8`).
    if phase == 12 && !held {
        st.kemaro_shake = 0;
    }
    // Arm 6 puts the name up on the pass its ramp reaches `0x1000`.
    if phase == 6 && !held && ramp_before < 0x1000 {
        base.caption = Some(ModuleCaption::SpellName);
    }
    // Arm 13's one-shot spawns, on the first pass that opens at or under
    // `scalar << 5` (the word read at `0x801F7C2C` ahead of the drain at
    // `0x801F7DA0`; `0x801F7C30..0x801F7D38`; arm 12's pass zeroes the latch).
    // The latch is the ramp word as the tick opened: the pass that leaves
    // resets the word, and retail's latch `0x801F92F8` stays raised.
    if phase == 13 && pass_word <= SPEED_SCALAR << 5 && ramp_before == 0 {
        st.ramp = 1;
        st.kemaro_shake = 1;
        base.spawns = &KEMARO_ARM13_SPAWNS;
    }
    // Retail drains the whole pass in one `subu` and then tests the word, so
    // arm 4 drifts the whole pass or none of it: test the word the pass ends
    // on, the ticks still owed after this one drained off it. Tested per
    // tick, the pass that crosses `scalar << 5` drifted three of its four
    // ticks (the `0x90` film's pitch `3970` and TR z `4316` against retail's
    // `3976` / `4348`).
    let pass_end = drained - i32::from(st.countdown.1) * MODULE_DRAIN_PER_TICK;
    let base = match kemaro_drift(phase, if phase == 4 { pass_end } else { drained }) {
        Some(d) => base.drifted(d),
        None => base,
    };
    if phase == 4 {
        return kemaro_arm4_shake(st, base, drained);
    }
    base
}

/// TR y on the arm-4 pass: `0x600` straight, and while the drained
/// countdown `w` is still above `scalar << 5` the parity halfword
/// [`ModuleCamState::kemaro_shake`] bumped first, `w / 2 + 0x600` on its even
/// passes (`0x801F7088..0x801F70C4`, `0x801F7120..0x801F7128`). Retail runs
/// it once a battle frame on the whole pass's drain, so the port bumps the
/// word on the pass's last tick ([`ModuleCountdown`]'s rest is `0`), where
/// the countdown has drained the pass, and the store travels as a drift
/// off the live TR y; the ticks before it keep the pass's earlier value.
fn kemaro_arm4_shake(st: &mut ModuleCamState, base: ArmDirection, drained: i32) -> ArmDirection {
    let Some((_, tr)) = st.live_pitch_tr else {
        return base;
    };
    let target = if drained > SPEED_SCALAR << 5 {
        if st.countdown.1 != 0 {
            return base;
        }
        st.kemaro_shake = st.kemaro_shake.wrapping_add(1) & 1;
        if st.kemaro_shake != 0 {
            0x600
        } else {
            drained / 2 + 0x600
        }
    } else {
        0x600
    };
    let rate = base.drift.unwrap_or_default();
    let mut d = rate;
    d.tr_y = d.tr_y.wrapping_add((target - tr[1]) as i16);
    ArmDirection {
        drift: Some(d),
        rest_drift: Some(Some(rate)),
        ..base
    }
}

/// The victim's quiver of arms `0x12` and `0x13`: every pass bumps the halfword
/// [`ModuleCamState::kemaro_shake`] mod `32`, and the anim node's cursor
/// `+0x68` goes up two on the passes that read `0` and `2` and back down on `1`
/// and `3` (`0x801F86E4..0x801F8758`). Arm 13 left the word at `1`, so the
/// victim starts two passes up and down and shakes twice every thirty-two.
/// Returns what the pass adds to the cursor.
pub fn kemaro_quiver(shake: &mut u16) -> i16 {
    *shake = shake.wrapping_add(1) & 0x1F;
    match *shake {
        0 | 2 => 2,
        1 | 3 => -2,
        _ => 0,
    }
}

fn kemaro_pass(phase: u8, seats: ModuleCamSeats, st: &ModuleCamState) -> ArmDirection {
    let creature_z = st
        .creature_live
        .or(st.creature)
        .map_or(-0xC00, |c| c.z)
        .wrapping_neg();
    let victim_z = seats.victim.z.wrapping_neg();
    // The arm-9 part arm `0xE` stood at the victim's height, negated into the
    // raw focus trio (`subu v1,zero,v1` at `0x801F82A0` / `0x801F83C4`).
    let part_y = st.part_height.wrapping_neg();
    let depth = seats.depth_raw as i16;
    match phase {
        0 => ArmDirection::shot(cut([0, 0x800], [0, 0x600, 0x800], 0, 0x400, 1)),
        3 => ArmDirection {
            spawns: &KEMARO_ARM3_SPAWNS,
            ..ArmDirection::PASS
        },
        4 => ArmDirection::shot(cut([-0xC0, 0x800], [0, 0x1900, -0x1200], 0, 0x400, 0x80)),
        5 => ArmDirection {
            spawns: &KEMARO_ARM5_SPAWNS,
            ..ArmDirection::PASS
        },
        8 => ArmDirection {
            effects: &KEMARO_ARM8_EFFECTS,
            ..ArmDirection::PASS
        },
        7 => ArmDirection {
            spawns: &KEMARO_ARM7_SPAWNS,
            caption: Some(ModuleCaption::AttackName),
            ..ArmDirection::shot(cut([-0x20, -0x80], [0, 0x500, 0x1C00], 0, 0x400, 1))
        },
        9 => ArmDirection {
            spawns: &KEMARO_ARM9_SPAWNS,
            ..ArmDirection::shot(cut([-0x40, -0x200], [0, 0x400, 0x780], 0, creature_z, 1))
        },
        11 => ArmDirection::shot(cut([0x40, -0x700], [0, 0x400, 0x800], 0, creature_z, 1)),
        // The direct stores of arm 12's exit (`0x801F7B8C..0x801F7BC4`): pitch
        // `-0x40`, yaw `0xEA0`, TR x `-0x780`, TR z `0x1A60`. They are the
        // global's own units, so the cut's raw TR z is the prescale's inverse.
        12 => ArmDirection::shot(cut(
            [-0x40, 0xEA0],
            [-0x780, 0x400, super::body_kit::raw_tr_z(0x1A60) as i16],
            0,
            creature_z,
            1,
        )),
        13 => ArmDirection::shot(cut([0, 0], [0, 0x400, 0], 0, victim_z, 1)),
        14 => ArmDirection::shot(cut([0x80, 0x900], [0, 0x500, depth], 0, victim_z, 1)),
        15 => ArmDirection {
            ..ArmDirection::PASS
        },
        16 => ArmDirection::shot(cut(
            [-0x20, 0xC00],
            [0, 0x200, depth / 4],
            part_y,
            victim_z,
            1,
        )),
        17 => {
            let z = (i32::from(depth) * 15 / 10) as i16;
            ArmDirection {
                spawns: &KEMARO_ARM17_SPAWNS,
                ..ArmDirection::shot(cut([-0x20, 0xC00], [0, 0x200, z], part_y, victim_z, 0x60))
            }
        }
        0x13 => ArmDirection {
            caption: Some(ModuleCaption::Cleared),
            ..ArmDirection::PASS
        },
        _ => ArmDirection::PASS,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The `0x90` recording's cursor from arm 16's `48`: `50`, `48`, then 29
    /// passes still, then `50`, `48`, `50`, `48`.
    #[test]
    fn the_victim_quivers_twice_every_thirty_two_passes() {
        let mut shake = 1;
        let mut cursor = 48i16;
        let mut moves = Vec::new();
        for pass in 0..34 {
            let d = kemaro_quiver(&mut shake);
            cursor += d;
            if d != 0 {
                moves.push((pass, cursor));
            }
        }
        assert_eq!(
            moves,
            [(0, 50), (1, 48), (30, 50), (31, 48), (32, 50), (33, 48)]
        );
    }

    #[test]
    fn kemaro_arm_4_drifts_only_above_its_threshold_and_shoots_on_the_pass() {
        let mut st = ModuleCamState::default();
        let seats = ModuleCamSeats::default();
        st.countdown.0 = SPEED_SCALAR << 7;
        let a = kemaro_direct(&mut st, 4, seats);
        assert!(a.hold);
        assert_eq!(a.drift.unwrap().tr_z, -2 * SPEED_SCALAR as i16);
        st.countdown.0 = SPEED_SCALAR * 2;
        let a = kemaro_direct(&mut st, 4, seats);
        assert!(a.hold);
        assert!(a.drift.is_none());
        let a = kemaro_direct(&mut st, 4, seats);
        assert!(!a.hold);
        assert_eq!(a.shot.unwrap().frames, 0x80);
    }

    #[test]
    fn kemaro_arm_4_drops_the_pitch_and_shakes_tr_y_on_alternate_passes() {
        // The `0x90` recording's arm 4: pitch `-8` a step-4 pass, yaw held,
        // TR y `0x600` then `w / 2 + 0x600` (`1888` at `w = 704`).
        let seats = ModuleCamSeats::default();
        let mut st = ModuleCamState {
            countdown: ModuleCountdown(SPEED_SCALAR * 96, 0),
            live_pitch_tr: Some((0, [0, 0x600, 0])),
            ..Default::default()
        };
        let a = kemaro_direct(&mut st, 4, seats);
        let d = a.drift.unwrap();
        assert_eq!((d.pitch, d.yaw), (-(SPEED_SCALAR as i16) / 4, 0));
        assert_eq!(d.tr_y, 0, "odd pass: 0x600");
        let w = st.countdown.0;
        let a = kemaro_direct(&mut st, 4, seats);
        let w2 = w - SPEED_SCALAR;
        assert_eq!(st.countdown.0, w2);
        assert_eq!(i32::from(a.drift.unwrap().tr_y), w2 / 2);
        assert_eq!(a.rest_drift, Some(Some(kemaro_drift(4, w2).unwrap())));
        // A tick with the pass still owing ticks keeps the word.
        st.countdown.1 = 3;
        let a = kemaro_direct(&mut st, 4, seats);
        assert_eq!(a.drift.unwrap().tr_y, 0);
        assert_eq!(st.kemaro_shake, 0);
    }

    /// Arm 9's exit stages clip 1 bare and zeroes the node's cursor beside
    /// it (`0x801F7820..0x801F7830`); a held pass stores neither.
    #[test]
    fn kemaro_arm_9_restarts_the_appear_clip_as_it_stages_the_next() {
        let mut st = ModuleCamState {
            countdown: ModuleCountdown(SPEED_SCALAR * 30, 0),
            ..Default::default()
        };
        let seats = ModuleCamSeats::default();
        assert!(kemaro_direct(&mut st, 9, seats).hold);
        assert_eq!((st.creature_stage, st.creature_seek), (None, None));
        st.countdown = ModuleCountdown(0, 0);
        assert!(!kemaro_direct(&mut st, 9, seats).hold);
        assert_eq!((st.creature_stage, st.creature_seek), (Some(1), Some(0)));
        assert!(!st.creature_restage);
    }

    #[test]
    fn kemaro_arm_13_spawns_once() {
        let mut st = ModuleCamState {
            countdown: ModuleCountdown(SPEED_SCALAR * 30, 0),
            ..Default::default()
        };
        let seats = ModuleCamSeats::default();
        let first = kemaro_direct(&mut st, 13, seats);
        assert_eq!(first.spawns.len(), 3);
        let again = kemaro_direct(&mut st, 13, seats);
        assert!(again.spawns.is_empty());
    }

    #[test]
    fn arm_four_drifts_the_whole_pass_or_none_of_it() {
        let seats = ModuleCamSeats::default();
        // The pass's four ticks bring the word from `(scalar << 5) + 2p` to
        // `(scalar << 5) - 2p`: it ends under the gate, so none drifts.
        let mut st = ModuleCamState {
            countdown: ModuleCountdown((SPEED_SCALAR << 5) + 3 * SPEED_SCALAR, 3),
            ..Default::default()
        };
        for owed in (0..4).rev() {
            st.countdown.1 = owed;
            let a = kemaro_direct(&mut st, 4, seats);
            assert!(a.drift.is_none_or(|d| d.pitch == 0), "owed {owed}");
        }
        // A pass that ends above the gate drifts on every tick.
        let mut st = ModuleCamState {
            countdown: ModuleCountdown((SPEED_SCALAR << 5) + 6 * SPEED_SCALAR, 3),
            ..Default::default()
        };
        for owed in (0..4).rev() {
            st.countdown.1 = owed;
            let a = kemaro_direct(&mut st, 4, seats);
            assert_eq!(
                a.drift.unwrap().pitch,
                -(SPEED_SCALAR as i16) / 4,
                "owed {owed}"
            );
        }
    }
}
