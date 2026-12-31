//! The camera's **visible-tile crop**: which `.MAP` cells retail's field
//! render library draws this frame, given the camera focus, the visible tile
//! window `0x1F8003E8..EB` and the walk-region box `0x1F800384..87`.
//!
//! Retail never draws a field scene's whole map. The slot-B render library
//! (PROT 0900) walks only the cells around the camera, in two passes that share
//! one rectangle:
//!
//! - the **decoration pass** `FUN_801F7088` - the `0x2000`-gated per-cell pack
//!   meshes (the port's terrain [`EnvDraw`](crate::field_env::EnvDraw) list);
//! - the **ground emitters** `FUN_801F6D48` / `FUN_801F69EC` it calls at the
//!   end (one or the other on `_DAT_8007BB4C`, same loop) - the `0x1000`-gated
//!   textured ground quads (the port's walk-ground heightfield).
//!
//! [`view_cells`] is the prologue of `FUN_801F7088` that both passes key on;
//! [`ViewCells::decoration_visible`] and [`ViewCells::ground_visible`] are the
//! two passes' per-cell gates. Everything is read from the disassembly
//! (`overlay_dance_801f7088.txt`, `overlay_dance_801f6d48.txt`,
//! `overlay_dance_801f69ec.txt`; the dance dump is the same 0900 image).
//!
//! ```text
//! // 0x801F722C..0x801F72D8: first cell, focus stored negated
//! col = ceil(-(focus_x - (E8 << 7)) / 128)     // (0x7F - s) >> 7
//! row = ceil(-(focus_z - (E9 << 7)) / 128)
//! // 0x801F7304..0x801F7408: clamp against the region box, written back
//! if col < R0            { E8 += R0 - col; col = R0 }
//! if col - E8 + EA > R2  { EA -= (col - E8 + EA) - R2 }
//! zlo = min(R1 + 2, 0x7E); if row < zlo { E9 += zlo - row; row = zlo }
//! zhi = min(R3 + 1, 0x7E); if row - E9 + EB > zhi { EB -= ... }
//! ```
//!
//! The write-back is **scoped to the pass**: the prologue saves the six
//! scratchpad bytes (`0x384`, `0x385`, `E8..EB`) to `0x801F9064..78`
//! (`0x801F7178..0x801F71A4`) and the epilogue stores them back
//! (`0x801F7A00..0x801F7A5C`) after the ground emitter has run. So the clamped
//! window is what the ground emitter reads, and every reader after the pass -
//! the actor cull, the ambient emitter, the next frame's prologue - sees the
//! window the camera region or op `0x46` wrote. The port keeps that shape by
//! never writing [`ViewCells::window`] back to the camera.
//!
//! Hosts reach this through `legaia_engine_world_views::field_view_window::field_view_cells`, which adds the port's policy:
//! the crop only holds at retail's own framing (see its docs).

use legaia_engine_camera::camera_distance::CameraDistance;
use legaia_engine_field::camera::Camera;
use legaia_engine_field::camera::FieldCullView;

/// The most a ground cell's corners may part in height, in world units, to
/// count as level floor and not a cliff face ([`ViewCells::ground_quad_visible`]).
const LEVEL_CELL: i32 = 32;

/// Whether a ground cell with these corners is level floor ([`LEVEL_CELL`]).
pub fn level_cell(corners: &[[f32; 3]]) -> bool {
    let (lo, hi) = corners.iter().fold((f32::MAX, f32::MIN), |(lo, hi), p| {
        (lo.min(p[1]), hi.max(p[1]))
    });
    hi - lo <= LEVEL_CELL as f32
}

/// The cell rectangle one frame of `FUN_801F7088` walks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct ViewCells {
    /// The clamped first cell `(col, row)` - scratchpad `0x1F8002BC` /
    /// `0x1F8002C0` after the clamp, which the ground emitter takes as its
    /// start column and (minus one) start row.
    pub first: [i32; 2],
    /// The visible tile window as the pass writes it back for its own
    /// duration (`[E8, E9, EA, EB]`, signed), clipped to the region box.
    pub window: [i8; 4],
    /// The focus's sub-tile remainders `& 0x7F` (`0x1F80030C` / `0x1F800310`),
    /// the emit origin's fractional part. Carried for completeness; the
    /// per-cell gates do not read it.
    pub sub: [i32; 2],
    /// The decoration pass's loop extents: the **pre-clamp** `(EA - E8) + 10`
    /// columns and `(EB - E9) + 10` rows (`sp+0x18` / `sp+0x20` + `0x0A`).
    pub span: [i32; 2],
    /// The walk-region box `[x_lo, z_lo, x_hi, z_hi]` the clamp read.
    pub region: [u8; 4],
    /// The window as it stood on entry, before the clamp: the bytes the
    /// actor cull `FUN_801D79E8` tests, which runs outside this pass and so
    /// never sees [`Self::window`]. Retail's stored window at retail
    /// framing; [`widened_window`]'s under a wider distance preset.
    pub window_in: [i8; 4],
    /// Which library's ground emitter walks the rectangle: the field's
    /// (PROT 0900) or the kingdom overworld's (PROT 0901). The two take a
    /// different first row ([`Self::ground_visible`]).
    pub ground: GroundEmitter,
    /// Under a widescreen view, what the window held before the view's
    /// growth and where the camera stands: a cell or actor only the growth
    /// lets in draws only where it stays out of the 4:3 column
    /// ([`WideColumn`]). `None` at every other framing.
    pub column: Option<WideColumn>,
}

/// A world point's eye-space `x` and `z` under one camera pose, as the
/// linear map `R * (p - focus) + tr` of the pose's eye space
/// (`legaia_engine_camera::psx_camera::FieldCameraView::eye_space`), in
/// `1/65536` fixed point so a [`ViewCells`] stays `Eq` and `Hash`; plus the
/// GTE `H` and the focus height the column test samples at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct EyeProjection {
    /// `[x_eye, z_eye]` rows: the coefficients on world `x`, `y`, `z` and
    /// the constant, all `* 65536`.
    rows: [[i64; 4]; 2],
    /// GTE `H`, the projection plane distance in stage pixels.
    h: i64,
    /// The focus's raw (Y-down) height.
    focus_y: i32,
}

impl EyeProjection {
    /// The projection of one camera pose.
    pub fn of_view(view: &legaia_engine_camera::psx_camera::FieldCameraView) -> Self {
        const STEP: f32 = 1024.0;
        let f = view.focus;
        let at = view.eye_space(f);
        let along = |axis: usize| {
            let mut p = f;
            p[axis] += STEP;
            let e = view.eye_space(p);
            [(e[0] - at[0]) / STEP, (e[2] - at[2]) / STEP]
        };
        let (dx, dy, dz) = (along(0), along(1), along(2));
        let q = |v: f32| (f64::from(v) * 65536.0).round() as i64;
        let row = |k: usize, e: f32| {
            let c = [dx[k], dy[k], dz[k]];
            let constant = e - c[0] * f[0] - c[1] * f[1] - c[2] * f[2];
            [q(c[0]), q(c[1]), q(c[2]), q(constant)]
        };
        Self {
            rows: [row(0, at[0]), row(1, at[2])],
            h: view.h.round() as i64,
            focus_y: f[1].round() as i32,
        }
    }

    /// Which side of the 4:3 column world point `(x, y, z)` falls on:
    /// `-1` left of it, `1` right of it, `0` inside it or too near the eye
    /// to tell.
    fn side(&self, x: i32, y: i32, z: i32) -> i64 {
        let p = [i64::from(x), i64::from(y), i64::from(z), 1];
        let [xe, ze] = self
            .rows
            .map(|r| r.iter().zip(p).map(|(c, v)| c * v).sum::<i64>());
        // Eye depth under a sixteenth of a tile: a point beside or behind the
        // lens projects to the side its `x` stands on.
        let near = 8 * 65536;
        let half = 160;
        if ze > near {
            if self.h * xe > half * ze {
                1
            } else if self.h * xe < -half * ze {
                -1
            } else {
                0
            }
        } else {
            xe.signum()
        }
    }

    /// The world cell point `(x, z)` moved sideways across the shot, at its own
    /// height and depth, to the nearer edge of the 4:3 column. `None` for a
    /// point inside the column or too near the eye to tell.
    ///
    /// The point says how far off the 4:3 window reaches where the wide view
    /// carries on: a window grown by whole tiles along the map's axes
    /// ([`wide_window`]) falls short of that under a camera turned off them,
    /// and `bubu1` `P2[2]`'s village had holes in its margins.
    pub fn at_column_edge(&self, x: i32, y: i32, z: i32) -> Option<(i32, i32)> {
        let side = self.side(x, y, z);
        let p = [i64::from(x), i64::from(y), i64::from(z), 1];
        let [xe, ze] = self
            .rows
            .map(|r| r.iter().zip(p).map(|(c, v)| c * v).sum::<i64>() as f64);
        if side == 0 || ze <= 8.0 * 65536.0 || self.h <= 0 {
            return None;
        }
        let back = side as f64 * 160.0 / self.h as f64 * ze - xe;
        // The level step that moves eye `x` by `back` and leaves eye `z`.
        let [a, b] = self.rows.map(|r| [r[0] as f64, r[2] as f64]);
        let det = a[0] * b[1] - a[1] * b[0];
        if det.abs() < 1.0 {
            return None;
        }
        let (dx, dz) = (back * b[1] / det, -back * b[0] / det);
        Some((x + dx.round() as i32, z + dz.round() as i32))
    }

    /// The height the column tests sample about.
    pub fn focus_y(&self) -> i32 {
        self.focus_y
    }

    /// Whether every world point of `points` lies to one side of the 4:3
    /// column, the same side for all: their hull can show only in a widened
    /// view's margin.
    pub fn points_beside_column(&self, points: impl IntoIterator<Item = [i32; 3]>) -> bool {
        let mut seen = 0;
        for [x, y, z] in points {
            let s = self.side(x, y, z);
            if s == 0 || (seen != 0 && s != seen) {
                return false;
            }
            seen = s;
        }
        seen != 0
    }

    /// Whether the world box `[x0, x1] x [z0, z1]`, from two tiles below the
    /// focus's height to six above it, lies wholly to one side of the 4:3
    /// column: what stands there can show only in a widened view's margin.
    pub fn beside_column(&self, x0: i32, z0: i32, x1: i32, z1: i32) -> bool {
        let mut seen = 0;
        for y in [self.focus_y + 256, self.focus_y - 768] {
            for (x, z) in [(x0, z0), (x1, z0), (x0, z1), (x1, z1)] {
                let s = self.side(x, y, z);
                if s == 0 || (seen != 0 && s != seen) {
                    return false;
                }
                seen = s;
            }
        }
        true
    }
}

/// A widescreen view's guard on its grown window: the window the view grew
/// from and the camera it is seen through.
///
/// [`wide_window`] grows a window along the map's axes, and under a camera
/// turned off them that also moves the edge nearest the lens. A tile window
/// a script ended there to keep scenery off the shot (`vozz` `P2[17]`'s
/// ferns before the hatching Ra-Seru, `retona`, `jagaroom`) then let the
/// scenery back into the 4:3 column. A cell or actor only the growth admits
/// draws only where it lies wholly beside the column
/// ([`EyeProjection::beside_column`]), so the wide frame's 4:3 column is the
/// 4:3 frame and the margins still fill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct WideColumn {
    /// The window before the widescreen growth, clamped (`ViewCells::window`).
    pub window: [i8; 4],
    /// That window as it stood before the clamp (`ViewCells::window_in`).
    pub window_in: [i8; 4],
    /// Its clamped first cell (`ViewCells::first`).
    pub first: [i32; 2],
    /// Its decoration loop extents (`ViewCells::span`).
    pub span: [i32; 2],
    /// The camera.
    pub eye: EyeProjection,
}

impl WideColumn {
    /// The guard of the window `inner` cells, seen through `eye`.
    pub fn new(inner: &ViewCells, eye: EyeProjection) -> Self {
        Self {
            window: inner.window,
            window_in: inner.window_in,
            first: inner.first,
            span: inner.span,
            eye,
        }
    }
}

/// The ground emitter a [`ViewCells`] rectangle feeds.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum GroundEmitter {
    /// The field render library's `FUN_801F6D48` / `FUN_801F69EC`
    /// (PROT 0900), handed the clamped first row minus one.
    #[default]
    Field,
    /// The kingdom overworld's `FUN_801F89B8` (PROT 0901), handed the
    /// clamped first cell as it stands.
    Overworld,
}

/// `ceil(-s / 128)` exactly as `0x801F726C..0x801F72D4` computes it:
/// `(0x7F - s) >> 7` on both signs (the overflow fix-up for `-s + 0x7F < 0`
/// only matters at `i32::MIN`).
fn first_cell(s: i32) -> i32 {
    0x7Fi32.wrapping_sub(s) >> 7
}

/// The prologue of `FUN_801F7088`: the first cell, the region clamp and its
/// scoped write-back of the window, and the decoration loop's extents.
///
/// PORT: FUN_801F7088 (prologue `0x801F7088..0x801F74B0`: first cell, window clamp)
pub fn view_cells(view: &FieldCullView) -> ViewCells {
    let [e8, e9, ea, eb] = view.window;
    // 0x801F709C..0x801F70B4 / 0x801F7170: the loop extents come from the
    // bytes as they stand on entry, before the clamp below moves them.
    let span = [
        i32::from(ea) - i32::from(e8) + 10,
        i32::from(eb) - i32::from(e9) + 10,
    ];
    let [r0, r1, r2, r3] = view.attr_box.map(i32::from);
    let s_x = view.focus_stored[0].wrapping_sub(i32::from(e8) << 7);
    let s_z = view.focus_stored[1].wrapping_sub(i32::from(e9) << 7);
    let mut col = first_cell(s_x);
    let mut row = first_cell(s_z);
    let sub = [s_x & 0x7F, s_z & 0x7F];

    let mut w = view.window;
    // 0x801F7304: `lbu E8; addu; sb` - a byte store, re-read with `lb`.
    if col < r0 {
        w[0] = w[0].wrapping_add((r0 - col) as i8);
        col = r0;
    }
    let last = col - i32::from(w[0]) + i32::from(w[2]);
    if last > r2 {
        w[2] = w[2].wrapping_sub((last - r2) as i8);
    }
    let zlo = if r1 + 2 < 0x7F { r1 + 2 } else { 0x7E };
    if row < zlo {
        w[1] = w[1].wrapping_add((zlo - row) as i8);
        row = zlo;
    }
    let zhi = if r3 + 1 < 0x7F { r3 + 1 } else { 0x7E };
    let last = row - i32::from(w[1]) + i32::from(w[3]);
    if last > zhi {
        w[3] = w[3].wrapping_sub((last - zhi) as i8);
    }
    ViewCells {
        first: [col, row],
        window: w,
        sub,
        span,
        region: view.attr_box,
        window_in: view.window,
        ground: GroundEmitter::Field,
        column: None,
    }
}

/// The kingdom overworld's cell rectangle: the prologue of the PROT 0901
/// terrain sweep `FUN_801F69D8`, which computes the first cell and clamps the
/// window against the region box exactly as the field pass does
/// (`0x801F6B8C..0x801F6D6C`, the same `(0x7F - s) >> 7` rounding and the
/// same `R1 + 2` / `R3 + 1` row bounds), and saves the clamped first cell
/// (`0x80208EF8` / `0x80208F00`) to hand the ground emitter `FUN_801F89B8`
/// at `0x801F732C..0x801F733C` with the window it wrote back. Only the
/// ground gate ([`Self::ground_visible`]) reads it differently.
///
/// PORT: FUN_801F69D8 (prologue `0x801F6B8C..0x801F6D90`, emitter call `0x801F730C..0x801F733C`)
pub fn overworld_view_cells(view: &FieldCullView) -> ViewCells {
    ViewCells {
        ground: GroundEmitter::Overworld,
        ..view_cells(view)
    }
}

/// Retail's visible tile window grown for a follow camera pulled back by
/// `scale` (the port's `Far` / `Farther` distance presets, `scale > 1`).
///
/// The window is authored for retail's frustum. A preset moves the eye back
/// along its own sight line and leaves the angles alone, so the ground the
/// frame covers grows about the focus by the same factor; each signed
/// offset is scaled away from the focus, rounded outward, and given one
/// tile of slack for the parts of the pose the preset does not scale (the
/// eye's lateral and vertical offsets). The port's own rule, not a retail
/// routine: it keeps what retail's window is for - scenery behind the lens
/// and other regions' sky shells stay undrawn - under a view retail never
/// frames.
///
/// A near edge at or past the focus tile, or a far edge short of it, holds.
/// Scaled like the others it would slide away from the focus and drop rows
/// retail draws: `town01` `P2[20]`'s `46 24 F6 03 08 0F` (the shot of Mei's
/// house after her father is brought home) starts three rows past the focus,
/// and a widescreen view lost the ground before the door and the two people
/// on it. Grown the other way it would let in what the script shut out: that
/// shot's camera stands in a tree.
pub fn widened_window(window: [i8; 4], scale: f32) -> [i8; 4] {
    if scale.is_nan() || scale <= 1.0 {
        return window;
    }
    let near = |v: i8| match v {
        0.. => v,
        _ => ((f32::from(v) * scale).floor() - 1.0).max(-127.0) as i8,
    };
    let far = |v: i8| match v {
        0.. => ((f32::from(v) * scale).ceil() + 1.0).min(127.0) as i8,
        _ => v,
    };
    let [x0, z0, x1, z1] = window;
    [near(x0), near(z0), far(x1), far(z1)]
}

/// The window in a widescreen view `widen` times wider than the stage, for a
/// camera at `yaw` radians: each edge moved out by what the wider view adds to the
/// sides, along that axis.
///
/// A wider view shows more at the sides and nothing more up or down, so the
/// window need only grow across the line of sight. Grown along it as well
/// ([`widened_window`]), it let in what a script's window shuts out ahead of
/// the camera or before it: `urudre1` `P2[2]`, Vahn alone among the stars,
/// had a piece of the room he left hanging at the top of the frame, `dolk`
/// `P2[9]`'s dark a strip of grass, and `koin1b` `P2[5]`'s table a potted
/// palm across Vahn. Grown across it, the 4:3 column of the wide frame is the
/// 4:3 frame.
///
/// An edge past its focus holds, as under [`widened_window`].
pub fn wide_window(window: [i8; 4], widen: f32, yaw: f32) -> [i8; 4] {
    let [gx, gz] = wide_growth(window, widen, yaw);
    let near = |v: i8, g: f32| match v {
        0.. => v,
        _ => (f32::from(v) - g).max(-127.0) as i8,
    };
    let far = |v: i8, g: f32| match v {
        0.. => (f32::from(v) + g).min(127.0) as i8,
        _ => v,
    };
    let [x0, z0, x1, z1] = window;
    [near(x0, gx), near(z0, gz), far(x1, gx), far(z1, gz)]
}

/// [`wide_window`] for the ground emitter: an edge that window holds moves
/// out here too ([`widened_ground_window`]).
pub fn wide_ground_window(window: [i8; 4], widen: f32, yaw: f32) -> [i8; 4] {
    let [gx, gz] = wide_growth(window, widen, yaw);
    let out = |v: i8, g: f32| (f32::from(v) + g).clamp(-127.0, 127.0) as i8;
    let [x0, z0, x1, z1] = window;
    [out(x0, -gx), out(z0, -gz), out(x1, gx), out(z1, gz)]
}

/// The whole tiles [`wide_window`] moves an X and a Z edge out by: the
/// window's half extent across the line of sight times what the view gains,
/// turned onto the axes, rounded up on the axis nearer the sides alone.
fn wide_growth(window: [i8; 4], widen: f32, yaw: f32) -> [f32; 2] {
    if widen.is_nan() || widen <= 1.0 {
        return [0.0; 2];
    }
    let [x0, z0, x1, z1] = window.map(f32::from);
    let (c, s) = (yaw.cos().abs(), yaw.sin().abs());
    let across = (x1 - x0).max(0.0) / 2.0 * c * c + (z1 - z0).max(0.0) / 2.0 * s * s;
    let side = across * (widen - 1.0);
    [c, s].map(|share| match side * share {
        g if share > 0.7 => g.ceil(),
        g => g.floor(),
    })
}

/// [`widened_window`] for the **ground** emitter: an edge that window holds
/// grows here too, by what a view `scale` times wider adds to each side of
/// the window's own extent. A wider view sees more floor past a held edge
/// (a black corner in `town01` `P2[20]`'s shot at a phone's 2.2:1), and the
/// floor, unlike the scenery standing on it, cannot hide the shot.
pub fn widened_ground_window(window: [i8; 4], scale: f32) -> [i8; 4] {
    let grown = widened_window(window, scale);
    if grown == window {
        return window;
    }
    let margin = |lo: i8, hi: i8| {
        let extent = f32::from(hi) - f32::from(lo);
        (extent * (scale - 1.0) / 2.0).ceil() + 1.0
    };
    let [x0, z0, x1, z1] = window;
    let near = |v: i8, g: i8, m: f32| match v {
        0.. => (f32::from(v) - m).max(-127.0) as i8,
        _ => g,
    };
    let far = |v: i8, g: i8, m: f32| match v {
        0.. => g,
        _ => (f32::from(v) + m).min(127.0) as i8,
    };
    let (mx, mz) = (margin(x0, x1), margin(z0, z1));
    [
        near(x0, grown[0], mx),
        near(z0, grown[1], mz),
        far(x1, grown[2], mx),
        far(z1, grown[3], mz),
    ]
}

/// Whether a camera differs from retail's framing by its distance preset
/// alone, and by how much as the camera stands now
/// (`Camera::blended_distance_scale`): `Some(scale)` under `Far` / `Farther` with the
/// drag / tilt / zoom knobs at identity. Those views keep retail's angles,
/// so the visible-tile crop still applies, widened ([`widened_window`]).
pub fn preset_only_scale(camera: &Camera) -> Option<f32> {
    (camera.distance != CameraDistance::Retail
        && camera.blended_orbit() == 0.0
        && camera.blended_tilt() == 0.0
        && camera.blended_zoom() == 1.0)
        .then(|| camera.blended_distance_scale())
}

impl ViewCells {
    /// The decoration pass's per-cell gate: whether `FUN_801F7088` reaches the
    /// cell `(col, row)` and lets a record with cull radius `radius`
    /// (`record[+0x1E]`) through to its draw.
    ///
    /// The walk starts one column left and three rows up of the clamped first
    /// cell (`0x801F7470` / `0x801F7484`) and runs the pre-clamp extents
    /// ([`Self::span`]). A cell must lie in the region box - `[R0, R2)` in X,
    /// `[R1 - 1, R3)` in Z (`0x801F74DC..0x801F7540`) - and then inside the
    /// clamped window widened by the radius (`0x801F7594..0x801F75D8`), with
    /// `i`, `j` the loop's column and row counters:
    ///
    /// ```text
    /// 1 - r < i < (EA - E8) + 1 + r
    ///   - r < j < (EB - E9) + 1 + r + 1
    /// ```
    ///
    /// The grid-word (`0x2000`) and placed-flag (`record[+0x12] & 4`) gates the
    /// same loop applies are properties of the draw list, not of the frame -
    /// the port's terrain list is built from exactly those cells.
    ///
    /// The kingdom overworld's decoration sweep in `FUN_801F69D8` (PROT
    /// 0901) runs the same loop over the same prologue: from one column left
    /// and three rows up of the clamped first cell over the pre-clamp extents
    /// plus ten, the region box with `R1 - 1`, the `0x2000` bit, the placed
    /// flag and the radius-widened window (`0x801F6E28..0x801F6F38`, `s7 = 1`,
    /// `s4 = 0`, `sp+0x10 = EA - E8 + 1`, `s8 = EB - E9 + 1`).
    ///
    /// PORT: FUN_801F7088 (per-cell loop gates `0x801F74B4..0x801F75D8`, `0x801F78D4..0x801F7900`)
    ///
    /// Under a widescreen guard ([`Self::column`]) a cell only the view's
    /// growth reaches passes only when it and its radius lie beside the 4:3
    /// column.
    pub fn decoration_visible(&self, col: i32, row: i32, radius: u8) -> bool {
        self.decoration_reaching_visible(col, row, radius, MeshReach::default())
    }

    /// [`Self::decoration_visible`] for a draw whose mesh reaches `reach`
    /// tiles past its cell ([`CellKey::reach`]): under a widescreen guard
    /// the cell passes on the growth alone only when the mesh's reach lies
    /// beside the 4:3 column as well. Retail's window test reads the radius
    /// alone.
    pub fn decoration_reaching_visible(
        &self,
        col: i32,
        row: i32,
        radius: u8,
        reach: MeshReach,
    ) -> bool {
        let Some(column) = self.column else {
            return self.decoration_visible_in_window(col, row, radius);
        };
        let inner = ViewCells {
            first: column.first,
            window: column.window,
            span: column.span,
            window_in: column.window_in,
            column: None,
            ..*self
        };
        if inner.decoration_visible_in_window(col, row, radius) {
            return true;
        }
        if !self.decoration_visible_in_window(col, row, radius)
            && !self
                .cell_at_column_edge(column, col, row, column.eye.focus_y)
                .is_some_and(|(c, r)| inner.decoration_visible_in_window(c, r, radius))
        {
            return false;
        }
        let [x0, z0, x1, z1] = reach.world_box(col, row, i32::from(radius));
        column.eye.beside_column(x0, z0, x1, z1)
    }

    /// The cell level with `(col, row)` at the edge of the 4:3 column
    /// ([`EyeProjection::at_column_edge`]), for a cell of the walk region:
    /// where the 4:3 window holds that one, a wider view carries on to this.
    fn cell_at_column_edge(
        &self,
        column: WideColumn,
        col: i32,
        row: i32,
        y: i32,
    ) -> Option<(i32, i32)> {
        let [r0, r1, r2, r3] = self.region.map(i32::from);
        if col < r0 || col >= r2 || row < r1 || row >= r3 {
            return None;
        }
        let (x, z) = column
            .eye
            .at_column_edge((col << 7) + 64, y, (row << 7) + 64)?;
        Some((x >> 7, z >> 7))
    }

    /// The cycles a cell with a record spends past an empty in-box cell's
    /// path when the window drops it, by the test that does
    /// (`0x801F7578..0x801F75DC`, `2` an instruction and `1` a data access):
    /// the record's address, flags and radius, then column low, column high,
    /// row low, row high. `None` outside the box and for a cell that draws.
    ///
    /// REF: FUN_801F7088
    pub fn decoration_drop_cycles(&self, col: i32, row: i32, radius: u8) -> Option<u32> {
        let i = col - (self.first[0] - 1);
        let j = row - (self.first[1] - 3);
        let [r0, r1, r2, r3] = self.region.map(i32::from);
        if !(0..self.span[0]).contains(&i)
            || !(0..self.span[1]).contains(&j)
            || !(r0..r2).contains(&col)
            || !(r1 - 1..r3).contains(&row)
        {
            return None;
        }
        let r = i32::from(radius);
        let cols = i32::from(self.window[2]) - i32::from(self.window[0]) + 1;
        let rows = i32::from(self.window[3]) - i32::from(self.window[1]) + 1;
        [
            (1 - r < i, 28),
            (i < cols + r, 41),
            (-r < j, 47),
            (j < rows + r + 1, 55),
        ]
        .into_iter()
        .find_map(|(passes, cycles)| (!passes).then_some(cycles))
    }

    /// [`Self::decoration_visible`] on the window alone.
    fn decoration_visible_in_window(&self, col: i32, row: i32, radius: u8) -> bool {
        let i = col - (self.first[0] - 1);
        let j = row - (self.first[1] - 3);
        if !(0..self.span[0]).contains(&i) || !(0..self.span[1]).contains(&j) {
            return false;
        }
        let [r0, r1, r2, r3] = self.region.map(i32::from);
        if col < r0 || col >= r2 || row < r1 - 1 || row >= r3 {
            return false;
        }
        let r = i32::from(radius);
        let cols = i32::from(self.window[2]) - i32::from(self.window[0]) + 1;
        let rows = i32::from(self.window[3]) - i32::from(self.window[1]) + 1;
        1 - r < i && i < cols + r && -r < j && j < rows + r + 1
    }

    /// The ground emitters' per-cell gate: whether `FUN_801F6D48` (or its
    /// `_DAT_8007BB4C` twin `FUN_801F69EC`) visits cell `(col, row)`.
    ///
    /// The caller hands it the clamped first column and the clamped first row
    /// minus one (`0x801F79E8..0x801F79F8`); it walks `EA - E8` columns by
    /// `EB - E9` rows of the window *as written back*. Both loops are
    /// `do`-`while` (`bgtz` after the decrement, `0x801F7038` / `0x801F7054`),
    /// so a non-positive count still runs once. The row wraps `& 0x7F`; the
    /// column does not. No region test: the clamp already confined the window.
    ///
    /// The overworld's `FUN_801F89B8` ([`GroundEmitter::Overworld`]) walks
    /// the same `EA - E8` by `EB - E9` do-`while` loops (`bgtz` after the
    /// decrement, `0x801F8E70` / `0x801F8E88`) from the clamped first cell
    /// itself, its column masked `& 0x7F` once on entry (`0x801F8A38`) and
    /// its row on every step. It has no far cull: every cell of the
    /// rectangle that passes the screen, near and winding tests links, and no
    /// cell past it is drawn, which is where the continent ends at the
    /// horizon.
    ///
    /// PORT: FUN_801F6D48, overlay_summon_render_0900_801f6d48 (cell loop `0x801F6D6C..0x801F6DD8`, `0x801F7028..0x801F7058`)
    /// PORT: FUN_801F89B8 (cell loop `0x801F8A38..0x801F8A48`, `0x801F8E64..0x801F8E8C`)
    // REF: FUN_801F69EC (the same loop, the `_DAT_8007BB4C != 0` emitter)
    ///
    /// Under a widescreen guard ([`Self::column`]) a cell only the view's
    /// growth reaches passes only when it lies beside the 4:3 column: a
    /// floor that climbs (`retona` `P2[17]`'s cliffs) hides what is past it
    /// as scenery does.
    pub fn ground_visible(&self, col: i32, row: i32) -> bool {
        let Some(column) = self.column else {
            return self.ground_visible_in_window(col, row);
        };
        let inner = ViewCells {
            first: column.first,
            window: column.window,
            span: column.span,
            window_in: column.window_in,
            column: None,
            ..*self
        };
        inner.ground_visible_in_window(col, row)
            || ((self.ground_visible_in_window(col, row)
                || self
                    .cell_at_column_edge(column, col, row, column.eye.focus_y)
                    .is_some_and(|(c, r)| inner.ground_visible_in_window(c, r)))
                && column
                    .eye
                    .beside_column(col << 7, row << 7, (col + 1) << 7, (row + 1) << 7))
    }

    /// [`Self::ground_visible`] for a ground quad whose corners are known:
    /// under a widescreen guard the cell's own corners, not a box at the
    /// focus's height, decide whether it lies beside the 4:3 column. A
    /// heightfield cell is a wall where its corners' heights part, and
    /// `retona`'s cliff faces rose from cells beside the column into it.
    pub fn ground_quad_visible(&self, col: i32, row: i32, corners: &[[f32; 3]]) -> bool {
        let Some(column) = self.column else {
            return self.ground_visible(col, row);
        };
        let inner = ViewCells {
            first: column.first,
            window: column.window,
            span: column.span,
            window_in: column.window_in,
            column: None,
            ..*self
        };
        if inner.ground_visible_in_window(col, row) {
            return true;
        }
        let points = || corners.iter().map(|p| p.map(|c| c.round() as i32));
        let (lo, hi) = points().fold((i32::MAX, i32::MIN), |(lo, hi), p| {
            (lo.min(p[1]), hi.max(p[1]))
        });
        if lo > hi {
            return false;
        }
        if column.eye.points_beside_column(points()) {
            return self.ground_visible_in_window(col, row)
                || self
                    .cell_at_column_edge(column, col, row, lo + (hi - lo) / 2)
                    .is_some_and(|(c, r)| inner.ground_visible_in_window(c, r));
        }
        // A level cell across the column's edge, next to the window: floor
        // no higher than the focus hides nothing, and left out it is a hole
        // that the wide view shows whole (`bubu1` `P2[2]`'s water). A raised
        // one stands before what is behind it (`retona` `P2[17]`'s chest).
        hi - lo <= LEVEL_CELL
            && lo >= column.eye.focus_y - LEVEL_CELL
            && points().any(|[x, y, z]| column.eye.side(x, y, z) != 0)
            && self
                .ground_toward_window(col, row)
                .into_iter()
                .flatten()
                .any(|(c, r)| inner.ground_visible_in_window(c, r))
    }

    /// Under a widescreen guard, the cells next to ground cell `(col, row)`
    /// on the way to the 4:3 window, one per axis it lies outside of; none
    /// for a cell of that window, or with no guard.
    ///
    /// The guard leaves out a cell that straddles the column's edge, so one
    /// behind it, wholly beside the column, stood on nothing: `retona`
    /// `P2[10]`'s cliff hung in the sky as a slab with a strip of sky under
    /// it. [`crate::field_ground::crop_indices`] draws a grown cell only
    /// where the cells these name draw too.
    pub fn ground_toward_window(&self, col: i32, row: i32) -> [Option<(i32, i32)>; 2] {
        let Some(column) = self.column else {
            return [None; 2];
        };
        let cols = (i32::from(column.window[2]) - i32::from(column.window[0])).max(1);
        let rows = (i32::from(column.window[3]) - i32::from(column.window[1])).max(1);
        let inward = |v: i32, lo: i32, n: i32| match v {
            v if v < lo => v + 1,
            v if v >= lo + n => v - 1,
            v => v,
        };
        let (c, r) = (
            inward(col, column.first[0], cols),
            inward(row, column.first[1] - 1, rows),
        );
        [
            (c != col).then_some((c, row)),
            (r != row).then_some((col, r)),
        ]
    }

    /// [`Self::ground_visible`] on the window alone.
    fn ground_visible_in_window(&self, col: i32, row: i32) -> bool {
        let cols = (i32::from(self.window[2]) - i32::from(self.window[0])).max(1);
        let rows = (i32::from(self.window[3]) - i32::from(self.window[1])).max(1);
        let (c0, r0) = match self.ground {
            GroundEmitter::Field => (self.first[0], (self.first[1] - 1) & 0x7F),
            GroundEmitter::Overworld => (self.first[0] & 0x7F, self.first[1] & 0x7F),
        };
        (c0..c0 + cols).contains(&col) && (row - r0).rem_euclid(0x80) < rows
    }

    /// A value that changes whenever either gate's answer can - for a host
    /// that caches a cropped index buffer or a per-draw mask and rebuilds it
    /// only when the rectangle moves. Never `0` (a host's "no crop" sentinel).
    pub fn stamp(&self) -> u32 {
        let mut h: u32 = 0x811C_9DC5;
        let mut eat = |v: i32| {
            for b in v.to_le_bytes() {
                h = (h ^ u32::from(b)).wrapping_mul(0x0100_0193);
            }
        };
        eat(self.first[0]);
        eat(self.first[1]);
        eat(i32::from_le_bytes(self.window.map(|b| b as u8)));
        eat(self.span[0]);
        eat(self.span[1]);
        eat(i32::from_le_bytes(self.region));
        eat(i32::from_le_bytes(self.window_in.map(|b| b as u8)));
        eat(self.ground as i32);
        if let Some(c) = self.column {
            eat(i32::from_le_bytes(c.window.map(|b| b as u8)));
            eat(i32::from_le_bytes(c.window_in.map(|b| b as u8)));
            for v in c.first.into_iter().chain(c.span) {
                eat(v);
            }
            for v in c.eye.rows.iter().flatten().chain([&c.eye.h]) {
                eat(*v as i32);
                eat((*v >> 32) as i32);
            }
            eat(c.eye.focus_y);
        }
        h.max(1)
    }
}

/// Whether a camera frames the field the way retail's own view does: the
/// retail distance preset and every user follow knob at identity. Retail sized
/// each scene's visible-tile window for that frustum, so the crop only makes
/// sense under it.
pub fn framing_is_retail(camera: &Camera) -> bool {
    camera.distance == CameraDistance::Retail
        && camera.blended_orbit() == 0.0
        && camera.blended_tilt() == 0.0
        && camera.blended_zoom() == 1.0
}

/// What the decoration gate needs to know about one terrain draw: its grid
/// cell and its record's cull radius. Hosts that bake their draws into
/// `(mesh, matrix)` pairs keep one of these beside each.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct CellKey {
    /// [`crate::field_env::EnvDraw::cell`].
    pub cell: (u8, u8),
    /// [`crate::field_env::EnvDraw::cull_radius`].
    pub cull_radius: u8,
    /// [`crate::field_env::EnvDraw::far_corner_order`].
    pub far_corner_order: bool,
    /// [`crate::field_env::EnvDraw::near_reject_exempt`].
    pub near_reject_exempt: bool,
    /// [`crate::field_env::EnvDraw::view_skip`].
    pub view_skip: u16,
    /// The record's `+0x08 / +0x0A / +0x0C` angles
    /// ([`crate::field_env::EnvDraw::rot_x`] and siblings): a cell folds them
    /// into its light matrix in its own order
    /// (`legaia_engine_field::field_lit_mesh::cell_light_matrix`).
    pub angles: [u16; 3],
    /// How many whole tiles the draw's mesh reaches past its own cell
    /// ([`reach_of_extent`]): read only by a widescreen guard
    /// ([`ViewCells::column`]), never by retail's window test. A mesh is
    /// authored to span several cells (`edbalden`'s hedge runs), and a cell
    /// only the view's growth lets in passed the guard while the hedge it
    /// anchors reached back into the 4:3 column. `0` tests the cell and its
    /// radius alone.
    pub reach: MeshReach,
}

/// How far a draw's mesh stands from its own cell, in whole tiles on each
/// side ([`reach_of_extent`]); read only by a widescreen guard
/// ([`ViewCells::column`]). The default is a mesh nobody measured, which the
/// guard takes at its cull radius.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub struct MeshReach {
    /// `[x0, z0, x1, z1]`: the first and the last tile the mesh stands on,
    /// from its cell.
    tiles: Option<[i8; 4]>,
}

impl MeshReach {
    /// The world box a mesh of cell `(col, row)` covers: its own tiles where
    /// they were measured, else the cell and `radius` tiles about it.
    pub fn world_box(self, col: i32, row: i32, radius: i32) -> [i32; 4] {
        let [x0, z0, x1, z1] = self
            .tiles
            .map_or([-radius, -radius, radius, radius], |t| t.map(i32::from));
        [
            (col + x0) << 7,
            (row + z0) << 7,
            (col + x1 + 1) << 7,
            (row + z1 + 1) << 7,
        ]
    }
}

/// The [`MeshReach`] of a mesh anchored at `cell` whose placed vertices span
/// `lo..=hi` in world `x` / `z`. A mesh with no vertices has none.
pub fn reach_of_extent(cell: (u8, u8), lo: [f32; 2], hi: [f32; 2]) -> MeshReach {
    if lo[0] > hi[0] || lo[1] > hi[1] {
        return MeshReach::default();
    }
    let tile = |v: f32, c: u8| ((v / 128.0).floor() - f32::from(c)).clamp(-127.0, 127.0) as i8;
    MeshReach {
        tiles: Some([
            tile(lo[0], cell.0),
            tile(lo[1], cell.1),
            tile(hi[0], cell.0),
            tile(hi[1], cell.1),
        ]),
    }
}

impl CellKey {
    /// The key of one resolved draw.
    pub fn of_draw(d: &crate::field_env::EnvDraw) -> Self {
        CellKey {
            cell: d.cell,
            cull_radius: d.cull_radius,
            far_corner_order: d.far_corner_order,
            near_reject_exempt: d.near_reject_exempt,
            view_skip: d.view_skip,
            angles: [d.rot_x, d.rot_y, d.rot_z],
            reach: MeshReach::default(),
        }
    }

    /// [`Self::of_draw`] with the draw's mesh `reach` ([`Self::reach`]).
    pub fn of_draw_reaching(d: &crate::field_env::EnvDraw, reach: MeshReach) -> Self {
        CellKey {
            reach,
            ..Self::of_draw(d)
        }
    }

    /// Whether the object draws with a bit in its colour word's top byte: both
    /// the decoration sweep (`0x801F7898..0x801F78C8`) and the placed-object
    /// spawners (`FUN_8003A55C` at `0x8003A720..0x8003A76C`, `FUN_801D7B50`)
    /// OR `0x40000000` in for a record with a cull radius and `0x10000000` for
    /// its farthest-corner flag.
    pub fn colour_word_flagged(&self) -> bool {
        self.cull_radius != 0 || self.far_corner_order
    }
}

/// The terrain-list gate a host applies per draw: `true` = draw it. With no
/// crop this frame (`cells = None`) every draw is drawn.
pub fn terrain_draw_visible(cells: Option<&ViewCells>, key: CellKey) -> bool {
    cells.is_none_or(|c| {
        c.decoration_reaching_visible(
            i32::from(key.cell.0),
            i32::from(key.cell.1),
            key.cull_radius,
            key.reach,
        )
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A town01-shaped view from the retail actor-cull capture: focus tile
    /// `(32, 92)`, region `[20, 77, 44, 108]`, window `(-8, -6, 8, 12)`.
    fn town01() -> FieldCullView {
        FieldCullView {
            focus_stored: [-4160, -11840],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        }
    }

    /// The overworld emitter `FUN_801F89B8` starts on the clamped first row,
    /// the field's emitters one row before it; both walk the same counts.
    #[test]
    fn the_overworld_ground_starts_on_the_first_row() {
        let field = view_cells(&town01());
        let over = overworld_view_cells(&town01());
        assert_eq!((over.first, over.window), (field.first, field.window));
        assert_ne!(field.stamp(), over.stamp());
        let [c, r] = over.first;
        assert!(field.ground_visible(c, r - 1) && !over.ground_visible(c, r - 1));
        assert!(over.ground_visible(c, r + 17) && !field.ground_visible(c, r + 17));
        assert!(over.ground_visible(c + 15, r) && !over.ground_visible(c + 16, r));
    }

    /// A mesh stands on the tiles its vertices span, on each side of its own
    /// cell apart; one nobody measured stands on its cull radius.
    #[test]
    fn a_mesh_reach_is_the_tiles_it_stands_on() {
        let cell = (10u8, 20u8);
        let (x, z) = (10.0 * 128.0, 20.0 * 128.0);
        let on = |lo, hi| reach_of_extent(cell, lo, hi).world_box(10, 20, 5);
        assert_eq!(
            on([x, z], [x + 127.0, z + 127.0]),
            [1280, 2560, 1408, 2688],
            "its own cell"
        );
        assert_eq!(
            on([x - 1.0, z], [x + 64.0, z + 4.5 * 128.0]),
            [1152, 2560, 1408, 3200],
            "one tile left, four on"
        );
        assert_eq!(
            on([f32::INFINITY; 2], [f32::NEG_INFINITY; 2]),
            [640, 1920, 2048, 3328],
            "unmeasured: the radius"
        );
    }

    /// A cell inside the walk box either draws or names the window test that
    /// drops it, in the loop's order.
    #[test]
    fn a_dropped_record_costs_by_the_test_it_fails() {
        let cells = view_cells(&town01());
        let [r0, r1, r2, r3] = cells.region.map(i32::from);
        let mut seen = std::collections::BTreeSet::new();
        for row in r1 - 2..=r3 {
            for col in r0 - 1..=r2 {
                let drop = cells.decoration_drop_cycles(col, row, 0);
                let in_box = (r0..r2).contains(&col) && (r1 - 1..r3).contains(&row);
                if !in_box {
                    assert_eq!(drop, None, "({col}, {row})");
                }
                if cells.decoration_visible(col, row, 0) {
                    assert_eq!(drop, None, "({col}, {row})");
                }
                seen.extend(drop);
            }
        }
        assert!(!seen.is_empty() && seen.iter().all(|c| [28, 41, 47, 55].contains(c)));
    }

    /// Past a window grown by whole tiles, the guard admits what stands level
    /// with a cell the 4:3 window holds at the column's edge, and nothing
    /// level with a cell it does not hold.
    #[test]
    fn the_window_carries_on_sideways_from_the_column_edge() {
        use legaia_engine_camera::psx_camera::FieldCameraView;
        let eye = EyeProjection::of_view(&FieldCameraView {
            focus: [8256.0, 0.0, 8256.0],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 256.0,
            tr_eye: [0.0, 0.0, 1000.0],
        });
        // At the focus's depth the column's edge is 625 units off.
        assert_eq!(eye.at_column_edge(8256, 0, 8256), None, "inside");
        let (x, z) = eye.at_column_edge(8256 + 2000, 0, 8256).unwrap();
        assert!((x - 8256 - 625).abs() <= 2 && (z - 8256).abs() <= 1);
        let view = FieldCullView {
            focus_stored: [-8256, -8256],
            attr_box: [0, 0, 127, 127],
            window: [-6, -2, 6, 3],
        };
        let inner = view_cells(&view);
        // No growth at all: what passes past the window passes on the edge.
        let wide = ViewCells {
            column: Some(WideColumn::new(&inner, eye)),
            ..inner
        };
        assert!(!inner.decoration_visible(76, 64, 0) && wide.decoration_visible(76, 64, 0));
        assert!(!inner.ground_visible(76, 64) && wide.ground_visible(76, 64));
        assert!(!wide.decoration_visible(76, 72, 0), "past the far edge");
        assert!(!wide.ground_visible(76, 72));
    }

    #[test]
    fn first_cell_rounds_up_on_both_signs() {
        assert_eq!(first_cell(0), 0);
        assert_eq!(first_cell(-1), 1);
        assert_eq!(first_cell(-128), 1);
        assert_eq!(first_cell(-129), 2);
        assert_eq!(first_cell(1), 0);
        assert_eq!(first_cell(128), -1);
        assert_eq!(first_cell(129), -1);
    }

    #[test]
    fn an_unclamped_window_starts_at_focus_plus_the_near_edge() {
        let c = view_cells(&town01());
        // -(-4160 - (-8 << 7)) = 3136 -> ceil(3136/128) = 25 = 32.5 - 8 rounded up.
        assert_eq!(c.first, [25, 87]);
        assert_eq!(c.window, [-8, -6, 8, 12]);
        assert_eq!(c.span, [26, 28]);
        assert_eq!(c.sub, [(-4160 + 1024) & 0x7F, (-11840 + 768) & 0x7F]);
    }

    #[test]
    fn the_window_is_clamped_to_the_region_and_written_back() {
        // Focus near the region's west + north edges: the near edges move in.
        let v = FieldCullView {
            focus_stored: [-(22 * 128), -(80 * 128)],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        };
        let c = view_cells(&v);
        // X: first = 22 - 8 = 14 < 20 -> E8 grows by 6 to -2, first = 20.
        assert_eq!(c.first[0], 20);
        assert_eq!(c.window[0], -2);
        // Z: first = 80 - 6 = 74 < 77 + 2 -> E9 grows by 5 to -1, first = 79.
        assert_eq!(c.first[1], 79);
        assert_eq!(c.window[1], -1);
        // Far edges inside the box: untouched.
        assert_eq!(c.window[2], 8);
        assert_eq!(c.window[3], 12);
        // The input the camera owns is not written: the write-back is scoped
        // to the pass (retail restores the bytes in the epilogue).
        assert_eq!(v.window, [-8, -6, 8, 12]);
        // The decoration loop still runs the PRE-clamp extents.
        assert_eq!(c.span, [26, 28]);
    }

    #[test]
    fn the_far_edges_shrink_to_the_region() {
        let v = FieldCullView {
            focus_stored: [-(40 * 128), -(104 * 128)],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        };
        let c = view_cells(&v);
        // X: last = 32 - (-8) + 8 = 48 > 44 -> EA -= 4.
        assert_eq!(c.first[0], 32);
        assert_eq!(c.window[2], 4);
        // Z: last = 98 + 6 + 12 = 116 > 108 + 1 -> EB -= 7.
        assert_eq!(c.first[1], 98);
        assert_eq!(c.window[3], 5);
    }

    #[test]
    fn the_z_bounds_cap_at_0x7e() {
        let v = FieldCullView {
            focus_stored: [-(64 * 128), -(126 * 128)],
            attr_box: [0, 125, 127, 127],
            window: [-8, -6, 8, 12],
        };
        let c = view_cells(&v);
        // zlo = min(125 + 2, 0x7E) = 126: first row 120 -> 126, E9 += 6.
        assert_eq!(c.first[1], 126);
        assert_eq!(c.window[1], 0);
        // zhi = min(127 + 1, 0x7E) = 126: last = 126 - 0 + 12 = 138 -> EB -= 12.
        assert_eq!(c.window[3], 0);
    }

    #[test]
    fn the_ground_walks_the_written_back_window_from_one_row_up() {
        let c = view_cells(&town01());
        // Columns first..first + (EA - E8), rows first - 1 ..+ (EB - E9).
        assert!(c.ground_visible(25, 86));
        assert!(c.ground_visible(25 + 15, 86 + 17));
        assert!(!c.ground_visible(24, 90));
        assert!(!c.ground_visible(25 + 16, 90));
        assert!(!c.ground_visible(30, 85));
        assert!(!c.ground_visible(30, 86 + 18));
    }

    /// A widescreen view's window grows across the line of sight: the X edges
    /// alone for a camera square to the map, the Z edges for one turned a
    /// quarter, and both, each by its share, between.
    #[test]
    fn a_wide_window_grows_across_the_line_of_sight() {
        use std::f32::consts::FRAC_PI_2;
        let w = [-8, -6, 8, 12];
        let at = |d: f32| wide_window(w, 1.66, d.to_radians());
        assert_eq!(at(0.0), [-14, -6, 14, 12]);
        assert_eq!(at(180.0), at(0.0));
        assert_eq!(at(90.0), [-8, -12, 8, 18]);
        assert_eq!(at(15.0), [-14, -7, 14, 13]);
        assert_eq!(wide_window(w, 1.0, 0.7), w);
        // `town01` P2[20]'s near edge holds for the scenery, not the floor.
        let held = [-10, 3, 8, 15];
        assert_eq!(wide_window(held, 1.66, 0.0), [-16, 3, 14, 15]);
        assert_eq!(wide_window(held, 1.66, FRAC_PI_2)[1], 3);
        assert!(wide_ground_window(held, 1.66, FRAC_PI_2)[1] < 3);
    }

    /// A widened view only ever adds: whatever window a script sets, every
    /// cell and decoration retail's own window lets through passes the grown
    /// one too, at every focus and region. Dropped ones left `town01`'s
    /// `P2[20]` black in front of Mei's house.
    #[test]
    fn a_grown_window_keeps_every_cell_retail_draws() {
        // A fixed sweep over the windows scripts set (edges `-24..=24`).
        let mut seed = 0x1234_5678u32;
        let mut roll = |lo: i32, hi: i32| {
            seed = seed.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            lo + ((seed >> 16) as i32) % (hi - lo + 1)
        };
        for _ in 0..300 {
            let (x0, z0) = (roll(-24, 12), roll(-24, 12));
            let window = [x0, z0, x0 + roll(1, 24), z0 + roll(1, 24)].map(|v| v as i8);
            let (c, r) = (roll(0, 90), roll(0, 90));
            let region = [c, r, c + roll(4, 37), r + roll(4, 37)].map(|v| v as u8);
            let view = |window| FieldCullView {
                focus_stored: [-(64 * 128 + 37), -(70 * 128 + 90)],
                attr_box: region,
                window,
            };
            let retail = view_cells(&view(window));
            for scale in [1.34, 1.66, 2.4] {
                let yaw = roll(0, 628) as f32 / 100.0;
                let grown = [
                    widened_window(window, scale),
                    wide_window(window, scale, yaw),
                ]
                .map(|w| view_cells(&view(w)));
                let floor = [
                    widened_ground_window(window, scale),
                    wide_ground_window(window, scale, yaw),
                ]
                .map(|w| view_cells(&view(w)));
                for i in 0..0x100 {
                    let (k, col) = (i >> 7, i as i32 & 0x7F);
                    let (grown, floor) = (&grown[k], &floor[k]);
                    for row in 0..0x80 {
                        for radius in [0, 2] {
                            assert!(
                                grown.decoration_visible(col, row, radius)
                                    || !retail.decoration_visible(col, row, radius),
                                "decoration {window:?} x{scale} {region:?} ({col}, {row})"
                            );
                        }
                        // A window clamped to nothing still runs one cell,
                        // wherever its clamp left the first one.
                        let whole = retail.window[2] > retail.window[0]
                            && retail.window[3] > retail.window[1];
                        assert!(
                            !whole
                                || floor.ground_visible(col, row)
                                || !retail.ground_visible(col, row),
                            "ground {window:?} x{scale} {region:?} ({col}, {row})"
                        );
                    }
                }
            }
        }
    }

    #[test]
    fn a_collapsed_ground_window_still_draws_one_cell() {
        let mut c = view_cells(&town01());
        c.window = [3, 3, 3, 3];
        assert!(c.ground_visible(c.first[0], c.first[1] - 1));
        assert!(!c.ground_visible(c.first[0] + 1, c.first[1] - 1));
    }

    #[test]
    fn the_ground_row_wraps_but_the_column_does_not() {
        let mut c = view_cells(&town01());
        c.first = [10, 0];
        c.window = [0, 0, 4, 4];
        // Start row is (0 - 1) & 0x7F = 127; rows 127, 0, 1, 2.
        assert!(c.ground_visible(10, 127));
        assert!(c.ground_visible(10, 2));
        assert!(!c.ground_visible(10, 3));
        assert!(!c.ground_visible(9, 0));
    }

    #[test]
    fn decorations_widen_by_their_cull_radius() {
        let c = view_cells(&town01());
        // i = col - 24, j = row - 84; cols = 17, rows = 19.
        // r = 0: 1 < i < 17 -> cols 26..=40; 0 < j < 20 -> rows 85..=103.
        assert!(!c.decoration_visible(25, 90, 0));
        assert!(c.decoration_visible(26, 90, 0));
        assert!(c.decoration_visible(40, 90, 0));
        assert!(!c.decoration_visible(41, 90, 0));
        assert!(!c.decoration_visible(30, 84, 0));
        assert!(c.decoration_visible(30, 85, 0));
        assert!(c.decoration_visible(30, 103, 0));
        assert!(!c.decoration_visible(30, 104, 0));
        // r = 2 opens two cells on every side.
        assert!(c.decoration_visible(24, 84, 2));
        assert!(
            !c.decoration_visible(24, 83, 2),
            "the loop starts three rows up"
        );
        assert!(c.decoration_visible(42, 105, 2));
        assert!(!c.decoration_visible(43, 90, 2));
    }

    #[test]
    fn decorations_stay_inside_the_loop_and_the_region() {
        let c = view_cells(&town01());
        // A huge radius cannot reach past the pre-clamp loop extent.
        assert!(!c.decoration_visible(24 + 26, 90, 60));
        assert!(!c.decoration_visible(23, 90, 60));
        // Nor outside the region box.
        let v = FieldCullView {
            focus_stored: [-(22 * 128), -(80 * 128)],
            attr_box: [20, 77, 44, 108],
            window: [-8, -6, 8, 12],
        };
        let c = view_cells(&v);
        assert!(!c.decoration_visible(19, 85, 60));
        assert!(c.decoration_visible(20, 85, 60));
        // Z lower bound is R1 - 1.
        assert!(c.decoration_visible(25, 76, 60));
        assert!(!c.decoration_visible(25, 75, 60));
    }

    #[test]
    fn the_stamp_tracks_the_rectangle() {
        let a = view_cells(&town01());
        let mut v = town01();
        assert_eq!(view_cells(&v).stamp(), a.stamp());
        // A sub-tile move inside one cell keeps the rectangle.
        v.focus_stored[0] -= 1;
        assert_eq!(view_cells(&v).first, a.first);
        v.focus_stored[0] -= 128;
        assert_ne!(view_cells(&v).stamp(), a.stamp());
        assert_ne!(a.stamp(), 0);
    }

    /// A pulled-back preset grows each offset away from the focus and never
    /// shrinks one; retail's scale is the identity.
    #[test]
    fn widened_window_grows_outward_and_is_identity_at_retail() {
        let w = [-8, -6, 6, 10];
        assert_eq!(widened_window(w, 1.0), w);
        assert_eq!(widened_window(w, 1.35), [-12, -10, 10, 15]);
        let far = widened_window(w, 1.8);
        assert!(far[0] < -12 && far[1] < -10 && far[2] > 10 && far[3] > 15);
        assert_eq!(widened_window([-100, 0, 100, 0], 1.8), [-127, 0, 127, 1]);
        let mut v = town01();
        let retail = view_cells(&v);
        assert_eq!(retail.window_in, v.window);
        v.window = widened_window(v.window, 1.35);
        let wide = view_cells(&v);
        // Every cell the retail walk reaches, the widened walk reaches.
        for col in 0..128 {
            for row in 0..128 {
                if retail.decoration_visible(col, row, 0) {
                    assert!(wide.decoration_visible(col, row, 0), "({col}, {row})");
                }
                if retail.ground_visible(col, row) {
                    assert!(wide.ground_visible(col, row), "ground ({col}, {row})");
                }
            }
        }
    }

    /// An edge past the focus tile holds: a wide view of `town01` `P2[20]`'s
    /// shot of Mei's house keeps its near rows (the ground and the two
    /// people before the door) and still leaves out the tree at the lens.
    #[test]
    fn widened_window_holds_an_edge_past_its_focus() {
        // 1592 x 720 against the 4:3 stage, quantised to 1/64.
        let wide = 106.0 / 64.0;
        assert_eq!(widened_window([-10, 3, 8, 15], wide), [-18, 3, 15, 26]);
        assert_eq!(widened_window([-7, -6, 3, -1], wide), [-13, -11, 6, -1]);
        // The floor itself runs on past a held edge, and only there.
        assert_eq!(
            widened_ground_window([-10, 3, 8, 15], wide),
            [-18, -2, 15, 26]
        );
        let town = [-10, -6, 8, 14];
        assert_eq!(
            widened_ground_window(town, wide),
            widened_window(town, wide)
        );
        assert_eq!(widened_ground_window(town, 1.0), town);
        for lo in -40..40i8 {
            for hi in lo..40 {
                for scale in [1.016, 1.35, 1.8, wide, 2.67] {
                    let [x0, z0, x1, z1] = widened_window([lo, lo, hi, hi], scale);
                    assert!(x0 <= lo && x1 >= hi, "({lo}, {hi}) x {scale}");
                    assert_eq!((x0, x1), (z0, z1));
                }
            }
        }
    }

    #[test]
    fn preset_only_scale_needs_identity_knobs() {
        let mut cam = Camera::new();
        cam.distance = CameraDistance::Retail;
        assert_eq!(preset_only_scale(&cam), None);
        cam.distance = CameraDistance::Far;
        assert_eq!(preset_only_scale(&cam), Some(CameraDistance::Far.scale()));
        cam.manual_orbit = 0.3;
        assert_eq!(preset_only_scale(&cam), None);
    }

    #[test]
    fn framing_is_retail_only_at_the_retail_preset_and_identity_knobs() {
        let mut cam = Camera::new();
        cam.distance = CameraDistance::Retail;
        assert!(framing_is_retail(&cam));
        cam.distance = CameraDistance::Far;
        assert!(!framing_is_retail(&cam));
        cam.distance = CameraDistance::Retail;
        cam.manual_zoom = 1.2;
        assert!(!framing_is_retail(&cam));
    }

    /// A door does not clear the window: the crop always has a rectangle to
    /// work from across a scene boundary, and the incoming scene's entry
    /// primer (`FUN_801DE37C`) re-stamps it - a window scripted wide in the
    /// scene the player left does not leak into the next one's crop.
    #[test]
    fn a_door_keeps_a_window_and_the_entry_primer_restamps_it() {
        let mut cam = Camera::new();
        cam.zone.view_window = [-12, -10, 12, 16];
        let wide = FieldCullView {
            window: cam.zone.view_window,
            ..town01()
        };
        cam.reset_globals_for_scene_entry();
        let (x0, z0, x1, z1) = legaia_engine_system::mode_entry_init::FIELD_DEFAULT_VIEW_WINDOW;
        assert_eq!(cam.zone.view_window, [x0, z0, x1, z1]);
        let entry = FieldCullView {
            window: cam.zone.view_window,
            ..town01()
        };
        let (a, b) = (view_cells(&wide), view_cells(&entry));
        assert_ne!(a, b);
        // The entry window still spans cells - never an empty crop.
        assert!(b.ground_visible(b.first[0], b.first[1] - 1));
    }

    /// A widescreen guard admits a cell only the view's growth reaches
    /// where it stands beside the 4:3 column, and never one in front of the
    /// lens: the wide frame's column stays the 4:3 frame.
    #[test]
    fn a_wide_guard_keeps_grown_cells_out_of_the_column() {
        use legaia_engine_camera::psx_camera::FieldCameraView;
        // Looking down +Z from 1000 units back, focus at tile (64, 64): eye
        // space is the world shifted by `tr`, and `H = 256` puts the
        // column's edge at `|x| = 160 / 256` of the depth.
        let eye = EyeProjection::of_view(&FieldCameraView {
            focus: [8256.0, 0.0, 8256.0],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 256.0,
            tr_eye: [0.0, 0.0, 1000.0],
        });
        let at = |x0: i32, z0: i32, x1: i32, z1: i32| {
            eye.beside_column(x0 + 8256, z0 + 8256, x1 + 8256, z1 + 8256)
        };
        assert!(!at(-64, -64, 64, 64), "the focus");
        assert!(at(1500, -64, 1700, 64), "well right");
        assert!(at(-1700, -64, -1500, 64), "well left");
        assert!(!at(-1700, -64, 1700, 64), "across");
        assert!(!at(-64, -900, 64, -800), "before the lens");
        assert!(at(200, -1200, 400, -1100), "beside and behind the lens");

        let view = FieldCullView {
            focus_stored: [-8256, -8256],
            attr_box: [0, 0, 127, 127],
            window: [-2, -2, 2, 2],
        };
        let inner = view_cells(&view);
        let wide = ViewCells {
            column: Some(WideColumn::new(&inner, eye)),
            ..view_cells(&FieldCullView {
                window: [-20, -20, 20, 20],
                ..view
            })
        };
        // Inside the inner window: drawn as before, column or not.
        assert!(inner.decoration_visible(64, 64, 0) && wide.decoration_visible(64, 64, 0));
        // Grown, straight before the lens: kept out.
        assert!(!wide.decoration_visible(64, 58, 0));
        assert!(!wide.ground_visible(64, 58));
        // Grown, far to the side: the margin draws it.
        assert!(wide.decoration_visible(78, 64, 0));
        assert!(wide.ground_visible(78, 64));
    }
    /// A grown ground cell draws only on an unbroken run of drawn cells from
    /// the 4:3 window: one behind a cell the column leaves out would hang
    /// over the gap. A cell the map has no quad for breaks no run.
    #[test]
    fn a_grown_ground_cell_stands_on_a_run_from_the_window() {
        use crate::field_ground::crop_indices;
        use legaia_engine_camera::psx_camera::FieldCameraView;
        use std::collections::HashSet;
        let view = FieldCullView {
            focus_stored: [-8256, -8256],
            attr_box: [0, 0, 127, 127],
            window: [-6, -4, 6, 6],
        };
        let yaw = 0.6;
        let inner = view_cells(&view);
        let eye = EyeProjection::of_view(&FieldCameraView {
            focus: [8256.0, 0.0, 8256.0],
            pitch: 0.2,
            yaw,
            roll: 0.0,
            h: 256.0,
            tr_eye: [0.0, 0.0, 1400.0],
        });
        let wide = ViewCells {
            column: Some(WideColumn::new(&inner, eye)),
            ..view_cells(&FieldCullView {
                window: wide_ground_window(view.window, 2.0, yaw),
                ..view
            })
        };
        // One quad a cell, rising `rise` across it, but for the hole
        // `missing` names.
        let drawn_on = |rise: f32, cells: &ViewCells, missing: Option<(i32, i32)>| {
            let (mut positions, mut indices) = (Vec::new(), Vec::new());
            for (c, r) in (40..90).flat_map(|c| (40..90).map(move |r| (c, r))) {
                if missing == Some((c, r)) {
                    continue;
                }
                let base = positions.len() as u32;
                for (x, z) in [(c, r), (c + 1, r), (c, r + 1), (c + 1, r + 1)] {
                    let y = if x == c { 0.0 } else { rise };
                    positions.push([x as f32 * 128.0, y, z as f32 * 128.0]);
                }
                indices.extend([0, 1, 2, 2, 1, 3].map(|i| base + i));
            }
            let quad = |q: &[u32]| {
                let p = positions[*q.iter().min().unwrap() as usize];
                ((p[0] / 128.0) as i32, (p[2] / 128.0) as i32)
            };
            let corners = |q: &[u32]| q.iter().map(|&i| positions[i as usize]).collect::<Vec<_>>();
            let alone: HashSet<_> = indices
                .chunks(6)
                .filter(|q| {
                    let (c, r) = quad(q);
                    cells.ground_quad_visible(c, r, &corners(q))
                })
                .map(quad)
                .collect();
            let kept: HashSet<_> = crop_indices(&positions, &indices, Some(cells))
                .chunks(6)
                .map(quad)
                .collect();
            (alone, kept)
        };
        let drawn = |cells: &ViewCells, missing| drawn_on(48.0, cells, missing);
        let (alone, kept) = drawn(&wide, None);
        assert!(kept.is_subset(&alone) && kept.len() < alone.len());
        for &(c, r) in &kept {
            for n in wide.ground_toward_window(c, r).into_iter().flatten() {
                assert!(kept.contains(&n), "({c}, {r}) hangs past {n:?}");
            }
        }
        let (retail, _) = drawn(&inner, None);
        assert!(
            retail.is_subset(&kept),
            "the 4:3 window's own cells all draw"
        );
        assert!(kept.len() > retail.len(), "and the margins still fill");
        // A hole in the map next to the window leaves the cells past it.
        let past = *kept
            .iter()
            .find(|&&(c, r)| wide.ground_toward_window(c, r) != [None; 2])
            .unwrap();
        let hole = wide.ground_toward_window(past.0, past.1)[0]
            .or(wide.ground_toward_window(past.0, past.1)[1]);
        assert!(drawn(&wide, hole).1.contains(&past));
        // Level floor needs no run.
        let (alone, kept) = drawn_on(0.0, &wide, None);
        assert_eq!(alone, kept);
        // No guard, no second look.
        let (alone, kept) = drawn(&inner, None);
        assert_eq!(alone, kept);
    }
}
