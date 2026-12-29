//! PROT 0962's three charge bodies, all Koru's: **Blade Breath** (`0xA2`,
//! `FUN_801F7AE4`), **Thunder Needle** (`0xA3`, `FUN_801F74A0`) and
//! **Gigaton Press** (`0xA4`, `FUN_801F6D54`) - their camera arms, gates,
//! seat stores and part spawns, the half the phase port
//! ([`crate::cast_arm_ticks::blade_breath_tick`]) does not carry.
//!
//! The three share arms `0` and `1` (the walk-in) and the shape of arm `2`
//! (cue, wind-up clip, one `0xC`-frame shot on the victim); they differ from
//! the strike on.
//!
//! See `ghidra/scripts/funcs/overlay_cast_blade_breath_0962_801f7ae4.txt`,
//! `..._801f74a0.txt` and `..._801f6d54.txt`.

use super::capture::{CaptureCamArm, CaptureDrift, CaptureSeatWrite, CastRibbonRing};
use super::*;

/// PROT 0962's `0xA2` tick body.
pub const BLADE_BREATH_BODY: u32 = 0x801F_7AE4;
/// PROT 0962's `0xA3` tick body.
pub const THUNDER_NEEDLE_BODY: u32 = 0x801F_74A0;
/// PROT 0962's `0xA4` tick body.
pub const GIGATON_PRESS_BODY: u32 = 0x801F_6D54;

/// The cursor `0xA3`'s arm 3 waits for (`slti v0,v0,0xf0` at `0x801F781C`).
pub const THUNDER_NEEDLE_STRIKE_CURSOR: u16 = 0xF0;
/// The cursor `0xA3`'s arm 4 waits for (`slti v0,v0,0x1c0` at `0x801F7A7C`).
pub const THUNDER_NEEDLE_TAIL_CURSOR: u16 = 0x1C0;
/// The span of `0xA3`'s arm-4 streak ring: the ring word `0x801F89B0`
/// draws while it is under `0x41` (`slti v0,v0,0x41` at `0x801F7980`).
pub const THUNDER_NEEDLE_RING_SPAN: i32 = 0x40;
/// The streaks `0xA3`'s arm 4 draws a pass (`sltiu v0,s0,0x10` at
/// `0x801F7A20`).
pub const THUNDER_NEEDLE_RING_STREAKS: usize = 16;
/// The trail id each streak passes the ribbon (`li a1,0xc` at `0x801F7A04`).
pub const THUNDER_NEEDLE_RING_TRAIL: u8 = 0xC;

/// The sixteen ground points `0xA3`'s arm 4 hands the chained streak ribbon
/// `FUN_801E1D98` on a pass whose ring word is `w` (`0x801F798C..0x801F7A24`):
/// streak `i` sits at angle `(i << 8) + (w & 0xFF)` and radius `w` (each lane
/// `table[angle] * w >> 7`, rounded toward zero, the sine view `*0x8007B81C`
/// on `x` and the cosine view `*0x8007B7F8` on `z`) about the **caster's**
/// live pair `+0x34` / `+0x38`, at height `0` (the stack vector's `y` is the
/// prologue's zero). The ring widens and turns as the word climbs.
pub fn thunder_needle_ring(
    caster_x: i16,
    caster_z: i16,
    w: i32,
) -> [[i16; 3]; THUNDER_NEEDLE_RING_STREAKS] {
    let lane = |t: i16| (i32::from(t) * w) / 128;
    std::array::from_fn(|i| {
        let angle = ((i as i32) << 8) + (w & 0xFF);
        let (sin, cos) = legaia_engine_system::trig::trig12(angle as u16);
        [
            (i32::from(caster_x) + lane(sin)) as i16,
            0,
            (i32::from(caster_z) + lane(cos)) as i16,
        ]
    })
}

/// The cursor `0xA4`'s arm 3 waits for (`slti v0,v0,0x100` at `0x801F70EC`).
pub const GIGATON_PRESS_STRIKE_CURSOR: u16 = 0x100;

/// The walk-in arms `0` and `1` all three bodies share: the facings
/// `FUN_80019B28` gives off the victim's body pair and case 6 on the caster.
fn walk_in(arm: &mut CaptureCamArm, phase: u8, caster_facing: u16) {
    arm.caster_write.facing = Some(caster_facing);
    if phase == 0 {
        arm.victim_write.facing = Some((caster_facing + 0x800) & 0xFFF);
    }
    arm.follow_caster = true;
}

/// The tween length of arm 2's wind-up shot, in display frames (`a3 = 0xC`
/// handed to the builder by all three bodies).
pub const WIND_UP_SHOT_FRAMES: u16 = 0xC;

/// Arm 2's shot, the one the three bodies make (`a3 = 0xC`): pitch `pitch`,
/// yaw `k - facing`, TR `(0, 0x400, 0x800)`, focus the victim's live pair.
fn wind_up_shot(pitch: i16, k: i32, caster_facing: u16, victim: ModuleSeat) -> ModuleShot {
    ModuleShot {
        angles: [pitch, yaw_from(k, caster_facing), 0],
        tr: [0, 0x400, 0x800],
        focus: focus_on(victim),
        frames: WIND_UP_SHOT_FRAMES,
    }
}

/// The node cursor (12.4) arm 3 waits for on the caster's wind-up clip
/// (`lh v0,0x68(v0)` / `slti v0,v0,0x300` at `0x801F7E88..0x801F7E90`).
pub const BLADE_BREATH_STRIKE_CURSOR: u16 = 0x300;

/// The camera, gate and seat half of **Blade Breath** (PROT 0962, body
/// `0x801F7AE4`, a `beq` / `slti` chain over `0..=4` and `0xFF`), by the
/// module phase the body is about to run. `s` is the speed scalar, `h` the
/// heading `FUN_80019B28` takes from the victim's body pair `+0x3C` / `+0x40`
/// to the caster's live pair:
///
/// | arm | every pass | gate | as it passes |
/// |---|---|---|---|
/// | 0 (`0x801F7BC8`) | caster faces `h + 0x800`, the victim `h` (`0x801F7BEC` / `0x801F7BFC`); case 6 on the caster | - | (the arrival test, the phase port) |
/// | 1 (`0x801F7CC0`) | caster faces `h + 0x800`; case 6 on the caster | - | (the arrival test) |
/// | 2 (`0x801F7D50`) | - | - | cue `0x18B`; caster faces `h + 0x800`; shot pitch `-0x20`, yaw `0x500 - facing`, TR `(0, 0x400, 0x800)`, focus the victim's live pair, `0xC` frames; the word `0x801F89AC = s << 7` |
/// | 3 (`0x801F7DFC`) | TR z `-s/2`, pitch `-s/8`, yaw `-s/4` | caster cursor `0x300` | pool flush; four records on the victim; the `0x200` hit; victim colour `0x3FF`, rate `4`; case 8 on the caster |
/// | 4 (`0x801F8000`) | victim rate `4`; case 8 on the caster | the victim's `+0x1D9` at `0` or `8` | - |
/// | `0xFF` (`0x801F803C`) | case 8 on the caster | - | - |
///
/// The three drifts are one product `s * delta` shifted (`sra 1` for TR z,
/// `/ 8` and `/ 4` rounded toward zero for the angles), spent ahead of the
/// gate on every pass. A clip gate whose input the host cannot answer
/// (`None`) passes.
///
/// PORT: FUN_801F7AE4 (PROT 0962 `0xA2`; the camera arms, the cursor gate,
/// the facings and the victim's colour / rate stores)
pub fn blade_breath_camera(
    st: &mut ModuleCamState,
    phase: u8,
    seats: ModuleCamSeats,
) -> CaptureCamArm {
    let s = SPEED_SCALAR as i16;
    let c = seats.caster;
    let vb = st.victim_body.unwrap_or(seats.victim);
    // `FUN_80019B28(victim+0x40, victim+0x3C, caster+0x38, caster+0x34)`.
    let h = heading(vb, c);
    let caster_facing = (h.wrapping_add(0x800)) & 0xFFF;
    let mut arm = CaptureCamArm::default();
    match phase {
        0 | 1 => walk_in(&mut arm, phase, caster_facing),
        2 => {
            arm.caster_write.facing = Some(caster_facing);
            st.countdown.0 = SPEED_SCALAR << 7;
            arm.shot = Some(wind_up_shot(-0x20, 0x500, caster_facing, seats.victim));
        }
        3 => {
            arm.drift = Some(CaptureDrift {
                pitch: -(s / 8),
                yaw: -(s / 4),
                tr_y: 0,
                tr_z: -(s >> 1),
                tr_x: 0,
            });
            arm.hold = st
                .caster_frame
                .is_some_and(|f| f < BLADE_BREATH_STRIKE_CURSOR);
            if !arm.hold {
                // `li 0x3FF; sw 0x4(s2)` / `li 0x1000; sw 0xc(s2)` and
                // `sb s6,0x21d(s2)` with `s6 = 4` (`0x801F7F50..0x801F7F6C`).
                arm.victim_write = CaptureSeatWrite {
                    colour: Some(0x3FF),
                    rate: Some(4),
                    ..Default::default()
                };
                arm.end_frame = true;
                // `FUN_801DD4B0(0x200, ...)` at `0x801F7F18`.
                arm.folds_hit = true;
            }
        }
        4 => {
            arm.victim_write.rate = Some(4);
            arm.end_frame = true;
            // `lbu s0,0x1d9(s2)` / `beq s0,zero` / `bne s0,8` at
            // `0x801F8018..0x801F8028`: the reaction the hit staged plays out.
            arm.hold = !st.victim_settled;
        }
        0xFF => arm.end_frame = true,
        _ => {}
    }
    arm
}

/// **Thunder Needle** (PROT 0962, body `0x801F74A0`, the same chain as
/// [`blade_breath_camera`]):
///
/// | arm | every pass | gate | as it passes |
/// |---|---|---|---|
/// | 0, 1 | the walk-in ([`blade_breath_camera`]) | - | - |
/// | 2 (`0x801F7710`) | - | - | cue `0x18C`; caster faces `h + 0x800`, clip `6` staged with the bump, rate `3`; shot pitch `0x20`, yaw `0x800 - facing`, TR `(0, 0x400, 0x800)` on the victim; the words `0x801F89B0 = 0`, `0x801F89AC = s << 7` |
/// | 3 (`0x801F77D4`) | caster stage `0`, rate `3`; TR z `+s` | caster cursor `0xF0` | pool flush; three records on the victim; the `0x200` hit; victim colour `0x3FF00000`, rate `4` |
/// | 4 (`0x801F7964`) | TR z `+s`; caster rate `2`, victim `4` | caster cursor `0x1C0` | the caster's `+0x1DC` bump |
///
/// Arm 4 also widens a ring of sixteen streaks about the caster every pass,
/// ahead of its gate, while its word (stepped by the frame step from arm 2's
/// `0`) is under `0x41` ([`thunder_needle_ring`], [`CaptureCamArm::ribbons`]).
/// Unlike the other two bodies it frames nothing through case 8.
///
/// PORT: FUN_801F74A0 (PROT 0962 `0xA3`; the camera arms, the two cursor
/// gates, the facings, the seat colour / rate stores and the streak ring)
pub fn thunder_needle_camera(
    st: &mut ModuleCamState,
    phase: u8,
    seats: ModuleCamSeats,
) -> CaptureCamArm {
    let s = SPEED_SCALAR as i16;
    let vb = st.victim_body.unwrap_or(seats.victim);
    let caster_facing = (heading(vb, seats.caster).wrapping_add(0x800)) & 0xFFF;
    let tr_z = CaptureDrift {
        tr_z: s,
        ..Default::default()
    };
    let mut arm = CaptureCamArm::default();
    match phase {
        0 | 1 => walk_in(&mut arm, phase, caster_facing),
        2 => {
            arm.caster_write.facing = Some(caster_facing);
            st.countdown.0 = SPEED_SCALAR << 7;
            // `sw zero,-0x7650(v0)` at `0x801F77B8`: the ring word.
            st.module_words[0] = 0;
            arm.shot = Some(wind_up_shot(0x20, 0x800, caster_facing, seats.victim));
        }
        3 => {
            arm.drift = Some(tr_z);
            arm.caster_write.rate = Some(3);
            arm.hold = st
                .caster_frame
                .is_some_and(|f| f < THUNDER_NEEDLE_STRIKE_CURSOR);
            if !arm.hold {
                // `lui 0x3ff0; sw 0x4(s3)` and `sb 4,0x21d(s3)`
                // (`0x801F78CC..0x801F78F0`).
                arm.victim_write.colour = Some(0x3FF0_0000);
                arm.victim_write.rate = Some(4);
                // `FUN_801DD4B0(0x200, ...)` at `0x801F788C`.
                arm.folds_hit = true;
            }
        }
        4 => {
            // The word climbs by the frame step once a pass (`lbu 0x393` /
            // `addu` at `0x801F796C..0x801F7978`), ahead of the ring the pass
            // draws and of the cursor gate. Stepped one a tick, a pass's ring
            // stood on the word its first tick held, `step - 1` short of
            // retail's: at step `4` every streak ran shorter by three
            // 128ths of the radius and drew fewer `rand()` words.
            let mut w = st.module_words[0];
            if st.opens_pass || st.frame_step <= 1 {
                w += i32::from(st.frame_step.max(1));
            }
            st.module_words[0] = w;
            if w <= THUNDER_NEEDLE_RING_SPAN {
                arm.ribbons = Some(CastRibbonRing {
                    points: super::capture::ribbon_points(&thunder_needle_ring(
                        seats.caster.x,
                        seats.caster.z,
                        w,
                    )),
                    trail_id: THUNDER_NEEDLE_RING_TRAIL,
                    count: THUNDER_NEEDLE_RING_STREAKS as u8,
                });
            }
            arm.drift = Some(tr_z);
            arm.caster_write.rate = Some(2);
            arm.victim_write.rate = Some(4);
            arm.hold = st
                .caster_frame
                .is_some_and(|f| f < THUNDER_NEEDLE_TAIL_CURSOR);
        }
        _ => {}
    }
    arm
}

/// The caster's height on `0xA4`'s arm 3, off its jump word `w`:
/// `-sin(16 w) / 8`, toward zero (`sll v0,a0,0x5` into the sine table
/// `*0x8007B81C`, `subu`, `+7`, `sra 3` at `0x801F70B8..0x801F70E0`).
pub fn gigaton_press_jump_height(w: i32) -> i16 {
    let s = i32::from(legaia_engine_system::trig::sin12((w * 16) as u16));
    ((-s) / 8) as i16
}

/// **Gigaton Press** (PROT 0962, body `0x801F6D54`, the same chain as
/// [`blade_breath_camera`]):
///
/// | arm | every pass | gate | as it passes |
/// |---|---|---|---|
/// | 0, 1 | the walk-in ([`blade_breath_camera`]) | - | - |
/// | 2 (`0x801F6FA0`) | - | - | cue `0x18D`; caster faces `h + 0x800`, clip `7` staged with the bump, rate `4`; shot pitch `0x20`, yaw `0x800 - facing`, TR `(0, 0x400, 0x800)` on the victim; the jump word `0x801F89B0 = 0` |
/// | 3 (`0x801F706C`) | caster rate `4`; TR z `+2s`; the jump word `+ d`, caster height `-sin(16 w) / 8` | caster cursor `0x100` | pool flush; five records on the caster at the pass's jump height; then caster height `0`; the `0x200` hit; victim rate `4`; the shake word `0x801F89B0 = 0x100` |
/// | 4 (`0x801F738C`) | TR z `+2s`; TR y `+-` the shake word, the sign flipping a pass; the word `- s d / 2` (floor `0`); victim rate `4`; case 8 is **not** called | the victim's `+0x1D9` at `0` or `8` | pool flush |
///
/// Arm 3's sixteen debris records (`rand() % 4` of four, on a ring of
/// radius `0x400` about the victim) are [`gigaton_press_debris`], which the
/// host seats on the arm's pass.
///
/// PORT: FUN_801F6D54 (PROT 0962 `0xA4`; the camera arms, the cursor and
/// settle gates, the jump arc, the shake and the rate stores)
pub fn gigaton_press_camera(
    st: &mut ModuleCamState,
    phase: u8,
    seats: ModuleCamSeats,
) -> CaptureCamArm {
    let s = SPEED_SCALAR as i16;
    let vb = st.victim_body.unwrap_or(seats.victim);
    let caster_facing = (heading(vb, seats.caster).wrapping_add(0x800)) & 0xFFF;
    let [mut w, mut toggle] = st.module_words;
    let mut arm = CaptureCamArm::default();
    match phase {
        0 | 1 => walk_in(&mut arm, phase, caster_facing),
        2 => {
            arm.caster_write.facing = Some(caster_facing);
            st.countdown.0 = SPEED_SCALAR << 7;
            w = 0;
            arm.shot = Some(wind_up_shot(0x20, 0x800, caster_facing, seats.victim));
        }
        3 => {
            arm.caster_write.rate = Some(4);
            arm.drift = Some(CaptureDrift {
                tr_z: 2 * s,
                ..Default::default()
            });
            w += 1;
            arm.caster_write.y = Some(gigaton_press_jump_height(w));
            arm.hold = st
                .caster_frame
                .is_some_and(|f| f < GIGATON_PRESS_STRIKE_CURSOR);
            if !arm.hold {
                // The five caster records read the jump height before the
                // zero lands (`0x801F70E0`, `0x801F70FC`, `0x801F72AC`), on
                // the word the passing pass stepped by its whole frame step
                // ahead of the cursor gate: the port's pass hands over on
                // its first tick, the rest of the step still owed
                // (`countdown.1`). Read on the first tick's word, the records
                // stood `12` deep where retail's stood `50` (step `4`).
                arm.spawn_caster_y = Some(gigaton_press_jump_height(w + i32::from(st.countdown.1)));
                arm.caster_write.y = Some(0);
                arm.victim_write.rate = Some(4);
                arm.folds_hit = true;
                // `li 0x100; sw -0x7650` / `sw zero,-0x764c`
                // (`0x801F7328..0x801F7338`).
                w = 0x100;
                toggle = 0;
            }
        }
        4 => {
            let mut drift = CaptureDrift {
                tr_z: 2 * s,
                ..Default::default()
            };
            // The shake steps once a battle frame: its sign flips a pass.
            if st.opens_pass {
                let up = toggle & 1 != 0;
                toggle += 1;
                drift.tr_y = if up { w as i16 } else { -(w as i16) };
                w = (w - ((SPEED_SCALAR * i32::from(st.frame_step.max(1))) >> 1)).max(0);
            }
            arm.drift = Some(drift);
            arm.victim_write.rate = Some(4);
            arm.hold = !st.victim_settled;
        }
        _ => {}
    }
    st.module_words = [w, toggle];
    arm
}

/// How a capture body's settle arm reads its victim, which the host turns
/// into `ModuleCamState::victim_settled`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CaptureVictimSettle {
    /// A standing victim back on clip `0`, a fallen one on the down clip `8`
    /// (PROT 0952's Bloody Horns, PROT 0950's Rolling Flare: `lhu +0x14C`,
    /// then `lbu +0x1D9` against `0` or `8`). PROT 0951's Scythe Wind also lets a
    /// fallen victim through once its prim word `+0x04` is `0`
    /// (`0x801F8110..0x801F8128`); a party seat's word is `0` only while a
    /// cast hides it, which nothing does under Scythe Wind's settle, and the
    /// engine's resting word `0` stands for the neutral one, so the host
    /// reads that body this way too.
    Rest,
    /// Either rest clip, `0` or `8`, whatever the HP: PROT 0962's Blade
    /// Breath and Gigaton Press test the playing clip `+0x1D9` alone (`bnez`
    /// on `0`, `bne` on `8`, `0x801F7440..0x801F7454` on Gigaton Press).
    EitherRestClip,
    /// [`Self::Rest`], and a fallen victim also once its prim word `+0x04`
    /// reads `0`: PROT 0949's arm 5 (`0x801F7460..0x801F7478`), which runs
    /// while its arm 0 has the whole field hidden (`sw zero,0x4`), so a victim
    /// the crystals fell settles at once.
    RestOrFaded,
    /// A standing victim back on clip `0`; a fallen party seat on the down
    /// clip `8`, a fallen monster seat once its prim word `+0x04` reads `0`
    /// and never on a clip. PROT 0955's three bodies fork on the victim's
    /// seat first (`sltiu v0,s1,0x3`): Terror Scream's arm 4
    /// (`0x801F7EB0..0x801F7F18`), Melt Spray's (`0x801F85F8..0x801F8660`)
    /// and Kiss of Death's (`0x801F8E14..0x801F8E7C`). A monster the cast
    /// felled holds the arm until its defeat fade has walked the word out.
    PartyRestMonsterFaded,
}

/// The [`CaptureVictimSettle`] rule of capture body `body` in PROT `entry`.
pub fn capture_victim_settle(entry: u32, body: Option<u32>) -> CaptureVictimSettle {
    match (entry, body) {
        (962, Some(BLADE_BREATH_BODY | GIGATON_PRESS_BODY)) => CaptureVictimSettle::EitherRestClip,
        (949, _) => CaptureVictimSettle::RestOrFaded,
        (955, _) => CaptureVictimSettle::PartyRestMonsterFaded,
        _ => CaptureVictimSettle::Rest,
    }
}

/// Whether a capture body's walk-in arms frame the caster through the
/// action SM's case 6 on every pass of the approach, and store phase `1` on
/// arm 0's pass so the walk runs on arm 1. The host's approach leg holds the
/// module while the caster walks, so it makes the call on the body's behalf.
///
/// `jal 0x801D5854` with `li a1,6` in the delay slot, once in each of the two
/// arms: PROT 0950 `0x5A` (`0x801F7BC4` / `0x801F7C68`), 0951 `0x36`
/// (`0x801F6BD4` / `0x801F6C10`) and `0x5B` (`0x801F79B8` / `0x801F7A5C`),
/// 0952 `0x5C` (`0x801F72E8` / `0x801F738C`) and `0xB8` (`0x801F6BDC` /
/// `0x801F6C80`), 0955 `0x6F` (`0x801F8128` / `0x801F8170`) and 0962's charge
/// bodies. PROT 0941's Steal frames on other arms and stays with its director.
pub fn capture_approach_follows(entry: u32, body: Option<u32>) -> bool {
    use crate::cast_module_ticks as t;
    match entry {
        950 => body == Some(crate::cast_arm_ticks::ROLLING_FLARE_TICK),
        951 => matches!(body, Some(t::CHAOS_FLARE_TICK | t::SCYTHE_WIND_TICK)),
        952 => matches!(body, Some(t::ASTRAL_SLASH_TICK | t::BLOODY_HORNS_TICK)),
        955 => body == Some(t::MELT_SPRAY_TICK),
        962 => matches!(
            body,
            Some(BLADE_BREATH_BODY | THUNDER_NEEDLE_BODY | GIGATON_PRESS_BODY)
        ),
        _ => false,
    }
}

/// Whether a walking body turns its victim onto the caster on every pass of
/// the walk. The bodies of [`capture_approach_follows`] all store the
/// victim's facing `+0x46` (the caster's plus `0x800`) on arm 0; PROT 0955's
/// Melt Spray alone stores it on arm 1 too (`0x801F8154..0x801F8164`), so its
/// victim keeps turning with the slime's sway.
pub fn capture_approach_turns_victim(entry: u32, body: Option<u32>) -> bool {
    entry == 955 && body == Some(crate::cast_module_ticks::MELT_SPRAY_TICK)
}

/// The caster's size class and body radius a walking body's arm 0 stores for
/// the walk, where it stores any: the range poll reads the class, so the walk
/// stops further out than the record's own.
pub fn capture_approach_reach(entry: u32, body: Option<u32>) -> Option<(u8, i16)> {
    (entry == 950 && body == Some(super::ROLLING_FLARE_BODY))
        .then_some(super::ROLLING_FLARE_WALK_REACH)
}

/// The yaw counter `ctx[+0x6DA]` a walking body's arm 0 stores before its
/// first case 6 (`li v0,0x200; sh v0,0x6DA(v1)`: PROT 0951 at `0x801F6B14` and
/// `0x801F78D4`, PROT 0952 at `0x801F6AF8` and `0x801F7204`).
pub fn capture_approach_yaw_base(entry: u32, body: Option<u32>) -> Option<i32> {
    use crate::cast_module_ticks as t;
    match (entry, body?) {
        (951, t::CHAOS_FLARE_TICK | t::SCYTHE_WIND_TICK)
        | (952, t::ASTRAL_SLASH_TICK | t::BLOODY_HORNS_TICK) => Some(0x200),
        _ => None,
    }
}

/// `0x801F7EA4..0x801F7F04`, arm 3: four records on the victim's `+0x34` /
/// `+0x44`, scale `0x1000`.
pub(super) const E962_A2_3: [ModuleSpawn; 4] = [
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8378),
        anchor: SpawnAnchor::Victim,
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_83D0),
        anchor: SpawnAnchor::Victim,
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8428),
        anchor: SpawnAnchor::Victim,
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8480),
        anchor: SpawnAnchor::Victim,
    },
];

/// `0x801F7830..0x801F7878`, `0xA3`'s arm 3: three records on the victim.
pub(super) const E962_A3_3: [ModuleSpawn; 3] = [
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_84D8),
        anchor: SpawnAnchor::Victim,
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_852C),
        anchor: SpawnAnchor::Victim,
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8940),
        anchor: SpawnAnchor::Victim,
    },
];

/// `0x801F7100..0x801F7178`, `0xA4`'s arm 3: five records on the caster's
/// `+0x34` / `+0x44`.
pub(super) const E962_A4_3: [ModuleSpawn; 5] = [
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_81E8),
        anchor: SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_823C),
        anchor: SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8290),
        anchor: SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_82F0),
        anchor: SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    },
    ModuleSpawn {
        record: SpawnRecord::Module(0x801F_8334),
        anchor: SpawnAnchor::CasterShifted { dy: 0, dz: 0 },
    },
];

/// `0xA4` arm 3's debris, the four records `rand() % 4` picks from
/// (`0x801F7240..0x801F7280`).
pub const GIGATON_PRESS_DEBRIS: [u32; 4] = [0x801F_8588, 0x801F_85D4, 0x801F_8620, 0x801F_866C];

/// `0xA4` arm 3's sixteen debris spawns (`0x801F717C..0x801F7294`), in call
/// order: point `i` at the victim's plane pair plus `trunc(sin(a) / 4)` on X
/// and `trunc(cos(a) / 4)` on Z for `a = i << 8` (the SCUS tables
/// `*0x8007B81C` / `*0x8007B7F8` read at `i << 9` bytes), on the floor with no
/// rotation, each record picked by its own `rand() % 4` (`FUN_80056798`).
pub fn gigaton_press_debris(victim: ModuleSeat, mut rand: impl FnMut() -> u32) -> Vec<ModuleSpawn> {
    (0..16u16)
        .map(|i| {
            let (sin, cos) = trig12(i << 8);
            let pos = [
                (i32::from(victim.x) + i32::from(sin) / 4) as i16,
                0,
                (i32::from(victim.z) + i32::from(cos) / 4) as i16,
            ];
            ModuleSpawn {
                record: SpawnRecord::Module(GIGATON_PRESS_DEBRIS[(rand() % 4) as usize]),
                anchor: SpawnAnchor::Literal { pos, rot: [0; 3] },
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {

    #[test]
    fn thunder_needle_ring_widens_and_turns_about_the_caster() {
        // Word 64: radius `4096 * 64 / 128 = 2048`, streak 0 at angle 64.
        let r = thunder_needle_ring(100, -200, 0x40);
        let (s0, c0) = legaia_engine_system::trig::trig12(0x40);
        assert_eq!(
            r[0],
            [
                100 + (i32::from(s0) * 64 / 128) as i16,
                0,
                -200 + (i32::from(c0) * 64 / 128) as i16
            ]
        );
        // Streak 4 sits a quarter turn on: `x` from the cosine side.
        let (s4, c4) = legaia_engine_system::trig::trig12(0x440);
        assert_eq!(
            r[4],
            [
                100 + (i32::from(s4) * 64 / 128) as i16,
                0,
                -200 + (i32::from(c4) * 64 / 128) as i16
            ]
        );
        // Word 0: every streak on the caster.
        assert!(thunder_needle_ring(5, 6, 0).iter().all(|p| *p == [5, 0, 6]));
    }

    #[test]
    fn thunder_needle_arm_four_draws_the_ring_for_its_span_only() {
        let seats = ModuleCamSeats::default();
        let mut st = ModuleCamState {
            opens_pass: true,
            frame_step: 1,
            ..Default::default()
        };
        thunder_needle_camera(&mut st, 2, seats);
        let drawn = (0..100)
            .filter(|_| thunder_needle_camera(&mut st, 4, seats).ribbons.is_some())
            .count();
        assert_eq!(drawn, THUNDER_NEEDLE_RING_SPAN as usize);
    }

    use super::*;

    #[test]
    fn arm_three_drifts_every_pass_and_waits_on_the_wind_up() {
        let seats = ModuleCamSeats::default();
        let mut st = ModuleCamState::default();
        let a = blade_breath_camera(&mut st, 2, seats);
        assert_eq!(a.shot.unwrap().tr, [0, 0x400, 0x800]);
        assert_eq!(st.countdown.0, SPEED_SCALAR << 7);
        st.caster_frame = Some(0x2F0);
        let a = blade_breath_camera(&mut st, 3, seats);
        assert!(a.hold);
        let d = a.drift.unwrap();
        assert_eq!((d.pitch, d.yaw, d.tr_z), (-1, -2, -4));
        st.caster_frame = Some(0x300);
        let a = blade_breath_camera(&mut st, 3, seats);
        assert!(!a.hold && a.end_frame);
        assert_eq!(a.victim_write.colour, Some(0x3FF));
    }

    #[test]
    fn thunder_needle_gates_both_arms_on_the_caster_cursor() {
        let seats = ModuleCamSeats::default();
        let mut st = ModuleCamState {
            caster_frame: Some(0xE0),
            ..Default::default()
        };
        assert!(thunder_needle_camera(&mut st, 3, seats).hold);
        st.caster_frame = Some(0xF0);
        let a = thunder_needle_camera(&mut st, 3, seats);
        assert!(!a.hold && a.folds_hit);
        assert_eq!(a.drift.unwrap().tr_z, SPEED_SCALAR as i16);
        st.caster_frame = Some(0x1B0);
        assert!(thunder_needle_camera(&mut st, 4, seats).hold);
        st.caster_frame = Some(0x1C0);
        assert!(!thunder_needle_camera(&mut st, 4, seats).hold);
    }

    #[test]
    fn gigaton_press_jumps_then_shakes_down_to_rest() {
        assert_eq!(gigaton_press_jump_height(0), 0);
        assert!(gigaton_press_jump_height(0x40) < -0x100);
        let seats = ModuleCamSeats::default();
        let mut st = ModuleCamState {
            caster_frame: Some(0x100),
            victim_settled: false,
            opens_pass: true,
            frame_step: 1,
            ..Default::default()
        };
        let a = gigaton_press_camera(&mut st, 3, seats);
        assert!(!a.hold && a.folds_hit);
        assert_eq!(a.caster_write.y, Some(0));
        // The strike's records stand on the pass's jump height, `w = 1`.
        assert_eq!(a.spawn_caster_y, Some(gigaton_press_jump_height(1)));
        assert_eq!(st.module_words, [0x100, 0]);
        let a = gigaton_press_camera(&mut st, 4, seats);
        assert!(a.hold);
        assert_eq!(a.drift.unwrap().tr_y, -0x100);
        let a = gigaton_press_camera(&mut st, 4, seats);
        assert_eq!(a.drift.unwrap().tr_y, 0x100 - 4);
    }

    /// A step-`4` pass that hands over on its first tick seats the strike's
    /// records on the word the whole pass reached (`w = 128 + 4`, retail's
    /// `50` on `nilboa_koru_pre_gigaton_press`), not on the first tick's.
    #[test]
    fn gigaton_press_records_read_the_whole_pass_word() {
        let mut st = ModuleCamState {
            caster_frame: Some(0x100),
            module_words: [128, 0],
            opens_pass: true,
            frame_step: 4,
            ..Default::default()
        };
        st.countdown.1 = 3;
        let a = gigaton_press_camera(&mut st, 3, ModuleCamSeats::default());
        assert!(!a.hold);
        assert_eq!(a.spawn_caster_y, Some(50));
        assert_eq!(a.spawn_caster_y, Some(gigaton_press_jump_height(132)));
    }

    /// The sixteen rocks sit on a `0x400` ring round the victim, one record
    /// per `rand() % 4` in call order. The picks are a retail RAM read of a
    /// `koru_strip_forced` cast's rocks on the arm's pass, the victim's
    /// ground pair `(-192, -564)`: point 0 straight down `+z`, point 4 on
    /// `+x`.
    #[test]
    fn gigaton_debris_rings_the_victim_one_pick_per_rock() {
        let victim = ModuleSeat {
            x: -192,
            y: 0,
            z: -564,
            facing: 0,
        };
        let picks = [0u32, 2, 2, 0, 2, 2, 1, 3, 0, 3, 2, 3, 1, 1, 0, 0];
        let mut k = 0;
        let rocks = gigaton_press_debris(victim, || {
            k += 1;
            picks[k - 1] + 4 * k as u32
        });
        assert_eq!(rocks.len(), 16);
        for (i, r) in rocks.iter().enumerate() {
            assert_eq!(
                r.record,
                SpawnRecord::Module(GIGATON_PRESS_DEBRIS[picks[i] as usize])
            );
        }
        let at = |i: usize| match rocks[i].anchor {
            SpawnAnchor::Literal { pos, rot } => (pos, rot),
            _ => panic!("literal"),
        };
        assert_eq!(at(0), ([-192, 0, 460], [0; 3]));
        assert_eq!(at(4), ([-192 + 1024, 0, -564], [0; 3]));
        assert_eq!(at(8), ([-192, 0, -564 - 1024], [0; 3]));
    }
}
