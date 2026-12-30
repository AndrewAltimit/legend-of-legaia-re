//! PROT 0914 (Gola Gola), 0915 (Mushura) and 0917 (Barra): each module's
//! whole phase chain as a director ([`ModuleProfile::director_body`]),
//! read off its tick's disassembly. Each countdown is a word in the module's
//! own image drained by the scalar times the delta ([`P`] a tick).
//!
//! What a director here carries: every gate and phase store, the shots, the
//! per-pass writes into the camera globals, the captions, the fades, the
//! creature seat and the clips the arms stage on it. What it does not: the
//! part spawns (the stager seats the module's record set on its first tick),
//! the writes to the other seats (hiding, scattering and re-seating the
//! monster row), and every hit beyond the one the band's fold lands on the
//! module's hit arm.
//!
//! See `ghidra/scripts/funcs/overlay_summon_gola_gola_0914_801f69f0.txt`,
//! `overlay_summon_mushura_0915_801f69d8.txt` and
//! `overlay_summon_barra_0917_801f6a30.txt`.
//!
//! The arms' fades are not reported here: the presentation hook
//! (`World::fire_cast_presentation`) fires them off the image's own decoded
//! call sites, on the arm timing these directors pace.

use super::body_kit::*;
use super::*;

// ---------------------------------------------------------------------------
// PROT 0914 - Gola Gola
// ---------------------------------------------------------------------------

/// PROT 0914's hit arm: its pass sweeps the living monster row through
/// `FUN_801DD0AC(0x12, 7, seat)` (`0x801F74A4..0x801F7890`).
pub const GOLA_GOLA_HIT_ARM: u8 = 0xD;

/// The cap of the creature's colour-word ramp in arm `0xE` (`0x801F790C..
/// 0x801F792C`).
pub const GOLA_GOLA_SHATTER_CAP: u16 = 0x7530;

/// The arm whose pass gives Gola Gola's attack clip its solo byte
/// (`0x801F72FC`, behind the park test at `0x801F72D8`).
pub const GOLA_GOLA_SOLO_ARM: u8 = 0xB;

/// The creature record entry arm `0xB`'s pass writes: the record's fourth
/// part offset (`lw v0,-0x6CA8(v0)` the record `0x801C9358`, `lw v0,0x58(v0)`),
/// clip `3`, the attack clip arm `0xA` stages.
pub const GOLA_GOLA_SOLO_CLIP: u8 = 3;

/// The solo byte arm `0xB`'s pass stores (`sb s7,0x87(v0)` at `0x801F72FC`,
/// `s7 = 1`) over the disc's `0`: the anim tick stamps the creature's history
/// ring `0x11` from then (`0x80048044..0x80048060`), so the spin of arms
/// `0xC..0xE` draws after-images (a `--ghost-trace` recording holds seat 7 at
/// depths `2` and `4` from arm `0xC`'s ramp to the cast's end).
pub const GOLA_GOLA_SOLO_FLAG: u8 = 1;

/// PROT 0914 (Gola Gola): every framing aims at the caster offset by
/// `(dx, -0x267)`.
///
/// | arm | gate | camera / writes |
/// |---|---|---|
/// | 0, 1 | - | cuts (`0x801F6B2C`, `0x801F6BA4`) |
/// | 2, 3 | - (the load) | TR z `+= 4 delta` a pass; arm 3 seats the creature `(0x400, -0x267)` off the caster, facing `0`, raises its floor clip, stages clip `1` and frames it over `0x40` frames |
/// | 4..6 | the creature's clip cursor `+0x68` past `0x100` / `0x200` / `0x300` | three `0x40` / `0x70`-frame framings |
/// | 7 | creature clip `0` | `0x40`-frame rise; clip `2` staged |
/// | 8 | the cursor past `0x200` | `0x40`-frame framing, floor clip dropped, the spell name |
/// | 9 | until clip `2` plays | word `= scalar * 180` |
/// | 0xA | word | a `0xC0`-frame tilt onto the caster, the attack name, clip `3` |
/// | 0xB | the clip's park (`+0x21B` off `0xFF`) | yaw `+= 4 p` a pass; word `= 0`; a red fade in |
/// | 0xC | word `+= p` until `word >> 4 + 2` reaches `0x20` | yaw and TR z `+= 4 p`; the park re-armed and the rate ramped to that byte; word `= scalar * 0x70` |
/// | 0xD | word | yaw / TR z `+= 4 p`, pitch `-= p`; on its pass the hit, a `0x40`-frame framing of the target (a group by its centroid, TR z four extents; a seat at two thirds of the depth), two fades; word `+= scalar << 7` |
/// | 0xE | the row settled and the word spent | the creature breaks up (`+= delta << 7` a pass, capped at `0x7530`); yaw `+= p / 2`, TR z `+= 4 p`; then `0xFF` |
/// | 0xFF | - | `ctx[+0x6DA] = 0`; the creature's loop counter cleared; done |
///
/// The frame and park waits are bounded ([`HOST_WAIT_CAP`]) so a creature
/// the host stops animating cannot hold the band.
///
/// PORT: FUN_801F69F0 (PROT 0914; the whole phase chain's gates, camera writes, captions, creature seat, clips, rate, loop window and colour word - the row's reaction writes not carried)
pub fn gola_gola_direct(st: &mut ModuleCamState, phase: u8, seats: ModuleCamSeats) -> ArmDirection {
    let c = seats.caster;
    let at = |dx: i32| [-i32::from(c.x) - dx, 0, -i32::from(c.z) + 0x267];
    let tr_z = Some(drift(0, 0, 0, 0, 4 * D));
    match phase {
        0 => cut([0, 0x800], [0, 0x600, 0x600], at(0x400), 1),
        1 => cut([0x200, 0x400], [0, 0, 0x600], at(0x18E), 1),
        2 => with_drift(ArmDirection::PASS, tr_z),
        3 => {
            st.creature = Some(ModuleSeat {
                x: (i32::from(c.x) + 0x400) as i16,
                y: 0,
                z: (i32::from(c.z) - 0x267) as i16,
                facing: 0,
            });
            st.creature_floor_clip = true;
            st.creature_stage = Some(1);
            with_drift(
                cut([-0x180, 0x400], [0, 0x600, 0x100], at(0x400), 0x40),
                tr_z,
            )
        }
        // `lh v0,0x68(node); slti v0,v0,0x100 / 0x200 / 0x300; bne` - the
        // arms hold until the creature's clip cursor reaches the frame
        // (`0x801F6D88`, `0x801F6E30`, `0x801F6EC4`).
        4 if frame_wait(st, phase, 0x100) => ArmDirection::HOLD,
        5 if frame_wait(st, phase, 0x200) => ArmDirection::HOLD,
        6 if frame_wait(st, phase, 0x300) => ArmDirection::HOLD,
        4 => cut([-0x180, 0xC00], [0, 0x600, 0x100], at(0x400), 0x40),
        5 => cut([0x200, 0xC00], [0, 0, 0x800], at(0x672), 0x40),
        6 => cut([0, 0x800], [0, 0x600, 0x1000], at(0x400), 0x70),
        7 => {
            if clip_wait(st, |k| k == 0) {
                return ArmDirection::HOLD;
            }
            st.creature_stage = Some(2);
            cut([-0x100, 0x800], [0, 0x2000, 0x1000], at(0x400), 0x40)
        }
        8 => {
            // `slti v0,v0,0x200` on the cursor at `0x801F7004`.
            if frame_wait(st, phase, 0x200) {
                return ArmDirection::HOLD;
            }
            st.creature_floor_clip = false;
            caption(
                cut([-0x80, 0x900], [0x200, 0x600, 0x800], at(0x400), 0x40),
                ModuleCaption::SpellName,
            )
        }
        9 => {
            if clip_wait(st, |k| k != 2) {
                return ArmDirection::HOLD;
            }
            st.countdown.0 = S * 180;
            ArmDirection::PASS
        }
        0xA => {
            if counted(st, P) {
                return ArmDirection::HOLD;
            }
            // `+0x1DA` and `+0x1DC` together (`0x801F7208..0x801F721C`).
            st.creature_stage = Some(3);
            st.creature_restage = true;
            caption(
                cut([0x400, 0x900], [0, 0, 0x800], on(c), 0xC0),
                ModuleCaption::AttackName,
            )
        }
        0xB => {
            let d = Some(drift(0, 4 * P, 0, 0, 0));
            // `lbu v0,0x21b(s5); beq v0,0xff` at `0x801F72D0`: the attack
            // clip arm `0xA` cut to has not reached its park frame.
            if park_wait(st, phase) {
                return held(d);
            }
            st.countdown.0 = 0;
            with_drift(ArmDirection::PASS, d)
        }
        0xC => {
            let d = Some(drift(0, 4 * P, 0, 0, 4 * P));
            // Every pass re-arms the creature's park (`0x801F73E0`) and
            // ramps its rate `+0x21D = word >> 4 + 2` (`0x801F7418`).
            st.creature_loop_arm = true;
            st.countdown.0 += P;
            let rate = (st.countdown.0 >> 4) + 2;
            if rate < 0x20 {
                st.creature_rate = Some(rate as u8);
                return held(d);
            }
            st.creature_rate = Some(0x20);
            st.countdown.0 = S * 0x70;
            with_drift(ArmDirection::PASS, d)
        }
        GOLA_GOLA_HIT_ARM => {
            let d = Some(drift(-P, 4 * P, 0, 0, 4 * P));
            if counted(st, P) {
                return held(d);
            }
            st.countdown.0 += S << 7;
            // The shot reads the yaw global after this pass's drift
            // (`0x801F74F0..0x801F74FC`, read back at `0x801F7630`): its yaw
            // gap is zero, so the yaw lane never walks and the drift of arm
            // `0xE` runs on it.
            // The pass's whole drift is in the global by then: on a tick
            // that hands over, the ticks of its pass still owed too.
            let yaw = st.live_yaw.map_or(0, i32::from) + 4 * P * (1 + i32::from(st.countdown.1));
            let shot = match (st.target_code, st.target_aim) {
                (Some(code), Some(a)) if code >= 8 => cut(
                    [0x80, yaw],
                    [0, 0x500, 4 * i32::from(a.extent)],
                    [i32::from(a.centroid_x), 0, i32::from(a.centroid_z)],
                    0x40,
                ),
                _ => cut(
                    [0x40, yaw],
                    [0, 0x600, 2 * i32::from(seats.depth_raw as i16) / 3],
                    on(seats.victim),
                    0x40,
                ),
            };
            // Retail's pass drifts first and builds the shot from the
            // drifted yaw, so the yaw lane has no gap and arm `0xE`'s drift
            // runs on it from the next pass.
            ArmDirection {
                drift_first: true,
                ..with_drift(shot, d)
            }
        }
        0xE => {
            let d = Some(drift(0, P / 2, 0, 0, 4 * P));
            // Every pass re-arms the park (`0x801F78B0`).
            st.creature_loop_arm = true;
            let w = st.creature_shatter.unwrap_or(0);
            st.creature_shatter =
                Some(w.saturating_add((D << 7) as u16).min(GOLA_GOLA_SHATTER_CAP));
            let drained = st.pass_word() > 0;
            if drained {
                st.countdown.0 -= P;
            }
            if !st.row_settled || st.countdown.0 > 0 {
                return held(d);
            }
            if drained {
                st.countdown.drain_rest(P);
            }
            // The exit steps the creature's clip back one with the `+0x1DC`
            // bump (`addiu v0,v0,-1` / `addiu v1,v1,1` at `0x801F7A14..
            // 0x801F7A34`): arm `0xA`'s attack clip `3` cuts back to `2` as
            // the creature is hidden.
            st.creature_stage = Some(2);
            st.creature_restage = true;
            finish(caption(
                with_drift(ArmDirection::PASS, d),
                ModuleCaption::Cleared,
            ))
        }
        0xFF => {
            st.yaw_base = 0;
            st.creature_loop_release = true;
            ArmDirection::HOLD
        }
        _ => ArmDirection::HOLD,
    }
}

// ---------------------------------------------------------------------------
// PROT 0915 - Mushura
// ---------------------------------------------------------------------------

/// PROT 0915's hit arm: the rampage, whose passes hit every monster the
/// creature reaches (`0x801F77E4`). Arm 7's quarter hit on the latched
/// victim, which cannot kill, is not carried.
pub const MUSHURA_HIT_ARM: u8 = 0xC;

/// PROT 0915 (Mushura): the victim is latched at arm 0.
///
/// | arm | gate | camera / writes |
/// |---|---|---|
/// | 0, 1 | - | a cut on the victim, the same pitched to `0x200` over `0x80` frames |
/// | 2, 3 | - (the load) | word `= scalar << 6` |
/// | 4 | word | a cut half a turn of `0x800` past the victim; `+= scalar << 6` |
/// | 5 | word | the creature seated `(v.x, v.z - 0xA00)`, facing `0`; `+= scalar << 6` |
/// | 6 | word | a `0x40`-frame framing on the victim; `+= scalar << 6` |
/// | 7 | word above `scalar << 5` | (the victim's quarter hit) |
/// | 8 | word | a `0x20`-frame framing of the creature, facing `0xB00`; the spell name; `+= scalar * 180` |
/// | 9 | word | the creature turned onto the victim and framed; the attack name; clip `1`; `+= scalar * 120` |
/// | 0xA | word, TR z `+= 4 p` a pass | clip `2`; a cut on the creature; `+= scalar * 120` |
/// | 0xB | word, pitch `-= p / 2` a pass | `+= scalar << 8` |
/// | 0xC | word | the rampage: a `0xC`-frame framing of the creature every pass |
/// | 0xD | the creature's tint word, fed by the host | a `0xC`-frame framing every pass; the caption cleared; `0xFF` |
///
/// The creature's walk through arms 6..8 and its rampage chase are the
/// host's (`World::apply_mushura_run`), which keeps the director's creature
/// seat on the live stand; arm 0xC's chase runs ahead of the director, so
/// each rampage framing follows the turn of its own pass. The arm 0xD
/// framing aims at the world anchor `0x80089118` / `0x80089120`, which holds
/// the last rampage framing's focus: the creature's stand as arm 0xC left it.
///
/// PORT: FUN_801F69D8 (PROT 0915; the whole phase chain's gates, camera writes, captions, creature seat and clips - the seat scatter, the creature's walk and steering, part spawns and the arm-7 hit not carried)
pub fn mushura_direct(st: &mut ModuleCamState, phase: u8, seats: ModuleCamSeats) -> ArmDirection {
    let v = seats.victim;
    let creature = st.creature.unwrap_or_default();
    let f = i32::from(creature.facing);
    let counted_rearm = |st: &mut ModuleCamState, add: i32| -> bool {
        if counted(st, P) {
            return true;
        }
        st.countdown.0 += add;
        false
    };
    match phase {
        0 => cut([0, 0x800], [0, 0x400, 0x800], on(v), 1),
        1 => cut([0x200, 0x800], [0, 0x400, 0x800], on(v), 0x80),
        2 => ArmDirection::PASS,
        3 => {
            st.countdown.0 = S << 6;
            ArmDirection::PASS
        }
        4 => {
            if counted_rearm(st, S << 6) {
                return ArmDirection::HOLD;
            }
            cut(
                [-0x40, 0xA00],
                [0, 0x500, 0x1000],
                [-i32::from(v.x), 0, 0x800 - i32::from(v.z)],
                1,
            )
        }
        5 => {
            if counted_rearm(st, S << 6) {
                return ArmDirection::HOLD;
            }
            st.creature = Some(ModuleSeat {
                x: v.x,
                y: 0,
                z: (i32::from(v.z) - 0xA00) as i16,
                facing: 0,
            });
            ArmDirection::PASS
        }
        6 => {
            if counted_rearm(st, S << 6) {
                return ArmDirection::HOLD;
            }
            cut([-0x40, 0xE00], [0, 0x500, 0xC00], on(v), 0x40)
        }
        7 => gate(st.countdown.holds_after_drain(P, S << 5)),
        8 => {
            if counted_rearm(st, S * 180) {
                return ArmDirection::HOLD;
            }
            let c = ModuleSeat {
                facing: 0xB00,
                ..creature
            };
            st.creature = Some(c);
            caption(
                cut([0, 0xE00], [0, 0x500, 0xC00], on(c), 0x20),
                ModuleCaption::SpellName,
            )
        }
        9 => {
            if counted_rearm(st, S * 120) {
                return ArmDirection::HOLD;
            }
            // The pass steps the victim back `0xCA` (`sh v0,0x38(s1)` at
            // `0x801F7494`) before it turns the creature onto it
            // (`jal 0x80019B28` at `0x801F7578`): a creature that has run
            // past the victim's old stand faces its new one.
            let moved = ModuleSeat {
                z: v.z.wrapping_add(0xCA),
                ..v
            };
            let c = ModuleSeat {
                facing: heading(creature, moved),
                ..creature
            };
            st.creature = Some(c);
            // `+0x1DA` and `+0x1DC` together (`0x801F75FC`, `0x801F7608`).
            st.creature_stage = Some(1);
            st.creature_restage = true;
            caption(
                cut(
                    [0x40, 0x800 - i32::from(c.facing)],
                    [0, 0x500, 0x800],
                    on(c),
                    1,
                ),
                ModuleCaption::AttackName,
            )
        }
        0xA => {
            let d = Some(drift(0, 0, 0, 0, 4 * P));
            st.creature_stage = Some(2);
            if counted_rearm(st, S * 120) {
                return held(d);
            }
            with_drift(cut([0x2E0, -f], [0, 0x400, 0x1000], on(creature), 1), d)
        }
        0xB => {
            let d = Some(drift(-(P / 2), 0, 0, 0, 0));
            if counted_rearm(st, S << 8) {
                return held(d);
            }
            with_drift(ArmDirection::PASS, d)
        }
        MUSHURA_HIT_ARM => {
            let shot = cut([0x100, -f], [0, 0x400, 0x1000], on(creature), 0xC);
            ArmDirection {
                hold: st.countdown.holds_after_drain(P, 0),
                ..shot
            }
        }
        // The framing re-arms every pass; the arm ends when the fade arm 0xC's
        // pass raised has eased the creature's word to `0` (`0x801F7EB0`).
        // Its focus is the focus pair `0x80089118` / `0x80089120` itself, so
        // it stays where arm 0xC's last glide left it: framed on the
        // creature, the `0x8D` film's focus walked `(720, 262)` to
        // `(817, 520)` where retail's holds.
        0xD => {
            // The pose holds the focus as the world point; the builder's
            // stack trio is its negation.
            let focus = st.live_focus.map_or(on(creature), |f| [-f[0], 0, -f[2]]);
            let shot = cut([0, -f], [0, 0x400, 0], focus, 0xC);
            if st.creature_word_up {
                ArmDirection { hold: true, ..shot }
            } else {
                finish(caption(shot, ModuleCaption::Cleared))
            }
        }
        _ => ArmDirection::HOLD,
    }
}

// ---------------------------------------------------------------------------
// PROT 0917 - Barra
// ---------------------------------------------------------------------------

/// PROT 0917's hit arm: its pass, once the dropped victim lands, rolls
/// `FUN_801DD0AC(0x12, 7, target)` (`0x801F7C48`).
pub const BARRA_HIT_ARM: u8 = 0xD;

/// PROT 0917's arm whose pass puts the creature into the capture / defeat
/// fade (`+0x21C = 2`, `+0x225 = 2` at `0x801F7FE4..0x801F7FE8`): it fades
/// out additive before arm 0xF frames the struck row on the ground.
pub const BARRA_CREATURE_FADE_ARM: u8 = 0xE;

/// Arms 4 and 5 pull the TR z global in by `p << 7` a pass from the `0xFFFF`
/// arm 3 / 4 store, to below `0x801` and `0xC01`.
const BARRA_PULL: i32 = P << 7;

/// PROT 0917 (Barra): the module stores the camera globals straight in arms
/// 3..6 and 0xC; the port lands each store as a one-frame cut on the origin,
/// where arm 4 has moved the victim. Its two module ramps (the TR z pull of
/// arms 4 / 5 and the victim's fall in arm 0xD) are modelled on
/// [`ModuleCamState::ramp`].
///
/// | arm | gate | camera / writes |
/// |---|---|---|
/// | 0 | - | a cut a quarter unit back from the victim |
/// | 1 | TR y below `0x800` | TR y `+= p`, pitch `-= p / 2` a pass |
/// | 2 | - (the CD poll) | word `= scalar << 6` |
/// | 3 | word | TR `(·, 0x400, 0xFFFF)`, yaw `0x800`, pitch `0`; the creature seated on the origin |
/// | 4 | TR z `-= p << 7` while at or above `0x801` | TR `(·, 0x400, 0xFFFF)`, yaw `0`, pitch `0x60` |
/// | 5 | the same to `0xC01` | TR `(·, 0x800, 0x2000)`, yaw `0x700`, pitch `-0x40`; a white fade in after `0xC0`; clip `1`; word `= 0` |
/// | 6 | word `+= p / 8` until `0x100` | pitch `-= p / 8` / TR z `-= 12 p` to `0xA0`, then TR z `+= 32 p` / pitch `+= p / 2`; yaw `= word + 0x700` (`+ 0xF00` from `0x51`); clip `2` after clip `1`; on its pass a cut, the fade out, word `= scalar << 8` |
/// | 7 | word, TR y `-= p` a pass | the spell name; `+= scalar * 180` |
/// | 8 | word | a cut; the attack name; word `= 0` |
/// | 9 | word `+= p / 8` until `0x81` | word `= scalar << 5` |
/// | 0xA | word | `+= scalar << 6` |
/// | 0xB | word | a cut on the creature (`z = -2 drop`); `+= scalar << 8` |
/// | 0xC | word, TR z `+= 3 p` a pass | TR `(0x1000, 0x1000, 0x42D3)`, yaw `0x8C4`, pitch `0xFE0`; clip `3`, cut in; word `= 0` |
/// | 0xD | the victim's fall (`+0x36 += 16 p` from `-0x2000`); word `+= p / 8` a pass | clip `4` after clip `3`; the hit |
/// | 0xE | word `+= p / 8` until `0x56`, on from arm 0xD's | word `= scalar << 7` |
/// | 0xF | word, the creature's word out, then the victim settled | every pass a cut on the victim's display pair at a third of the depth, TR z easing from half the depth; on its pass the victim back on arm 4's saved seat, the focus and yaw stored onto it; the caption cleared; `0xFF` |
///
/// PORT: FUN_801F6A30, overlay_summon_barra_0917_801f6a30 (PROT 0917; the whole phase chain's gates, camera writes and stores, captions, creature seat and clips - the seat swaps and the victim and creature arcs are the engine's `World::apply_barra_writes`; part spawns and the epilogue's ctx bytes not carried)
pub fn barra_direct(st: &mut ModuleCamState, phase: u8, seats: ModuleCamSeats) -> ArmDirection {
    let v = seats.victim;
    // The global TR z lands as stored: a raw TR z through the builder's
    // prescale can miss it by a unit or two (arm 0xC's `0x42D3`). A store
    // arms no walker task (`frames` `0`): arm 5's `sw` / `sh` run at
    // `0x801F6FB4..0x801F6FD4` with no builder call.
    let store = |pitch: i32, yaw: i32, tr: [i32; 3]| ArmDirection {
        tr_z_store: Some(tr[2]),
        ..cut([pitch, yaw], [tr[0], tr[1], raw_tr_z(tr[2])], [0; 3], 0)
    };
    let depth = i32::from(seats.depth_raw as i16);
    // Arms 3 and 4 store TR z `0xFFFF` as a word (`sw` at `0x801F6E68` and
    // `0x801F6F3C`): the global reads `65535` and arms 4 / 5 pull it in from
    // there. Through the builder's halfword it would wrap to `-13109`.
    let far_store = |dir: ArmDirection| ArmDirection {
        tr_z_store: Some(0xFFFF),
        ..dir
    };
    match phase {
        0 => {
            let h = heading(v, seats.caster).wrapping_add(0x800) & 0xFFF;
            let (sin, cos) = trig12(h);
            st.tr_y = 0x400;
            cut(
                [0, i32::from(yaw_from(0x800, h))],
                [0, 0x400, 0x400],
                [
                    -i32::from(v.x) + i32::from(sin) / 4,
                    0,
                    -i32::from(v.z) + i32::from(cos) / 4,
                ],
                1,
            )
        }
        // The climb tests TR y once a pass, ahead of its `+= p` (`slti
        // 0x800`): a pass that opens under the line climbs on all its ticks.
        1 => {
            if st.pass_tr_y() < 0x800 {
                st.tr_y += P;
                return ArmDirection::HOLD.nudged(ModuleNudge {
                    pitch: -(P >> 1) as i16,
                    tr_x: 0,
                    tr_y: P as i16,
                    tr_z: 0,
                    creature_y: 0,
                });
            }
            ArmDirection::PASS
        }
        2 => {
            st.countdown.0 = S << 6;
            ArmDirection::PASS
        }
        3 => {
            if counted(st, P) {
                return ArmDirection::HOLD;
            }
            st.creature = Some(ModuleSeat::default());
            st.ramp = 0xFFFF;
            far_store(store(0, 0x800, [0, 0x400, 0]))
        }
        4 | 5 => {
            st.ramp -= BARRA_PULL;
            let floor = if phase == 4 { 0x801 } else { 0xC01 };
            if st.ramp >= floor {
                return held(Some(drift(0, 0, 0, 0, -BARRA_PULL)));
            }
            if phase == 4 {
                st.saved_victim = Some(v);
                st.ramp = 0xFFFF;
                return far_store(store(0x60, 0, [0, 0x400, 0]));
            }
            st.countdown.0 = 0;
            // `+0x1DC` and `+0x1DA` both bumped (`0x801F703C..0x801F7058`):
            // clip 1, cut in at once.
            st.creature_stage = Some(1);
            st.creature_restage = true;
            store(-0x40, 0x700, [0, 0x800, 0x2000])
        }
        6 => {
            // Every pass, held or not (`lbu v0,0x1d9(s4)` / `bne v0,t5` /
            // `sb v0,0x1da(s4)` at `0x801F70E4..0x801F70F4`): with clip 1
            // playing, clip 2 waits for its natural end (no `+0x1DC` bump).
            if st.creature_clip == Some(1) {
                st.creature_stage = Some(2);
            }
            st.countdown.0 += P / 8;
            let cd = st.countdown.0;
            // Retail adds the whole pass's `p / 8` in one store and tests the
            // sum (`0x801F70D4..0x801F7104`), so every tick of a pass drifts
            // the way the pass's end word picks: a pass that carries the word
            // across `0xA0` climbs on all its vsyncs, not only the ones past
            // the line. Tested tick by tick, the Gobu Gobu film's (`0x8F`)
            // turn-round pass sank a vsync first and every later pass of the
            // arc stood `352` TR z units short.
            let end = cd + P / 8 * i32::from(st.countdown.1);
            if end < 0x100 {
                let (pitch, tr_z) = if end <= 0xA0 {
                    (-(P / 8), -12 * P)
                } else {
                    (P / 2, 32 * P)
                };
                let base = if end >= 0x51 { 0xF00 } else { 0x700 };
                let yaw = yaw_to(st, cd + base);
                return held(Some(drift(pitch, yaw, 0, 0, tr_z)));
            }
            st.countdown.0 = S << 8;
            cut([0xC0, 0x880], [0, 0xC00, 0x700], [0; 3], 1)
        }
        7 => {
            let d = Some(drift(0, 0, 0, -P, 0));
            if counted(st, P) {
                return held(d);
            }
            st.countdown.0 += S * 180;
            caption(with_drift(ArmDirection::PASS, d), ModuleCaption::SpellName)
        }
        8 => {
            if counted(st, P) {
                return ArmDirection::HOLD;
            }
            st.countdown.0 = 0;
            caption(
                cut([0, 0], [0, 0x300, 0], [0; 3], 1),
                ModuleCaption::AttackName,
            )
        }
        9 | 0xE => {
            st.countdown.0 += P / 8;
            let (end, rearm) = if phase == 9 {
                (0x81, S << 5)
            } else {
                (0x56, S << 7)
            };
            if st.countdown.0 < end {
                return ArmDirection::HOLD;
            }
            st.countdown.0 = rearm;
            ArmDirection::PASS
        }
        0xA => {
            if counted(st, P) {
                return ArmDirection::HOLD;
            }
            st.countdown.0 += S << 6;
            ArmDirection::PASS
        }
        0xB => {
            if counted(st, P) {
                return ArmDirection::HOLD;
            }
            st.countdown.0 += S << 8;
            // The focus trio's `z` is the drop word doubled (`lh v0,-0x6ca2`
            // / `sllv` / `sh v0,0x34(sp)` at `0x801F7918..0x801F7930`): the
            // creature arm 9's pass left at `z = -2 drop`, which with the
            // victim at `z = -drop` is the victim's `-2 z`.
            cut(
                [-4, 0x900],
                [0, 0x2000, 0x800],
                [0, 0, -2 * i32::from(v.z)],
                1,
            )
        }
        0xC => {
            let d = Some(drift(0, 0, 0, 0, 3 * P));
            if counted(st, P) {
                return held(d);
            }
            st.countdown.0 = 0;
            // `+0x1DA` and `+0x1DC` both bumped (`0x801F7B68..0x801F7B94`):
            // arm 6's clip 2 becomes 3, cut in at once.
            st.creature_stage = Some(3);
            st.creature_restage = true;
            // The victim and the creature hang at `+0x36 = -0x2000`.
            st.ramp = -0x2000;
            // The stores leave the focus globals alone (none of
            // `0x80089118..` at `0x801F7B40..0x801F7B60`): the focus stays on
            // arm 0xB's cut, `z = -2 v.z`, the victim's doubled drop.
            let focus = st
                .live_focus
                .map_or([0, 0, -2 * i32::from(v.z)], |f| [-f[0], -f[1], -f[2]]);
            let mut d = store(0xFE0, 0x8C4, [0x1000, 0x1000, 0x42D3]);
            if let Some(shot) = d.shot.as_mut() {
                shot.focus = focus.map(|c| c as i16);
            }
            d
        }
        BARRA_HIT_ARM => {
            // Every pass (`0x801F7C48..0x801F7C5C`): with clip 3 playing,
            // clip 4 waits for its natural end.
            if st.creature_clip == Some(3) {
                st.creature_stage = Some(4);
            }
            st.ramp += 16 * P;
            // The arm also steps the word by `p / 8` every pass (the
            // creature's arc, `0x801F7CB0..0x801F7CE0`), and arm 0xE climbs
            // on from where it leaves it rather than from zero.
            st.countdown.0 += P / 8;
            // Both climb by the whole pass: a tick that leaves climbs for the
            // ticks of its pass still owed too, or arm 0xE opens short.
            let held = st.ramp < 0;
            if !held {
                let owed = i32::from(st.countdown.1);
                st.ramp += 16 * P * owed;
                st.countdown.0 += P / 8 * owed;
            }
            gate(held)
        }
        0xF => {
            let full = S << 7;
            // The ease reads the word ahead of the pass's drain
            // (`lw v0,-0x6cb4(s1)` at `0x801F8084`, the drain after the cut):
            // every tick of a multi-vsync pass on the word its pass opened
            // on, unclamped - a pass that overshot zero leaves it negative,
            // and the cast's last passes ease past the half depth.
            let ease = ((full - st.pass_word()) * (depth / 2)) / full;
            // The cut frames the victim's display pair `+0x3C` / `+0x40`
            // (`lhu v0,0x3c(s3)` / `lhu v1,0x40(s3)` at `0x801F8068` /
            // `0x801F8078`), which its knockdown clip carries off the live
            // pair the arm-4 seat stood it on.
            let body = st.victim_body.unwrap_or(v);
            let shot = cut([0, 0x80], [0, depth / 3, depth / 2 + ease], on(body), 1);
            if st.countdown.0 > 0 && st.countdown.holds_after_drain(P, 0) {
                return ArmDirection { hold: true, ..shot };
            }
            // The creature's word, eased out by arm 0xE's defeat fade
            // (`lw v0,0x4(s4)` / `bne` at `0x801F816C..0x801F8174`): the cast
            // waits for the creature to have faded.
            if st.creature_word_up {
                return ArmDirection { hold: true, ..shot };
            }
            if !st.victim_settled {
                return ArmDirection { hold: true, ..shot };
            }
            // The exit puts the victim back on its saved seat and stores the
            // camera straight onto it after the shot: the focus words
            // `0x80089118` / `0x80089120` on the seat, the yaw global on its
            // heading negated (`0x801F81B4..0x801F8204`). The shot's walker
            // task steps over them on the same frame ([`ModuleSeatStore`]).
            let back = st.saved_victim.unwrap_or(v);
            let exit = ArmDirection {
                seat_store: Some(ModuleSeatStore {
                    yaw: (back.facing as i16).wrapping_neg(),
                    focus_xz: [back.x, back.z],
                }),
                ..shot
            };
            finish(caption(exit, ModuleCaption::Cleared))
        }
        _ => ArmDirection::HOLD,
    }
}

/// PROT 0917's backdrop scroll: the module words `0x801F9360` (`u`) and
/// `0x801F9362` (`v`) one pass of arm `phase` leaves, and the scanline wash's
/// sample origin `ctx[+0x285]` / `+0x286` the tick epilogue
/// (`0x801F8230..0x801F82A0`) builds from them.
///
/// Arm 6's pass arms the wash in scanline mode `1` (`0x801F73D0..0x801F7400`),
/// so from arm 7 on the sky the arms draw is the uploaded page sampled from
/// this origin, and the arms slide it:
///
/// | arm | every pass | on the pass |
/// |---:|---|---|
/// | 0 | both `= 0` (`0x801F6C68..0x801F6C7C`) | |
/// | 7 | `v += 4p`, `u -= p` (`0x801F7484..0x801F74A8`) | |
/// | 8 | `u -= p` (`0x801F75A0..0x801F75AC`) | `v = 0x2000`, `u -= 0x6000` (`0x801F7650..0x801F7664`) |
/// | 9 | `v -= 4p` (`0x801F76A8..0x801F76BC`) | |
/// | `0xA` | `v -= 2p` (`0x801F7800..0x801F7818`) | |
/// | `0xB` | `v -= p` (`0x801F78B0..0x801F78BC`) | `v = 0`, `u -= 0x6000` (`0x801F793C..0x801F794C`) |
/// | `0xC` | `v += 8p` while the wash alpha lasts (`0x801F7AEC..0x801F7AFC`) | |
///
/// `p` is the pass's scalar times its frame step. The epilogue stores
/// `u >> 8` as the start `u`, and `v >> 8` as the start row clamped to
/// `0..=0x20` (`bgez` / `slti 0x2001`); the Done arm stores both `0`
/// (`0x801F8220..0x801F822C`).
///
/// PORT: overlay_summon_barra_0917_801f6a30 (PROT 0917; the backdrop words `0x801F9360` / `0x801F9362` and the epilogue's `ctx[+0x285]` / `+0x286` stores)
pub fn barra_backdrop_scroll(
    phase: u8,
    passed: bool,
    wash_live: bool,
    words: (u16, u16),
    p: i32,
) -> ((u16, u16), (u8, u8)) {
    let (mut u, mut v) = (words.0 as i32, words.1 as i32);
    match phase {
        0 => (u, v) = (0, 0),
        7 => {
            v += 4 * p;
            u -= p;
        }
        8 => {
            u -= p;
            if passed {
                v = 0x2000;
                u -= 0x6000;
            }
        }
        9 => v -= 4 * p,
        0xA => v -= 2 * p,
        0xB => {
            v -= p;
            if passed {
                v = 0;
                u -= 0x6000;
            }
        }
        0xC if wash_live => v += 8 * p,
        _ => {}
    }
    let words = (u as u16, v as u16);
    if phase == 0xFF {
        return (words, (0, 0));
    }
    let row = match words.1 as i16 {
        r if r < 0 => 0,
        r if r > 0x2000 => 0x20,
        r => (r as u16 >> 8) as u8,
    };
    (words, ((words.0 >> 8) as u8, row))
}

/// PROT 0917's stage byte `ctx[+0x278]` for one pass of arm `phase`, with
/// `word` the module word `0x801F934C` as the pass leaves it:
///
/// | arm | store |
/// |---:|---|
/// | 2 | `2` on the pass (`0x801F6DEC`) |
/// | 3 | the phase, `3`, on the pass (`sb s1` at `0x801F6E90`) |
/// | 4, `0xC` | `2` on the pass (`0x801F6F70`, `0x801F7B60`) |
/// | 6 | `3` on every pass whose stepped word has reached `0xA1` (`slti 0xA1` at `0x801F7100`, the store at `0x801F71F4`) |
///
/// Arm 6's store is in the arc's second branch, not at the arm's entry: the
/// ground stays up, dimmed, through the first half of the arc.
///
/// PORT: overlay_summon_barra_0917_801f6a30 (PROT 0917; the stage byte stores of arms 2, 3, 4, 6 and 0xC)
pub fn barra_stage_byte(phase: u8, passed: bool, word: i32) -> Option<u8> {
    match phase {
        2 | 4 | 0xC if passed => Some(2),
        3 if passed => Some(3),
        6 if passed || word >= 0xA1 => Some(3),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Arm `0xD`'s exit shot reads the yaw global after the pass's own drift
    /// (`0x801F74F0..0x801F74FC`, read back at `0x801F7630`), so its yaw gap
    /// is zero and arm `0xE`'s drift runs on.
    /// Arm 7 slides the sample origin down the page and back along it, and
    /// the row clamps at `0x20` once the word passes `0x2000`.
    #[test]
    fn barra_arm7_scrolls_the_backdrop() {
        let (w, uv) = barra_backdrop_scroll(7, false, true, (0, 0), 8);
        assert_eq!(w, (0xFFF8, 32));
        assert_eq!(uv, (0xFF, 0));
        let (_, uv) = barra_backdrop_scroll(7, false, true, (0, 0x2100), 8);
        assert_eq!(uv.1, 0x20);
        let (_, uv) = barra_backdrop_scroll(9, false, true, (0, 0x10), 8);
        assert_eq!(uv.1, 0, "a negative word clamps to row 0");
        let (w, _) = barra_backdrop_scroll(8, true, true, (0x7000, 0x1000), 8);
        assert_eq!(w, (0x7000 - 8 - 0x6000, 0x2000));
        assert_eq!(
            barra_backdrop_scroll(0xFF, false, true, (0x1234, 0x1000), 8).1,
            (0, 0)
        );
    }

    /// Arm 6 takes the ground away only from the arc's second half.
    #[test]
    fn barra_arm6_stage_store_waits_for_the_arc() {
        assert_eq!(barra_stage_byte(6, false, 0xA0), None);
        assert_eq!(barra_stage_byte(6, false, 0xA1), Some(3));
        assert_eq!(barra_stage_byte(3, true, 0), Some(3));
        assert_eq!(barra_stage_byte(4, false, 0), None);
    }

    #[test]
    fn gola_gola_hit_exit_yaw_includes_the_pass_drift() {
        let mut st = ModuleCamState {
            live_yaw: Some(1000),
            ..Default::default()
        };
        let d = gola_gola_direct(&mut st, GOLA_GOLA_HIT_ARM, ModuleCamSeats::default());
        assert_eq!(d.shot.expect("exit shot").angles[1], (1000 + 4 * P) as i16);
        assert!(d.drift_first, "the shot is built over the pass's drift");
    }
}
