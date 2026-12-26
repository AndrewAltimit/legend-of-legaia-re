//! The walk-ground heightfield **as a render surface** - the one kernel both
//! hosts feed their ground draw through.
//!
//! [`legaia_scene_formats::field_objects::WalkHeightfield`] is the `.MAP` floor grid
//! as data: authored heights, and triangles in whatever order its builder
//! emits them. Two things change on the way to the screen, and both are
//! render-site decisions rather than facts about the grid:
//!
//! - **Height**: the surface sinks by [`GROUND_SINK`] so the env pack's
//!   authored floor art on the same plane wins the depth test.
//! - **Winding**: the heightfield is engine-synthesised geometry with no
//!   retail winding to preserve, and its builder winds opposite to the scene
//!   TMDs. Every triangle is reversed here so the ground carries the disc
//!   meshes' parity.
//!
//! The ground draw itself shows both sides ([`GROUND_NCLIP`]).
//!
//! The winding half used to live in the native window only
//! (`heightfield_to_vram_mesh`), so the browser play page drew the grid as
//! the builder left it: under the opdeene prologue's cutscene camera the page
//! culled the whole floor under the Genesis-tree vignette, which the native
//! window and retail both draw.
//!
//! [`GROUND_SINK`]: crate::coplanar_draws::GROUND_SINK

use legaia_scene_formats::field_objects::WalkHeightfield;

/// The nearest `SZ` a field ground cell's `(x0, z1)` corner may sit at and
/// still link (`addi s2,t9,-0x40` / `bltz` at `0x801F6F68..0x801F6F6C`).
pub const FIELD_CELL_NEAR_SZ: u32 = 0x40;

/// The ordering-table entry `FUN_801F6D48` links a cell at, or `None` for a
/// cell it drops. `corner_sz` is the corners' `SZ` in packet order
/// (`(x0, z0)`, `(x1, z0)`, `(x0, z1)`, `(x1, z1)`), `depth_sorted` the cell's
/// `0x8000` bit and `ot_shift` the byte at `0x1F8003A4`.
///
/// The near test reads `SZ3` after the `RTPT` of the first three corners
/// (`mfc2 t9,SZ3` at `0x801F6F60`), so it is one corner's depth and not a
/// mean. A sorted cell takes the farthest of the last three corners: the
/// fourth corner's `RTPS` has shifted `(x0, z0)` out of the registers the
/// emitter compares (`0x801F6FA0..0x801F6FD8`).
///
/// The hosts' mesh stage drops a cell on the mean instead
/// (`legaia_render_kernels::prim_near_reject`). The two disagree only on cells
/// that straddle the eye, and in the catalogued field states no such cell
/// covers a screen pixel.
///
/// PORT: FUN_801F6D48, overlay_summon_render_0900_801f6d48 (near test and entry `0x801F6F60..0x801F6FE8`)
///
/// NOT WIRED: no host calls it. The shaders sort the cells themselves, and
/// their near test reads the cell's mean depth in place of the one corner's.
pub fn field_cell_ot_index(corner_sz: [u32; 4], depth_sorted: bool, ot_shift: u32) -> Option<u32> {
    let [_, x1z0, x0z1, x1z1] = corner_sz;
    if x0z1 < FIELD_CELL_NEAR_SZ {
        return None;
    }
    Some(if depth_sorted {
        (x1z0.max(x0z1).max(x1z1) >> 5) + 2
    } else {
        0x3FF6 >> ot_shift
    })
}

/// The NCLIP word of the walk-ground draw: both sides, under the field's
/// facing cull (`camera_frame::nclip_cull_mode`) or not.
///
/// `FUN_801F6D48` projects a cell's four corners, drops it on the `(x0, z1)`
/// corner's depth ([`field_cell_ot_index`]) and links the packet (`0x801F6E94..0x801F7020`); no `NCLIP` runs, so
/// a slope that falls away from the camera draws like any other. Culled, a
/// raised cell behind a ridge left a hole (`rikuroa2`'s cliff top at
/// `(96..104, 46..48)`).
///
/// REF: FUN_801F6D48
pub const GROUND_NCLIP: u32 = 0;

/// The heightfield's vertex positions as drawn: authored positions sunk by
/// [`crate::coplanar_draws::GROUND_SINK`] (retail Y-down frame, so the sink
/// is added).
pub fn render_positions(hf: &WalkHeightfield) -> Vec<[f32; 3]> {
    hf.positions
        .iter()
        .map(|p| [p[0], p[1] + crate::coplanar_draws::GROUND_SINK, p[2]])
        .collect()
}

/// [`render_positions`] under the **live** floor-height ladder: each vertex's
/// Y re-resolved from its corner tier
/// ([`WalkHeightfield::corner_tiers`]) through `world_lut`, the runtime
/// scratchpad ladder (`World::terrain.floor_height_lut`, `0x1F80035C`).
///
/// Retail's field ground emitter (`FUN_801F6D48`, PROT 0900) takes each
/// cell's four corner tiers through that ladder on every frame it draws, so
/// when the field VM animates the ladder (op `0x4C` nibble 9: `jou`'s
/// organic floor, `jouina`'s pulsing path, `concnow`'s flesh pits) the
/// ground surface deforms per vertex - and the floor sampler `FUN_80019278`
/// reads the same ladder, so what the player stands on is what is drawn.
/// The scratchpad ladder is the negation of the MAN-header one the
/// heightfield was built from, which is the frame the built positions are
/// already in, so the rung value is the Y directly.
///
/// A heightfield without tier data (an older builder) falls back to its
/// baked positions.
///
/// REF: FUN_801F6D48 (the per-frame ladder read of the ground pass)
pub fn live_render_positions(hf: &WalkHeightfield, world_lut: &[i16; 16]) -> Vec<[f32; 3]> {
    if hf.corner_tiers.len() != hf.positions.len() {
        return render_positions(hf);
    }
    hf.positions
        .iter()
        .zip(&hf.corner_tiers)
        .map(|(p, &tier)| {
            let y = f32::from(world_lut[usize::from(tier & 0x0F)]);
            [p[0], y + crate::coplanar_draws::GROUND_SINK, p[2]]
        })
        .collect()
}

/// The tile `(col, row)` of each heightfield vertex's cell: read off each
/// quad's lowest vertex (the builder places it at `(col * 128, _, row *
/// 128)` and gives every cell its own four corners), `None` for a vertex no
/// quad references.
pub fn vertex_cells(hf: &WalkHeightfield) -> Vec<Option<(i32, i32)>> {
    let mut out = vec![None; hf.positions.len()];
    for quad in hf.indices.chunks(6) {
        let Some(&base) = quad.iter().min() else {
            continue;
        };
        let Some(p) = hf.positions.get(base as usize) else {
            continue;
        };
        let cell = ((p[0] / 128.0).floor() as i32, (p[2] / 128.0).floor() as i32);
        for &i in quad {
            if let Some(c) = out.get_mut(i as usize) {
                *c = Some(cell);
            }
        }
    }
    out
}

/// [`live_render_positions`] with a ladder **per cell**: vertex `i` resolves
/// through `lut_of(cells[i])` ([`vertex_cells`]). A whole-map view draws
/// every room at once, and a scene whose rooms each install their own ladder
/// (`concnow`'s system script re-installs it per region) shows each room on
/// the ladder it would hold with the player standing in it. A vertex with no
/// cell takes `lut_of(None)`.
pub fn live_render_positions_by_cell<'a>(
    hf: &WalkHeightfield,
    cells: &[Option<(i32, i32)>],
    lut_of: impl Fn(Option<(i32, i32)>) -> &'a [i16; 16],
) -> Vec<[f32; 3]> {
    if hf.corner_tiers.len() != hf.positions.len() {
        return render_positions(hf);
    }
    hf.positions
        .iter()
        .zip(&hf.corner_tiers)
        .enumerate()
        .map(|(i, (p, &tier))| {
            let lut = lut_of(cells.get(i).copied().flatten());
            let y = f32::from(lut[usize::from(tier & 0x0F)]);
            [p[0], y + crate::coplanar_draws::GROUND_SINK, p[2]]
        })
        .collect()
}

/// The heightfield's triangle indices as drawn: every triangle reversed
/// (`[a, b, c]` -> `[a, c, b]`) onto the scene TMDs' winding parity. A
/// trailing partial triangle, which a well-formed grid never has, is kept
/// as-is.
pub fn render_indices(hf: &WalkHeightfield) -> Vec<u32> {
    let mut out = hf.indices.clone();
    for tri in out.as_chunks_mut::<3>().0 {
        tri.swap(1, 2);
    }
    out
}

/// The per-vertex flat-depth references both hosts upload beside the ground
/// mesh: [`legaia_engine_field::overworld_draw_order::ground_flat_refs`] over the drawn
/// `positions` (same vertex order as `hf`), plus the field ground pass's
/// **far-bucket** marker.
///
/// Retail's field ground pass (`FUN_801F6D48`, PROT 0900) links a cell
/// without the object-grid sort bit ([`WalkHeightfield::far_bucket`]) into
/// the ordering table's fixed far bucket, which the GPU draws first: every
/// other primitive in the frame paints over it, nearer or not. A depth buffer
/// reproduces that for a **flat** cell - nothing can stand behind a floor and
/// in front of it at once - but not for a **sloped** one. A far-bucket cell
/// whose corners sit on different floor tiers rises between them, and where
/// the tiers are a cliff apart it is a near-vertical sheet of ground texture
/// that retail never shows: the cliff mesh in front of it paints over it. A
/// depth buffer draws it in front of that cliff instead (`town01`'s cell
/// `(30, 38)`, a 384-unit rise against the overhang by the plateau's cave
/// mouth, read as a stray sliver on every host).
///
/// So a sloped far-bucket cell carries the marker - its `x0` / `x1` pair
/// **swapped** (`x0 > x1`; the overworld key reads `x1 <= x0` as "no flat
/// depth", so the two uses cannot collide) - and the hosts' ground shaders
/// push the marked cell's depth into a thin slice behind every other draw
/// (`FIELD_FAR_BUCKET_DEPTH_SCALE` in `engine-render`, the GLSL twin in
/// `site/js/webgl-shaders.js`), keeping its own per-pixel order inside the
/// slice. A **flat** far-bucket cell carries its own marker - the `z0` /
/// `z1` pair swapped - and goes into the same slice. A flat cell needs it as
/// much as a sloped one: a decal authored on or under the floor plane draws
/// over retail's far bucket wherever it lies, and the subtractive wall-base
/// shadow strips of `conc` / `conc2` / `conc3` / `concnow` / `urudre2` (CLUT
/// `0x7F84`, tpage `0x5F`) lie six units **below** it. A push of half a
/// percent of the cell's depth, which `doman`'s strips (a tenth of a unit
/// above the sunk ground) clear, left every one of those strips under the
/// floor in `conc_field_card_boot`.
///
/// An unmarked cell (one with the sort bit) keeps its corners as they are,
/// and the shaders draw it at one depth, its ordering-table bucket
/// `(max SZ >> 5) + 2` over every corner but `(x0, z0)`, which the emitter does
/// not compare (`field_sorted_cell_depth` in `engine-render`,
/// `fieldSortedCellDepth` on the page), so a mesh sunk below a raised floor
/// tier paints over it as retail's ordering table lets it.
///
/// REF: FUN_801F6D48
pub fn flat_refs(hf: &WalkHeightfield, positions: &[[f32; 3]]) -> Vec<[f32; 8]> {
    let mut refs = legaia_engine_field::overworld_draw_order::ground_flat_refs(positions);
    if hf.far_bucket.len() != positions.len() {
        return refs;
    }
    for ((cell, far), out) in positions
        .as_chunks::<4>()
        .0
        .iter()
        .zip(hf.far_bucket.as_chunks::<4>().0)
        .zip(refs.as_chunks_mut::<4>().0)
    {
        if !far[0] {
            continue;
        }
        // Sloped: the x pair swaps (the slice behind every draw). Flat: the
        // z pair swaps (a slight push back, so a decal lying on the floor -
        // `doman`'s baked shadow strips - paints over it as retail's far
        // bucket lets it, instead of tying it to the float rounding).
        let flat = cell.iter().all(|p| p[1] == cell[0][1]);
        for r in out.iter_mut() {
            if flat {
                r.swap(1, 3);
            } else {
                r.swap(0, 2);
            }
        }
    }
    refs
}

/// How far below a ground cell the hosts' depth test takes the floor while
/// the camera stands off retail's vantage, in world units
/// ([`dropped_floor_w`]).
///
/// The far bucket and the sorted-cell bucket ([`flat_refs`]) reproduce
/// retail's ordering table, which is only faithful under retail's own
/// camera. They let anything not in the bucket paint over the floor -
/// nearer or not - and retail's scenes hide meshes below the floor plane
/// that its steep follow camera only ever sees as slivers at their seams. A
/// camera swung, tilted toward the horizon or pulled back sees those buried
/// faces whole, painted over the ground: in `town01` a green-brick
/// triangle buried more than eight units under the path south of the garden
/// fence shows on the path from a swung camera.
///
/// So off retail's vantage a bucketed cell is depth-tested as the level
/// plane this far beyond it, along each pixel's own ray: the floor still
/// yields to a decal authored on or just under it (`conc`'s wall-base shadow
/// strips, six units down), and hides what is buried deeper.
///
/// A **flat** cell - far-bucket or sorted - takes the plane this far below
/// itself. A **sloped far-bucket** cell takes the plane this far beyond the
/// corner farthest from the eye ([`dropped_floor_ref`]): it cannot keep the
/// far slice once the flat cells around it have left it, or every flat cell
/// and mesh behind it paints over it - `town01`'s plateau cell `(32, 23)`,
/// a 32-unit ramp, drew the beach 192 units below it and the beach's rock
/// pile through the plateau as a pale quad with a dark hole wherever the
/// camera looked past it toward the sea. The level plane also keeps what the
/// slice was for: a cell rising a cliff's height between tiers (`(30, 38)`)
/// is tested as its foot's floor, so the cliff face recessed behind it still
/// paints over it. A **sloped sorted** cell keeps its per-pixel depth.
pub const FREE_VANTAGE_FLOOR_DROP: f32 = 8.0;

/// The height a ground cell's dropped plane is measured from: of its four
/// corner heights `corners` (`[y00, y10, y01, y11]`, the frame
/// [`render_positions`] draws in), the one farthest from the eye's height
/// `eye_y` - the lowest corner for an eye above the cell. A flat cell's is
/// its own height.
pub fn dropped_floor_ref(eye_y: f32, corners: [f32; 4]) -> f32 {
    let lo = corners.iter().copied().fold(f32::MAX, f32::min);
    let hi = corners.iter().copied().fold(f32::MIN, f32::max);
    if (hi - eye_y).abs() > (lo - eye_y).abs() {
        hi
    } else {
        lo
    }
}

/// The view depth at which the ray through a ground vertex meets the level
/// plane `drop` units beyond the cell's reference height `floor_y`
/// ([`dropped_floor_ref`]), given the depth `w` at which it meets the vertex
/// itself, the eye's height `eye_y` and the vertex's `vertex_y`. Along the ray
/// the height changes linearly, so the plane lies `(h + drop) / d` times as
/// far as the vertex, `h` the eye's distance from `floor_y` and `d` the
/// vertex's from the eye's height, toward the plane; on a flat cell `d = h`
/// and the factor is `(h + drop) / h`. A vertex level with or past the eye's
/// height (a ray that never descends to the plane) takes the factor at a
/// one-unit `d`, which puts it at the back of the frame.
///
/// A plane is affine in `1 / w` across the screen, so a vertex stage that
/// writes this per corner interpolates the plane exactly. The hosts' ground
/// shaders are the GPU twins (`field_dropped_floor_depth` in
/// `engine-render`, `fieldDroppedFloorScale` on the play page), which recover
/// the eye from the draw's own matrix.
///
/// Two cells whose reference corners lie on one level - the near and the far
/// side of a rise - have one plane between them, and wherever the camera sees
/// both on one ray their depths would tie and the rounding pick between them.
/// So a [`FREE_VANTAGE_FLOOR_OWN`] share of the inverse depth stays the
/// vertex's own, which puts the nearer cell in front. The sum is still affine
/// in `1 / w`.
pub fn dropped_floor_w(w: f32, eye_y: f32, vertex_y: f32, floor_y: f32, drop: f32) -> f32 {
    let plane = dropped_plane_w(w, eye_y, vertex_y, floor_y, drop);
    1.0 / ((1.0 - FREE_VANTAGE_FLOOR_OWN) / plane + FREE_VANTAGE_FLOOR_OWN / w)
}

/// The share of a dropped cell's inverse depth that stays its own
/// ([`dropped_floor_w`]): far under what would take back the drop, and far
/// over what a depth buffer rounds off.
pub const FREE_VANTAGE_FLOOR_OWN: f32 = 1.0 / 512.0;

/// The plane's own depth along the ray, the larger part of
/// [`dropped_floor_w`].
pub fn dropped_plane_w(w: f32, eye_y: f32, vertex_y: f32, floor_y: f32, drop: f32) -> f32 {
    let toward = if floor_y > eye_y {
        1.0
    } else if floor_y < eye_y {
        -1.0
    } else {
        0.0
    };
    let h = (floor_y - eye_y).abs();
    w * (h + drop) / (toward * (vertex_y - eye_y)).max(1.0)
}

/// Whether [`flat_refs`] marked this vertex's cell as a sloped far-bucket
/// cell (its `x0` / `x1` pair swapped).
pub fn is_far_bucket_ref(r: &[f32; 8]) -> bool {
    r[0] > r[2]
}

/// Whether [`flat_refs`] marked this vertex's cell as a **flat** far-bucket
/// cell (its `z0` / `z1` pair swapped).
pub fn is_flat_far_bucket_ref(r: &[f32; 8]) -> bool {
    r[1] > r[3]
}

/// The ground map's side, in cells.
const GROUND_SIDE: i32 = 0x80;

/// Where ground cell `(col, row)` stands in a map-sized table, `None` off the
/// map.
fn cell_slot((col, row): (i32, i32)) -> Option<usize> {
    ((0..GROUND_SIDE).contains(&col) && (0..GROUND_SIDE).contains(&row))
        .then_some((row * GROUND_SIDE + col) as usize)
}

/// What [`crop_indices`] knows of a ground cell under a widescreen guard.
#[derive(Clone, Copy, PartialEq, Eq)]
enum RunCell {
    /// The map has no quad for it.
    Bare,
    /// Its quad does not draw.
    Hidden,
    /// Its quad draws; whether a run carries it is not answered yet.
    Drawn,
    /// Every cell from it to the 4:3 window draws, or one does not.
    OnRun,
    OffRun,
}

/// Whether every cell from drawn `cell` to the 4:3 window, on each axis it
/// lies outside of, draws ([`crop_indices`]); `grid` keeps the answers found.
fn on_a_run(
    cells: &crate::field_view_window::ViewCells,
    grid: &mut [RunCell],
    cell: (i32, i32),
) -> bool {
    let Some(slot) = cell_slot(cell) else {
        return true;
    };
    match grid[slot] {
        RunCell::OnRun => return true,
        RunCell::Hidden | RunCell::OffRun => return false,
        RunCell::Bare | RunCell::Drawn => {}
    }
    let run = cells
        .ground_toward_window(cell.0, cell.1)
        .into_iter()
        .flatten()
        .all(|n| on_a_run(cells, grid, n));
    grid[slot] = if run { RunCell::OnRun } else { RunCell::OffRun };
    run
}

/// Crop an already-built ground index list to this frame's visible cells: keep
/// each quad (six indices, as [`render_indices`] or the builder emits them)
/// whose cell the ground emitters visit
/// ([`crate::field_view_window::ViewCells::ground_visible`]). The cell is read
/// back off the quad's lowest vertex, which the builder places at
/// `(col * 128, _, row * 128)` - X and Z survive the sink untouched, so the
/// same call serves [`render_positions`]. `cells = None` returns the list
/// whole.
///
/// Both hosts upload the result as the ground's index buffer whenever
/// [`crate::field_view_window::ViewCells::stamp`] moves.
pub fn crop_indices(
    positions: &[[f32; 3]],
    indices: &[u32],
    cells: Option<&crate::field_view_window::ViewCells>,
) -> Vec<u32> {
    let Some(cells) = cells else {
        return indices.to_vec();
    };
    // Under a widescreen guard, each cell with a quad and whether it draws:
    // a grown one draws only on an unbroken run of drawn cells from the 4:3
    // window ([`crate::field_view_window::ViewCells::ground_toward_window`]).
    // Level floor needs no run: it stands behind what is left out, and
    // cannot hang over it as a cliff face does. A cell the map has no quad
    // for breaks no run. The list is cropped again
    // on every frame the camera moves, so the cells stand in a flat table.
    let guarded = cells.column.is_some();
    let mut grid = if guarded {
        vec![RunCell::Bare; (GROUND_SIDE * GROUND_SIDE) as usize]
    } else {
        Vec::new()
    };
    let mut out = Vec::with_capacity(indices.len());
    let mut kept: Vec<((i32, i32), &[u32])> = Vec::new();
    for quad in indices.chunks(6) {
        let Some(&base) = quad.iter().min() else {
            continue;
        };
        let Some(p) = positions.get(base as usize) else {
            continue;
        };
        let col = (p[0] / 128.0).floor() as i32;
        let row = (p[2] / 128.0).floor() as i32;
        let mut corners = [[0.0f32; 3]; 6];
        let mut n = 0;
        for p in quad.iter().filter_map(|&i| positions.get(i as usize)) {
            corners[n] = *p;
            n += 1;
        }
        let drawn = cells.ground_quad_visible(col, row, &corners[..n]);
        if !guarded {
            if drawn {
                out.extend_from_slice(quad);
            }
            continue;
        }
        if let Some(slot) = cell_slot((col, row)) {
            grid[slot] = if drawn && crate::field_view_window::level_cell(&corners[..n]) {
                RunCell::OnRun
            } else if drawn {
                RunCell::Drawn
            } else {
                RunCell::Hidden
            };
        }
        if drawn {
            kept.push(((col, row), quad));
        }
    }
    for (cell, quad) in kept {
        if on_a_run(cells, &mut grid, cell) {
            out.extend_from_slice(quad);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn grid() -> WalkHeightfield {
        WalkHeightfield {
            aprons: Vec::new(),
            positions: vec![
                [0.0, 0.0, 0.0],
                [128.0, 0.0, 0.0],
                [0.0, -32.0, 128.0],
                [128.0, -32.0, 128.0],
            ],
            tile_ids: vec![0; 4],
            uvs: vec![[0, 0]; 4],
            cba_tsb: vec![[0, 0]; 4],
            colors: vec![legaia_scene_formats::field_objects::GROUND_PRIM_COLOR; 4],
            indices: vec![0, 1, 2, 1, 3, 2],
            corner_tiers: vec![0, 0, 1, 1],
            far_bucket: Vec::new(),
        }
    }

    #[test]
    fn live_positions_follow_the_ladder_per_vertex() {
        let hf = grid();
        // The MAN ladder the grid was built from (tier 1 = 32 up), as the
        // scratchpad holds it: negated.
        let mut lut = [0i16; 16];
        lut[1] = -32;
        assert_eq!(live_render_positions(&hf, &lut), render_positions(&hf));
        // The script swells tier 1 to 80 up: only the tier-1 corners move.
        lut[1] = -80;
        let live = live_render_positions(&hf, &lut);
        let sink = crate::coplanar_draws::GROUND_SINK;
        assert_eq!(live[0][1], sink);
        assert_eq!(live[1][1], sink);
        assert_eq!(live[2][1], -80.0 + sink);
        assert_eq!(live[3][1], -80.0 + sink);
        assert_eq!(live[2][0], 0.0);
        assert_eq!(live[2][2], 128.0);
    }

    #[test]
    fn every_triangle_is_reversed_and_keeps_its_vertices() {
        let hf = grid();
        assert_eq!(render_indices(&hf), vec![0, 2, 1, 1, 2, 3]);
    }

    #[test]
    fn positions_sink_by_the_shared_constant() {
        let hf = grid();
        let pos = render_positions(&hf);
        assert_eq!(pos.len(), hf.positions.len());
        for (a, b) in pos.iter().zip(&hf.positions) {
            assert_eq!(a[0], b[0]);
            assert_eq!(a[1], b[1] + crate::coplanar_draws::GROUND_SINK);
            assert_eq!(a[2], b[2]);
        }
    }

    #[test]
    fn crop_keeps_only_the_quads_the_ground_emitter_visits() {
        // Two cells: (0, 2) and (5, 2).
        let mut positions = Vec::new();
        for col in [0.0f32, 5.0] {
            let (x, z) = (col * 128.0, 256.0);
            positions.extend([
                [x, 0.0, z],
                [x + 128.0, 0.0, z],
                [x, 0.0, z + 128.0],
                [x + 128.0, 0.0, z + 128.0],
            ]);
        }
        let indices = vec![0, 2, 1, 1, 2, 3, 4, 6, 5, 5, 6, 7];
        assert_eq!(crop_indices(&positions, &indices, None), indices);
        let view = legaia_engine_field::camera::FieldCullView {
            // Focus tile (4, 3) with a (-2, 0, 4, 2) window: first cell
            // (2, 3), so the ground walks columns 2..=7 by rows 2..=3.
            focus_stored: [-(4 * 128), -(3 * 128)],
            attr_box: [0, 0, 127, 127],
            window: [-2, 0, 4, 2],
        };
        let cells = crate::field_view_window::view_cells(&view);
        assert_eq!(cells.first, [2, 3]);
        assert_eq!(
            crop_indices(&positions, &indices, Some(&cells)),
            vec![4, 6, 5, 5, 6, 7]
        );
    }

    #[test]
    fn far_bucket_cells_carry_the_slope_or_the_flat_marker() {
        // `grid()` is one sloped cell (two corners 32 up).
        let mut hf = grid();
        let pos = render_positions(&hf);
        let overworld = legaia_engine_field::overworld_draw_order::ground_flat_refs(&pos);
        // No far-bucket data (an overworld / older build): the overworld refs.
        assert_eq!(flat_refs(&hf, &pos), overworld);
        // Depth-sorted cell: unmarked.
        hf.far_bucket = vec![false; 4];
        assert!(flat_refs(&hf, &pos).iter().all(|r| !is_far_bucket_ref(r)));
        // Far-bucket and sloped: every vertex marked, x pair swapped.
        hf.far_bucket = vec![true; 4];
        let refs = flat_refs(&hf, &pos);
        assert!(refs.iter().all(is_far_bucket_ref));
        assert_eq!(refs[0][0], overworld[0][2]);
        assert_eq!(refs[0][2], overworld[0][0]);
        assert_eq!(refs[0][1..2], overworld[0][1..2]);
        assert_eq!(refs[0][3..], overworld[0][3..]);
        assert!(refs.iter().all(|r| !is_flat_far_bucket_ref(r)));
        // Far-bucket but flat: not the slice, the slight push - z pair
        // swapped, x pair kept.
        for p in &mut hf.positions {
            p[1] = 0.0;
        }
        let pos = render_positions(&hf);
        let refs = flat_refs(&hf, &pos);
        assert!(refs.iter().all(|r| !is_far_bucket_ref(r)));
        assert!(refs.iter().all(is_flat_far_bucket_ref));
        // Depth-sorted and flat: neither.
        hf.far_bucket = vec![false; 4];
        assert!(
            flat_refs(&hf, &pos)
                .iter()
                .all(|r| !is_flat_far_bucket_ref(r))
        );
    }

    /// The dropped plane is met along the same ray: a camera `h` above a
    /// flat floor reaches the plane `drop` lower `(h + drop) / h` times as
    /// deep, from either side, and a decal six units under the floor stays in
    /// front of it.
    #[test]
    fn dropped_floor_is_the_parallel_plane_along_the_ray() {
        let w = 1000.0;
        let flat = |eye: f32, drop: f32| dropped_plane_w(w, eye, 0.0, 0.0, drop);
        assert_eq!(flat(-500.0, 0.0), w);
        assert_eq!(flat(-500.0, 50.0), 1100.0);
        assert_eq!(flat(500.0, 50.0), 1100.0);
        // A decal six units under the floor, on the same ray, is nearer than
        // the dropped plane; a mesh buried twelve units is behind it.
        let drop = FREE_VANTAGE_FLOOR_DROP;
        let at = |depth: f32| flat(-300.0, depth);
        assert!(at(6.0) < at(drop));
        assert!(at(12.0) > at(drop));
        // An eye level with the floor does not divide by zero.
        assert!(flat(0.0, drop).is_finite());
    }

    /// A sloped cell's plane hangs off the corner farthest from the eye, and
    /// each vertex meets it along its own ray: the ray from an eye 300 above
    /// the low corner through a vertex 32 higher descends `300 - 32` to the
    /// vertex and `300 + 8` to the plane. A vertex above the eye never meets
    /// it and goes to the back.
    #[test]
    fn a_sloped_cell_meets_the_level_plane_beyond_its_far_corner() {
        // Retail Y-down: the eye at -300 is above a cell whose corners sit at
        // 0 (low) and -32 (high).
        let corners = [0.0, 0.0, -32.0, 0.0];
        assert_eq!(dropped_floor_ref(-300.0, corners), 0.0);
        assert_eq!(dropped_floor_ref(300.0, corners), -32.0);
        let w = 1000.0;
        let drop = FREE_VANTAGE_FLOOR_DROP;
        let low = dropped_plane_w(w, -300.0, 0.0, 0.0, drop);
        let high = dropped_plane_w(w, -300.0, -32.0, 0.0, drop);
        assert_eq!(low, w * 308.0 / 300.0);
        assert_eq!(high, w * 308.0 / 268.0);
        // Over a flat cell the two rules agree.
        assert_eq!(
            dropped_plane_w(w, -300.0, 0.0, dropped_floor_ref(-300.0, [0.0; 4]), drop),
            low
        );
        // A cliff-high vertex above the eye goes to the back.
        assert!(dropped_plane_w(w, -300.0, -384.0, 0.0, drop) > 100.0 * w);
        assert!(dropped_floor_w(w, -300.0, -384.0, 0.0, drop) > 100.0 * w);
    }

    /// The near and the far side of a rise hang off one level, so along one
    /// ray their planes are the same plane: the nearer side stands in front,
    /// by more than a depth buffer rounds off, and the drop keeps its hold on
    /// a decal and a buried mesh.
    #[test]
    fn the_near_side_of_a_rise_stands_in_front_of_the_far_side() {
        let drop = FREE_VANTAGE_FLOOR_DROP;
        // One ray from an eye 300 above the floor, falling 1 in 4: it meets
        // the near side 40 above the floor and the far side 10 above it.
        let depth = |height: f32| (300.0 - height) * 4.0;
        let near = dropped_floor_w(depth(40.0), -300.0, -40.0, 0.0, drop);
        let far = dropped_floor_w(depth(10.0), -300.0, -10.0, 0.0, drop);
        let plane = |h: f32| dropped_plane_w(depth(h), -300.0, -h, 0.0, drop);
        assert!((plane(40.0) - plane(10.0)).abs() < 1e-3, "one plane");
        assert!(far - near > 1e-4 * near, "{near} against {far}");
        let floor = dropped_floor_w(1000.0, -300.0, 0.0, 0.0, drop);
        assert!(floor > dropped_plane_w(1000.0, -300.0, 0.0, 0.0, 7.0));
        assert!(floor < dropped_plane_w(1000.0, -300.0, 0.0, 0.0, 9.0));
    }
}
