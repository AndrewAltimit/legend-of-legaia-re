//! CLUT-cell HSV cycler - the move-VM-driven palette animation behind the
//! field scenes' "pulsating" textures (jou's Juggernaut flesh, lightning
//! brightness spikes).
//!
//! PORT: FUN_80019d50
//!
//! ## Retail chain
//!
//! A `0x4000` render-mode part (`actor[+0x5A] = 3`) whose move program runs
//! op `0x2C` (`KEY_BUFFER_ALLOC [x, y, w, h]`) captures the VRAM rect
//! `(x, y, w, h)` into a per-actor buffer (descriptor init `FUN_8005842C`;
//! `w >= 0x11` heap-allocates, smaller cells use the inline `+0xAC` buffer)
//! and arms the frame gate `+0x9C = 1`. From then on the actor render tail
//! (`FUN_80021DF4`, mode-3 arm) each frame:
//!
//! 1. integrates the HSV offset triple: `+0x90/92/94 +=
//!    (+0x96/98/9A * DAT_1F800393 * DAT_1F80037D) >> 6` (the tween source /
//!    scale registers, repurposed as **H / S / V adds** and their
//!    velocities - ops `0x2B`/`0x2E`/`0x2D` steer them);
//! 2. ramps the white-blend amount `+0x68 += (+0x6A * dt) >> 6`, clamped to
//!    `0x100`;
//! 3. once `+0x9C > 1`, calls `FUN_80019D50(mode = +0x9E, white = +0x68,
//!    h = +0x90, s = +0x92, v = +0x94, captured_texels, descriptor)` -
//!    which rewrites every captured 15-bit texel through an RGB→HSV→RGB
//!    round trip with the adds applied, optionally blends toward
//!    white/invert (`mode == 1`: `c += (255 - 2c) * white >> 8`), repacks
//!    with the STP bit preserved (zero texels stay zero), and emits a
//!    `LoadImage` packet of the result onto the captured rect
//!    (`FUN_800583C8` enqueue);
//! 4. advances `+0x9C` (clamped at 1000).
//!
//! jou's ambient stager tree is the worked example
//! (`docs/subsystems/field-ambient-fx.md`): fifteen spawned instances of one
//! record tile CLUT row 502 in 16-halfword cells (a self-modifying
//! `ext 0x1E` steps the captured `x` per spawn), idle at zero adds, and jump
//! their S/V adds on the shared lightning flag - palette-space pulses with
//! no vertex ever moving.
//!
//! ## Engine split
//!
//! The **integrator** ([`mode3_integrate`]) mutates the move-VM
//! [`ActorState`] exactly like the retail tail; the **writer**
//! ([`apply_hsv_cell`]) is a pure texel kernel. The renderer owns VRAM:
//! it captures the rect's texels the first time a part's
//! [`ClutCellFx`] surfaces (`World::active_clut_cell_fx`), applies
//! [`apply_hsv_cell`] per frame, and uploads the result - the engine-side
//! mirror of the per-frame `LoadImage` packet.
//!
//! REF: FUN_80021DF4, FUN_8005842C, FUN_800583C8

use legaia_engine_vm::move_vm::{ActorState, hsv_to_rgb, rgb_to_hsv};

/// The game-speed rate byte `DAT_1F80037D` the part tick multiplies the frame
/// step by (`lbu 0x69(0x1F800314)` beside `lbu 0x7f`, `0x80022704`). SCUS
/// plants `8` at boot (`0x80055FB4` / `0x80055FBC`) and only the Baka Fighter
/// and DEBUG MODE overlays write another value (`docs/subsystems/move-vm.md`);
/// field captures read `8` there (`town01`, `koin1`). A wait the casino cone
/// cycler set to `5 << 3 = 40` reads `16` one tick later at frame step 3:
/// one drain of `3 * 8`. The same byte `MoveHost::keyframe_curve_multiplier`
/// returns.
pub const SPEED_SCALAR: u32 = 8;

/// One live CLUT-cell effect, snapshot from a mode-3 part's actor state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ClutCellFx {
    /// Captured VRAM rect `(x, y, w, h)` in halfwords (op `0x2C` operands).
    pub rect: (u16, u16, u16, u16),
    /// Hue add, degrees `0..0x168` space (`actor[+0x90]`).
    pub h_add: i16,
    /// Saturation add (`actor[+0x92]`).
    pub s_add: i16,
    /// Value/brightness add (`actor[+0x94]`).
    pub v_add: i16,
    /// Post-HSV blend mode (`actor[+0x9E]`; `1` = white/invert blend).
    pub mode: i16,
    /// White-blend amount `0..=0x100` (`actor[+0x68]`).
    pub white: i16,
}

impl ClutCellFx {
    /// `true` when this frame's write would reproduce the captured texels
    /// exactly (all adds zero and no white blend) - lets a renderer skip
    /// the rewrite for idle cells.
    pub fn is_identity(&self) -> bool {
        self.h_add == 0 && self.s_add == 0 && self.v_add == 0 && (self.mode != 1 || self.white == 0)
    }
}

/// The `FUN_80021DF4` mode-3 per-frame integrator: advance the H/S/V adds by
/// their velocities, ramp the white-blend amount, and advance the frame gate.
/// Returns the effect snapshot to write this frame (`None` until the gate has
/// seen one armed frame, mirroring `+0x9C > 1`).
///
/// `frame_step` is the adaptive per-mode step `DAT_1F800393` (2 in towns, 3
/// on the overworld); the speed scalar is pinned at [`SPEED_SCALAR`].
pub fn mode3_integrate(state: &mut ActorState, frame_step: u8) -> Option<ClutCellFx> {
    let dt = u32::from(frame_step) * SPEED_SCALAR;
    let step = |v: i16| -> i16 { ((i32::from(v) * dt as i32) >> 6) as i16 };
    state.tween_src_x = state.tween_src_x.wrapping_add(step(state.tween_scale_x));
    state.tween_src_y = state.tween_src_y.wrapping_add(step(state.tween_scale_y));
    state.tween_src_z = state.tween_src_z.wrapping_add(step(state.tween_scale_z));
    let ramped = i32::from(state.field_68) + ((i32::from(state.field_6a) * dt as i32) >> 6);
    // The retail clamp is on the sign-extended 16-bit value: `0x100 <
    // (short)v` caps at 0x100 (no lower clamp - negative ramps wrap).
    state.field_68 = if ramped > 0x100 { 0x100 } else { ramped as i16 };
    if state.field_9c == 0 {
        return None;
    }
    let emit = state.field_9c > 1;
    state.field_9c = (state.field_9c + 1).min(1000);
    emit.then_some(ClutCellFx {
        rect: (
            state.keyframe_desc[0],
            state.keyframe_desc[1],
            state.keyframe_desc[2],
            state.keyframe_desc[3],
        ),
        h_add: state.tween_src_x,
        s_add: state.tween_src_y,
        v_add: state.tween_src_z,
        mode: state.field_9e as i16,
        white: state.field_68,
    })
}

/// What the upload `FUN_800583C8` at the end of a [`hsv_cell_cycles`] call
/// costs on PCSX-Redux's clock: `1517` or `1629` by where the packet lands,
/// their mean.
pub const HSV_UPLOAD_CYCLES: u64 = 1573;

/// The same upload of a cell of `texels` by its own instructions: `LoadImage`
/// round its queue, and `19` a word its leaf writes to the port by hand
/// (`0x80059D78..0x80059D94`): those past the last whole block of sixteen,
/// which goes by DMA (`0x80059DA0..0x80059DE0`, `42`). A sixteen-texel row
/// costs `1629` in every film state measured, and `opstati`'s wide strips,
/// whole blocks both, `1517` (`retail-exec frame-cost --funcs 800583C8`).
///
/// REF: FUN_800583C8
pub fn hsv_upload_cycles(texels: usize) -> u64 {
    let words = texels.div_ceil(2) as u64;
    let by_hand = match words % 16 {
        0 => 0,
        n => 2 + 19 * n,
    };
    1475 + by_hand + if words >= 16 { 42 } else { 0 }
}

/// What one `FUN_80019D50` call over `src` costs on PCSX-Redux's clock (two
/// cycles an instruction, one a data access), its upload
/// ([`HSV_UPLOAD_CYCLES`]) apart: the paths of the kernel, of `RGB -> HSV`
/// and of `HSV -> RGB` counted off the listings. A sixteen-texel row runs
/// about four hblanks. `retail-exec`'s `clut_cell` test holds it to the
/// routine's own count, call by call.
///
/// REF: FUN_80019D50, FUN_8001A78C, FUN_8001A6C8, FUN_8001A8DC
pub fn hsv_cell_cycles(src: &[u16], fx: &ClutCellFx) -> u64 {
    161 + src
        .iter()
        .map(|&t| 21 + if t == 0 { 3 } else { hsv_texel_cycles(t, fx) })
        .sum::<u64>()
}

/// A non-zero texel's share of [`hsv_cell_cycles`].
fn hsv_texel_cycles(texel: u16, fx: &ClutCellFx) -> u64 {
    let on = |b: bool, c: u64| if b { c } else { 0 };
    let r = i32::from(texel & 0x1F) << 3;
    let g = (i32::from(texel) >> 2) & 0xF8;
    let b = (i32::from(texel) >> 7) & 0xF8;
    let (max, min) = (r.max(g).max(b), r.min(g).min(b));
    let (h, s, v) = rgb_to_hsv(r, g, b);
    // `FUN_8001A78C`: the two sorts, the saturation's division, the hue arm
    // of the largest channel.
    let mut n = 47 + on(r >= g, 2) + on(r.max(g) < b, 2) + on(g >= r, 2) + on(b < r.min(g), 2);
    n += if max == 0 { 5 } else { 11 };
    n += if s == 0 {
        5
    } else {
        let arm = if r == max {
            (15, (g - b) * 0x100 / (max - min))
        } else if g == max {
            (21, 0x200)
        } else {
            (25, 0x400)
        };
        arm.0 + 22 + on(arm.1 * 0x3C < 0, 5)
    };
    // The kernel's own adds, wrap and clamps.
    let turned = (h + i32::from(fx.h_add)) % 0x168;
    let (s, v) = (s + i32::from(fx.s_add), v + i32::from(fx.v_add));
    n += 202 + on(turned < 0, 5) + on(s < 0, 3) + on(s > 0xFF, 3) + on(v < 0, 3) + on(v > 0xFF, 5);
    n += on(fx.mode == 1, 66);
    // `FUN_8001A8DC` by its sextant, and `FUN_8001A6C8`'s caps at `0xF8`.
    let h = turned.rem_euclid(0x168);
    let (r, g, b) = hsv_to_rgb(h, s.clamp(0, 0xFF), v.clamp(0, 0xFF));
    n + 131
        + if h / 60 == 5 { 13 } else { 11 }
        + 111
        + [r, g, b].iter().map(|&c| on(c > 0xF8, 3)).sum::<u64>()
}

/// The `FUN_80019D50` texel kernel: rewrite `src` (15-bit BGR555 halfwords,
/// the captured cell) through the HSV shift + optional white blend. Zero
/// texels stay zero and every texel's STP bit is preserved.
pub fn apply_hsv_cell(src: &[u16], fx: &ClutCellFx) -> Vec<u16> {
    src.iter()
        .map(|&texel| {
            if texel == 0 {
                return 0;
            }
            let stp = texel & 0x8000;
            let r = i32::from(texel & 0x1F) << 3;
            let g = (i32::from(texel) >> 2) & 0xF8;
            let b = (i32::from(texel) >> 7) & 0xF8;
            let (h, s, v) = rgb_to_hsv(r, g, b);
            let h = (h + i32::from(fx.h_add)).rem_euclid(0x168);
            let s = (s + i32::from(fx.s_add)).clamp(0, 0xFF);
            let v = (v + i32::from(fx.v_add)).clamp(0, 0xFF);
            let (nr, ng, nb) = hsv_to_rgb(h, s, v);
            // FUN_8001A6C8 caps each channel at 0xF8 before the caller's
            // blend (the same clamp ext sub-ops 0x1F/0x20 mirror).
            let (mut nr, mut ng, mut nb) = (nr.min(0xF8), ng.min(0xF8), nb.min(0xF8));
            if fx.mode == 1 {
                // White/invert blend: c += (255 - 2c) * white >> 8. At
                // white = 0x100 this inverts; at 0x80 it converges to grey.
                let blend =
                    |c: i32| -> i32 { c + ((((0xFF & !c) - c) * i32::from(fx.white)) >> 8) };
                nr = blend(nr);
                ng = blend(ng);
                nb = blend(nb);
            }
            // Retail packs with `addu` (`0x80019FC8..0x80019FE0`), not `or`:
            // a white amount below zero (the integrator has no floor) drives
            // a channel negative, and its sign bits carry into the next
            // field rather than masking it.
            (((nr >> 3) + ((ng >> 3) << 5) + ((nb >> 3) << 10)) as u16) | stp
        })
        .collect()
}

/// One light level the photosensitivity guard softens: the simulated value's
/// running mean, and the level shown, which follows it.
#[derive(Clone, Copy, Debug)]
struct SoftenedLevel {
    /// The running mean, in 1/256ths.
    mean: i32,
    shown: i32,
}

impl SoftenedLevel {
    /// The most `shown` moves in one game tick.
    const STEP: i32 = 16;

    fn at(value: i32) -> Self {
        Self {
            mean: value << 8,
            shown: value,
        }
    }

    /// `ticks` game ticks toward the simulated `target`: the mean an eighth
    /// of the way each, rounded away from zero so a steady target is reached
    /// exactly.
    fn step(&mut self, target: i32, ticks: u32) -> i32 {
        for _ in 0..ticks {
            let gap = (target << 8) - self.mean;
            self.mean += (gap + 7 * gap.signum()) / 8;
            let d = ((self.mean + 128) >> 8) - self.shown;
            self.shown += d.clamp(-Self::STEP, Self::STEP);
        }
        self.shown
    }
}

/// A cycled cell under the photosensitivity guard (not retail): each texel's
/// brightness follows the running mean of what the cycler writes, so a
/// strobe between lit and black shows half lit and steady, and a held level
/// is the cycler's own texel exactly. Softening the add instead would not
/// do: the kernel clamps `V`, so the middle of a `-256 <-> 0` swing is black
/// for every texel up to mid-grey.
///
/// Hue and saturation are the cycler's own each tick. The white blend is
/// softened as an amount, before the kernel.
#[derive(Clone, Debug)]
pub struct SoftenedCell {
    white: SoftenedLevel,
    light: Vec<SoftenedLevel>,
}

impl SoftenedCell {
    /// The guarded write of `fx` over `src`, `ticks` game ticks after the
    /// last. `cell` is the rect's state; a first write is the cycler's own.
    pub fn apply(cell: &mut Option<Self>, src: &[u16], fx: &ClutCellFx, ticks: u32) -> Vec<u16> {
        let brightest = |t: u16| {
            [t & 0x1F, (t >> 5) & 0x1F, (t >> 10) & 0x1F]
                .into_iter()
                .max()
        };
        let light_of = |t: u16| i32::from(brightest(t).unwrap_or(0)) << 3;
        let Some(soft) = cell.as_mut().filter(|c| c.light.len() == src.len()) else {
            let out = apply_hsv_cell(src, fx);
            *cell = Some(Self {
                white: SoftenedLevel::at(i32::from(fx.white)),
                light: out
                    .iter()
                    .map(|&t| SoftenedLevel::at(light_of(t)))
                    .collect(),
            });
            return out;
        };
        let white = soft.white.step(i32::from(fx.white), ticks) as i16;
        let mut out = apply_hsv_cell(src, &ClutCellFx { white, ..*fx });
        // A texel written black has no hue of its own to show the light in.
        let mut lit: Option<Vec<u16>> = None;
        for (i, level) in soft.light.iter_mut().enumerate() {
            let target = light_of(out[i]);
            let shown = level.step(target, ticks);
            if shown == target || src[i] == 0 {
                continue;
            }
            let texel = if target > 0 {
                out[i]
            } else {
                lit.get_or_insert_with(|| {
                    apply_hsv_cell(
                        src,
                        &ClutCellFx {
                            v_add: 0,
                            white,
                            ..*fx
                        },
                    )
                })[i]
            };
            let full = light_of(texel);
            if full == 0 {
                continue;
            }
            let scaled = |shift: u16| {
                let c = i32::from((texel >> shift) & 0x1F);
                (((c * shown + full / 2) / full).clamp(0, 0x1F) as u16) << shift
            };
            out[i] = scaled(0) | scaled(5) | scaled(10) | (src[i] & 0x8000);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn fx(h: i16, s: i16, v: i16, mode: i16, white: i16) -> ClutCellFx {
        ClutCellFx {
            rect: (0, 502, 16, 1),
            h_add: h,
            s_add: s,
            v_add: v,
            mode,
            white,
        }
    }

    /// The two uploads read on retail: a sixteen-texel row, all of it by
    /// hand, and `opstati`'s `320 x 34` strip, all of it by DMA.
    #[test]
    fn an_upload_costs_its_words_and_its_dma() {
        assert_eq!(hsv_upload_cycles(16), 1629);
        assert_eq!(hsv_upload_cycles(320 * 34), 1517);
    }

    #[test]
    fn zero_adds_round_trip_preserves_zero_and_stp() {
        // Zero texels stay zero (transparent CLUT slots untouched).
        let out = apply_hsv_cell(&[0, 0x8000 | 0x7FFF], &fx(0, 0, 0, 0, 0));
        assert_eq!(out[0], 0);
        assert_eq!(out[1] & 0x8000, 0x8000, "STP preserved");
    }

    #[test]
    fn v_add_darkens_toward_black() {
        // A mid-grey texel with V-add -255 collapses to (near) black.
        let grey = 0x10 | (0x10 << 5) | (0x10 << 10);
        let out = apply_hsv_cell(&[grey], &fx(0, 0, -255, 0, 0));
        assert_eq!(out[0], 0x8000 & out[0], "fully darkened");
        // And a positive V-add brightens.
        let bright = apply_hsv_cell(&[grey], &fx(0, 0, 100, 0, 0))[0];
        assert!((bright & 0x1F) > (grey & 0x1F));
    }

    #[test]
    fn white_blend_full_inverts_channels() {
        // mode 1, white 0x100: c += (255 - 2c) → 255 - c (invert).
        let dark_red = 0x08u16; // r = 0x40
        let out = apply_hsv_cell(&[dark_red], &fx(0, 0, 0, 1, 0x100));
        let r = out[0] & 0x1F;
        assert!(r >= 0x17, "dark red inverts to bright: r5 = {r:#x}");
    }

    #[test]
    fn integrator_gates_on_9c_and_ramps_adds() {
        let mut st = ActorState::new();
        // Not armed: integrates but never emits.
        st.tween_scale_z = -0x100;
        assert!(mode3_integrate(&mut st, 2).is_none());
        assert_eq!(st.tween_src_z, -((0x100 * 2 * 8) >> 6) as i16);
        // Arm the gate the way op 0x2C does.
        st.field_9c = 1;
        st.keyframe_desc = [0x70, 0x1F8, 0x10, 1];
        // First armed frame: 9c 1 → 2, no emit yet.
        assert!(mode3_integrate(&mut st, 2).is_none());
        // Second armed frame emits with the integrated adds.
        let fx = mode3_integrate(&mut st, 2).expect("emits once 9c > 1");
        assert_eq!(fx.rect, (0x70, 0x1F8, 0x10, 1));
        assert_eq!(fx.v_add, st.tween_src_z);
        // The white ramp clamps at 0x100.
        st.field_6a = 0x7FFF;
        mode3_integrate(&mut st, 2);
        assert_eq!(st.field_68, 0x100);
    }

    /// `koin1`'s cone cycler (CLUT cell `(16, 507)`) in two retail captures:
    /// adds `v = -12`, velocity `+0x9A = 16` (op `0x2E` `2 << 3`), frame step
    /// 3, wait `16` one tick after a `WAIT_SET 5` (`40 - 3 * 8`). Its last two
    /// uploads are `v = -18` (the older packet buffer) and `v = -12` (VRAM):
    /// one tick integrates `16 * 3 * 8 >> 6 = 6`, the rate byte being `8`.
    #[test]
    fn the_rate_byte_is_eight_as_the_cone_cycler_captures_show() {
        let mut st = ActorState::new();
        st.tween_src_z = -18;
        st.tween_scale_z = 2 << 3;
        mode3_integrate(&mut st, 3);
        assert_eq!(st.tween_src_z, -12);
        let mut w = ActorState::new();
        w.wait_timer = 5 << 3;
        legaia_engine_vm::move_vm::decrement_wait_timer(&mut w, (3 * SPEED_SCALAR) as u16);
        assert_eq!(w.wait_timer, 16);
    }

    #[test]
    fn identity_snapshot_skips() {
        assert!(fx(0, 0, 0, 0, 0).is_identity());
        assert!(
            fx(0, 0, 0, 0, 0x100).is_identity(),
            "white idle without mode 1"
        );
        assert!(!fx(0, 0, -1, 0, 0).is_identity());
        assert!(!fx(0, 0, 0, 1, 1).is_identity());
    }

    /// The casino floor's strobe starts on its black phase. Under the guard
    /// it settles half lit, not black, and shimmers within a few levels.
    #[test]
    fn a_strobe_settles_half_lit_under_the_guard() {
        // A mid-dark red: half the strobe's swing already blacks it out.
        let src = [0u16, 0x8000 | 0x10];
        let mut cell = None;
        let shown: Vec<u16> = (0..200)
            .map(|t| {
                let v = if t % 2 == 0 { -256 } else { 0 };
                let out = SoftenedCell::apply(&mut cell, &src, &fx(0, 0, v, 0, 0), 1);
                assert_eq!(out[0], 0, "a transparent texel stays one");
                assert_eq!(out[1] & 0xFFE0, 0x8000, "the hue and STP hold");
                out[1] & 0x1F
            })
            .collect();
        assert_eq!(shown[0], 0, "the first write is the cycler's own");
        assert!(
            shown[100..].iter().all(|v| (7..=9).contains(v)),
            "{:?}",
            &shown[100..]
        );
    }

    /// A held level is the cycler's own write, texel for texel, whatever the
    /// guard showed on the way there.
    #[test]
    fn a_held_level_is_exact_under_the_guard() {
        let src: Vec<u16> = (1..64u16).map(|i| i.wrapping_mul(0x0421) ^ 0x1A5).collect();
        let mut cell = None;
        for held in [
            fx(0, 0, -256, 0, 0),
            fx(30, -20, -40, 0, 0),
            fx(0, 0, 60, 1, 90),
        ] {
            let out = SoftenedCell::apply(&mut cell, &src, &held, 120);
            assert_eq!(out, apply_hsv_cell(&src, &held));
        }
    }
}
