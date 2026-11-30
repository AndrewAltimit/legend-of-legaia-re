//! Per-frame move-FX streak emitter - the pass that turns the battle
//! context's projection block into [`crate::afterimage`] quads.
//!
//! REF: FUN_801e1ab0 - the retail per-call emitter this pass drives. The
//! packet arithmetic (jitter, brightness band, UVs, CLUT, texpage) is ported
//! in [`crate::afterimage`]; this module supplies its two inputs and its
//! screen-space corners once per frame.
//!
//! ## What this closes
//!
//! [`crate::afterimage`] was inert for two reasons, and this module is the
//! second half of the answer to both:
//!
//! * **The projection inputs had no producer.** Retail reads the billboard
//!   centre from `ctx[+0x1144]` and the half-width from `ctx[+0x6C6] - 0x200`,
//!   both written by the action effect script's terminator
//!   (`FUN_801DEA50`, `0x801DF290` / `0x801DF2B4`). Those writes now have a
//!   sink: `legaia_engine_effects::action_effect_script::MoveFxStreak`, installed
//!   by the live battle tick and read back through `World::casting.move_fx_streak`.
//! * **Nothing emitted a per-frame pass.** `World::casting.move_fx_trail_texpage`
//!   was read only as a log line. [`streak_quads`] is the pass; the native
//!   //!   battle FX layer both hosts draw (`legaia_engine_screens::battle_fx`)
//!   calls it every battle frame and links the quads into the screen-prim
//!   pass at [`MOVE_FX_STREAK_OT`].
//!
//! ## Projection: the engine camera, not the GTE
//!
//! Retail projects the billboard through `FUN_800195a8` - one GTE `MVMVA`
//! for the centre, four 16-bit corner adds in view space, then `RTPT`. That
//! path is ported as [`crate::billboard::project_billboard`] and needs a GTE
//! rotation matrix + translation vector, which the engine's battle camera
//! does not carry (it is a `glam` MVP). [`project_streak_corners_mvp`]
//! therefore does the same *operation* against the engine camera: it projects
//! the centre, takes the screen-space gradient of the MVP at that point, and
//! fans the four corners out along the screen axes - which is what
//! "camera-facing quad of half-size `(hw, hh)`" means under any projection.
//!
//! So the **placement** is engine-side and the **packet** is retail: corner
//! order, jitter law, brightness band, UVs, CLUT and texpage all come
//! unchanged from [`crate::afterimage::build_afterimage_quad`]. When the
//! battle camera grows a GTE form, swap [`project_streak_corners_mvp`] for
//! [`crate::afterimage::project_streak_corners`] and nothing else moves.
//!
//! ## Which sibling this drives
//!
//! Both. The retail move-FX draw dispatcher reaches two emitters -
//! `0x801E0CA0` calls the single-quad afterimage, `0x801E0CD0` the chained
//! ribbon (`FUN_801E1D98`, [`crate::afterimage::build_streak_ribbon`]) - and
//! the selector is decoded: the streak counter `ctx[+0x6C6]` (walked down 4
//! per frame by the phase driver, `MoveFxStreak::tick_counter` engine-side)
//! schedules the handoff. [`streak_quads_scheduled`] is the ported
//! dispatcher: party afterimage at `counter >= 0x281`, ribbon below
//! `0x201`, monster ribbon always.

use crate::afterimage::{AfterimageQuad, SCREEN_Y_OFFSET, build_afterimage_quad};
use glam::{Mat4, Vec3, Vec4};

/// Retail stage width in pixels - the frame the projected corners live in.
pub const STAGE_W: f32 = 320.0;
/// Retail stage height in pixels.
pub const STAGE_H: f32 = 240.0;

/// Billboard half-height handed to the projector, matching
/// [`crate::afterimage::PROJECTION_HALF_SIZE`].
pub const HALF_HEIGHT: f32 = 256.0;

/// Everything one frame's streak needs, lifted out of the engine world.
///
/// Hosts build this from `World::casting.move_fx_streak()` (the launch point and the
/// half-width) plus `World::casting.move_fx_trail_texpage()` (the trail id).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct StreakSource {
    /// `ctx[+0x1144]` - the world-space launch position the streak centres
    /// on, before the [`SCREEN_Y_OFFSET`] push.
    pub launch: [f32; 3],
    /// `ctx[+0x6C6] - 0x200` - the billboard half-width in world units.
    pub half_width: f32,
    /// The trail texture id - the low byte of the GP0 CLUT word
    /// `0x7700 + id` the move-power record's `+0x0B` field selects.
    pub trail_id: u8,
}

impl StreakSource {
    /// Build from the engine's context block and the active move's trail
    /// texpage word (`0x7700 + id`, as `World::casting.move_fx_trail_texpage`
    /// reports it). Returns `None` when the block is not armed - i.e. no
    /// terminator has staged a launch point this action.
    pub fn from_block(
        launch: Option<(i32, i32, i32)>,
        half_width: i16,
        trail_texpage: Option<u16>,
    ) -> Option<Self> {
        let (x, y, z) = launch?;
        Some(Self {
            launch: [x as f32, y as f32, z as f32],
            half_width: f32::from(half_width),
            // The CLUT base is `0x7700`; the id is what
            // `build_afterimage_quad` adds back. A missing texpage means the
            // move staged no 3D scene, so the trail falls back to column 0.
            trail_id: trail_texpage.map(|w| (w & 0xFF) as u8).unwrap_or(0),
        })
    }
}

/// Project the four streak-quad corners into the 320x240 stage under an
/// arbitrary MVP, camera-facing, in the retail vertex order
/// (`TL, TR, BL, BR` - the order `FUN_801E1AB0` wires straight into the
/// `POLY_FT4`'s `xy0..xy3` slots).
///
/// `centre` is the world point **before** the retail `+0x120` Y push; this
/// function applies it, exactly as
/// [`crate::afterimage::project_streak_corners`] does for the GTE path.
///
/// Returns `None` when the centre is at or behind the near plane (clip
/// `w <= 0`) - retail smears such a quad across the screen, which is a PSX
/// artifact worth not reproducing in a pass that draws over a clean scene.
pub fn project_streak_corners_mvp(
    mvp: &Mat4,
    centre: [f32; 3],
    half_w: f32,
    half_h: f32,
) -> Option<[(i16, i16); 4]> {
    project_corners_mvp(mvp, centre, half_w, half_h, f32::from(SCREEN_Y_OFFSET))
}

/// The ribbon caller's projection (`FUN_801E1D98` via `0x801E0CD4`): the
/// same camera-facing fan at the **constant** half sizes
/// ([`crate::afterimage::RIBBON_PROJECTION_HALF_WIDTH`] /
/// [`crate::afterimage::RIBBON_PROJECTION_HALF_HEIGHT`]) and **no** `+0x120`
/// Y push - the ribbon anchors on the launch point itself.
pub fn project_ribbon_corners_mvp(mvp: &Mat4, centre: [f32; 3]) -> Option<[(i16, i16); 4]> {
    project_corners_mvp(
        mvp,
        centre,
        f32::from(crate::afterimage::RIBBON_PROJECTION_HALF_WIDTH),
        f32::from(crate::afterimage::RIBBON_PROJECTION_HALF_HEIGHT),
        0.0,
    )
}

/// The battle camera's view units per world unit
/// (`battle_cam_script::battle_view_depth`'s `4 * p`).
const VIEW_UNITS_PER_WORLD: f32 = 4.0;

fn project_corners_mvp(
    mvp: &Mat4,
    centre: [f32; 3],
    half_w: f32,
    half_h: f32,
    y_push: f32,
) -> Option<[(i16, i16); 4]> {
    let p = Vec3::new(centre[0], centre[1] + y_push, centre[2]);
    let clip = *mvp * Vec4::new(p.x, p.y, p.z, 1.0);
    if clip.w <= 1e-4 {
        return None;
    }
    let ndc_x = clip.x / clip.w;
    let ndc_y = clip.y / clip.w;

    // Screen-space gradient of the projection at `p`. For
    // `x_ndc = (r0 . p + t0) / (rw . p + tw)`, `d x_ndc / d p` is
    // `(r0 - x_ndc * rw) / w`; its magnitude is the NDC displacement a unit
    // world offset produces along the screen-X axis. That is precisely the
    // "camera-facing half-extent" the GTE gets for free by fanning the
    // corners out in view space before the divide.
    let m = mvp.to_cols_array_2d();
    let row = |r: usize| Vec3::new(m[0][r], m[1][r], m[2][r]);
    let (r0, r1, rw) = (row(0), row(1), row(3));
    let gx = (r0 - ndc_x * rw) / clip.w;
    let gy = (r1 - ndc_y * rw) / clip.w;

    let cx = (ndc_x * 0.5 + 0.5) * STAGE_W;
    let cy = (0.5 - ndc_y * 0.5) * STAGE_H;
    // The half sizes are view units (`FUN_800195A8` fans the corners out after
    // `FUN_8003D344`), and the battle camera's view is `R * 4 * p + tr`, four
    // view units a world unit.
    let hw_px = gx.length() * half_w.abs() / VIEW_UNITS_PER_WORLD * 0.5 * STAGE_W;
    let hh_px = gy.length() * half_h.abs() / VIEW_UNITS_PER_WORLD * 0.5 * STAGE_H;

    let clamp = |v: f32| v.clamp(-4096.0, 4096.0) as i16;
    let (l, r) = (clamp(cx - hw_px), clamp(cx + hw_px));
    let (t, b) = (clamp(cy - hh_px), clamp(cy + hh_px));
    Some([(l, t), (r, t), (l, b), (r, b)])
}

/// A tiny deterministic uniform source for the packet jitter.
///
/// Retail draws from the BIOS `rand()` LCG (`FUN_80056798`), whose stream is
/// shared with the rest of the frame and is not reproducible outside a
/// capture. The pass seeds a private generator per frame instead, so the
/// shimmer is stable for a given frame number and the pass stays a pure
/// function of world state + frame - which is what the determinism replay
/// harness needs.
fn frame_rng(seed: u32) -> impl FnMut() -> u32 {
    // BIOS `rand()` returns 0..0x7FFF; the ported jitter only consumes low
    // bits and small moduli, so any uniform source of that width works.
    let mut s = seed.wrapping_mul(0x9E37_79B9).wrapping_add(0x1234_5678) | 1;
    move || {
        s ^= s << 13;
        s ^= s >> 17;
        s ^= s << 5;
        s >> 17
    }
}

/// Emit this frame's streak quads.
///
/// Empty when the source does not project (behind the camera) - the same
/// "nothing to link" outcome retail reaches when its projector returns a
/// degenerate quad.
pub fn streak_quads(src: &StreakSource, mvp: &Mat4, frame: u32) -> Vec<AfterimageQuad> {
    let Some(corners) = project_streak_corners_mvp(mvp, src.launch, src.half_width, HALF_HEIGHT)
    else {
        return Vec::new();
    };
    vec![build_afterimage_quad(
        corners,
        src.trail_id,
        frame_rng(frame),
    )]
}

/// Overlay OT bucket the move-FX streak links at when drawn through the
/// screen-prim pass (nearer than the weapon trail's
/// `crate::battle_trail::WEAPON_TRAIL_OT`; retail links each packet at the
/// projected billboard's own scene-depth bucket, which PSX mode's
/// depth-tested packets carry - `move_fx_streak_prims` - and a clean frame
/// does not).
pub const MOVE_FX_STREAK_OT: u32 = 0x18;

/// The single-quad afterimage draws while the streak counter `ctx[+0x6C6]`
/// is at least this (`slti 0x281` at `0x801E0C8C`) - party actors only.
pub const AFTERIMAGE_COUNTER_MIN: u16 = 0x281;
/// The chained ribbon takes over once the counter falls below this
/// (`slti 0x201` at `0x801E0CBC`); a monster actor draws the ribbon at any
/// counter (the `0x801E0C7C` branch).
pub const RIBBON_COUNTER_MAX: u16 = 0x201;

/// Emit this frame's streak per the retail emitter schedule - the decoded
/// move-FX draw dispatcher (`FUN_801E09F8` phase 1, `0x801E0C64..0x801E0CE8`):
///
/// * a **party** acting actor draws the single-billboard afterimage while
///   `counter >= 0x281` (its half-width is `counter - 0x200`, shrinking 4
///   per frame), nothing through `0x280..0x201`, and the chained ribbon
///   once `counter < 0x201`;
/// * a **monster** acting actor draws the ribbon at every counter value.
///
/// The ribbon is `FUN_801E1D98` ported as
/// [`crate::afterimage::build_streak_ribbon`], projected at its constant
/// half sizes with no Y push.
pub fn streak_quads_scheduled(
    src: &StreakSource,
    mvp: &Mat4,
    frame: u32,
    counter: u16,
    party: bool,
) -> Vec<AfterimageQuad> {
    if party && counter >= AFTERIMAGE_COUNTER_MIN {
        return streak_quads(src, mvp, frame);
    }
    if party && counter >= RIBBON_COUNTER_MAX {
        // The retail dead band between the two emitters: nothing draws.
        return Vec::new();
    }
    let Some(corners) = project_ribbon_corners_mvp(mvp, src.launch) else {
        return Vec::new();
    };
    crate::afterimage::build_streak_ribbon(corners, src.trail_id, frame_rng(frame))
}

/// Emit the **clip-tag** streak ribbon - the second retail caller of
/// `FUN_801E1D98`, outside the move-FX dispatcher.
///
/// `FUN_8004CE2C` pass 2's Gala tag-`0x67` arm (`0x8004D1E8..0x8004D248`)
/// calls the ribbon directly on every frame the committed clip's cursor sits
/// in `0xB0..=0xF0`, with `$a0` = the **target's seat vector** (actor
/// `+0x3C`) instead of the launch point `ctx[+0x1144]`, and `$a1 = 0xC`
/// instead of the move-power record's trail byte. The ribbon body is the same
/// routine, so the projection ([`project_ribbon_corners_mvp`] - constant half
/// sizes, no Y push) and the packet chain
/// ([`crate::afterimage::build_streak_ribbon`]) are the move-FX ribbon's.
///
/// `seat` is in the same world frame the host's `mvp` expects (the page
/// scales it by its placement factor inside the MVP, as it does the
/// move-FX launch point). Engine source:
/// `legaia_engine_battle_loop::battle_state::BattleState::clip_ribbon`.
pub fn clip_ribbon_quads(
    seat: [f32; 3],
    trail_id: u8,
    mvp: &Mat4,
    frame: u32,
) -> Vec<AfterimageQuad> {
    let Some(corners) = project_ribbon_corners_mvp(mvp, seat) else {
        return Vec::new();
    };
    crate::afterimage::build_streak_ribbon(corners, trail_id, frame_rng(frame))
}

/// The streak ribbon as a module arm's call draws it: `point` the stack trio
/// the arm hands `FUN_801E1D98` (retail battle space, Y down), projected
/// through the matrix the battle frame holds
/// ([`crate::gte::FieldGteView::from_battle_pose`]) by the billboard routine
/// itself ([`crate::afterimage::project_ribbon_corners`], `FUN_800195A8`), on
/// the game's own `rand()` words.
///
/// `seed` is the world stream's state as the call starts (`0x80009010`), and
/// the second value is the state its draws leave. Retail's routine draws
/// inside the caller's tick (`jal 0x80056798` at `0x801E1E94..0x801E2054` for
/// the bottom segment, `0x801E2134..0x801E2218` a chained one). A ribbon the
/// top-edge test suppresses (`0x801E1E5C`) draws nothing and leaves the
/// stream where it stood: with `H = 256` and a half-width of `0x100` that is
/// every anchor nearer than `0x7E0` view units, one behind the eye included,
/// whose saturated divide spreads the corners furthest.
///
/// The tick that makes the call steps the stream through this and keeps the
/// seed; the draw replays the same words from it.
// REF: FUN_801E1D98
pub fn ribbon_quads_seeded(
    view: &crate::gte::FieldGteView,
    point: [i16; 3],
    trail_id: u8,
    seed: u32,
) -> (Vec<AfterimageQuad>, u32) {
    use legaia_engine_system::rand::{bios_rand_shape, world_lcg_step};
    let corners = crate::afterimage::project_ribbon_corners(
        &view.rot,
        crate::gte::GteVec3::new(view.tr[0], view.tr[1], view.tr[2]),
        (point[0], point[1], point[2]),
        i32::from(view.h),
        view.ofx,
        view.ofy,
        0,
    );
    let mut state = seed;
    let quads = crate::afterimage::build_streak_ribbon(corners.xy, trail_id, || {
        state = world_lcg_step(state);
        bios_rand_shape(state)
    });
    (quads, state)
}

/// What one pass of the move-FX streak emitter calls
/// ([`streak_pass_schedule`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StreakPassEmit {
    /// The single afterimage `FUN_801E1AB0`, once.
    Afterimage,
    /// Nothing: a party actor's counter in `0x201..=0x280`.
    Nothing,
    /// The chained ribbon `FUN_801E1D98`, this many times on one anchor.
    Ribbons(u8),
}

/// Which emitter one pass of the move-FX streak loop calls
/// (`FUN_801E09F8`, `0x801E0C64..0x801E0CE8`): the loop of four reads the
/// counter `ctx[+0x6C6]` as a signed halfword (`lh`). A party acting actor
/// (`ctx[+0x13] < 3`, `0x801E0C78`) calls the afterimage once while the
/// counter is above `0x280` and leaves the loop (`li s3,0x4` in the call's
/// delay slot), calls nothing through `0x201..=0x280`, and calls the ribbon
/// on every iteration at or below `0x200`; a monster actor calls the ribbon
/// on every iteration whatever the counter.
///
/// PORT: FUN_801E09F8 (`0x801E0C64..0x801E0CE8`, the streak loop's emitter choice)
pub fn streak_pass_schedule(counter: u16, party: bool) -> StreakPassEmit {
    let signed = counter as i16;
    if party && signed >= AFTERIMAGE_COUNTER_MIN as i16 {
        StreakPassEmit::Afterimage
    } else if party && signed >= RIBBON_COUNTER_MAX as i16 {
        StreakPassEmit::Nothing
    } else {
        StreakPassEmit::Ribbons(4)
    }
}

/// One pass of the move-FX streak emitter as retail's phase driver runs it
/// (`FUN_801E09F8`, `0x801E0C64..0x801E0CE8`), dealt on the game's stream:
/// a loop of four, which for a **party** acting actor (`ctx[+0x13] < 3`)
/// calls the single afterimage `FUN_801E1AB0` once while `counter >= 0x281`
/// and leaves the loop (`li s3,0x4` in the call's delay slot), draws
/// nothing through `0x280..0x201`, and below `0x201` calls the chained
/// ribbon `FUN_801E1D98` on **every** iteration; a monster acting actor
/// calls the ribbon on every iteration whatever the counter. So the ribbon
/// arm is four ribbons a pass on one anchor, each on its own words.
///
/// `counter` is `ctx[+0x6C6]` after the pass's walk (the loop reads it
/// fresh); `point` is `ctx[+0x1144]`, retail battle space. The afterimage
/// projects through the view with its `+0x120` push and the counter's
/// half-width; the ribbon is [`ribbon_quads_seeded`]. Returns the packets
/// and the stream state the draws leave.
// REF: FUN_801E09F8
pub fn streak_pass_dealt(
    view: &crate::gte::FieldGteView,
    point: [i16; 3],
    counter: u16,
    party: bool,
    trail_id: u8,
    seed: u32,
) -> (Vec<AfterimageQuad>, u32) {
    use legaia_engine_system::rand::{bios_rand_shape, world_lcg_step};
    let signed = counter as i16;
    let mut state = seed;
    let mut out = Vec::new();
    let emit = streak_pass_schedule(counter, party);
    if emit == StreakPassEmit::Afterimage {
        let corners = crate::afterimage::project_streak_corners(
            &view.rot,
            crate::gte::GteVec3::new(view.tr[0], view.tr[1], view.tr[2]),
            (point[0], point[1], point[2]),
            crate::afterimage::streak_half_width(signed),
            i32::from(view.h),
            view.ofx,
            view.ofy,
            0,
        );
        out.push(build_afterimage_quad(corners.xy, trail_id, || {
            state = world_lcg_step(state);
            bios_rand_shape(state)
        }));
        return (out, state);
    }
    let StreakPassEmit::Ribbons(n) = emit else {
        return (out, state);
    };
    for _ in 0..n {
        let (quads, next) = ribbon_quads_seeded(view, point, trail_id, state);
        out.extend(quads);
        state = next;
    }
    (out, state)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn clip_ribbon_projects_at_the_seat_with_the_ribbon_law() {
        let m = cam();
        let q = clip_ribbon_quads([0.0, 0.0, 0.0], 0xC, &m, 3);
        // Same corners, same packets as the move-FX ribbon at that point.
        let corners = project_ribbon_corners_mvp(&m, [0.0, 0.0, 0.0]).unwrap();
        let direct = crate::afterimage::build_streak_ribbon(corners, 0xC, frame_rng(3));
        assert_eq!(q, direct);
        // Behind the camera: nothing.
        assert!(clip_ribbon_quads([0.0, 0.0, 5000.0], 0xC, &m, 3).is_empty());
    }

    /// A plain perspective * look-at facing -Z from `+z`, the shape the
    /// battle camera has.
    fn cam() -> Mat4 {
        glam::camera::rh::proj::directx::perspective(1.0, 4.0 / 3.0, 1.0, 10_000.0)
            * glam::camera::rh::view::look_at_mat4(
                Vec3::new(0.0, 0.0, 1000.0),
                Vec3::ZERO,
                Vec3::new(0.0, 1.0, 0.0),
            )
    }

    #[test]
    fn source_needs_an_armed_block() {
        assert!(StreakSource::from_block(None, 0x100, Some(0x7703)).is_none());
        let s = StreakSource::from_block(Some((1, 2, 3)), 0x100, Some(0x7703)).unwrap();
        assert_eq!(s.launch, [1.0, 2.0, 3.0]);
        assert_eq!(s.half_width, 256.0);
        // The trail id is the CLUT word's low byte - the same id
        // `build_afterimage_quad` adds back onto `CLUT_BASE`.
        assert_eq!(s.trail_id, 3);
        // No staged scene: column 0.
        let bare = StreakSource::from_block(Some((0, 0, 0)), 0x100, None).unwrap();
        assert_eq!(bare.trail_id, 0);
    }

    #[test]
    fn corners_are_in_the_retail_tl_tr_bl_br_order() {
        let c =
            project_streak_corners_mvp(&cam(), [0.0, -f32::from(SCREEN_Y_OFFSET), 0.0], 64.0, 64.0)
                .expect("in front of the camera");
        // TL / TR share a Y, BL / BR share a Y, TL / BL share an X.
        assert_eq!(c[0].1, c[1].1);
        assert_eq!(c[2].1, c[3].1);
        assert_eq!(c[0].0, c[2].0);
        assert_eq!(c[1].0, c[3].0);
        // Top above bottom, left of right (stage Y grows downward).
        assert!(c[0].1 < c[2].1);
        assert!(c[0].0 < c[1].0);
    }

    #[test]
    fn the_y_push_displaces_the_quad_along_screen_y_only() {
        // Retail adds 0x120 to the centre's world Y before projecting
        // (`0x801E1AF8`). The direction on screen is the camera's business -
        // this fixture's look-at is Y-up while the engine's battle frame is
        // retail's Y-down - so what is asserted is that the push lands, that
        // it is purely vertical, and that it is worth the whole `0x120`.
        let m = cam();
        let pushed = project_streak_corners_mvp(&m, [0.0, 0.0, 0.0], 32.0, 32.0).unwrap();
        let unpushed =
            project_streak_corners_mvp(&m, [0.0, -f32::from(SCREEN_Y_OFFSET), 0.0], 32.0, 32.0)
                .unwrap();
        assert_ne!(pushed, unpushed, "the +0x120 push did nothing");
        for (p, u) in pushed.iter().zip(unpushed.iter()) {
            assert_eq!(p.0, u.0, "the push moved the quad sideways");
        }
        let dy = (pushed[0].1 - unpushed[0].1).abs();
        assert!(dy > 40, "push displaced only {dy} px");
    }

    #[test]
    fn half_width_scales_the_quad_and_a_negative_word_still_draws() {
        let m = cam();
        let narrow = project_streak_corners_mvp(&m, [0.0, 0.0, 0.0], 32.0, 64.0).unwrap();
        let wide = project_streak_corners_mvp(&m, [0.0, 0.0, 0.0], 256.0, 64.0).unwrap();
        assert!(wide[1].0 - wide[0].0 > narrow[1].0 - narrow[0].0);
        // `ctx[+0x6C6] - 0x200` is a signed subtract, so a small counter
        // yields a negative half-width; the quad keeps its extent.
        let neg = project_streak_corners_mvp(&m, [0.0, 0.0, 0.0], -256.0, 64.0).unwrap();
        assert_eq!(neg, wide);
    }

    #[test]
    fn a_centre_behind_the_camera_emits_nothing() {
        let m = cam();
        // The camera sits at z = +1000 looking toward -Z; put the point well
        // behind it.
        assert!(project_streak_corners_mvp(&m, [0.0, 0.0, 5000.0], 64.0, 64.0).is_none());
        let src = StreakSource {
            launch: [0.0, 0.0, 5000.0],
            half_width: 64.0,
            trail_id: 0,
        };
        assert!(streak_quads(&src, &m, 0).is_empty());
    }

    #[test]
    fn the_pass_emits_one_retail_packet_per_frame() {
        let src = StreakSource {
            launch: [0.0, -f32::from(SCREEN_Y_OFFSET), 0.0],
            half_width: 128.0,
            trail_id: 0x0B,
        };
        let q = streak_quads(&src, &cam(), 7);
        assert_eq!(q.len(), 1);
        // The packet fields are the ported retail ones, unchanged.
        assert_eq!(q[0].clut, crate::afterimage::CLUT_BASE + 0x0B);
        assert_eq!(q[0].tpage, crate::afterimage::TEXPAGE);
        assert_eq!(q[0].color, crate::afterimage::MODULATION_COLOR);
        assert!(q[0].semi_transparent);
        // The brightness band picks one of the four 0x20-wide sub-columns.
        let band = q[0].uv[2].0;
        assert!(
            matches!(band, 0x00 | 0x20 | 0x40 | 0x60),
            "band {band:#04x}"
        );
        assert_eq!(q[0].uv[0].0, band | 0x1f);
    }

    #[test]
    fn the_shimmer_is_deterministic_per_frame_and_moves_between_frames() {
        let src = StreakSource {
            launch: [0.0, -f32::from(SCREEN_Y_OFFSET), 0.0],
            half_width: 128.0,
            trail_id: 0,
        };
        let m = cam();
        assert_eq!(streak_quads(&src, &m, 42), streak_quads(&src, &m, 42));
        // Over a short run the jitter has to actually vary, or the "streak"
        // is a static quad.
        let frames: Vec<_> = (0..16).map(|f| streak_quads(&src, &m, f)).collect();
        assert!(frames.windows(2).any(|w| w[0] != w[1]));
    }
    /// The module-arm ribbon draws on the stream it is handed: an anchor far
    /// enough to pass the top-edge test takes seven words for its bottom
    /// segment and four a chained one, and one inside the suppression range
    /// (or behind the eye) leaves the stream where it stood.
    /// `FUN_801E09F8`'s emitter loop: a party afterimage once, nothing in
    /// the dead band, and four ribbons a pass on one anchor otherwise, each
    /// on the words the one before it left.
    #[test]
    fn the_streak_pass_deals_one_afterimage_or_four_ribbons() {
        use legaia_engine_camera::projection::BattleCamPose;
        use legaia_engine_system::rand::world_lcg_step;
        let view = crate::gte::FieldGteView::from_battle_pose(&BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, 0.0, 8000.0],
            focus: [0.0, 0.0, 0.0],
            roll: 0.0,
        });
        let seed = 0x0BAD_F00D;
        let (one, state) = streak_pass_dealt(&view, [0, 0, 0], 0x300, true, 4, seed);
        assert_eq!(one.len(), 1, "the afterimage leaves the loop");
        let mut walked = seed;
        for _ in 0..9 {
            walked = world_lcg_step(walked);
        }
        assert_eq!(state, walked, "nine draws");
        let (none, state) = streak_pass_dealt(&view, [0, 0, 0], 0x240, true, 4, seed);
        assert!(none.is_empty());
        assert_eq!(state, seed, "the dead band draws nothing");
        for party in [true, false] {
            let counter = if party { 0x180 } else { 0x300 };
            let (four, state) = streak_pass_dealt(&view, [0, 0, 0], counter, party, 4, seed);
            let mut want = Vec::new();
            let mut s = seed;
            for _ in 0..4 {
                let (q, next) = ribbon_quads_seeded(&view, [0, 0, 0], 4, s);
                assert!(!q.is_empty());
                want.extend(q);
                s = next;
            }
            assert_eq!((four, state), (want, s), "party {party}");
        }
    }

    #[test]
    fn a_seeded_ribbon_steps_the_stream_only_when_it_draws() {
        use legaia_engine_camera::projection::BattleCamPose;
        use legaia_engine_system::rand::world_lcg_step;
        let pose = BattleCamPose {
            pitch: 0.0,
            yaw: 0.0,
            tr: [0.0, 0.0, 8000.0],
            focus: [0.0, 0.0, 0.0],
            roll: 0.0,
        };
        let view = crate::gte::FieldGteView::from_battle_pose(&pose);
        let seed = 0x1234_5678;
        let (quads, state) = ribbon_quads_seeded(&view, [0, 0, 0], 0xC, seed);
        assert!(!quads.is_empty());
        let mut walked = seed;
        for _ in 0..7 + 4 * (quads.len() - 1) {
            walked = world_lcg_step(walked);
        }
        assert_eq!(state, walked);
        // The same call replays the same quads.
        assert_eq!(ribbon_quads_seeded(&view, [0, 0, 0], 0xC, seed).0, quads);

        let near = BattleCamPose {
            tr: [0.0, 0.0, 1000.0],
            ..pose
        };
        let view = crate::gte::FieldGteView::from_battle_pose(&near);
        let (quads, state) = ribbon_quads_seeded(&view, [0, 0, 0], 0xC, seed);
        assert!(quads.is_empty());
        assert_eq!(state, seed);
        let behind = BattleCamPose {
            tr: [0.0, 0.0, -4000.0],
            ..pose
        };
        let view = crate::gte::FieldGteView::from_battle_pose(&behind);
        assert_eq!(ribbon_quads_seeded(&view, [0, 0, 0], 0xC, seed).1, seed);
    }
}
