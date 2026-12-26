//! PROT 0943's **Curse** body (`0x801F6EF4`, action `0x40`): the camera arms,
//! the seat hides and the records, over
//! [`crate::cast_arm_ticks::curse_single_tick`]. The one-seat twin of
//! [`super::curse_all_camera`].
//!
//! See `ghidra/scripts/funcs/overlay_cast_curse_0943_801f6ef4.txt`.

use super::capture::{CaptureCamArm, CaptureSeatWrite};
use super::v_windhash::{HIDDEN, SHOWN, seat};
use super::{ModuleCamSeats, ModuleCamState, ModuleShot, SPEED_SCALAR, focus_on, yaw_from};

/// PROT 0943's Curse tick body.
pub const CURSE_BODY: u32 = crate::cast_arm_ticks::CURSE_SINGLE_TICK;

/// Arm 1's record (`0x801F71A0`) and arm 3's (`0x801F7404`), each at
/// `(0, 0, 0x100)` on the zeroed stack trios.
pub const CURSE_RECORDS: [u32; 2] = [0x801F_7770, 0x801F_77D0];

/// The tint arm 3 stores into the cursed seat's `+0x04` (`0x801F7414`).
const CURSED_TINT: u32 = 0x3FF0_03FF;

/// **Curse** (`sltiu 5` through the table at `0x801F69F0`; caster
/// `actor_table[ctx + 0x13]`, victim `actor_table[caster[+0x1DD]]`, word
/// `0x801F7A04`):
///
/// | arm | camera and seats | word |
/// |---|---|---|
/// | 0 (`0x801F6FA8`) | the caster shown with flag `6`, every seated party member (fallen or not) and live monster hidden; pitch `-0x20`, yaw `0x800 - facing`, TR `(0, 0x400, depth / 3)`, `0x20` frames | `= scalar << 5` |
/// | 1 (`0x801F7164`) | gate; a record; pitch `0`, the same yaw, TR `(0, 0x400, depth)`, `0x80` frames | `+= scalar * 0xA0` |
/// | 2 (`0x801F7284`) | gate; the caster hidden, the victim shown; on the victim: yaw `0x800 - facing`, TR `(0, -5 * victim[+0x3E], radius * 3 / 2)`, a cut | `+= scalar << 5` |
/// | 3 (`0x801F73C0`) | gate; the victim tinted and marked; a record; TR z `radius * 3`, `0x60` frames | `+= scalar << 7` |
/// | 4 (`0x801F74C0`) | gate; every live monster and present party seat shown; done | - |
///
/// Unlike Curse All, arm 0 leaves the caster's heading alone: no store into
/// `+0x46` anywhere in the body.
///
/// PORT: FUN_801F6EF4 (PROT 0943 `0x40`; the camera arms, the seat hides and the records)
pub fn curse_camera(st: &mut ModuleCamState, phase: u8, seats: ModuleCamSeats) -> CaptureCamArm {
    let (c, v) = (seats.caster, seats.victim);
    let depth = i32::from(seats.depth_raw as i16);
    let radius = i32::from(seats.victim_radius);
    let mut arm = CaptureCamArm::default();
    let gate = |st: &mut ModuleCamState| st.countdown.drain_above(0);
    let on_victim = |st: &ModuleCamState, tr_z: i32, frames: u16| ModuleShot {
        angles: [0, yaw_from(0x800, v.facing), 0],
        tr: [
            0,
            (-5 * i32::from(st.victim_body.map_or(v.y, |b| b.y))) as i16,
            tr_z as i16,
        ],
        focus: focus_on(v),
        frames,
    };
    match phase {
        0 => {
            // The party walk reads the roster byte `0x8007BD10 + seat`, not
            // HP (`0x801F7080..0x801F70A8`); the monster walk runs by count
            // behind an HP test (`0x801F70F8..0x801F713C`).
            arm.others_write = HIDDEN;
            arm.others_reach_seat_7 = true;
            arm.victim_write = HIDDEN;
            arm.caster_write = CaptureSeatWrite {
                render_flag: Some(6),
                colour: SHOWN.colour,
                ..Default::default()
            };
            arm.shot = Some(ModuleShot {
                angles: [-0x20, yaw_from(0x800, c.facing), 0],
                tr: [0, 0x400, (depth / 3) as i16],
                focus: focus_on(c),
                frames: 0x20,
            });
            st.countdown.0 = SPEED_SCALAR << 5;
        }
        1 => {
            if gate(st) {
                arm.hold = true;
            } else {
                arm.pass_spawns[0] = Some(seat(CURSE_RECORDS[0], [0, 0, 0x100], [0; 3]));
                arm.shot = Some(ModuleShot {
                    angles: [0, yaw_from(0x800, c.facing), 0],
                    tr: [0, 0x400, depth as i16],
                    focus: focus_on(c),
                    frames: 0x80,
                });
                st.countdown.add(0xA0);
            }
        }
        2 => {
            if gate(st) {
                arm.hold = true;
            } else {
                arm.caster_write = HIDDEN;
                arm.victim_write = SHOWN;
                arm.shot = Some(on_victim(st, radius * 3 / 2, 1));
                st.countdown.add(1 << 5);
            }
        }
        3 => {
            if gate(st) {
                arm.hold = true;
            } else {
                arm.victim_write = CaptureSeatWrite {
                    colour: Some(CURSED_TINT),
                    ..Default::default()
                };
                arm.pass_spawns[0] = Some(seat(CURSE_RECORDS[1], [0, 0, 0x100], [0; 3]));
                arm.shot = Some(on_victim(st, radius * 3, 0x60));
                st.countdown.add(1 << 7);
            }
        }
        4 => {
            if gate(st) {
                arm.hold = true;
            } else {
                // The same two walks (`0x801F7534..0x801F75F4`).
                arm.others_write = SHOWN;
                arm.others_reach_seat_7 = true;
            }
        }
        _ => {}
    }
    arm
}

#[cfg(test)]
mod tests {
    use super::super::ModuleSeat;
    use super::*;

    fn seats() -> ModuleCamSeats {
        ModuleCamSeats {
            action: 0x40,
            depth_raw: 0xC00,
            victim_radius: 0x101,
            victim: ModuleSeat {
                x: 100,
                y: 0,
                z: -200,
                facing: 0x300,
            },
            ..Default::default()
        }
    }

    /// The arms dwell what the two Curse bodies' shared countdowns read.
    #[test]
    fn the_arms_dwell_retails_lengths() {
        let mut st = ModuleCamState::default();
        assert!(!curse_camera(&mut st, 0, seats()).hold);
        for (phase, want) in [(1, 32), (2, 160), (3, 32), (4, 128)] {
            let mut n = 1;
            while curse_camera(&mut st, phase, seats()).hold {
                n += 1;
            }
            assert_eq!(n, want, "arm {phase}");
        }
    }

    /// Arm 2 cuts to the one victim, at its body height and girth.
    #[test]
    fn the_victim_is_framed_by_its_own_body() {
        let mut st = ModuleCamState {
            victim_body: Some(ModuleSeat {
                y: -0x100,
                ..Default::default()
            }),
            ..Default::default()
        };
        let arm = curse_camera(&mut st, 2, seats());
        let shot = arm.shot.expect("arm 2 frames");
        assert_eq!(shot.tr, [0, 0x500, 0x181]);
        assert_eq!(shot.angles[1], 0x500);
        assert_eq!(shot.frames, 1);
        assert_eq!(arm.caster_write, HIDDEN);
        assert_eq!(arm.victim_write, SHOWN);
    }
}
