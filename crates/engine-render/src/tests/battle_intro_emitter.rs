//! The field-to-battle intro emitter, from a captured frame to drawn pixels.
//!
//! The claim under test is the one the whole lane rests on: that a battle can
//! now **open with its transition** rather than cutting straight in. That is
//! not a statement about a kernel composing - `battle_intro_chain.rs` in
//! `engine-vm` already pins that - it is a statement about pixels, so the
//! end-to-end case here drives the real overlay pipeline on a GPU and reads
//! the drawn frame back.
//!
//! The identity frame is what makes it checkable. The curtain's row warp is
//! `y = (row - 120) * (clock + 28) / 28 + 120`, which at `clock == 0` is the
//! identity - so the very first transition frame must reproduce the captured
//! field frame **pixel for pixel**, modulo the one thing the style does to
//! every strip unconditionally (see [`drawn_channel`]). Anything wrong in
//! the chain (the capture rect, the texture-page decode, the UV per strip, the
//! two-halves split at `0xC0`, the ordering, the geometry space) breaks that
//! equality. Later frames must then differ, or the warp is not advancing.
//!
//! Disc-free by construction: the "field frame" is a synthetic gradient and
//! the descriptor table is [`IntroQuadTable::neutral`]. The disc-gated
//! companion that parses the real table lives in
//! `crates/engine-render/tests/battle_intro_table_real.rs`.

use crate::tests::screen_overlay_gpu::{build_harness_vram, headless_device, render_frame_rgba};
use legaia_render_kernels::battle_intro::{BattleIntro, IntroQuadTable};
use legaia_render_kernels::battle_intro_particles::ParticleEnv;
use legaia_render_kernels::battle_intro_styles::{CURTAIN_COLS, CURTAIN_ROWS, IntroStyle};
use legaia_render_kernels::battle_intro_swirl::SwirlTrig;
use legaia_render_kernels::screen_prim::ScreenPrim;
use legaia_render_kernels::vram_capture::{
    CaptureOpts, FIELD_CAPTURE_LAND, FIELD_CAPTURE_ROWS, PSX_SCREEN_HEIGHT, PSX_SCREEN_WIDTH,
    blit_rgba_into_vram,
};
use psx_tim::Vram;

/// Deterministic stand-in for the disc's trig tables, sqrt and PRNG - the same
/// shape `engine-vm`'s `battle_intro_chain.rs` uses, kept synthetic so this
/// file needs no disc.
struct Env {
    rng: legaia_render_kernels::battle_intro_particles::IntroRng,
}

impl Env {
    fn new() -> Self {
        Self {
            rng: legaia_render_kernels::battle_intro_particles::IntroRng::new(0x1234_5678),
        }
    }
    fn sin_q12(units: i32) -> i16 {
        let r = (units.rem_euclid(0x1000) as f64) * std::f64::consts::TAU / 4096.0;
        (r.sin() * 4096.0) as i16
    }
}

impl ParticleEnv for Env {
    fn heading(&mut self, x: i32, z: i32) -> i32 {
        let a = (z as f64).atan2(x as f64);
        ((a * 4096.0 / std::f64::consts::TAU) as i32).rem_euclid(0x1000)
    }
    fn sin(&mut self, h: i32) -> i16 {
        Self::sin_q12(h)
    }
    fn cos(&mut self, h: i32) -> i16 {
        Self::sin_q12(h + 0x400)
    }
    fn sqrt(&mut self, v: i32) -> i32 {
        if v <= 0 { 0 } else { (v as f64).sqrt() as i32 }
    }
    fn rand(&mut self) -> i32 {
        self.rng.draw()
    }
}

impl SwirlTrig for Env {
    fn table_x(&mut self, e: i32) -> i16 {
        Env::sin_q12(e + 0x400)
    }
    fn table_y(&mut self, e: i32) -> i16 {
        Env::sin_q12(e)
    }
}

fn intro(style: IntroStyle, total: i32) -> BattleIntro {
    let mut env = Env::new();
    let mut trig = Env::new();
    BattleIntro::new(
        style,
        0,
        total,
        IntroQuadTable::neutral(),
        &mut env,
        &mut trig,
        [0, 1, 0x11, 0x12],
    )
}

/// A frame's primitives with the unconditional backdrop (`prims[0]`, see
/// [`legaia_render_kernels::battle_intro::backdrop_prim`]) dropped, so the positional
/// assertions below index the style's own emission.
fn style_prims(f: &legaia_render_kernels::battle_intro::IntroFrame) -> &[ScreenPrim] {
    assert!(
        matches!(f.prims[0], ScreenPrim::Flat(q) if q.ot_index == u32::MAX
            && !q.semi_transparent),
        "prims[0] must be the backdrop"
    );
    &f.prims[1..]
}

/// The 5-bit source channel of the synthetic field frame at `(x, y)`.
///
/// A high-frequency ramp on all three channels: red walks with x, green with
/// y, blue with their sum, each stepping one 5-bit level per pixel. A strip
/// drawn one row or one column off its source is therefore wrong in a whole
/// level, not in a rounding bit.
fn source_c5(x: usize, y: usize) -> [u8; 3] {
    [(x % 32) as u8, (y % 32) as u8, ((x + y) % 32) as u8]
}

/// The synthetic field frame, as RGBA8 with every channel exactly
/// representable in 5 bits - so the 24->15 quantisation on the way into VRAM
/// is lossless and nothing downstream can blame rounding.
fn field_frame() -> Vec<u8> {
    let (w, h) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
    let expand = |c5: u8| (c5 << 3) | (c5 >> 2);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = source_c5(x, y);
            rgba.extend_from_slice(&[expand(c[0]), expand(c[1]), expand(c[2]), 0xFF]);
        }
    }
    rgba
}

/// What the overlay pipeline must put on screen for a 5-bit source channel
/// carried by a curtain strip.
///
/// Two transforms compose, and both are the port reproducing hardware rather
/// than slack to be tolerated:
///
/// * **The style's modulation.** Every strip is drawn with `param_5 = 0x80`
///   ([`legaia_render_kernels::battle_intro_styles::CURTAIN_INTENSITY`]) and the
///   disc's descriptor records carry `0xFF` on both edges, so
///   `build_intro_quad`'s `c * intensity / 256` shades white to `0x7F` - and
///   PSX texture modulation is `(texel * colour) >> 7` at the framebuffer's
///   5-bit depth ([`legaia_render_kernels::screen_prim::psx_texture_blend`]). A
///   curtain strip therefore lands one 5-bit level below the frame it was
///   cut from (level 0 stays 0), on hardware as here.
/// * **The 5-bit expansion.** The shader widens the blended level as
///   `c5 / 31`, the exact rescale, before the UNORM8 write.
///
/// The comparison below allows a **one-step** difference per channel and no
/// more. That is not slack for the wiring: it covers only the UNORM8 write's
/// rounding, where one source level (`c5 = 28`) lands 0.02 above a `.5`
/// boundary and the GPU's `f32` chain settles just below it. The frame steps
/// one 5-bit level per pixel, so a strip drawn one row or one column off its
/// source is wrong by about **eight** 8-bit steps - far outside the bound.
fn drawn_channel(c5: u8) -> u8 {
    let q = legaia_render_kernels::screen_prim::psx_texture_blend(c5, 0x7F);
    ((q as f32 / 31.0) * 255.0).round() as u8
}

/// [`field_frame`] as the curtain must redraw it.
fn expected_frame() -> Vec<u8> {
    let (w, h) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
    let mut rgba = Vec::with_capacity(w * h * 4);
    for y in 0..h {
        for x in 0..w {
            let c = source_c5(x, y);
            rgba.extend_from_slice(&[
                drawn_channel(c[0]),
                drawn_channel(c[1]),
                drawn_channel(c[2]),
                0xFF,
            ]);
        }
    }
    rgba
}

/// The page the one-shot capture leaves behind: the field frame in
/// [`FIELD_CAPTURE_LAND`] (four rows into the column page) and nothing in [`FIELD_CAPTURE_ROWS`], because the
/// rows rect is the intermediate the curtain's column pass renders each frame.
fn vram_with_capture() -> Vram {
    let mut vram = Vram::new();
    let frame = field_frame();
    blit_rgba_into_vram(
        &frame,
        PSX_SCREEN_WIDTH as u32,
        PSX_SCREEN_HEIGHT as u32,
        &mut vram,
        FIELD_CAPTURE_LAND,
        CaptureOpts { set_mask_bit: true },
    );
    vram
}

// ---------------------------------------------------------------------------
// CPU-side shape
// ---------------------------------------------------------------------------

#[test]
fn the_curtain_emits_two_strips_per_scanline_plus_the_visible_columns() {
    let mut it = intro(IntroStyle::Curtain, 200);
    let frame = it.tick(0, 1);
    assert!(frame.style_drawn);
    // Every scanline is drawn in two halves. Only those reach the screen: the
    // column pass renders the intermediate that the row pass samples, so its
    // 320 quads are held for the CPU rasteriser instead of being emitted.
    assert_eq!(
        style_prims(&frame).len(),
        2 * CURTAIN_ROWS as usize,
        "480 row strips on screen"
    );
    // At clock zero no column is culled yet, so all 320 are pending.
    assert_eq!(
        it.pending_column_quads().len(),
        CURTAIN_COLS as usize,
        "320 column strips into the intermediate"
    );
    // No fade this early: style 3's ramp only starts 0x40 frames from the end.
    assert!(frame.fade.is_none());
}

#[test]
fn the_row_strips_are_the_identity_on_the_first_frame() {
    let mut it = intro(IntroStyle::Curtain, 200);
    let frame = it.tick(0, 1);
    // The row pass emits first, two quads per scanline: left at x 0 width
    // 0xC0, right at x 0xC0 width 0x80.
    let strips = style_prims(&frame);
    for row in 0..CURTAIN_ROWS as usize {
        let ScreenPrim::Textured(l) = strips[row * 2] else {
            panic!("row {row} left half is not textured")
        };
        let ScreenPrim::Textured(r) = strips[row * 2 + 1] else {
            panic!("row {row} right half is not textured")
        };
        assert_eq!(l.xy[0], (0, row as i16));
        assert_eq!(r.xy[0], (0xC0, row as i16));
        assert_eq!(l.xy[1].0 - l.xy[0].0, 0xC0, "left half width");
        assert_eq!(r.xy[1].0 - r.xy[0].0, 0x80, "right half width");
        // Each strip samples its own scanline of the capture.
        assert_eq!(l.uv[0], (0, row as u8));
    }
}

#[test]
fn the_rows_pull_apart_from_the_screen_centre_as_the_clock_runs() {
    let mut it = intro(IntroStyle::Curtain, 400);
    let first = it.tick(0, 1);
    let later = it.tick(28, 1);
    let y = |f: &legaia_render_kernels::battle_intro::IntroFrame, row: usize| match style_prims(f)
        [row * 2]
    {
        ScreenPrim::Textured(q) => q.xy[0].1,
        _ => panic!(),
    };
    assert_eq!(y(&first, 0), 0);
    // (0 - 120) * (28 + 28) / 28 + 120 == -120: the top scanline has left the
    // screen, which is the curtain opening.
    assert_eq!(y(&later, 0), -120);
    // The centre scanline is the pivot and never moves.
    assert_eq!(y(&first, 120), 120);
    assert_eq!(y(&later, 120), 120);
}

#[test]
fn the_column_pass_draws_outside_the_display_and_that_is_retails() {
    // `FUN_801D11D0` tests a column's visibility against `warped + 0xA0` in
    // `0..0x140` and then draws it at `warped + 0x1E0` (`0x801D1438` and the
    // delay slot at `0x801D1454`). The two biases differ by exactly one screen
    // width, so every column that passes the test is drawn 320 pixels to the
    // right of where it was tested.
    //
    // That is not an off-screen draw: retail links `SetDrawOffset(0, 0)` +
    // `SetDrawArea(320, 0, 320, 240)` at OT bucket `0x1F4` and restores the
    // back buffer at `0x190`, so the column pass runs with the draw area on
    // VRAM `(320, 0)` and its coordinates are absolute VRAM. `0x1E0` puts
    // every visible column exactly inside that rect - which is
    // `FIELD_CAPTURE_ROWS`, the rect the row pass then samples.
    //
    // Pinned so a future change has to argue with the disassembly rather than
    // with a silent expectation.
    let mut it = intro(IntroStyle::Curtain, 200);
    let frame = it.tick(0, 1);
    // Nothing from the column pass reaches the screen list.
    assert!(
        style_prims(&frame).len() == 2 * CURTAIN_ROWS as usize,
        "the column pass must not be on screen"
    );
    let cols: Vec<i16> = it
        .pending_column_quads()
        .iter()
        .map(|q| q.verts[0].x)
        .collect();
    assert_eq!(cols.len(), CURTAIN_COLS as usize);
    let rect = FIELD_CAPTURE_ROWS;
    assert!(
        cols.iter()
            .all(|&x| x >= rect.x as i16 && x < (rect.x + rect.w) as i16),
        "every column strip lands inside the intermediate rect the row pass samples"
    );
    // And it starts past the display, which is what the two biases encode.
    assert!(cols.iter().all(|&x| x >= PSX_SCREEN_WIDTH as i16));
}

#[test]
fn the_fade_rides_the_same_clock_and_arrives_as_a_full_screen_quad() {
    let total = 200;
    let mut it = intro(IntroStyle::Curtain, total);
    // Style 3's lead is 0x40.
    assert!(it.tick(total as i16 - 0x40, 1).fade.is_none());
    let f = it.tick(total as i16 - 0x40 + 1, 1);
    let fade = f.fade.expect("the ramp has started");
    assert_eq!(fade.level, 4);
    // The last primitive is the fade quad: full display rect, blended.
    let ScreenPrim::Flat(q) = f.prims.last().copied().unwrap() else {
        panic!("the fade is not a flat quad")
    };
    assert_eq!(q.xy[0], (0, 0));
    assert_eq!(q.xy[3], (PSX_SCREEN_WIDTH as i16, PSX_SCREEN_HEIGHT as i16));
    assert!(q.semi_transparent);
    assert_eq!(q.color[..3], [4, 4, 4]);
    // `FUN_80024EE4`'s second argument is the GPU semi-transparency mode, not
    // an OT depth: it reaches the GPU through the `SetDrawMode` packet's tpage
    // bits 5..=6 (`sll a3,s3,0x5 ; ori a3,a3,0xe`). The curtain's arm passes
    // `2` = `B - F`, so its tail is a subtractive fade to black. The OT bucket
    // is `a0`, the layer every arm shares.
    assert_eq!(q.abr_mode, 2, "the curtain fades subtractively");
    assert_eq!(q.ot_index, u32::from(fade.layer));
}

/// The two additive styles must reach a real white-out, not a half blend.
///
/// `INTRO_FADE_RAMPS` gives [`IntroStyle::SpinUpParticles`] and
/// [`IntroStyle::Swirl`] ABR `1` (`B + F`), and the ramp colour is the level
/// smeared across all three channels - so their tails saturate to white. Read
/// as an OT depth (which is what the field used to be called) both landed on
/// ABR `0`, `0.5B + 0.5F`, and the transition's last frames stayed a washed
/// grey with the outgoing frame still legible through them.
#[test]
fn the_additive_styles_white_out_and_the_rest_fade_to_black() {
    for (style, want_abr) in [
        (IntroStyle::ScatterParticles, 2u8),
        (IntroStyle::SpinUpParticles, 1),
        (IntroStyle::Curtain, 2),
        (IntroStyle::Swirl, 1),
    ] {
        let total = 200;
        let mut it = intro(style, total);
        // Far past every style's lead, so the ramp has saturated.
        let f = it.tick(total as i16 + 8, 1);
        let fade = f.fade.unwrap_or_else(|| panic!("{style:?} lost its fade"));
        assert_eq!(fade.level, 0xFF, "{style:?} must saturate");
        let ScreenPrim::Flat(q) = f.prims.last().copied().unwrap() else {
            panic!("{style:?}: the fade quad must be last")
        };
        assert_eq!(q.abr_mode, want_abr, "{style:?} blend mode");
        assert_eq!(q.color[..3], [0xFF, 0xFF, 0xFF], "{style:?} ramp colour");
    }
}

/// No frame of the transition may be empty, at any point in the window.
///
/// This is the whole shape of the field-to-battle hole. The host composites
/// the emitter's primitives *over a live field scene*, and it only takes the
/// compositing arm when the list is non-empty - so a frame that emitted
/// nothing presented the field, untouched and still animating, in the middle
/// of a transition. For [`IntroStyle::SpinUpParticles`] that was most of the
/// window: `FUN_801D0370` decays every moving particle's colour by
/// `-0x50505` per frame and the tick's own top-byte test masks a particle for
/// good once it underflows, so run a clock unit a frame (as here) the last
/// patch expires around a third of the way in and the ramp does not start
/// until `total - 0x18`.
///
/// Retail has no hole to fill, because it has no field to show: the intro's
/// init writes game mode `9` into `_DAT_8007B83C` and the field renderer never
/// runs again for the rest of the window. [`backdrop_prim`] is the port's
/// stand-in for that, which is why it is unconditional.
///
/// [`backdrop_prim`]: legaia_render_kernels::battle_intro::backdrop_prim
#[test]
fn every_transition_frame_covers_the_screen() {
    for style in [
        IntroStyle::ScatterParticles,
        IntroStyle::SpinUpParticles,
        IntroStyle::TileShatter,
        IntroStyle::Curtain,
        IntroStyle::Swirl,
    ] {
        let total = 132;
        let mut it = intro(style, total);
        let mut empty_style_frames = 0;
        for clock in 0..=total as i16 {
            let f = it.tick(clock, 1);
            let ScreenPrim::Flat(b) = f.prims[0] else {
                panic!("{style:?} clock {clock}: prims[0] is not a flat quad")
            };
            assert_eq!(
                b.ot_index,
                u32::MAX,
                "{style:?} clock {clock}: backdrop must own the farthest bucket"
            );
            assert!(
                !b.semi_transparent,
                "{style:?} clock {clock}: backdrop must be opaque"
            );
            assert_eq!(
                (b.xy[0], b.xy[3]),
                ((0, 0), (PSX_SCREEN_WIDTH as i16, PSX_SCREEN_HEIGHT as i16)),
                "{style:?} clock {clock}: backdrop must cover the display"
            );
            if !f.style_drawn {
                empty_style_frames += 1;
            }
        }
        // Non-vacuous: the defect only exists because some styles really do
        // spend frames drawing nothing of their own. If a style ever stopped
        // having those, this test would still hold but would stop meaning
        // anything for it - so assert at least one style has them.
        if style == IntroStyle::SpinUpParticles {
            assert!(
                empty_style_frames > 10,
                "the spin-up style is expected to run dry mid-window \
                 (got {empty_style_frames} frames with no style geometry); \
                 if that changed, re-derive what this test is guarding"
            );
        }
    }
}

#[test]
fn every_style_skips_its_first_frame_and_keeps_its_fade_schedule() {
    // Frame one projects through the field camera's stale view matrix in
    // retail, so no style draws it; and whatever a style draws, the fade and
    // the handoff ride the same clock.
    for style in [
        IntroStyle::ScatterParticles,
        IntroStyle::SpinUpParticles,
        IntroStyle::Swirl,
    ] {
        let total = 100;
        let mut it = intro(style, total);
        let early = it.tick(0, 1);
        assert!(!early.style_drawn, "{style:?} must not draw frame one");
        assert_eq!(
            early.prims.len(),
            1,
            "{style:?} emitted frame-one geometry beyond the backdrop"
        );
        assert!(
            matches!(early.prims[0], ScreenPrim::Flat(q) if q.ot_index == u32::MAX
                && !q.semi_transparent),
            "{style:?}: prims[0] must be the opaque backdrop"
        );
        // The fade still arrives on schedule, over the style's own draws.
        let lead = match style {
            IntroStyle::Swirl => 0x20,
            _ => 0x18,
        };
        let late = it.tick(total as i16 - lead + 1, 1);
        assert!(
            late.fade.is_some(),
            "{style:?} lost its fade because the clock did not reach it"
        );
        let ScreenPrim::Flat(f) = late.prims.last().copied().unwrap() else {
            panic!("{style:?}: the fade quad must be last");
        };
        assert!(f.semi_transparent, "{style:?}: fade quad is blended");
    }
}

// ---------------------------------------------------------------------------
// The particle fields' emitters (FUN_801CFDA0 / FUN_801D0370)
// ---------------------------------------------------------------------------

/// Prims of one frame split into (wash, textured particle quads, flat ring
/// quads, fade).
///
/// The backdrop shares the wash's farthest OT bucket, so the two are told
/// apart by blend: the backdrop is opaque, the wash is the subtractive quad
/// `FUN_80046978` hands to `FUN_80024EE4` with ABR `2`.
fn split_particle_frame(
    f: &legaia_render_kernels::battle_intro::IntroFrame,
) -> (
    usize,
    Vec<legaia_render_kernels::screen_prim::ScreenQuad>,
    usize,
) {
    let mut washes = 0;
    let mut quads = Vec::new();
    let mut flats = 0;
    for p in &f.prims {
        match p {
            ScreenPrim::Textured(q) => quads.push(*q),
            ScreenPrim::Flat(q) if q.ot_index == u32::MAX && !q.semi_transparent => {} // backdrop
            ScreenPrim::Flat(q) if q.ot_index == u32::MAX => washes += 1,
            ScreenPrim::Flat(q) if q.semi_transparent && f.fade.is_none() => flats += 1,
            ScreenPrim::Flat(_) => flats += 1,
        }
    }
    (washes, quads, flats)
}

#[test]
fn the_scatter_field_reconstructs_the_screen_as_8px_patches_at_rest() {
    use legaia_render_kernels::battle_intro_styles::{PARTICLE_TICK_COUNT, PARTICLE_TPAGE_BIAS};
    let mut it = intro(IntroStyle::ScatterParticles, 400);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    assert!(f.style_drawn);
    let (washes, quads, _) = split_particle_frame(&f);
    // FUN_801CFDA0 washes near-black behind the confetti from frame two on.
    assert_eq!(washes, 1, "the 0x101010 wash");
    // All 0x488 visited records are on screen at the seeded rest pose.
    assert_eq!(quads.len(), PARTICLE_TICK_COUNT);
    // Particle 0 is the top-left 8x8 patch of the captured frame: page 0x135
    // (the capture's own column 320), texel (0, 4), projected to its source
    // cell. At z 0x1000 under H 0x80 the projection is a 1/32 scale, so the
    // 0x100-unit quad is 8 px.
    let q0 = quads[0];
    assert_eq!(q0.tpage, PARTICLE_TPAGE_BIAS as u16);
    assert_eq!(q0.uv, [(0, 4), (8, 4), (0, 12), (8, 12)]);
    let w = q0.xy[1].0 - q0.xy[0].0;
    assert!((w - 8).abs() <= 1, "an 8-px patch, got {w}");
    // The whole sheet tiles the display.
    let max_x = quads.iter().map(|q| q.xy[3].0).max().unwrap();
    let max_y = quads.iter().map(|q| q.xy[3].1).max().unwrap();
    assert!((i32::from(max_x) - 320).abs() <= 8, "right edge at {max_x}");
    assert!(max_y >= 220, "bottom edge at {max_y}");
    // Retail links every scatter quad at OT word 100 (byte 400).
    assert!(
        quads
            .iter()
            .all(|q| q.ot_index == legaia_render_kernels::battle_intro::PARTICLE_OT)
    );
    // At clock 1 the diagonal delay ramp (`(col + row) * 0x40`) has released
    // the cells within `1 * 0x6E`: (0,0) at delay 0 and (0,1)/(1,0) at 0x40.
    // A moved particle turns semi-transparent (the `|= 2` on the packet code
    // byte); cell (0,2) at delay 0x80 has not moved yet.
    assert!(quads[0].semi_transparent, "cell (0,0) has moved");
    assert!(quads[1].semi_transparent, "cell (0,1) has moved");
    assert!(!quads[2].semi_transparent, "cell (0,2)'s delay is 0x80");
}

#[test]
fn the_spinup_field_draws_confetti_and_the_expanding_ring() {
    use legaia_render_kernels::battle_intro_styles::PARTICLE_TICK_COUNT;
    let mut it = intro(IntroStyle::SpinUpParticles, 400);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    assert!(f.style_drawn);
    let (washes, quads, ring) = split_particle_frame(&f);
    assert_eq!(washes, 0, "FUN_801D0370 never washes");
    assert_eq!(quads.len(), PARTICLE_TICK_COUNT);
    // The FUN_801D1CFC tail: a 96-segment ring, phase 0xA0 at clock 1.
    assert_eq!(
        ring,
        legaia_render_kernels::battle_intro::SPINUP_RING_SEGMENTS
    );
    // Style B's rest pose also reconstructs the frame: the `>> 3` position
    // pre-divide against the doubled seed constants lands the same 8-px
    // cells (x = -0x500 + col * 0x40 at view z 0x400 is a 1/8 scale).
    let q0 = quads[0];
    let w = q0.xy[1].0 - q0.xy[0].0;
    assert!((w - 8).abs() <= 1, "an 8-px patch, got {w}");
}

#[test]
fn a_moved_spinup_particle_links_one_ot_word_nearer() {
    use legaia_render_kernels::battle_intro::{PARTICLE_OT, PARTICLE_OT_MOVED};
    let mut it = intro(IntroStyle::SpinUpParticles, 400);
    it.tick(0, 1);
    // Run the clock far enough that the radial delays start expiring but not
    // so far that everything has flown off screen.
    it.tick(1, 1);
    let f = it.tick(6, 1);
    let (_, quads, _) = split_particle_frame(&f);
    let moved: Vec<_> = quads.iter().filter(|q| q.semi_transparent).collect();
    let still: Vec<_> = quads.iter().filter(|q| !q.semi_transparent).collect();
    assert!(!moved.is_empty(), "no particle moved by clock 6");
    assert!(!still.is_empty(), "every particle moved by clock 6");
    assert!(moved.iter().all(|q| q.ot_index == PARTICLE_OT_MOVED));
    assert!(still.iter().all(|q| q.ot_index == PARTICLE_OT));
}

#[test]
fn the_spinup_ring_expands_fades_and_expires() {
    use legaia_render_kernels::battle_intro::emit_spinup_ring;
    // Phase 0: not started. Phase past 0x1000: expired (clock 26 on).
    let mut none = Vec::new();
    assert!(!emit_spinup_ring(0, &mut none));
    assert!(!emit_spinup_ring(0x1001, &mut none));
    assert!(none.is_empty());

    let radius = |prims: &Vec<ScreenPrim>| -> i32 {
        prims
            .iter()
            .filter_map(|p| match p {
                ScreenPrim::Flat(q) => Some(i32::from(q.xy[0].0)),
                _ => None,
            })
            .max()
            .unwrap()
    };
    let mut early = Vec::new();
    assert!(emit_spinup_ring(0xA0, &mut early));
    let mut later = Vec::new();
    assert!(emit_spinup_ring(0x500, &mut later));
    assert!(
        radius(&later) > radius(&early),
        "the ring must expand with the phase"
    );
    // The depth-cue fade toward the staged black ambient: the colour level
    // falls as the phase grows.
    let level = |prims: &Vec<ScreenPrim>| match prims[0] {
        ScreenPrim::Flat(q) => q.color[0],
        _ => panic!(),
    };
    assert!(level(&later) < level(&early));
}

// ---------------------------------------------------------------------------
// The swirl's emitter (FUN_801D1888 / FUN_801D1A20)
// ---------------------------------------------------------------------------

#[test]
fn the_swirl_draws_both_halves_of_every_drawing_band() {
    use legaia_render_kernels::battle_intro_swirl::{
        BANDS_DRAWN, COLUMNS, TPAGE_MIRRORED, TPAGE_PRIMARY,
    };
    let mut it = intro(IntroStyle::Swirl, 400);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    assert!(f.style_drawn);
    let quads: Vec<_> = f
        .prims
        .iter()
        .filter_map(|p| match p {
            ScreenPrim::Textured(q) => Some(*q),
            _ => None,
        })
        .collect();
    // At most 12 bands x 2 halves x 32 column pairs x 2 quads (ring +
    // wall): the dispatch is double-sided (flag bit 27), so the mirrored
    // half's reversed winding does not cull, but the flag word also selects
    // the depth-cue bank, whose leaf drops a quad lying wholly off screen
    // (`FUN_80044798`, pinned by the retail differential).
    assert!(quads.len() <= BANDS_DRAWN * 2 * (COLUMNS - 1) * 2);
    assert!(quads.len() > BANDS_DRAWN * (COLUMNS - 1) * 2);
    // The two halves sample the two capture pages - the right and left
    // 320-column halves of the captured frame.
    let primary = quads.iter().filter(|q| q.tpage == TPAGE_PRIMARY as u16);
    let mirrored = quads.iter().filter(|q| q.tpage == TPAGE_MIRRORED as u16);
    let (primary, mirrored) = (primary.count(), mirrored.count());
    assert_eq!(primary + mirrored, quads.len());
    assert!(primary > 0 && mirrored > 0);
    // Ring quads carry the neutral colour word, wall quads the darker one,
    // and the whole packet is opaque (code 0x2C, no |2 anywhere).
    for q in &quads {
        assert!(!q.semi_transparent);
        assert!(
            q.color == legaia_render_kernels::battle_intro::SWIRL_RING_RGB
                || q.color == legaia_render_kernels::battle_intro::SWIRL_WALL_RGB
        );
    }
}

#[test]
fn swirl_bands_fly_along_z_and_wind_down_bands_stop_drawing() {
    // The band scalar is a view depth, not a rotation angle: bands with
    // negative rates fly toward the camera and drop below the 0x80 draw
    // threshold, after which their quads stop appearing.
    let mut it = intro(IntroStyle::Swirl, 400);
    it.tick(0, 1);
    let first = it.tick(1, 1);
    // Band 0's rate is -0x6E00 >> 8 per frame ~ -110/frame from 0xA00: it
    // crosses 0x80 within ~21 frames.
    let mut clock = 2i16;
    let mut later = it.tick(clock, 1);
    while clock < 40 {
        clock += 1;
        later = it.tick(clock, 1);
    }
    let count = |f: &legaia_render_kernels::battle_intro::IntroFrame| {
        f.prims
            .iter()
            .filter(|p| matches!(p, ScreenPrim::Textured(_)))
            .count()
    };
    assert!(
        count(&later) < count(&first),
        "wound-down bands must stop drawing: {} vs {}",
        count(&later),
        count(&first)
    );
}

#[test]
fn the_swirl_washes_once_the_late_phase_arrives() {
    use legaia_render_kernels::battle_intro_swirl::LATE_PHASE_FRAME;
    let mut it = intro(IntroStyle::Swirl, 400);
    it.tick(0, 1);
    // The wash reads the previous frame's clock, so it lags the crossing.
    let at = it.tick(LATE_PHASE_FRAME as i16, 1);
    let washes = |f: &legaia_render_kernels::battle_intro::IntroFrame| {
        f.prims
            .iter()
            // The backdrop shares the bucket; the wash is the blended one.
            .filter(|p| {
                matches!(p, ScreenPrim::Flat(q) if q.ot_index == u32::MAX
                    && q.semi_transparent)
            })
            .count()
    };
    assert_eq!(washes(&at), 0, "the wash lags the late-phase crossing");
    // `DAT_801D2470` takes this frame's clock *after* the wash test reads the
    // previous one, so the wash needs the stored clock to have passed the
    // bound - two frames after the crossing.
    let next = it.tick(LATE_PHASE_FRAME as i16 + 1, 1);
    assert_eq!(washes(&next), 0, "the stored clock is exactly the bound");
    let after = it.tick(LATE_PHASE_FRAME as i16 + 2, 1);
    assert_eq!(washes(&after), 1, "the 0x101010 wash");
}

// ---------------------------------------------------------------------------
// The tile shatter's emitter
// ---------------------------------------------------------------------------

#[test]
fn the_tile_shatter_skips_its_first_frame_and_draws_from_the_second() {
    // Retail's first shatter frame projects through the field camera's stale
    // view matrix and every tile lands behind the near plane (pinned live);
    // the emitter reproduces the outcome by gating on the same
    // `not_first_frame` signal the retail tick derives.
    let mut it = intro(IntroStyle::TileShatter, 200);
    let first = it.tick(0, 1);
    assert!(!first.style_drawn, "frame one draws no tiles in retail");
    assert!(style_prims(&first).is_empty());

    let second = it.tick(1, 1);
    assert!(second.style_drawn);
    // 256 tiles, ten faces each, minus NCLIP rejects - at the seeded pose
    // every front face survives, so at minimum the full 16x16 sheet draws.
    assert!(
        style_prims(&second).len() >= 256,
        "{} prims for 256 tiles",
        style_prims(&second).len()
    );
}

#[test]
fn the_seeded_sheet_projects_to_the_retail_screen_rect() {
    // The projection constants under test are the pinned trio OFX=160,
    // OFY=114, H=0x80, *and* the seeder's deliberate stored-vs-pivot offset:
    // a tile's corners are made relative to a pivot 0xA0 *below* the stored
    // position, so the whole sheet projects 10 px lower than the raw lattice
    // would. Lattice x -0xA00..0xA00 at view z 0x800 maps to x 0..320;
    // lattice y -0x800..0x800 plus the 0xA0 lift maps to y -4..252 - the
    // OFY=114 six-up and the pivot ten-down nearly cancelling is what centres
    // the retail sheet on the display.
    let mut it = intro(IntroStyle::TileShatter, 200);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    let (mut min_x, mut max_x, mut min_y, mut max_y) = (i16::MAX, i16::MIN, i16::MAX, i16::MIN);
    for p in &f.prims {
        let ScreenPrim::Textured(q) = p else { continue };
        for &(x, y) in &q.xy {
            min_x = min_x.min(x);
            max_x = max_x.max(x);
            min_y = min_y.min(y);
            max_y = max_y.max(y);
        }
    }
    // The UNR reciprocal tracks the exact divide to within one step.
    assert!(min_x.abs() <= 1, "left edge at {min_x}");
    assert!((max_x - 320).abs() <= 1, "right edge at {max_x}");
    assert!((min_y - -4).abs() <= 1, "top edge at {min_y}");
    assert!((max_y - 252).abs() <= 1, "bottom edge at {max_y}");
}

/// Screen bounding box of a frame's primitives - the measurement that told a
/// moving transition from a still one.
fn prim_bbox(f: &legaia_render_kernels::battle_intro::IntroFrame) -> (i16, i16, i16, i16) {
    let (mut lo_x, mut lo_y, mut hi_x, mut hi_y) = (i16::MAX, i16::MAX, i16::MIN, i16::MIN);
    for p in &f.prims {
        let ScreenPrim::Textured(q) = p else { continue };
        for &(x, y) in &q.xy {
            lo_x = lo_x.min(x);
            lo_y = lo_y.min(y);
            hi_x = hi_x.max(x);
            hi_y = hi_y.max(y);
        }
    }
    (lo_x, lo_y, hi_x, hi_y)
}

/// **The tile shatter has to shatter.** A per-frame audit of the five styles
/// found this one's prim bounding box pinned at the seeded sheet's rect
/// (`[0,-4]..[320,252]`) *to the pixel* for the whole transition, while the
/// spin-up field's grew as its confetti flew - so the style was a whitening
/// fade over a re-tiled still frame, not a shatter.
///
/// Two independent causes, both fixed and both pinned here:
///
/// 1. the seeder's PRNG stand-in was a degenerate LCG that returned one
///    constant from its sixth draw on, so all 256 records got the *same*
///    spawn delay ([`IntroRng`](legaia_render_kernels::battle_intro_particles::IntroRng));
/// 2. the transition ran for 32 frames against a spawn window that needs 84
///    ([`INTRO_DURATION_FRAMES`](legaia_render_kernels::battle_intro_styles::INTRO_DURATION_FRAMES)
///    is retail's `0x84`).
///
/// Either one alone parks the grid, so the test drives a retail-length
/// transition and asserts the box **grows past the sheet on every side**.
#[test]
fn the_tile_sheet_breaks_apart_over_a_retail_length_transition() {
    use legaia_render_kernels::battle_intro_styles::{
        INTRO_DURATION_FRAMES, intro_duration_frames,
    };

    let total = intro_duration_frames(IntroStyle::TileShatter);
    assert_eq!(total, INTRO_DURATION_FRAMES);

    let mut it = intro(IntroStyle::TileShatter, total);
    it.tick(0, 1);
    let seeded = prim_bbox(&it.tick(1, 1));
    assert_eq!(
        seeded,
        (0, -4, 320, 252),
        "the seeded sheet is the retail rect"
    );

    let mut widest = seeded;
    let mut moved_frame = None;
    for clock in 2..=total as i16 {
        let bb = prim_bbox(&it.tick(clock, 1));
        if bb.0 == i16::MAX {
            continue; // every record retired
        }
        if moved_frame.is_none() && bb != seeded {
            moved_frame = Some(clock);
        }
        widest = (
            widest.0.min(bb.0),
            widest.1.min(bb.1),
            widest.2.max(bb.2),
            widest.3.max(bb.3),
        );
    }

    let moved = moved_frame.expect("the sheet never moved - the shatter is static again");
    assert!(
        moved <= 40,
        "the first record only starts at frame {moved}; some tiles must go early"
    );
    assert!(widest.0 < seeded.0, "nothing left the sheet on the left");
    assert!(widest.1 < seeded.1, "nothing left the sheet on the top");
    assert!(widest.2 > seeded.2, "nothing left the sheet on the right");
    assert!(widest.3 > seeded.3, "nothing left the sheet on the bottom");
}

/// The same style over the **old** 32-frame window still moves, which is what
/// separates the two causes: with a working PRNG the early records start at
/// once, so a short transition degrades the shatter rather than freezing it.
#[test]
fn a_short_transition_still_moves_the_early_records() {
    let mut it = intro(IntroStyle::TileShatter, 32);
    it.tick(0, 1);
    let seeded = prim_bbox(&it.tick(1, 1));
    let mut changed = false;
    for clock in 2..=32i16 {
        changed |= prim_bbox(&it.tick(clock, 1)) != seeded;
    }
    assert!(changed, "not even the zero-delay records moved");
}

#[test]
fn the_shade_faces_carry_the_three_literals_and_blend_additively() {
    use legaia_render_kernels::battle_intro_tiles::{SHADE_CLUT, SHADE_TPAGE, SHADE_UVS};
    let mut it = intro(IntroStyle::TileShatter, 200);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    let shade: Vec<_> = f
        .prims
        .iter()
        .filter_map(|p| match p {
            ScreenPrim::Textured(q) if q.tpage == SHADE_TPAGE => Some(q),
            _ => None,
        })
        .collect();
    assert!(!shade.is_empty(), "no shade faces drawn");
    for q in &shade {
        assert_eq!(q.clut, SHADE_CLUT);
        assert_eq!(q.uv, SHADE_UVS);
        assert!(q.semi_transparent);
        // tpage 0x0027 bits 5..=6 = 01: ABR mode 1, additive - the glint adds
        // over the opaque side underneath it.
        assert_eq!(q.abr_mode(), 1);
    }
}

#[test]
fn a_shade_face_draws_on_top_of_its_opaque_sibling() {
    use legaia_render_kernels::battle_intro_tiles::SHADE_TPAGE;
    use legaia_render_kernels::screen_prim::order_primitives;
    let mut it = intro(IntroStyle::TileShatter, 200);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    // Find a shade face and the opaque record face with identical corners
    // (packet rows 0 and 5 share the corner table row). Same corners = same
    // AVSZ4 = same OT bucket, so only the tie-break separates them.
    let order = order_primitives(&f.prims);
    let mut pos_of = vec![0usize; f.prims.len()];
    for (draw_pos, &idx) in order.iter().enumerate() {
        pos_of[idx] = draw_pos;
    }
    let mut checked = 0;
    for (i, p) in f.prims.iter().enumerate() {
        let ScreenPrim::Textured(q) = p else { continue };
        if q.tpage != SHADE_TPAGE {
            continue;
        }
        for (j, p2) in f.prims.iter().enumerate() {
            let ScreenPrim::Textured(q2) = p2 else {
                continue;
            };
            if q2.tpage == SHADE_TPAGE || q2.xy != q.xy || q2.ot_index != q.ot_index {
                continue;
            }
            assert!(
                pos_of[i] > pos_of[j],
                "shade prim {i} must draw after opaque sibling {j}"
            );
            checked += 1;
        }
    }
    assert!(checked > 0, "no shade/opaque sibling pair found");
}

#[test]
fn the_euler_kernel_matches_the_cardinal_rotations() {
    use legaia_render_kernels::battle_intro::euler_rot_psx;
    // FUN_80026988 composes Rx * Ry * Rz. At the cardinals the q12
    // truncation is exact, so the axis matrices come out clean.
    let id = euler_rot_psx((0, 0, 0));
    assert_eq!(id.m, [[4096, 0, 0], [0, 4096, 0], [0, 0, 4096]]);
    // Pure Z quarter turn: [c -s 0; s c 0; 0 0 1].
    let rz = euler_rot_psx((0, 0, 0x400));
    assert_eq!(rz.m, [[0, -4096, 0], [4096, 0, 0], [0, 0, 4096]]);
    // Pure Y quarter turn: [c 0 s; 0 1 0; -s 0 c].
    let ry = euler_rot_psx((0, 0x400, 0));
    assert_eq!(ry.m, [[0, 0, 4096], [0, 4096, 0], [-4096, 0, 0]]);
    // Pure X quarter turn: [1 0 0; 0 c -s; 0 s c].
    let rx = euler_rot_psx((0x400, 0, 0));
    assert_eq!(rx.m, [[4096, 0, 0], [0, 0, -4096], [0, 4096, 0]]);
    // Angles fold at 12 bits, exactly the `& 0xFFF` masks in the kernel.
    assert_eq!(euler_rot_psx((0x1400, 0, 0)).m, rx.m);
    // A mixed rotation agrees with the generic q12 product to within the
    // kernel's own per-term truncation (each element one step at most).
    let m = euler_rot_psx((0x100, 0x200, 0x300));
    let composed = legaia_render_kernels::billboard::rot_z_psx(0); // identity in q12
    let _ = composed;
    let rx = euler_rot_psx((0x100, 0, 0));
    let ry = euler_rot_psx((0, 0x200, 0));
    let rz = euler_rot_psx((0, 0, 0x300));
    let want = rx.mul(&ry).mul(&rz);
    for r in 0..3 {
        for c in 0..3 {
            assert!(
                (i32::from(m.m[r][c]) - i32::from(want.m[r][c])).abs() <= 2,
                "element ({r},{c}): {} vs {}",
                m.m[r][c],
                want.m[r][c]
            );
        }
    }
}

/// A tile with the seeded local shape at an arbitrary `pos.z`.
fn boxy_tile(pos_z: i16) -> legaia_render_kernels::battle_intro_tiles::TileRecord {
    use legaia_render_kernels::battle_intro_tiles::TileRecord;
    let mut rec = TileRecord::default();
    for k in 0..4 {
        let (x, y) = [(-0xA0, -0xA0), (0xA0, -0xA0), (-0xA0, 0xA0), (0xA0, 0xA0)][k];
        rec.front[k].x = x;
        rec.front[k].y = y;
        rec.front[k].z = -0x80;
        rec.back[k].x = x;
        rec.back[k].y = y;
        rec.back[k].z = 0x80;
    }
    rec.pos = (0, 0, pos_z);
    rec
}

#[test]
fn the_backface_cull_is_single_sided() {
    use legaia_render_kernels::battle_intro::emit_tile;
    // At the resting pose the front face passes NCLIP and the back face -
    // whose packet row reverses the corner order - rejects. Front is the one
    // 0x80-grey opaque quad; back would be the 0x20-grey one.
    let mut prims = Vec::new();
    emit_tile(&boxy_tile(0x880), &mut prims);
    let greys: Vec<u32> = prims
        .iter()
        .filter_map(|p| match p {
            ScreenPrim::Textured(q) if !q.semi_transparent => Some(q.color & 0xFF),
            _ => None,
        })
        .collect();
    assert!(greys.contains(&0x80), "the front face draws");
    assert!(!greys.contains(&0x20), "the back face culls at rest");
}

#[test]
fn the_near_cutoff_drops_a_face_hugging_the_camera() {
    use legaia_render_kernels::battle_intro::emit_tile;
    // Control: at the seeded depth the front face (OTZ 0x800) draws.
    let mut far = Vec::new();
    emit_tile(&boxy_tile(0x880), &mut far);
    let front = |prims: &[ScreenPrim]| {
        prims.iter().any(|p| match p {
            ScreenPrim::Textured(q) => !q.semi_transparent && q.color & 0xFF == 0x80,
            _ => false,
        })
    };
    assert!(front(&far));
    // Hugging the camera: pos.z = 0x8C puts the front corners at view z 0xC,
    // whose AVSZ4 average lands below the 0x10 cutoff - the face is dropped,
    // and nothing that survives may sit below the cutoff either.
    let mut near = Vec::new();
    emit_tile(&boxy_tile(0x8C), &mut near);
    assert!(!front(&near), "the front face must fall to the near cutoff");
    for p in &near {
        assert!(p.ot_index() >= 0x10);
    }
}

#[test]
fn the_capture_is_a_one_shot() {
    let mut it = intro(IntroStyle::Curtain, 200);
    assert!(it.needs_capture());
    // Ticking must not consume it - the capture happens once, when the host
    // still has a field frame to capture, and every later frame samples it.
    it.tick(0, 1);
    it.tick(1, 1);
    assert!(it.needs_capture());
}

#[test]
fn the_tile_sheet_covers_the_display_on_the_gpu() {
    // End-to-end for the shatter's draw path: real overlay pipeline, real
    // 4bpp CLUT sampling of the shade page, on a headless device. At clock 1
    // every tile still rests on the grid plane, so the opaque front faces
    // tile the whole display - clear to magenta and require that almost none
    // of it survives. (The curtain's identity-frame twin below pins exact
    // pixels; a resting tile sheet is not pixel-identity - the seeder's 0xA0
    // pivot offset shifts it - so this case pins coverage, not equality.)
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping the tile-shatter end-to-end frame");
        return;
    };
    let mut vram = vram_with_capture();
    // A synthetic shade page at (448,0): texel index = row nibble, and the
    // (16,473) CLUT strip as a grey ramp - enough for the additive side
    // faces to sample real data through the real decode.
    let page_rows: Vec<u8> = (0..64u16)
        .flat_map(|row| {
            let n = (row % 16) as u8;
            std::iter::repeat_n(n | n << 4, 32)
        })
        .collect();
    vram.write_block(448, 0, 16, 64, &page_rows);
    let clut: Vec<u8> = (0..16u16)
        .flat_map(|i| (0x8000u16 | i << 10 | i << 5 | i).to_le_bytes())
        .collect();
    vram.write_clut_row(16, 473, &clut);

    let h = build_harness_vram(
        device,
        queue,
        &vram,
        (PSX_SCREEN_WIDTH as u32, PSX_SCREEN_HEIGHT as u32),
    );
    let mut it = intro(IntroStyle::TileShatter, 200);
    it.tick(0, 1);
    let f = it.tick(1, 1);
    assert!(f.style_drawn);
    let drawn = render_frame_rgba(&h, &f.prims, [1.0, 0.0, 1.0, 1.0]);
    let (w, hpx) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
    let mut magenta = 0usize;
    let mut black = 0usize;
    for px in drawn.as_chunks::<4>().0 {
        if px[0] > 200 && px[1] < 50 && px[2] > 200 {
            magenta += 1;
        }
        if px[0] == 0 && px[1] == 0 && px[2] == 0 {
            black += 1;
        }
    }
    let total = w * hpx;
    assert!(
        magenta * 20 < total,
        "{magenta} of {total} pixels undrawn - the sheet is not covering the display"
    );
    assert!(
        black * 2 < total,
        "{black} of {total} pixels black - the tiles drew but sampled nothing"
    );
}

// ---------------------------------------------------------------------------
// End to end on the GPU
// ---------------------------------------------------------------------------

/// Both end-to-end frames, driven through **one** GPU device.
///
/// Deliberately a single test rather than two: each case needs the whole
/// 1024x512 VRAM page and a 320x240 colour target, and two `headless_device()`
/// adapters holding that at once takes the driver down. One device, one
/// harness, both frames.
#[test]
fn the_curtain_redraws_the_captured_field_frame_and_then_opens_it() {
    let Some((device, queue)) = headless_device() else {
        eprintln!("no GPU adapter; skipping the battle-intro end-to-end frames");
        return;
    };
    let (w, h_px) = (PSX_SCREEN_WIDTH as usize, PSX_SCREEN_HEIGHT as usize);
    // Retail's column record samples `v = 0..240` of a page whose drawn row
    // `d` sits at `v = d + 4` (`FIELD_CAPTURE_V_OFFSET`), so the identity
    // curtain shows the field four rows down, over the intermediate's opaque
    // black start - the console's own picture, not a port slip.
    let off = usize::from(legaia_render_kernels::vram_capture::FIELD_CAPTURE_V_OFFSET);
    let field = expected_frame();
    let source: Vec<u8> = (0..h_px)
        .flat_map(|y| {
            let field = &field;
            (0..w).flat_map(move |x| {
                if y < off {
                    [0, 0, 0, 0xFF]
                } else {
                    let o = ((y - off) * w + x) * 4;
                    [field[o], field[o + 1], field[o + 2], 0xFF]
                }
            })
        })
        .collect();
    let mut it = intro(IntroStyle::Curtain, 400);

    // Both passes, in retail's order. The capture lands in the columns rect
    // only; the column pass renders the intermediate at (320, 0) that the row
    // pass then samples. At clock zero both warps are the identity, so a
    // correct two-pass composition has to come back out as the captured frame
    // - which makes this an exact test of the CPU column rasteriser as well as
    // of the GPU row draw.
    it.seed_capture_for_test(vram_with_capture());
    let f1 = it.tick(0, 1);
    it.compose_intermediate_for_test();
    let h = build_harness_vram(
        device,
        queue,
        it.captured_vram().expect("seeded above"),
        (PSX_SCREEN_WIDTH as u32, PSX_SCREEN_HEIGHT as u32),
    );

    // --- Frame 1: clear to magenta so an undrawn pixel is unmistakable.
    let drawn = render_frame_rgba(&h, &f1.prims, [1.0, 0.0, 1.0, 1.0]);
    assert_eq!(drawn.len(), w * h_px * 4);

    let mut worst = 0i32;
    let mut worst_at: Option<(usize, usize, [u8; 3], [u8; 3])> = None;
    let mut off_by_one = 0usize;
    for y in 0..h_px {
        for x in 0..w {
            let o = (y * w + x) * 4;
            let got = [drawn[o], drawn[o + 1], drawn[o + 2]];
            let want = [source[o], source[o + 1], source[o + 2]];
            let d = (0..3)
                .map(|i| (got[i] as i32 - want[i] as i32).abs())
                .max()
                .unwrap();
            if d > 0 {
                off_by_one += 1;
            }
            if d > worst {
                worst = d;
                worst_at = Some((x, y, got, want));
            }
        }
    }
    assert!(
        worst <= 1,
        "a pixel is off by {worst} steps at {worst_at:?} - that is a misplaced \
         strip, not the UNORM8 rounding"
    );
    assert!(
        off_by_one * 8 < w * h_px,
        "{off_by_one} of {} pixels differ; too many for the single boundary level",
        w * h_px
    );

    // --- Frame 2: at clock 28 the warp doubles the scanline spread about
    // y = 120, so most destination rows lose their strip and keep the clear
    // colour. If this frame still matched, the curtain would not be opening.
    // Drawn against frame 1's intermediate - the harness binds its VRAM once,
    // and the claim here is about the row pass, not the column pass.
    let opened = render_frame_rgba(&h, &it.tick(28, 1).prims, [1.0, 0.0, 1.0, 1.0]);
    let differing = (0..h_px * w)
        .filter(|&i| {
            let o = i * 4;
            [opened[o], opened[o + 1], opened[o + 2]] != [source[o], source[o + 1], source[o + 2]]
        })
        .count();
    assert!(
        differing > w * h_px / 4,
        "only {differing} pixels moved; the curtain is not opening"
    );
    // The pivot scanline is the one place the warp stays the identity, so it
    // must still carry its own row of the capture.
    let o = (120 * w + 10) * 4;
    assert!(
        (0..3).all(|i| (opened[o + i] as i32 - source[o + i] as i32).abs() <= 1),
        "the pivot scanline moved: {:?} vs {:?}",
        &opened[o..o + 3],
        &source[o..o + 3]
    );
}

/// The capture must not overwrite a texture page the style itself samples.
///
/// `FIELD_CAPTURE_ROWS` spans VRAM `320..640` x `0..240`, which contains the
/// tile shatter's 4bpp side-face shade page at `(448, 0)`. Blitting the rows
/// rect for that style destroys an input it depends on and gains it nothing -
/// its own pages (`0x135` / `0x137`) are both inside the columns rect. The
/// curtain does sample the rows rect, so it must keep both.
mod capture_rects {
    use legaia_render_kernels::battle_intro::{TILE_SHADE_PAGE, capture_rects_for};
    use legaia_render_kernels::battle_intro_styles::IntroStyle;
    use legaia_render_kernels::vram_capture::{
        FIELD_CAPTURE_COLS, FIELD_CAPTURE_LAND, FIELD_CAPTURE_ROWS, VramRect,
    };

    /// Halfword-rect overlap, the relation that makes the clobber a clobber.
    fn overlaps(a: VramRect, b: VramRect) -> bool {
        a.x < b.x + b.w && b.x < a.x + a.w && a.y < b.y + b.h && b.y < a.y + a.h
    }

    #[test]
    fn the_rows_rect_really_does_cover_the_shade_page() {
        // If this ever stops being true the whole guard below is vacuous.
        assert!(
            overlaps(FIELD_CAPTURE_ROWS, TILE_SHADE_PAGE),
            "the premise of the fix: rows {FIELD_CAPTURE_ROWS:?} covers the \
             shade page {TILE_SHADE_PAGE:?}"
        );
        // ...and the columns rect does not, which is why columns-only is safe.
        assert!(!overlaps(FIELD_CAPTURE_COLS, TILE_SHADE_PAGE));
    }

    #[test]
    fn tile_shatter_captures_columns_only() {
        let rects = capture_rects_for(IntroStyle::TileShatter);
        assert_eq!(rects, [FIELD_CAPTURE_LAND]);
        assert!(
            !rects.iter().any(|r| overlaps(*r, TILE_SHADE_PAGE)),
            "the tile style must not blit over its own shade page"
        );
    }

    #[test]
    fn the_curtain_captures_columns_only_because_the_rows_rect_is_its_own_output() {
        // Its row pass samples pages at (320, 0) / (512, 0), which is the rows
        // rect - but retail does not put the capture there. The column pass
        // runs under `SetDrawArea(320, 0, 320, 240)` and renders it, every
        // frame. Blitting the capture into it would be overwritten by the
        // first column strip.
        assert_eq!(capture_rects_for(IntroStyle::Curtain), [FIELD_CAPTURE_LAND]);
    }

    #[test]
    fn the_particle_and_swirl_pages_live_wholly_in_the_columns_rect() {
        // Particle pages 0x135..=0x139 and swirl pages 0x115/0x117 all carry
        // the y=256 texpage bit, so their sampling sits inside the columns
        // rect and the rows blit would buy them nothing.
        for s in [
            IntroStyle::ScatterParticles,
            IntroStyle::SpinUpParticles,
            IntroStyle::Swirl,
        ] {
            assert_eq!(capture_rects_for(s), [FIELD_CAPTURE_LAND]);
        }
        // The page decode behind that claim: 15bpp texpage x/y from the TSB.
        for tpage in [0x135u16, 0x139, 0x115, 0x117] {
            let x = u32::from(tpage & 0xF) * 64;
            let y = u32::from((tpage >> 4) & 1) * 256;
            assert_eq!(y, 256, "page {tpage:#x} carries the y=256 bit");
            assert!((320..640).contains(&x), "page {tpage:#x} at x {x}");
        }
    }
}

// ---------------------------------------------------------------------------
// The curtain's no-clear accumulation (FUN_801D1D9C + the per-frame wash)
// ---------------------------------------------------------------------------

/// The two decays and where they sit, pinned against the dump
/// (`ghidra/scripts/funcs/overlay_field_battle_intro_801d1d9c.txt` and the
/// wash arm at `0x801D1228..0x801D1230` of `..._801d11d0.txt`).
mod curtain_accumulation {
    use super::*;
    use legaia_render_kernels::battle_intro::{
        CURTAIN_DISPLAY_DECAY_5, CURTAIN_MIDPASS_ABR, CURTAIN_MIDPASS_DECAY_5, CURTAIN_MIDPASS_OT,
        CURTAIN_MIDPASS_RGB, CURTAIN_TRAIL_OT, CURTAIN_TRAIL_RECT,
    };
    use legaia_render_kernels::battle_intro_styles::{
        CURTAIN_COL_OT_DEPTH, CURTAIN_ROW_OT_DEPTH, CURTAIN_WASH_RGB,
    };

    #[test]
    fn the_midpass_emitter_is_a_subtractive_decay_between_the_area_install_and_the_columns() {
        // FUN_801D1D9C(0x1EA, 2, 0x808080): the OT layer sits between the
        // draw-area install at 0x1F4 (draws first) and the column strips at
        // 0x1C2, so the decay lands on the previous frame's intermediate
        // before this frame's columns draw over it. `black_box` keeps
        // clippy's constant-assertion lint out of what is deliberately a
        // pinned-constants test.
        use std::hint::black_box as bb;
        assert!(bb(CURTAIN_MIDPASS_OT) < 0x1F4);
        assert!(bb(CURTAIN_MIDPASS_OT) > CURTAIN_COL_OT_DEPTH);
        assert_eq!(bb(CURTAIN_MIDPASS_ABR), 2, "B - F, a decay, not a fill");
        // 0x80 per 8-bit channel is 0x10 per 5-bit level: two frames to black.
        assert_eq!(bb(CURTAIN_MIDPASS_RGB), 0x0080_8080);
        assert_eq!(bb(CURTAIN_MIDPASS_DECAY_5), 0x80 >> 3);
        // The display wash 0x80808 is one 5-bit level per frame: ~31 frames.
        assert_eq!(bb(CURTAIN_WASH_RGB), 0x0008_0808);
        assert_eq!(bb(CURTAIN_DISPLAY_DECAY_5), 0x08 >> 3);
        // The trail draws behind the on-screen rows and in front of nothing
        // else the style emits.
        assert!(bb(CURTAIN_TRAIL_OT) > CURTAIN_ROW_OT_DEPTH);
    }

    #[test]
    fn a_culled_column_leaves_a_two_frame_ghost_in_the_intermediate() {
        let mut it = intro(IntroStyle::Curtain, 400);
        it.seed_capture_for_test(vram_with_capture());
        // Frame 1 at the identity: every column draws, the intermediate is the
        // (modulated) field.
        it.tick(0, 1);
        it.compose_intermediate_for_test();
        let rect = FIELD_CAPTURE_ROWS;
        let before: Vec<u16> = (0..rect.w as usize)
            .map(|x| {
                it.captured_vram()
                    .unwrap()
                    .pixel(rect.x as usize + x, rect.y as usize + 100)
            })
            .collect();
        // Frame 2 far into the warp: most columns are culled, and the x each
        // survivor lands on is sparse - the rest of the rect must now hold the
        // previous content one mid-pass step down, not black and not intact.
        it.tick(100, 1);
        let drawn: std::collections::HashSet<i32> = it
            .pending_column_quads()
            .iter()
            .map(|q| i32::from(q.verts[0].x) - i32::from(rect.x))
            .collect();
        it.compose_intermediate_for_test();
        assert!(
            drawn.len() < rect.w as usize / 2,
            "the premise: most columns are culled at clock 100"
        );
        let mut ghosts = 0;
        for (x, &v) in before.iter().enumerate() {
            if drawn.contains(&(x as i32)) {
                continue;
            }
            let got = it
                .captured_vram()
                .unwrap()
                .pixel(rect.x as usize + x, rect.y as usize + 100);
            let want = {
                (v & 0x1F).saturating_sub(CURTAIN_MIDPASS_DECAY_5)
                    | ((v >> 5) & 0x1F).saturating_sub(CURTAIN_MIDPASS_DECAY_5) << 5
                    | ((v >> 10) & 0x1F).saturating_sub(CURTAIN_MIDPASS_DECAY_5) << 10
                    | (v & 0x8000)
            };
            assert_eq!(
                got, want,
                "x {x}: an undrawn intermediate column must decay by one mid-pass step"
            );
            ghosts += 1;
        }
        assert!(ghosts > 0, "no undrawn column found; the test is vacuous");
    }

    #[test]
    fn the_display_trail_is_the_decayed_capture_before_the_rows_land() {
        let mut it = intro(IntroStyle::Curtain, 400);
        it.seed_capture_for_test(vram_with_capture());
        let f1 = it.tick(0, 1);
        // Before the first capture step there is no model, so no trail quads.
        assert!(
            !f1.prims.iter().any(|p| p.ot_index() == CURTAIN_TRAIL_OT),
            "no trail before the model is seeded"
        );
        it.compose_intermediate_for_test();
        it.update_display_trail_for_test();
        // The uploaded trail rect is the capture one wash step down: the model
        // seeds from the field frame (retail's init lands it in both display
        // buffers) and the wash is re-armed on every frame including the
        // first. The rows land in the model only after the upload.
        let r = CURTAIN_TRAIL_RECT;
        for (x, y) in [(0usize, 0usize), (10, 100), (319, 239)] {
            let got = it
                .captured_vram()
                .unwrap()
                .pixel(r.x as usize + x, r.y as usize + y);
            let c = source_c5(x, y);
            let want = u16::from(c[0].saturating_sub(1))
                | u16::from(c[1].saturating_sub(1)) << 5
                | u16::from(c[2].saturating_sub(1)) << 10
                | 0x8000;
            assert_eq!(got, want, "({x}, {y})");
        }
        // The model itself now carries the rows: at the identity warp they
        // redraw every scanline, so the accum is non-black wherever the field
        // was.
        let accum = it.display_accum_for_test();
        let mid = accum[100 * PSX_SCREEN_WIDTH as usize + 10];
        assert_ne!(
            mid & 0x7FFF,
            0,
            "the rows must have landed in the display model"
        );
        // And the next frame emits the trail quads behind the strips: five
        // 64-px pages tiling the display, opaque, at the trail bucket.
        let f2 = it.tick(1, 1);
        let trail: Vec<_> = f2
            .prims
            .iter()
            .filter_map(|p| match p {
                ScreenPrim::Textured(q) if q.ot_index == CURTAIN_TRAIL_OT => Some(q),
                _ => None,
            })
            .collect();
        assert_eq!(trail.len(), 5, "five 64-px pages tile the 320 columns");
        for (k, q) in trail.iter().enumerate() {
            assert_eq!(q.xy[0], (k as i16 * 64, 0));
            assert_eq!(q.xy[3], (k as i16 * 64 + 64, PSX_SCREEN_HEIGHT as i16));
            assert_eq!(q.tpage, 0x11A + k as u16, "page {k} of the trail rect");
            assert!(!q.semi_transparent);
            assert_eq!(q.color, 0x0080_8080, "neutral modulation");
        }
    }

    #[test]
    fn a_gap_scanline_keeps_decaying_instead_of_going_black() {
        let mut it = intro(IntroStyle::Curtain, 400);
        it.seed_capture_for_test(vram_with_capture());
        // Run the full per-frame chain twice, the second far into the warp so
        // most destination scanlines lose their strip.
        for clock in [0i16, 28] {
            it.tick(clock, 1);
            it.compose_intermediate_for_test();
            it.update_display_trail_for_test();
        }
        // At clock 28 the row warp doubles the spread, so odd source rows skip
        // destination scanlines; find a y no row landed on this frame.
        let landed: std::collections::HashSet<i16> = it
            .pending_row_quads_for_test()
            .iter()
            .map(|q| q.verts[0].y)
            .collect();
        // Below the four rows the identity frame paints black: retail's
        // column record samples from `v = 0`, four rows above the drawn
        // frame (`FIELD_CAPTURE_V_OFFSET`), so those rows carry no field.
        let off = legaia_render_kernels::vram_capture::FIELD_CAPTURE_V_OFFSET as i16;
        let gap_y = (off..PSX_SCREEN_HEIGHT as i16)
            .find(|y| !landed.contains(y))
            .expect("some scanline must be a gap at clock 28");
        // That scanline of the model is its frame-1 content one more wash step
        // down - a fading trail, not black.
        let accum = it.display_accum_for_test();
        let px = accum[gap_y as usize * PSX_SCREEN_WIDTH as usize + 10];
        assert_ne!(px & 0x7FFF, 0, "the gap must not be black this early");
        assert_eq!(px & 0x8000, 0x8000, "the model must stay opaque");
    }

    /// Two display buffers, each losing one level per unit of step on the
    /// frames that draw into it. A PCSX-Redux run with the style selector set
    /// to the curtain reads wash packets of `0x181818` on step-3 frames and
    /// `0x080808` on step-1 ones, and an undrawn pixel three levels (one
    /// level) under the picture two frames back.
    #[test]
    fn an_undrawn_curtain_pixel_fades_by_the_step_on_every_other_frame() {
        for step in [1u8, 3] {
            let mut it = intro(IntroStyle::Curtain, 400);
            it.seed_capture_for_test(vram_with_capture());
            let r = CURTAIN_TRAIL_RECT;
            let (x, y) = (106usize, 236usize);
            let mut shown = Vec::new();
            for frame in 0..6i16 {
                // A clock far enough in that no strip lands on the probed row.
                it.tick(400 + frame * i16::from(step), step);
                assert!(
                    it.pending_row_quads_for_test()
                        .iter()
                        .all(|q| q.verts[0].y != y as i16),
                    "the probed row must be a gap"
                );
                it.refresh_captured_page().expect("a drawn frame uploads");
                assert!(
                    it.refresh_captured_page().is_none(),
                    "a redraw with no frame drawn changes nothing"
                );
                let page = it.captured_vram().expect("the page");
                shown.push(page.pixel(r.x as usize + x, r.y as usize + y) & 0x1F);
            }
            let first = source_c5(x, y)[0] as u16;
            let want: Vec<u16> = (0..6u16)
                .map(|k| first.saturating_sub(u16::from(step) * (k / 2 + 1)))
                .collect();
            assert_eq!(shown, want, "step {step}");
        }
    }
}

// ---------------------------------------------------------------------------
// The scatter style's never-cleared display (FUN_801CFDA0's per-frame wash)
// ---------------------------------------------------------------------------

/// `FUN_801CFDA0` arms `0x101010` on every frame after the first and nothing
/// clears the double-buffered display, so what no particle redraws fades one
/// 5-bit level a vsync (two levels times the step on each buffer, each buffer
/// every other frame) - the trail a flown patch leaves - where the spin-up,
/// which arms no wash, keeps it.
mod scatter_display {
    use super::*;
    use legaia_render_kernels::battle_intro::{PARTICLE_WASH_RGB, SCATTER_DISPLAY_DECAY_5};

    /// A pixel on a row the particle grid never visits (`29 * 8 = 232` rows).
    fn bottom_pixel(it: &BattleIntro) -> u16 {
        let accum = it.display_accum_for_test();
        accum[236 * PSX_SCREEN_WIDTH as usize + 106]
    }

    fn levels(px: u16) -> [u16; 3] {
        [px & 0x1F, (px >> 5) & 0x1F, (px >> 10) & 0x1F]
    }

    fn run(style: IntroStyle, clocks: i16) -> Vec<u16> {
        let mut it = intro(style, 400);
        it.seed_capture_for_test(vram_with_capture());
        (0..clocks)
            .map(|clock| {
                it.tick(clock, 1);
                let _ = it.refresh_captured_page();
                bottom_pixel(&it)
            })
            .collect()
    }

    #[test]
    fn the_display_fades_one_level_a_step() {
        // Two levels off a buffer per draw, each buffer every other frame.
        assert_eq!(
            SCATTER_DISPLAY_DECAY_5,
            ((PARTICLE_WASH_RGB & 0xFF) >> 3) as u16 / 2
        );
        assert_eq!(SCATTER_DISPLAY_DECAY_5, 1);
    }

    /// The model is double-buffered as retail's display is: each frame
    /// draws into the buffer two frames back, washed by both frames' worth,
    /// so an undrawn pixel holds for two frames between drops of two levels
    /// a unit - the `31, 31, 25, 25, 19, 19` a retail film reads at step `3`.
    #[test]
    fn an_undrawn_scatter_pixel_fades_in_pairs_from_the_second_frame() {
        let px = run(IntroStyle::ScatterParticles, 5);
        let first = levels(px[0]);
        assert!(
            first.iter().all(|&c| c >= 6),
            "the probe needs a lit pixel: {first:?}"
        );
        for (k, p) in px.iter().enumerate() {
            let drop = 2 * SCATTER_DISPLAY_DECAY_5 * (k as u16).div_ceil(2);
            let want = first.map(|c| c.saturating_sub(drop));
            assert_eq!(levels(*p), want, "frame {k}: the first frame is not washed");
            assert_eq!(p & 0x8000, 0x8000, "the model stays opaque");
        }
    }

    /// A host redraws more often than the scatter steps (once every three
    /// clock units): a refresh with no step since the last leaves the page
    /// as the last refresh uploaded it. The model already holds the last
    /// step's particles, which the host draws live over the page, so
    /// re-uploading it would add them twice on the redraws between steps.
    #[test]
    fn a_refresh_between_steps_keeps_the_page() {
        use legaia_render_kernels::battle_intro::CURTAIN_TRAIL_RECT;
        let mut it = intro(IntroStyle::ScatterParticles, 400);
        it.seed_capture_for_test(vram_with_capture());
        let rect = |it: &mut BattleIntro| -> Vec<u16> {
            let page = it
                .refresh_captured_page()
                .expect("the page")
                .as_u16()
                .to_vec();
            let r = CURTAIN_TRAIL_RECT;
            (r.y..r.y + r.h)
                .flat_map(|y| (r.x..r.x + r.w).map(move |x| (x, y)))
                .map(|(x, y)| page[usize::from(y) * 1024 + usize::from(x)])
                .collect()
        };
        let _ = it.advance_to(0);
        let _ = rect(&mut it);
        let _ = it.advance_to(30);
        let stepped = rect(&mut it);
        let _ = it.advance_to(31);
        assert_eq!(rect(&mut it), stepped, "no step, no change");
        let _ = it.advance_to(32);
        assert_eq!(rect(&mut it), stepped, "still between steps");
    }

    #[test]
    fn the_spinup_display_keeps_what_nothing_redraws() {
        let px = run(IntroStyle::SpinUpParticles, 4);
        assert!(px.iter().all(|&p| p == px[0]), "{px:x?}");
    }

    #[test]
    fn the_scatter_frame_draws_its_display_trail_behind_the_particles() {
        use legaia_render_kernels::battle_intro::CURTAIN_TRAIL_OT;
        let mut it = intro(IntroStyle::ScatterParticles, 400);
        it.seed_capture_for_test(vram_with_capture());
        it.tick(0, 1);
        let _ = it.refresh_captured_page();
        let frame = it.tick(1, 1);
        let trail = frame
            .prims
            .iter()
            .filter(|p| matches!(p, ScreenPrim::Textured(q) if q.ot_index == CURTAIN_TRAIL_OT))
            .count();
        assert_eq!(trail, 5, "five 64-px pages tile the display model");
    }
}
