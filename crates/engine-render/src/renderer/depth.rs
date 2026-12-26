//! The renderer's depth conventions: the depth target format + view, the
//! reversed-Z projection fold and clear value, and the shadow-map
//! resolution and compare bias.

pub(super) const DEPTH_FORMAT: wgpu::TextureFormat = wgpu::TextureFormat::Depth32Float;

/// Shadow-map resolution per light (square). One layer of the depth array
/// per possible scene light.
pub(crate) const SHADOW_MAP_DIM: u32 = 512;

/// Shader-side depth-compare bias for the shadow test (on top of the
/// pipeline's rasterizer depth bias); staged into `SceneLightsU.params.z`.
pub(crate) const SHADOW_COMPARE_BIAS: f32 = 0.0015;

/// The reversed-Z clear value: depth 0.0 is the far plane under the
/// `Greater` / `GreaterEqual` compares every 3D pipeline uses.
pub(super) const DEPTH_CLEAR: f32 = 0.0;

/// Post-multiply a projection (or full MVP) into the **reversed-Z**
/// convention: clip `z' = w - z`, so NDC depth runs 1.0 (near) -> 0.0 (far).
///
/// With a float depth buffer this spends the format's exponent range across
/// the whole view volume - resolution stays proportional to view depth
/// (`~z * 2^-23`) instead of collapsing quadratically toward the far plane,
/// which is what lets the sub-unit coplanar-separation nudges
/// (`legaia_tmd::mesh::coplanar`, `legaia_engine_scene::coplanar_draws`)
/// resolve at every camera distance up to the engine-wide `SCENE_FAR`.
/// Callers never build reversed projections themselves - the renderer's two
/// MVP upload sites apply this centrally, so every camera (orbit, field
/// follow, world map, cutscene, VR fork) inherits it. The clip `w` row is
/// untouched, so CPU-side view-depth keys (`psx_blend::prim_depth_key`) and
/// the shaders' `clip_pos.w` reads are unaffected.
pub(super) fn reverse_z(mvp: glam::Mat4) -> glam::Mat4 {
    if let Some(depth) = far_bucket_layer_depth(&mvp) {
        let mut m = mvp;
        for c in 0..4 {
            let col = m.col_mut(c);
            col.z = depth * col.w;
        }
        m.w_axis.z += FAR_BUCKET_LAYER_NEAR;
        return m;
    }
    // Rows: x, y unchanged; z' = -z + w; w' = w.  (glam is column-major.)
    glam::Mat4::from_cols(
        glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, -1.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0, 1.0),
    ) * mvp
}

/// [`reverse_z`] with the depth row written from the projection itself.
///
/// A frame drawn by ordering-table entry keys its primitives on depths a
/// fraction of an entry apart, whatever draw they belong to, and the shader
/// reads the projection's `z = a * w + b` back out of each draw's own matrix.
/// Folded through a camera and a model in `f32`, the forward row stands within
/// rounding of the `w` row (`a = 1 + 4e-6`), so `w - z` keeps hardly a digit of
/// `a` and two draws under one camera read it apart by several units of view
/// depth: the horizon mist of `kor_shade_strike` and the wall behind it, two
/// matrices over one entry, sorted by that noise. `a` and `b` are the scene
/// projection's constants (near [`PSX_NEAR`], far
/// [`SCENE_FAR`]), so every draw that carries them
/// takes them exactly; a matrix whose row is another's (a pinned bucket, an
/// orthographic view) keeps the plain fold.
///
/// [`PSX_NEAR`]: legaia_engine_camera::projection::PSX_NEAR
/// [`SCENE_FAR`]: legaia_engine_camera::projection::SCENE_FAR
pub(super) fn reverse_z_exact(mvp: glam::Mat4) -> glam::Mat4 {
    use legaia_engine_camera::projection::{PSX_NEAR, SCENE_FAR};
    let mut out = reverse_z(mvp);
    let slope = -PSX_NEAR / (SCENE_FAR - PSX_NEAR);
    let offset = PSX_NEAR * (1.0 - slope);
    let reach = mvp.w_axis.w.abs().max(1.0);
    let carries = (0..3).all(|c| {
        let col = out.col(c);
        (col.z - slope * col.w).abs() <= 1.0e-5 * mvp.col(c).w.abs().max(1.0)
    }) && (out.w_axis.z - slope * out.w_axis.w - offset).abs()
        <= 1.0e-5 * reach + 1.0e-2;
    if carries {
        for c in 0..4 {
            let col = out.col_mut(c);
            col.z = slope * col.w + if c == 3 { offset } else { 0.0 };
        }
    }
    out
}

/// [`reverse_z`] with the depth row rebuilt as a multiple of the `w` row, for
/// draws that share a plane.
///
/// Forward clip `z` is `a * w + b`, so a perspective matrix's depth row is `a`
/// times its `w` row whatever the model under it, and the reversed row is
/// `1 - a` (four millionths, at the battle's near plane) times it. [`reverse_z`]
/// takes that as the difference of two rows that agree to six digits, and what
/// the rounding leaves is another direction: over a billboard `20000` units
/// wide it turns a plane facing the eye by a thousandth of its depth. Iota's
/// burst stacks rays and discs that size on one plane, each turned its own way,
/// and its rays were lost behind a disc across half the frame. One factor for
/// the row gives a vertex the depth of its own `w`, so one plane is one depth.
/// A matrix with no perspective keeps the plain fold.
pub(super) fn reverse_z_by_w(mvp: glam::Mat4) -> glam::Mat4 {
    let plain = reverse_z(mvp);
    let (z, w) = (mvp.row(2).as_dvec4(), mvp.row(3).as_dvec4());
    let along = w.truncate();
    let len2 = along.length_squared();
    if len2 <= 1.0e-12 {
        return plain;
    }
    let a = z.truncate().dot(along) / len2;
    let row = (w.truncate() * (1.0 - a)).extend(w.w - z.w).as_vec4();
    let mut m = plain;
    for (c, v) in [row.x, row.y, row.z, row.w].into_iter().enumerate() {
        m.col_mut(c).z = v;
    }
    m
}

/// The depth [`pin_to_far_bucket`] seats a draw on, after the central
/// [`reverse_z`] fold: above the reversed-Z clear `0.0` the `Greater`
/// compares reject, and under the depth `PSX_NEAR / w` of anything the
/// battle projection (`psx_projection`, near `4`) draws nearer than some
/// `4e6` - several times every battle frame's extent.
///
/// One constant rather than the field ground's depth-scaled far bucket
/// (`FIELD_FAR_BUCKET_DEPTH_SCALE` in the mesh shader): reversed-Z depth
/// falls as `near / w`, so a scaled slice deep enough to sit behind a far
/// backdrop wall from the grid's nearest cell is a difference the `f32`
/// fold rounds away, and the grid fails the clear test. The grid is one flat
/// layer, so it has no order of its own to keep.
pub const FAR_BUCKET_DEPTH: f32 = 1.0e-6;

/// Seat a whole draw in the far bucket, the way retail links a primitive
/// into the ordering table's far end: every fragment takes the depth
/// [`FAR_BUCKET_DEPTH`], so the draw still covers the cleared background but
/// anything else drawn on the frame, in either order, lands in front of it.
/// `x`, `y` and `w` - the screen position, the perspective divide and every
/// `clip_pos.w` read - are untouched.
///
/// The battle ground grid is the one user: `FUN_801D02C0` links every one of
/// its quads into the single entry `0x3FEC >> otshift`
/// (`ori t3,zero,0x3fec` / `srav` / `sll` / `add` at `0x801D02D4..0x801D02E0`),
/// so retail paints it first and never lets it hide what stands in front of
/// it or reaches below the floor plane: PROT 0946's Call Wave rays fan out
/// round Zeto over the floor, where a depth-tested grid hid every ray
/// pointing down.
pub fn pin_to_far_bucket(mvp: glam::Mat4) -> glam::Mat4 {
    // Forward clip `z = (1 - d) * w`; `reverse_z`'s `z' = w - z` is then
    // `d * w`, a product of `w` alone, so no cancellation reaches it.
    glam::Mat4::from_cols(
        glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0 - FAR_BUCKET_DEPTH, 1.0),
    ) * mvp
}

/// How many draws may overlap in the far bucket
/// ([`pin_to_far_bucket_layer`]).
pub const FAR_BUCKET_LAYERS: usize = 5;

/// The reversed depth of each layer.
const FAR_BUCKET_LAYER_DEPTHS: [f32; FAR_BUCKET_LAYERS] = [8.0e-5, 6.5e-5, 5.0e-5, 3.5e-5, 2.0e-5];

/// What a layer's depth gains over `w`: a panel is cut where `w` falls to it,
/// and of two panels of one layer the nearer stands in front. At the distance
/// of a sky it is less than the step between layers.
///
/// It is small because a layer may also hold ground the eye all but touches.
/// In one of `town01`'s story shots the lens stands under a unit over a copy of
/// the grass sheet (`legaia_engine_scene::ground_sheet`), so the sheet fills the
/// picture below the horizon at a `w` near `1`, and a gain of a hundredth put
/// it in front of the town.
const FAR_BUCKET_LAYER_NEAR: f32 = 1.0e-4;

/// [`pin_to_far_bucket`] for one of up to [`FAR_BUCKET_LAYERS`] draws that
/// overlap behind the scene (`legaia_render_kernels::sky_fill::sky_backing`):
/// layer `n` stands behind layer `n - 1`.
///
/// The plain bucket will not do for these. Its depth row is a multiple of the
/// `w` row alone, so no near plane cuts a panel that runs past the eye: the
/// panel ends on a corner at `w = 0`, the depth there is `0 / 0`, and which of
/// two such draws wins changes from tile to tile and frame to frame. The
/// layers stand at [`FAR_BUCKET_LAYER_DEPTHS`], behind a surface `50000` units
/// off, and carry [`FAR_BUCKET_LAYER_NEAR`]. A layer is staged as a depth row
/// of `-(n + 1)` times the `w` row, which no camera has, and [`reverse_z`]
/// writes the row it is drawn with.
pub fn pin_to_far_bucket_layer(mvp: glam::Mat4, layer: usize) -> glam::Mat4 {
    let mark = -((layer.min(FAR_BUCKET_LAYERS - 1) + 1) as f32);
    let mut m = mvp;
    for c in 0..4 {
        let col = m.col_mut(c);
        col.z = mark * col.w;
    }
    m
}

/// The reversed depth of a draw [`pin_to_far_bucket_layer`] staged.
fn far_bucket_layer_depth(mvp: &glam::Mat4) -> Option<f32> {
    (1..=FAR_BUCKET_LAYERS)
        .find(|&n| {
            (0..4).all(|c| {
                let col = mvp.col(c);
                (col.z + n as f32 * col.w).abs() <= 1.0e-5 * col.w.abs()
            })
        })
        .map(|n| FAR_BUCKET_LAYER_DEPTHS[n - 1])
}

/// Fold a constant screen-row offset into a clip matrix: `rows` PSX stage
/// rows down the screen (negative is up), `240` rows to the NDC span of `2`.
///
/// It is the overworld curvature table's build offset
/// (`legaia_render_kernels::overworld_curvature::REBUILD_BIAS`): a constant
/// on every table entry, so where the depth-indexed part is evaluated per
/// vertex (`OVERWORLD_CURVE_WGSL`), the offset is exactly `y' = y - rows *
/// (2 / 240) * w` - linear in clip space - and rides the matrix. A flat
/// table (the map display's, curvature scale `0`) still carries it.
pub(super) fn fold_screen_rows(mvp: glam::Mat4, rows: f32) -> glam::Mat4 {
    if rows == 0.0 {
        return mvp;
    }
    let k = -rows * (2.0 / 240.0);
    glam::Mat4::from_cols(
        glam::Vec4::new(1.0, 0.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 1.0, 0.0, 0.0),
        glam::Vec4::new(0.0, 0.0, 1.0, 0.0),
        glam::Vec4::new(0.0, k, 0.0, 1.0),
    ) * mvp
}

pub(super) fn create_depth_view(
    device: &wgpu::Device,
    width: u32,
    height: u32,
) -> wgpu::TextureView {
    let tex = device.create_texture(&wgpu::TextureDescriptor {
        label: Some("depth target"),
        size: wgpu::Extent3d {
            width: width.max(1),
            height: height.max(1),
            depth_or_array_layers: 1,
        },
        mip_level_count: 1,
        sample_count: 1,
        dimension: wgpu::TextureDimension::D2,
        format: DEPTH_FORMAT,
        // Sampled by the volumetric ground-fog pass's soft intersection
        // (`renderer/fog_volume.rs`), which reads the scene's depth in a
        // pass of its own with the attachment held read-only.
        usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::TEXTURE_BINDING,
        view_formats: &[],
    });
    tex.create_view(&wgpu::TextureViewDescriptor::default())
}

#[cfg(test)]
mod reverse_z_tests {
    use super::*;

    #[test]
    fn near_maps_to_one_far_to_zero_and_w_is_preserved() {
        let near = 4.0f32;
        let far = 1_000_000.0f32;
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 1.0, near, far);
        let rz = reverse_z(proj);
        for (z_eye, expect) in [(near, 1.0f32), (far, 0.0f32)] {
            let clip = rz * glam::Vec4::new(0.0, 0.0, -z_eye, 1.0);
            let ndc = clip.z / clip.w;
            assert!(
                (ndc - expect).abs() < 1e-3,
                "z_eye {z_eye}: ndc {ndc} != {expect}"
            );
            // w row untouched: still the view depth.
            assert!((clip.w - z_eye).abs() < 1e-2);
        }
        // Nearer geometry must now test GREATER than farther geometry.
        let near_pt = rz * glam::Vec4::new(0.0, 0.0, -10.0, 1.0);
        let far_pt = rz * glam::Vec4::new(0.0, 0.0, -1000.0, 1.0);
        assert!(near_pt.z / near_pt.w > far_pt.z / far_pt.w);
    }

    /// Two models under one battle camera key one view depth on one value:
    /// the slope and offset the mesh shader reads out of each matrix are the
    /// projection's own. The plain fold reads them apart by more than a link
    /// place. A pinned draw's row is left alone.
    #[test]
    fn the_exact_fold_reads_one_depth_law_out_of_every_model() {
        use legaia_engine_camera::projection::{BattleCamPose, battle_vp};
        let pose = BattleCamPose {
            pitch: 37.0,
            yaw: 2963.0,
            tr: [344.0, 1140.0, 2140.0],
            focus: [-482.0, 0.0, 819.0],
            roll: 0.0,
        };
        let cam = glam::Mat4::from_cols_array(&battle_vp(&pose, 4.0, 4.0 / 3.0));
        // The shader's `clip_depth_affine`, then the depth of a key.
        let key = |m: glam::Mat4, w: f32| {
            let j = (0..3)
                .max_by(|&x, &y| m.col(x).w.abs().total_cmp(&m.col(y).w.abs()))
                .unwrap();
            let a = m.col(j).z / m.col(j).w;
            a + (m.w_axis.z - a * m.w_axis.w) / w
        };
        let models: Vec<glam::Mat4> = (0..32)
            .map(|i| {
                glam::Mat4::from_rotation_y(i as f32 * 0.2)
                    * glam::Mat4::from_scale(glam::Vec3::new(-4.0, 4.0, 4.0))
            })
            .collect();
        let spread = |fold: fn(glam::Mat4) -> glam::Mat4| {
            let d = models.iter().map(|m| key(fold(cam * *m), 13_488.0));
            let (lo, hi) = d.fold((f32::MAX, f32::MIN), |(l, h), v| (l.min(v), h.max(v)));
            hi - lo
        };
        // One place among 4096 links of an entry sixteen units deep.
        let place = 4.0 / 13_488.0 - 4.0 / (13_488.0 + 16.0 / 4096.0 * 8.0);
        assert!(
            spread(reverse_z_exact) < place,
            "{}",
            spread(reverse_z_exact)
        );
        assert!(spread(reverse_z) > place, "{}", spread(reverse_z));
        let pinned = pin_to_far_bucket(cam);
        assert_eq!(reverse_z_exact(pinned), reverse_z(pinned));
    }

    /// Two of Iota's burst's billboards on one plane, under the matrices the
    /// window composes for them (the second turned in the plane, which leaves
    /// rounding in its depth row): one depth across both. The plain fold
    /// spreads them.
    #[test]
    fn a_depth_row_along_w_keeps_one_plane_at_one_depth() {
        let flat = [
            6.4,
            0.0,
            0.0,
            0.0,
            0.0,
            -8.533_334,
            0.0,
            0.0,
            0.0,
            0.2,
            4.000_016,
            4.0,
            0.0,
            1_535.999_1,
            30_716.125,
            30_720.0,
        ];
        let turned = [
            1.843_725_9,
            8.171_569,
            0.0,
            -1.192_092_9e-7,
            6.128_677,
            -2.458_301,
            -2.980_232_2e-8,
            -2.980_232_2e-8,
            0.0,
            0.2,
            4.000_016,
            4.0,
            0.0,
            1_535.999_1,
            30_716.125,
            30_720.0,
        ];
        let spread = |fold: fn(glam::Mat4) -> glam::Mat4| {
            let mut depths = Vec::new();
            for m in [&flat, &turned] {
                let m = fold(glam::Mat4::from_cols_array(m));
                for (x, y) in [(-1.0f32, -1.0f32), (1.0, -1.0), (-1.0, 1.0), (1.0, 1.0)] {
                    let q = m * glam::Vec4::new(20_000.0 * x, 20_000.0 * y, 0.0, 1.0);
                    depths.push(q.z / q.w);
                }
            }
            let hi = depths.iter().copied().fold(f32::MIN, f32::max);
            let lo = depths.iter().copied().fold(f32::MAX, f32::min);
            (hi - lo) / hi
        };
        assert!(spread(reverse_z) > 5.0e-4, "{:e}", spread(reverse_z));
        assert!(
            spread(reverse_z_by_w) < 1.0e-6,
            "{:e}",
            spread(reverse_z_by_w)
        );
        // The same picture: position and `w` stand, the depth moves by rounding.
        let mvp = glam::Mat4::from_cols_array(&turned);
        let p = glam::Vec4::new(900.0, 250.0, -1200.0, 1.0);
        let (a, b) = (reverse_z(mvp) * p, reverse_z_by_w(mvp) * p);
        assert_eq!((a.x, a.y, a.w), (b.x, b.y, b.w));
        assert!((a.z / a.w - b.z / b.w).abs() < 1.0e-6);
        // No perspective: the plain fold.
        let flat = glam::Mat4::from_scale(glam::Vec3::new(0.5, 0.5, 0.01));
        assert_eq!(reverse_z_by_w(flat), reverse_z(flat));
    }

    /// A far-bucket draw sits on [`FAR_BUCKET_DEPTH`] at every view depth -
    /// behind a far backdrop wall, still in front of the clear - with its
    /// screen position and `w` unchanged, under the folded `f32` matrix the
    /// renderer uploads (a turned, translated camera on the battle frame's
    /// `PSX_NEAR = 4` projection, whose depth at a view depth `w` is about
    /// `4 / w`: the pin stands behind everything nearer than some `4e6`).
    #[test]
    fn a_far_bucket_draw_sits_behind_the_scene() {
        let near = 4.0f32;
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 4.0 / 3.0, near, 1_000_000.0);
        let view = glam::camera::rh::view::look_at_mat4(
            glam::Vec3::new(1234.5, 2900.0, -5600.25),
            glam::Vec3::new(37.0, 0.0, 1.0),
            glam::Vec3::Y,
        );
        let plain = reverse_z(proj * view);
        let pinned = reverse_z(pin_to_far_bucket(proj * view));
        let wall = plain * glam::Vec4::new(30_000.0, 4_000.0, 60_000.0, 1.0);
        for p in [
            [0.0f32, 0.0, 0.0],
            [-9000.0, 0.0, 9000.0],
            [3000.0, 0.0, -4000.0],
        ] {
            let p = glam::Vec4::new(p[0], p[1], p[2], 1.0);
            let (a, b) = (plain * p, pinned * p);
            let depth = b.z / b.w;
            assert!(depth > DEPTH_CLEAR, "near {near} {p}");
            assert!(
                (depth - FAR_BUCKET_DEPTH).abs() < 1e-7,
                "near {near} {p}: {depth}"
            );
            assert!(depth < wall.z / wall.w, "near {near} {p}");
            assert_eq!((a.x, a.y, a.w), (b.x, b.y, b.w));
        }
    }

    /// The mesh shader knows the ground grid's draw by its depth row
    /// (`draw_far_pinned`): a small multiple of the `w` row, of its own sign, on
    /// every column; an unpinned camera's runs against it.
    #[test]
    fn a_pinned_matrix_is_told_by_its_depth_row() {
        let told = |m: glam::Mat4| {
            let (z, w) = (m.row(2), m.row(3));
            (0..3).all(|i| z[i] * w[i] >= 0.0 && z[i].abs() <= w[i].abs() * 1.0e-4)
        };
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 4.0 / 3.0, 4.0, 1_000_000.0);
        for k in 0..64 {
            let a = k as f32 * 0.37;
            let view = glam::camera::rh::view::look_at_mat4(
                glam::Vec3::new(5000.0 * a.sin(), 90.0 * k as f32, 5000.0 * a.cos()),
                glam::Vec3::new(37.0, 0.0, 1.0),
                glam::Vec3::Y,
            );
            assert!(told(reverse_z(pin_to_far_bucket(proj * view))), "{k}");
            assert!(!told(reverse_z(proj * view)), "{k}");
            // ...on each layer, and no point of one reaches the next.
            let layers =
                [0, 1, 2, 3, 4].map(|n| reverse_z(pin_to_far_bucket_layer(proj * view, n)));
            assert!(layers.iter().all(|&m| told(m)), "{k}");
            let depths = layers.map(|m| {
                let mut span = (f32::INFINITY, f32::NEG_INFINITY);
                for p in [
                    [0.0, 0.0],
                    [9000.0, 0.0],
                    [-7000.0, 5445.0],
                    [311.0, -846.0],
                ] {
                    let c = m * glam::Vec4::new(p[0], p[1], p[0] * 0.7, 1.0);
                    // Nearer than a sky is seen at, the near plane's share
                    // of the depth is more than a step.
                    if c.w < 1000.0 {
                        continue;
                    }
                    span = (span.0.min(c.z / c.w), span.1.max(c.z / c.w));
                }
                span
            });
            assert!(depths.windows(2).all(|d| d[0].0 > d[1].1), "{k}");
            assert!(depths[4].0 > DEPTH_CLEAR, "{k}");
            // ...and the near plane cuts it before the eye.
            for m in layers {
                // The depth row where the `w` row is zero.
                let col = (0..3)
                    .map(|c| m.col(c))
                    .max_by(|a, b| a.w.abs().total_cmp(&b.w.abs()))
                    .unwrap();
                let at_eye = m.w_axis.z - m.w_axis.w * (col.z / col.w);
                assert!((at_eye / FAR_BUCKET_LAYER_NEAR - 1.0).abs() < 0.01, "{k}");
            }
        }
    }

    /// A copy of the ground just under the lens stays behind the scene: the
    /// layer's depth holds down to a `w` of one unit.
    #[test]
    fn a_layer_the_eye_all_but_touches_stays_behind_the_scene() {
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 16.0 / 9.0, 4.0, 1_000_000.0);
        let (sheet, plain) = (reverse_z(pin_to_far_bucket_layer(proj, 0)), reverse_z(proj));
        let depth = |m: glam::Mat4, w: f32| {
            let c = m * glam::Vec4::new(0.0, -0.3, -w, 1.0);
            c.z / c.w
        };
        for w in [1.0, 3.0, 40.0] {
            assert!(depth(sheet, w) < depth(plain, 20_000.0), "{w}");
        }
    }

    /// The curvature table's build offset moves every vertex the same number
    /// of stage rows at any depth - exactly what adding it to `SY` does - and
    /// leaves `x`, depth and `w` alone. `-6` (the map display's rebuild) is up.
    #[test]
    fn folded_rows_shift_every_depth_alike() {
        let proj = glam::camera::rh::proj::directx::perspective(1.0, 4.0 / 3.0, 4.0, 1_000_000.0);
        let folded = fold_screen_rows(proj, -6.0);
        for z in [10.0f32, 500.0, 40_000.0] {
            let p = glam::Vec4::new(3.0, -2.0, -z, 1.0);
            let (a, b) = (proj * p, folded * p);
            let rows = |c: glam::Vec4| (1.0 - c.y / c.w) * 120.0;
            assert!((rows(b) - rows(a) + 6.0).abs() < 1e-3, "z {z}");
            assert_eq!((a.x, a.z, a.w), (b.x, b.z, b.w));
        }
        assert_eq!(fold_screen_rows(proj, 0.0), proj);
    }
}
