//! Cutscene camera mover - the per-frame glide behind field-VM op `0x45`.
//!
//! PORT: FUN_801DC0BC, FUN_801DD310, overlay_field_0897_801dd310
//! REF: FUN_801DE084, FUN_8002519C
//!
//! # Where the mover sits
//!
//! Op `0x45` CONFIGURE merges its masked params into the persistent camera
//! staging struct (`0x801C6EA8`) and commits with
//! `FUN_801DE084(struct, apply, curve)`, where `apply` is the u16 at operand
//! `+2` and `curve = op0 >> 2 & 0xF` (`overlay_0897_801de840.txt`, case `0x45`
//! sub-`0x00`).
//!
//! * `apply == 0` - **snap**. `FUN_801DE084` writes the ten params straight
//!   into the camera globals and marks every live mover actor dead (flag bit
//!   `8`), cancelling any glide in flight.
//! * `apply != 0` - **glide**. `FUN_801DD310` finds (or allocates) the ONE
//!   camera-mover actor - the node in list `_DAT_8007C34C` whose tick fn is
//!   `FUN_801DC0BC` - and hands it a 40-byte block of ten `(start, end)` u16
//!   pairs: `start` read from the LIVE camera globals, `end` from the staging
//!   struct. It then sets `actor[+0x9C] = 0` (progress), `actor[+0x9E] = apply`
//!   (duration) and `actor[+0x50] = curve`.
//!
//! Two consequences the engine has to mirror:
//!
//! * The mover is a **separate actor**, ticked by the per-frame actor-list
//!   walk (`FUN_8002519C`) like any other. The script that staged the beat
//!   does **not** block on it - choreography and glide run in parallel, and a
//!   record whose `WaitFrames` run out before the glide does simply moves on
//!   while the camera keeps travelling (the `opurud` `apply 2300` beat is
//!   interrupted about a quarter of the way through its travel).
//! * A new glide beat landing mid-tween **re-seeds every axis' `start` from
//!   the current interpolated globals and resets the shared progress to `0`**.
//!   There is no per-axis progress and no carry-over: one counter, one
//!   duration, one curve for all ten axes.
//!
//! # Per-frame law (`FUN_801DC0BC`, body `0x801DC104..0x801DD220`)
//!
//! ```text
//! t = min((i16)(t + DAT_1F800393), d)    // halfword progress, clamped to the duration
//! for each axis but focus Y (start s, end e):
//!     if e == s: value = s              // untouched axis holds
//!     elif t >= d: value = e            // arrived: exact target, no overshoot
//!     else: value = s + curve_num(e - s, t, d, curve)
//! ```
//!
//! `DAT_1F800393` is the adaptive frame-skip factor (the logic tick's `dt` in
//! display frames), so `t` counts **display frames** and `apply` is a duration
//! in display frames 1:1 - live-confirmed on the `opurud` `apply 2300` beat,
//! whose progress advances exactly 30 per 30 display frames while the factor
//! reads `3`.
//!
//! The tick stores nine of the ten: it has no block for the focus Y pair, so
//! `0x8008911C` holds through a glide ([`CameraMover::write_globals`]).
//!
//! Every axis - the three angles included - uses the same curve. There is no
//! per-axis curve split and no shortest-arc handling: the angle axes are
//! lerped as plain integers over their raw 12-bit-space values.
//!
//! On `t >= d` the mover actor sets its own dead bit and frees the pair block,
//! so the glide is one-shot.
//!
//! The globals the ten axes drive, in order: pitch / yaw / roll
//! (`0x8007B790/92/94`), the eye-space translation trio
//! (`0x800840B8/BC/C0`), the negated focus trio (`0x80089118/1C/20`), and the
//! GTE `H` projection register (`0x8007B6F4`). Camera shake
//! (`_DAT_8007B630`) is added to the two eye axes *after* the tween and is
//! not part of the mover law.
//!
//! The env-gated oracle `tests/camera_mover_recomp_oracle.rs`
//! (`LEGAIA_RECOMP_TRACE_DIR`) replays staged opening-chain beats against
//! per-display-frame recomp captures of the camera globals: snap, mode-1
//! (linear on every slot, angles included), mode-2 and mode-4 beats all
//! reproduce bit-exact within the mover's own frame-skip quantisation.

/// Number of camera axes an op-`0x45` beat can stage.
pub const AXIS_COUNT: usize = 10;

/// The focus Y axis (`0x8008911C`), the one pair the tick never stores
/// ([`CameraMover::write_globals`]).
pub const FOCUS_Y_AXIS: usize = 7;

/// Truncating-toward-zero integer division, matching MIPS `div`.
///
/// Rust's `/` on integers already truncates toward zero, but the mover's
/// arithmetic is expressed on `i32` intermediates that can legitimately be
/// negative, so this is spelled out to keep the port readable next to the
/// decompiled `iVar / iVar` sequences it mirrors.
#[inline]
fn tdiv(a: i32, b: i32) -> i32 {
    if b == 0 { 0 } else { a / b }
}

/// The curve numerator: the offset from `start` at progress `t` of `d` for a
/// span of `delta = end - start`.
///
/// Mirrors the per-axis block that `FUN_801DC0BC` repeats ten times. The
/// double truncating divisions are load-bearing - `(k*t/d)*t/d` is **not**
/// `k*t*t/(d*d)` in integer arithmetic, and retail computes the former.
///
/// | `curve` | shape | expression |
/// |---|---|---|
/// | `2` | quadratic ease-**out** | `n = k*t; (n + (n/d)*(d - t)) / d` |
/// | `3` | quadratic ease-**in** | `((k*t)/d * t) / d` |
/// | `4` | ease-in-out (two halves) | ease-in over `d/2` to the midpoint `k/2`, then curve `2` from there |
/// | any other (incl. `1`) | linear | `(k*t) / d` |
///
/// `curve 4`'s halves both run over `h = d >> 1`, so an odd `d` spends its
/// final frame at the exact target via the `t >= d` arrival branch.
pub fn curve_offset(delta: i32, t: i32, d: i32, curve: i16) -> i32 {
    if d <= 0 {
        return delta;
    }
    match curve {
        4 => {
            let h = d >> 1;
            let half = delta >> 1;
            if h < t {
                // Second half: quad-out from the midpoint to the end.
                let t2 = t - h;
                let mid = half;
                let k2 = delta - mid;
                let n = k2.wrapping_mul(t2);
                half.wrapping_add(quad_out_num(n, h, t2))
            } else {
                // First half: quad-in toward the midpoint.
                tdiv(tdiv(half.wrapping_mul(t), h).wrapping_mul(t), h)
            }
        }
        3 => tdiv(tdiv(delta.wrapping_mul(t), d).wrapping_mul(t), d),
        2 => quad_out_num(delta.wrapping_mul(t), d, t),
        _ => tdiv(delta.wrapping_mul(t), d),
    }
}

/// `curve 2`'s body: `(n + (n/d)*(d - t)) / d` for `n = delta * t`.
#[inline]
fn quad_out_num(n: i32, d: i32, t: i32) -> i32 {
    if d == 0 {
        return 0;
    }
    tdiv(n.wrapping_add(tdiv(n, d).wrapping_mul(d - t)), d)
}

/// Value of one axis at progress `t`.
///
/// `start == end` holds the axis (retail's `if (e != s)` guard), and
/// `t >= d` lands exactly on `end` - a glide never overshoots.
pub fn axis_value(start: i32, end: i32, t: i32, d: i32, curve: i16) -> i32 {
    if end == start {
        return start;
    }
    if t >= d {
        return end;
    }
    start.wrapping_add(curve_offset(end - start, t, d, curve))
}

/// The single camera-mover actor: ten `(start, end)` pairs advanced by one
/// shared progress counter.
///
/// A [`CameraMover`] is one-shot - [`Self::tick`] reports arrival on the frame
/// the progress reaches the duration, mirroring the retail actor marking
/// itself dead and freeing its pair block.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CameraMover {
    /// Per-axis `(start, end)`.
    pub pairs: [(i32, i32); AXIS_COUNT],
    /// Progress in display frames.
    pub t: i32,
    /// Duration in display frames (the beat's `apply_trigger`).
    pub d: i32,
    /// Ease curve (`op0 >> 2 & 0xF`), shared by all ten axes.
    pub curve: i16,
}

impl CameraMover {
    /// The axes whose start and end differ: the tick passes over the others
    /// (`0x801DC348` and its nine like it).
    ///
    /// REF: FUN_801DC0BC
    pub fn moving_axes(&self) -> u32 {
        self.pairs.iter().filter(|(a, b)| a != b).count() as u32
    }

    /// Arm a glide from `current` toward `targets` over `apply` frames.
    ///
    /// Mirrors `FUN_801DD310`: every axis is re-seeded from the live pose, the
    /// shared progress resets to `0`, and the duration / curve are replaced.
    /// Calling this on a mover already in flight is exactly what retail does
    /// when a beat lands mid-tween.
    pub fn arm(
        &mut self,
        current: [i32; AXIS_COUNT],
        targets: [i32; AXIS_COUNT],
        apply: u16,
        curve: u8,
    ) {
        // The pair block holds halfwords: the starts are the live globals'
        // low halves (`lhu` at `0x801DD418..0x801DD490`) and the ends the
        // staging struct's, and the tick reads both back with `lh`.
        let half = |v: i32| i32::from(v as i16);
        for (p, (&c, &t)) in self
            .pairs
            .iter_mut()
            .zip(current.iter().zip(targets.iter()))
        {
            *p = (half(c), half(t));
        }
        self.t = 0;
        // `+0x9E` is a halfword the tick reads with `lh`: a duration past
        // `0x7FFF` is negative there and the glide lands on its first frame.
        self.d = i32::from(apply as i16);
        self.curve = i16::from(curve & 0x0F);
    }

    /// Advance the shared progress by `dt` display frames (retail's
    /// `DAT_1F800393`) and return `true` once the glide has arrived.
    ///
    /// The progress is the halfword `+0x9C`: the tick adds the step, stores
    /// it with `sh` and reads it back with `lh` before the clamp
    /// (`0x801DC104..0x801DC138`), so a sum past `0x7FFF` goes negative,
    /// escapes the clamp and runs the curve from a negative progress (the
    /// pose swings back past the start) until it climbs to the duration
    /// again. Only a duration within a step of `0x7FFF` gets there. The step
    /// is a byte (`lbu`), so `dt` is taken to at most `0xFF`.
    pub fn tick(&mut self, dt: i32) -> bool {
        let t = i32::from((self.t + dt.clamp(0, 0xFF)) as i16);
        self.t = if self.d < t { self.d } else { t };
        self.t >= self.d
    }

    /// Lay the current pose onto the ten camera globals, as the tick stores
    /// them: every axis but focus Y. The tick has a block for nine of the ten
    /// pairs and none for `+0x1C` / `+0x1E`, so `0x8008911C` keeps whatever it
    /// held while a glide runs (`0x801DCC88..0x801DD044` step from the focus
    /// X block straight to the focus Z one). A beat that stages a focus Y
    /// moves it only by a snap.
    ///
    /// PORT: FUN_801DC0BC (the nine axis stores)
    pub fn write_globals(&self, globals: &mut [i32; AXIS_COUNT]) {
        let v = self.values();
        for (k, (g, v)) in globals.iter_mut().zip(v).enumerate() {
            if k != FOCUS_Y_AXIS {
                *g = v;
            }
        }
    }

    /// One whole tick's stores after [`Self::tick`]: the nine axes
    /// ([`Self::write_globals`]), then the shake tail
    /// (`0x801DD264..0x801DD2F8`), `FUN_801D9D30`'s arithmetic inline: the
    /// jitter pair `shake_offset` (camera context `+0x18` / `+0x1C`) is
    /// zeroed, and with a non-zero `amplitude` (`_DAT_8007B630`) two fresh
    /// `rand()` draws from `seed` go into it and onto eye X / Y. The head's
    /// removal of the old pair (`0x801DC0BC..0x801DC100`) lands on eye X / Y,
    /// which the axis stores then overwrite, so a glide shakes about the
    /// mover's own pose.
    ///
    /// PORT: FUN_801DC0BC
    pub fn store_frame(
        &self,
        globals: &mut [i32; AXIS_COUNT],
        shake_offset: &mut [i32; 2],
        amplitude: u32,
        seed: &mut u32,
    ) {
        self.write_globals(globals);
        *shake_offset = [0, 0];
        let mut eye = [globals[3], globals[4]];
        crate::battle_camera::apply_shake(&mut eye, shake_offset, amplitude, seed);
        globals[3] = eye[0];
        globals[4] = eye[1];
    }

    /// [`Self::store_frame`] on a pair of `rand()` values drawn earlier in
    /// the frame, at the mover's own seat in the actor walk.
    /// PORT: FUN_801DC0BC
    pub fn store_frame_drawn(
        &self,
        globals: &mut [i32; AXIS_COUNT],
        shake_offset: &mut [i32; 2],
        amplitude: u32,
        draws: [u32; 2],
    ) {
        self.write_globals(globals);
        *shake_offset = [0, 0];
        let mut eye = [globals[3], globals[4]];
        crate::battle_camera::apply_shake_drawn(&mut eye, shake_offset, amplitude, draws);
        globals[3] = eye[0];
        globals[4] = eye[1];
    }

    /// The current pose of all ten pairs, focus Y's included, which the tick
    /// never stores ([`Self::write_globals`]).
    pub fn values(&self) -> [i32; AXIS_COUNT] {
        let mut out = [0i32; AXIS_COUNT];
        for (o, &(s, e)) in out.iter_mut().zip(self.pairs.iter()) {
            *o = axis_value(s, e, self.t, self.d, self.curve);
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Linear (`curve 1`) is a plain truncating lerp with exact arrival.
    #[test]
    fn linear_curve_is_a_truncating_lerp() {
        assert_eq!(axis_value(0, 1000, 0, 100, 1), 0);
        assert_eq!(axis_value(0, 1000, 25, 100, 1), 250);
        assert_eq!(axis_value(0, 1000, 50, 100, 1), 500);
        assert_eq!(axis_value(0, 1000, 99, 100, 1), 990);
        assert_eq!(axis_value(0, 1000, 100, 100, 1), 1000);
        // Truncation, not rounding: 1000*33/100 = 330 exactly, 1000*7/100 = 70.
        assert_eq!(axis_value(0, 7, 50, 100, 1), 3);
    }

    /// `curve 2` = quadratic ease-OUT: fast first, decelerating.
    #[test]
    fn curve_two_eases_out() {
        // n = k*t; (n + (n/d)*(d - t)) / d, with k = 1000, d = 100.
        // t = 50: n = 50000; n/d = 500; 50000 + 500*50 = 75000; /100 = 750.
        assert_eq!(axis_value(0, 1000, 50, 100, 2), 750);
        // t = 25: n = 25000; n/d = 250; 25000 + 250*75 = 43750; /100 = 437.
        assert_eq!(axis_value(0, 1000, 25, 100, 2), 437);
        assert_eq!(axis_value(0, 1000, 100, 100, 2), 1000);
        // Past the halfway point of TIME it is past halfway in DISTANCE.
        assert!(axis_value(0, 1000, 50, 100, 2) > 500);
    }

    /// `curve 3` = quadratic ease-IN: slow first, accelerating.
    #[test]
    fn curve_three_eases_in() {
        // ((k*t)/d * t)/d, k = 1000, d = 100. t = 50: (50000/100)*50/100 = 250.
        assert_eq!(axis_value(0, 1000, 50, 100, 3), 250);
        // t = 25: (25000/100)*25/100 = 62.
        assert_eq!(axis_value(0, 1000, 25, 100, 3), 62);
        assert_eq!(axis_value(0, 1000, 100, 100, 3), 1000);
        assert!(axis_value(0, 1000, 50, 100, 3) < 500);
    }

    /// `curve 4` = ease-in-out: quad-in to the midpoint, quad-out from it.
    #[test]
    fn curve_four_eases_in_then_out() {
        // Midpoint at t = d/2 lands on delta/2 (the halves meet).
        assert_eq!(axis_value(0, 1000, 50, 100, 4), 500);
        // First half is ease-IN, so below the linear line.
        assert!(axis_value(0, 1000, 25, 100, 4) < 250);
        // Second half is ease-OUT, so above it.
        assert!(axis_value(0, 1000, 75, 100, 4) > 750);
        assert_eq!(axis_value(0, 1000, 100, 100, 4), 1000);
        // Symmetric about the midpoint (integer truncation aside).
        let a = axis_value(0, 1000, 25, 100, 4);
        let b = axis_value(0, 1000, 75, 100, 4);
        assert!((1000 - b - a).abs() <= 2, "a={a} b={b}");
    }

    /// Every axis uses the SAME curve - there is no angle/eye split.
    #[test]
    fn all_axes_share_one_curve() {
        let mut mv = CameraMover::default();
        mv.arm([0; 10], [1000; 10], 100, 2);
        mv.tick(50);
        let v = mv.values();
        assert!(v.iter().all(|&x| x == v[0]), "{v:?}");
        assert_eq!(v[0], 750);
    }

    /// An untouched axis (start == end) holds through the whole glide.
    #[test]
    fn untouched_axis_holds() {
        let mut mv = CameraMover::default();
        let cur = [5, 0, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut tgt = [0i32; 10];
        tgt[0] = 5;
        tgt[1] = 400;
        mv.arm(cur, tgt, 80, 1);
        mv.tick(40);
        let v = mv.values();
        assert_eq!(v[0], 5, "axis 0 was not restaged");
        assert_eq!(v[1], 200);
    }

    /// Progress counts display frames, advancing by the frame-skip `dt`, and
    /// clamps at the duration.
    #[test]
    fn progress_advances_by_dt_and_clamps() {
        let mut mv = CameraMover::default();
        mv.arm([0; 10], [900; 10], 90, 1);
        assert!(!mv.tick(3));
        assert_eq!(mv.t, 3);
        assert!(!mv.tick(3));
        assert_eq!(mv.t, 6);
        // 60Hz counting: 30 frames of dt=3 logic ticks == 90 display frames.
        for _ in 0..28 {
            mv.tick(3);
        }
        assert_eq!(mv.t, 90);
        assert!(mv.tick(3), "arrived");
        assert_eq!(mv.t, 90, "clamped, never past the duration");
        assert_eq!(mv.values()[0], 900);
    }

    /// Re-arming mid-tween re-seeds every start from the live pose and resets
    /// the shared progress - retail's `FUN_801DD310` on an in-flight mover.
    #[test]
    fn rearm_midtween_reseeds_from_the_live_pose() {
        let mut mv = CameraMover::default();
        mv.arm([0; 10], [1000; 10], 100, 1);
        mv.tick(40);
        let mid = mv.values();
        assert_eq!(mid[0], 400);
        // A new beat re-stages only axis 1; axis 0 keeps the same target but
        // still restarts from where it currently sits.
        let mut tgt = [1000i32; 10];
        tgt[1] = -500;
        mv.arm(mid, tgt, 50, 1);
        assert_eq!(mv.t, 0);
        assert_eq!(
            mv.pairs[0],
            (400, 1000),
            "start re-seeded, no discontinuity"
        );
        assert_eq!(mv.values()[0], 400, "continuous across the re-stage");
        mv.tick(25);
        assert_eq!(mv.values()[0], 700);
    }

    /// A zero-length glide is a snap.
    #[test]
    fn zero_duration_snaps() {
        assert_eq!(axis_value(10, 900, 0, 0, 1), 900);
        let mut mv = CameraMover::default();
        mv.arm([10; 10], [900; 10], 0, 2);
        assert!(mv.tick(1), "arrives immediately");
        assert_eq!(mv.values()[0], 900);
    }

    /// Angles are plain integer lerps in their raw 12-bit space - no
    /// shortest-arc wrap. A beat staging 4000 -> 100 travels DOWN through
    /// 2000, not up through the 4096 wrap.
    #[test]
    fn angle_axes_do_not_take_the_short_arc() {
        assert_eq!(axis_value(4000, 100, 50, 100, 1), 2050);
    }

    /// Negative spans truncate toward zero, like MIPS `div`.
    #[test]
    fn negative_spans_truncate_toward_zero() {
        assert_eq!(axis_value(0, -7, 50, 100, 1), -3);
        assert_eq!(tdiv(-7, 2), -3);
    }
}
