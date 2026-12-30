//! The VRAM-textured mesh shader: PSX texture fetch from the software VRAM, CLUT decode and the blend passes.

/// VRAM-mesh shader: faithful PSX texture lookup + retail's lighting.
///
/// Each vertex carries `(u, v, cba, tsb)` and the prim's baked colour word
/// alongside its position. The fragment shader computes, per-fragment:
///   * texture-page origin from `tsb` (`tpage_x = (tsb & 0xF) * 64`,
///     `tpage_y = ((tsb >> 4) & 1) * 256`),
///   * pixel-format from `tsb` bits 7..8 (0 = 4bpp, 1 = 8bpp, 2 = 15bpp),
///   * for 4/8 bpp, indexes into the in-VRAM CLUT at
///     `(cba & 0x3F) * 16, (cba >> 6) & 0x1FF`,
///   * decodes the resulting BGR555 + STP word to RGBA,
///   * modulates it by the prim colour, then applies the GTE depth cue.
///
/// **Lighting.** Retail's two TMD renderers (`FUN_8002735c` and its
/// light-source sibling `FUN_80029888`) run exactly one GTE colour op between
/// them - `DPCS` (`cop2 0x780010`, depth cue). Neither ever issues `NCDS` /
/// `NCS` / `NCCS`, so there is no runtime light source on the field path: the
/// lighting is *baked into the TMD's colour words* and applied by the GPU's
/// texture blend, `texel * colour / 128`. `0x80` is neutral, below darkens,
/// above brightens (to nearly 2x). See [`psx_modulate`] and
/// [`crate::renderer::Renderer::set_depth_cue`].
pub(crate) const VRAM_MESH_SHADER_SRC: &str = concat!(
    r#"
struct MeshUniforms {
    mvp: mat4x4<f32>,
    // GTE depth cue: (far_r, far_g, far_b, ir0), all 0..1. ir0 = 0 = identity.
    depth_cue: vec4<f32>,
    // (viewport_w, viewport_h, snap_enable, dither_enable)
    psx_params: vec4<f32>,
    // GP0(0xE2) "Texture Window setting":
    //   .x = mask_x  (in 8-pixel steps, 0..31)
    //   .y = mask_y  (in 8-pixel steps, 0..31)
    //   .z = offset_x (in 8-pixel steps, 0..31)
    //   .w = offset_y (in 8-pixel steps, 0..31)
    // No-op when all four are zero (Legaia's default; the register only
    // gets written by some effect / scene-init scripts in retail).
    tex_window: vec4<u32>,
    // Full-scene colour grade (gold_rgb, strength). strength 0 = identity.
    grade: vec4<f32>,
    // Render flags. .x = backface cull mode: 0 = draw both sides,
    // 1 = discard back-facing fragments, 2 = discard front-facing.
    // (Retail GTE NCLIP winding rejection as a fragment discard.)
    flags: vec4<f32>,
    // Opt-in dynamic-lighting enhancement (see `dyn_light` in the prelude).
    // `.xyz` = direction TOWARD the light (mesh model space), `.w` = enable
    // (0.0 = off = retail-identical, the default).
    light_dir: vec4<f32>,
    // `.xyz` = warm light tint applied to the diffuse + pool terms,
    // `.w` = ambient floor.
    light_color: vec4<f32>,
    // View-depth IR0 ramp for the per-render-node depth cue (see
    // `cue_ramp_ir0` in the prelude): (near_z, inv_range, max_ir0, enable).
    // enable 0 (the default) = constant `depth_cue.a` (identity when 0).
    cue_ramp: vec4<f32>,
    // Prologue palette-collapse grade (see `palette_law_word` in the
    // prelude): .xyz = the global screen tint (neutral 1,1,1), .w = enable.
    // When enabled the textured/colour paths collapse texels + packet
    // colours to gold instead of the `apply_grade` multiply, and the
    // view-depth cue ramp is inert (the capture shows no node carries a
    // depth cue during the prologue).
    palette: vec4<f32>,
    // The draw's model (mesh -> world) matrix as its three affine rows,
    // staged by the renderer as `view_proj^-1 * mvp` when a scene camera
    // is registered (identity otherwise). Row form keeps the struct at one
    // 256-byte dynamic-offset slot. Only the per-scene point-light layer
    // reads it - it shades and shadow-tests in world space.
    model_r0: vec4<f32>,
    model_r1: vec4<f32>,
    model_r2: vec4<f32>,
};
@group(0) @binding(0) var<uniform> u: MeshUniforms;
@group(1) @binding(0) var t_vram: texture_2d<u32>;

struct VsOut {
    @builtin(position) clip_pos: vec4<f32>,
    @location(0) world_pos: vec3<f32>,
    // PSX hardware does affine (linear-in-screen-space) UV interpolation,
    // not perspective-correct. WGSL's `@interpolate(linear)` gives exactly
    // that. The float UV is converted to integer texel coordinates in the
    // fragment shader.
    @location(1) @interpolate(linear) uv_affine: vec2<f32>,
    @location(2) @interpolate(flat) cba_tsb: vec2<u32>,
    @location(3) normal: vec3<f32>,
    // Baked prim colour (raw 0..255 bytes). Gouraud prims carry one word per
    // corner, flat prims the same word on every corner - so interpolating is
    // correct for both. PSX gouraud interpolation is affine in screen space,
    // same as the UVs, hence `linear` rather than the default perspective.
    @location(4) @interpolate(linear) prim_color: vec3<f32>,
    // World-space position (`u.model * position`) for the per-scene
    // point-light layer.
    @location(5) world_w: vec3<f32>,
    // The vertex's corner of its primitive, one-hot over the record's four
    // corners (`prim_corner_weight`): interpolated, the fragment's
    // barycentric weights, which keep PSX mode's texel row inside the
    // primitive (`psx_sample_uv`). All ones on a vertex with no single owner.
    @location(6) @interpolate(linear) prim_bary: vec4<f32>,
    // A quad's four corners for PCSX-Redux's quad walk (`quad_walk_uv`, an
    // instrument): snapped stage X, stage Y, then each corner's U and V.
    // `quad_u.x < 0` when the fragment's primitive is no such quad.
    @location(7) @interpolate(flat) quad_x: vec4<f32>,
    @location(8) @interpolate(flat) quad_y: vec4<f32>,
    @location(9) @interpolate(flat) quad_u: vec4<f32>,
    @location(10) @interpolate(flat) quad_v: vec4<f32>,
    // How many of `quad_x` / `quad_y` are the primitive's own corners: 3 or 4
    // on the native target, 0 when the vertex names no single primitive.
    @location(11) @interpolate(flat) prim_n: u32,
    // The battle ground diagnostic's channel (`ground_diag_mode`): a vertex
    // stage value from the provoking vertex, which the fragment's raw view
    // (bit 256) draws. Part of the Adreno vertex-stage structure (`vs_main`).
    @location(12) @interpolate(flat) prim_color_flat: vec3<f32>,
    // `x`: the overworld's winding verdict on the unbent corners
    // (`overworld_unbent_winding`): `WOUND_KEPT` skips the fragment stage's
    // own test; bit `QUAD_C_STAGED` above it when `yzw` hold a split quad's
    // four corner colours (`split_quad_corner_colours`). One location: the
    // stage has no other free (`max_inter_stage_shader_variables`).
    @location(13) @interpolate(flat) wound: vec4<u32>,
};

const QUAD_C_STAGED: u32 = 0x100u;
// Bit of the same word: the primitive's halves are drawn apart (`pcsx_halves_apart`).
const QUAD_HALVES_APART: u32 = 0x200u;
// `wound.x` bit: the quad's lone corners `v0` and `v3` are one vertex, so none of
// its vertices carries the last corner's weight (`prim_corner_weight`).
const QUAD_LONE_CORNERS_ONE: u32 = 0x400u;

// `z = a * w + b` of `m`'s depth row over its `w` row, read the way
// `legaia_engine_field::overworld_draw_order::depth_affine` reads it: the
// column with the largest `w` weight gives `a`, the translation column `b`.
fn depth_affine(m: mat4x4<f32>) -> vec2<f32> {
    var col = m[2];
    if (abs(m[0].w) > abs(col.w) && abs(m[0].w) >= abs(m[1].w)) {
        col = m[0];
    } else if (abs(m[1].w) > abs(col.w)) {
        col = m[1];
    }
    var a = 0.0;
    if (abs(col.w) > 1.0e-7) {
        a = col.z / col.w;
    }
    return vec2<f32>(a, m[3].z - a * m[3].w);
}

// The `SZ` of a walk-ground cell's corner: the GTE's own where the draw holds
// its registers (`gte_eye_point`), else the clip `w` in its units. `y` is the
// mesh's height, `GROUND_SINK` under the authored one.
fn ground_corner_sz(x: f32, y: f32, z: f32, sz_scale: f32) -> i32 {
    if (u.psx_params.z >= 0.5 && gte_focus_word().w >= 0.5) {
        return clamp(i32(gte_eye_point(vec3<f32>(x, y - GROUND_SINK, z), true).z), 0, 0xFFFF);
    }
    return clamp(i32(round((u.mvp * vec4<f32>(x, y, z, 1.0)).w * sz_scale)), 0, 0xFFFF);
}

// The overworld continent's flat bucket depth
// (`legaia_engine_field::overworld_draw_order`): retail links each ground
// cell (`FUN_801F89B8`) at `(max corner SZ >> 5) + 14` of the one ordering
// table the fog sheets link into, so the whole cell draws at that bucket's
// depth. `fa` / `fb` are the cell's `[x0, z0, x1, z1]` / `[y00, y10, y01,
// y11]` (zero on every other mesh, which keeps its per-pixel depth); the
// bucket's representative `SZ` is `32 k + 32`, taken back to this matrix's
// `w` through the frame's `clip.w`-to-`SZ` factor and to normalised depth
// through its depth row. Off the overworld (`sz_scale == 0`) nothing moves.
fn overworld_flat_depth(clip: vec4<f32>, fa: vec4<f32>, fb: vec4<f32>, sz_scale: f32) -> vec4<f32> {
    if (sz_scale <= 0.0 || fa.z <= fa.x || clip.w <= 0.0) {
        return clip;
    }
    let sz = max(
        max(ground_corner_sz(fa.x, fb.x, fa.y, sz_scale), ground_corner_sz(fa.z, fb.y, fa.y, sz_scale)),
        max(ground_corner_sz(fa.x, fb.z, fa.w, sz_scale), ground_corner_sz(fa.z, fb.w, fa.w, sz_scale)),
    );
    let bucket = (sz >> 5u) + 14;
    let rep_w = (f32(bucket) * 32.0 + 32.0) / sz_scale;
    let ab = depth_affine(u.mvp);
    let ndc = ab.x + ab.y / rep_w;
    return vec4<f32>(clip.x, clip.y, ndc * clip.w, clip.w);
}

// The field ground pass's far bucket (`legaia_engine_scene::field_ground::
// flat_refs`): retail links a field ground cell without the object-grid sort
// bit `0x8000` into the ordering table's fixed far bucket, so every other
// primitive paints over it. A sloped such cell is marked by a swapped x pair
// (`fa.x > fa.z`); its depth is pushed into the thin slice behind every other
// draw - reversed-Z, so scaling `z` toward 0 moves it toward the far plane
// while keeping the cell's own per-pixel order inside the slice. Off the
// field (`sz_scale > 0`, the overworld's key) and on every unmarked vertex
// nothing moves.
// A flat far-bucket cell (`fa.y > fa.w`, its z pair swapped) goes into the
// same slice: a decal authored under the floor plane (`conc`'s shadow strips,
// six units down) paints over it, as it does over retail's far bucket.
// Off retail's vantage (`ground_drop_param() > 0`) every far-bucket cell,
// flat or sloped, takes the dropped floor instead
// (`field_dropped_floor_depth`): a sloped one left in the slice behind flat
// cells that have left it would let them paint over it from behind.
// A frame drawn by entry (`gte_sat_params().z`) gives every cell of the
// bucket one depth, by its place in the emitter's walk: the rows and, in each,
// the columns upward, each packet linked ahead of the last (`FUN_801F6D48`, the
// loop at `0x801F6DE4..0x801F704C`), so the GPU paints the first cell on top,
// whether or not a later one is nearer. The depths are nearer than the clear
// and farther than any entry's, a sky at bucket 2001 included.
const FIELD_FAR_BUCKET_ENTRY_DEPTH: f32 = 1.0e-7;
const FIELD_FAR_BUCKET_DEPTH_SCALE: f32 = 0.001;
fn field_far_bucket_depth(clip: vec4<f32>, fa: vec4<f32>, fb: vec4<f32>, sz_scale: f32, py: f32) -> vec4<f32> {
    if (sz_scale > 0.0 || clip.w <= 0.0) {
        return clip;
    }
    if (fa.x > fa.z || fa.y > fa.w) {
        if (ground_drop_param() > 0.0) {
            return field_dropped_floor_depth(clip, fb, py);
        }
        let cell = min(fa.xy, fa.zw) / 128.0;
        let rank = clamp(cell.y * 128.0 + cell.x, 0.0, 16383.0) / 16384.0;
        let z = select(
            clip.z * FIELD_FAR_BUCKET_DEPTH_SCALE,
            (2.0 - rank) * FIELD_FAR_BUCKET_ENTRY_DEPTH * clip.w,
            gte_sat_params().z > 0.0,
        );
        return vec4<f32>(clip.x, clip.y, z, clip.w);
    }
    return clip;
}

// The eye of a projection `m`, in its object space: the point every one of
// the clip `x`, `y` and `w` rows maps to zero. `(0, 0, 0)` for a projection
// with no eye (an orthographic one).
fn eye_of_matrix(m: mat4x4<f32>) -> vec3<f32> {
    let r0 = vec4<f32>(m[0].x, m[1].x, m[2].x, m[3].x);
    let r1 = vec4<f32>(m[0].y, m[1].y, m[2].y, m[3].y);
    let r3 = vec4<f32>(m[0].w, m[1].w, m[2].w, m[3].w);
    let c13 = cross(r1.xyz, r3.xyz);
    let det = dot(r0.xyz, c13);
    if (abs(det) < 1.0e-20) {
        return vec3<f32>(0.0);
    }
    return -(r0.w * c13 + r1.w * cross(r3.xyz, r0.xyz) + r3.w * cross(r0.xyz, r1.xyz)) / det;
}

// The field ground off retail's vantage (`ground_drop_param()`, staged by
// `Renderer::set_field_ground_drop`): a bucketed cell is depth-tested as the
// level plane `drop` units beyond its corner farthest from the eye, along
// each pixel's own ray (`legaia_engine_scene::field_ground::dropped_floor_w` /
// `dropped_floor_ref`) - a decal on or just under the floor still paints over
// it, a mesh buried deeper stays hidden. `fb` holds the corners' heights, `py`
// the vertex's own. The ray from the eye through the vertex meets the plane
// `(h + drop) / d` times as deep, `h` the eye's distance from the reference
// corner and `d` the vertex's from the eye's height (`d = h` on a flat cell);
// a plane is affine in `1 / w` on screen, so the corners' depths
// interpolate it exactly. A share of the inverse depth stays the vertex's own
// (`FREE_VANTAGE_FLOOR_OWN`): the two sides of a rise have one plane between
// them, and the nearer one stands in front.
const FIELD_DROPPED_FLOOR_OWN: f32 = 0.001953125;
fn field_dropped_floor_depth(clip: vec4<f32>, fb: vec4<f32>, py: f32) -> vec4<f32> {
    let drop = ground_drop_param();
    if (drop <= 0.0 || clip.w <= 0.0) {
        return clip;
    }
    let e = eye_of_matrix(u.mvp).y;
    let lo = min(min(fb.x, fb.y), min(fb.z, fb.w));
    let hi = max(max(fb.x, fb.y), max(fb.z, fb.w));
    var floor_y = lo;
    if (abs(hi - e) > abs(lo - e)) {
        floor_y = hi;
    }
    let toward = sign(floor_y - e);
    let near = max(toward * (py - e), 1.0) / (abs(floor_y - e) + drop);
    let ab = depth_affine(u.mvp);
    let inv = mix(near, 1.0, FIELD_DROPPED_FLOOR_OWN);
    return vec4<f32>(clip.x, clip.y, ab.x * clip.w + ab.y * inv, clip.w);
}

// The field ground pass's sorted cells (`legaia_engine_scene::field_ground::
// flat_refs`, object-grid bit `0x8000` set): `FUN_801F6D48` links such a cell
// at `(max corner SZ >> 5) + 2` (`0x801F6FAC..0x801F6FE8`), two buckets
// behind its farthest corner, so the whole cell draws at that bucket's depth
// and every primitive whose own bucket is nearer paints over it - a rock or
// a post sunk below a raised floor tier shows its buried faces, as retail's
// ordering table draws them. `fa` / `fb` are the cell's `[x0, z0, x1, z1]` /
// `[y00, y10, y01, y11]` (an unmarked cell has `x0 < x1` and `z0 < z1`; every
// other mesh carries zeros and keeps its per-pixel depth). The field frame's
// `SZ` is `clip.w` times the base matrix's scale
// (`legaia_engine_field::camera::CUTSCENE_WORLD_SCALE`). Off the field
// (`sz_scale > 0`, the overworld's key) nothing moves. Off retail's vantage
// a flat cell's bucket gives way to the dropped floor
// (`field_dropped_floor_depth`), a sloped one's to its own per-pixel depth.
const FIELD_SZ_PER_W: f32 = 6.0;
fn field_sorted_cell_depth(clip: vec4<f32>, fa: vec4<f32>, fb: vec4<f32>, sz_scale: f32, py: f32) -> vec4<f32> {
    if (sz_scale > 0.0 || clip.w <= 0.0 || fa.z <= fa.x || fa.w <= fa.y) {
        return clip;
    }
    if (ground_drop_param() > 0.0) {
        if (fb.x != fb.y || fb.x != fb.z || fb.x != fb.w) {
            return clip;
        }
        return field_dropped_floor_depth(clip, fb, py);
    }
    // `SZ1..SZ3` past the last `RTPS`: the first corner, `(x0, z0)`, has left
    // the registers the emitter compares.
    let sz = max(
        ground_corner_sz(fa.z, fb.y, fa.y, FIELD_SZ_PER_W),
        max(ground_corner_sz(fa.x, fb.z, fa.w, FIELD_SZ_PER_W), ground_corner_sz(fa.z, fb.w, fa.w, FIELD_SZ_PER_W)),
    );
    let bucket = (sz >> 5u) + 2;
    // A frame drawn by entry (`gte_sat_params().z` its primitive count): the
    // ground pass links after the actor lists and the decoration sweep, so a
    // cell stands behind every mesh primitive of its entry (the last of them
    // at `1 - 0.5 / total`) and ahead of the fog sheets at its far edge.
    var place = 0.0;
    let total = gte_sat_params().z;
    if (total > 0.0) {
        place = 1.0 - 0.25 / total;
    }
    let rep_w = (f32(bucket) + place) * 32.0 / FIELD_SZ_PER_W;
    let ab = depth_affine(u.mvp);
    let ndc = ab.x + ab.y / rep_w;
    return vec4<f32>(clip.x, clip.y, ndc * clip.w, clip.w);
}

// The overworld continent's depth cue
// (`legaia_engine_field::overworld_ground_cue`): retail's ground emitter
// (`FUN_801F89B8`) runs each cell's packet colour through `DPCS` with
// `IR0 = max(SZ1 - 0x5000, 0) >> 3`, `SZ1` the depth of the cell's corner
// `(x1, z0)`, toward the far colour `0x1000` its caller sets with the literal
// `SetFarColor(0x100, 0x100, 0x100)` - one value per cell, since every
// vertex carries the same corners. Same gate as `overworld_flat_depth`.
fn overworld_ground_cue(color: vec3<f32>, fa: vec4<f32>, fb: vec4<f32>, sz_scale: f32) -> vec3<f32> {
    if (sz_scale <= 0.0 || fa.z <= fa.x) {
        return color;
    }
    // The map display's scale is `1` with a flag bit set
    // (`overworld_curvature::FLAT_TABLE_SCALE`); the cue steps a level every
    // `256` of `SZ`, so the flag's nine units at the survey camera's depth
    // would lift every cell standing just under a step.
    var cue_scale = sz_scale;
    if (cue_scale == 1.0 + 1.0 / 4096.0) {
        cue_scale = 1.0;
    }
    let sz1 = ground_corner_sz(fa.z, fb.y, fa.y, cue_scale);
    let ir0 = max(sz1 - 0x5000, 0) >> 3u;
    let base = vec3<i32>(color) << vec3<u32>(16u);
    let far = vec3<i32>(0x1000 << 12u);
    let ir = clamp((far - base) >> vec3<u32>(12u), vec3<i32>(-0x8000), vec3<i32>(0x7FFF));
    let mac = (base + ir * ir0) >> vec3<u32>(12u);
    return vec3<f32>(clamp(mac >> vec3<u32>(4u), vec3<i32>(0), vec3<i32>(255)));
}

@vertex
fn vs_main(
    @location(0) position: vec3<f32>,
    @location(1) uv_in: vec4<u32>,
    @location(2) cba_tsb_in: vec2<u32>,
    @location(3) normal_in: vec3<f32>,
    @location(4) color_in: vec4<u32>,
    @location(5) flat_a: vec4<f32>,
    @location(6) flat_b: vec4<f32>,
    @location(7) prim_c0: vec4<f32>,
    @location(8) prim_c1: vec3<f32>,
    @location(9) prim_c2: vec3<f32>,
    @location(10) prim_c3: vec3<f32>,
) -> VsOut {
    var out: VsOut;
    prim_links_at_mean = (cba_tsb_in.y & 0x4200u) == 0x4200u;
    var clip = mesh_vertex_clip(position, flat_a, flat_b, prim_c0, prim_c1, prim_c2, prim_c3);
    // PCSX-Redux's quad walk covers its chains' outline, which a folded quad's
    // console triangles do not (`quad_walk_outline_corner`): the vertex stands
    // at the corner whose slot it takes. The fragment's UV is the walk's.
    // Battle frames only (`sz_per_w` 1): on the field's culled passes the
    // stand-in opened holes the capture does not show (`concend` and `vozz`
    // door / card states), a law not yet read.
    if u.psx_params.z > 2.5 && prim_c0.w > 3.5 && normal_in.x >= 0.0 && (cba_tsb_in.y & 0x0400u) != 0u
        && gte_sat_params().x > 0.0 && gte_sat_params().x < 1.5 {
        let k = quad_corner_slot(position, prim_c0.xyz, prim_c1, prim_c2, prim_c3);
        let a = quad_corner_stage(prim_c0.xyz, false);
        let b = quad_corner_stage(prim_c1, false);
        let c = quad_corner_stage(prim_c2, false);
        let d = quad_corner_stage(prim_c3, false);
        if k >= 0 && min(min(a.z, b.z), min(c.z, d.z)) >= 0.0 {
            let j = quad_walk_outline_corner(
                k,
                vec4<f32>(a.x, b.x, c.x, d.x),
                vec4<f32>(a.y, b.y, c.y, d.y),
            );
            if j != k {
                let corners = array<vec3<f32>, 4>(prim_c0.xyz, prim_c1, prim_c2, prim_c3);
                clip = mesh_vertex_clip(corners[j], flat_a, flat_b, prim_c0, prim_c1, prim_c2, prim_c3);
            }
        }
    }
    // A walk-ground cell is a primitive of its own (`PRIM_GROUND_CELL`), which
    // the span test does not trim.
    let ground = any(flat_a != vec4<f32>(0.0));
    if ground && u.psx_params.z > 2.5 {
        // The same stand-in for a cell the walk takes whole, on every frame: a
        // cell is not judged per face (`winding_dropped`), so nothing opens.
        // The fragment reads the cell's UVs at the corners the host had
        // (`ground_cell_host_at`).
        let v = ground_cell_corners(flat_a, flat_b);
        let a = quad_corner_stage(v[0] - vec3<f32>(0.0, GROUND_SINK, 0.0), true);
        let b = quad_corner_stage(v[1] - vec3<f32>(0.0, GROUND_SINK, 0.0), true);
        let c = quad_corner_stage(v[2] - vec3<f32>(0.0, GROUND_SINK, 0.0), true);
        let d = quad_corner_stage(v[3] - vec3<f32>(0.0, GROUND_SINK, 0.0), true);
        let k = select(0, 1, position.x == v[1].x) + select(0, 2, position.z == v[2].z);
        if min(min(a.z, b.z), min(c.z, d.z)) >= 0.0 {
            let qx = vec4<f32>(a.x, b.x, c.x, d.x);
            let qy = vec4<f32>(a.y, b.y, c.y, d.y);
            let slots = ground_cell_walk_corners(qx, qy);
            if slots[k] != k {
                clip = mesh_vertex_clip(v[slots[k]], flat_a, flat_b, prim_c0, prim_c1, prim_c2, prim_c3);
            }
            if clip.w > 0.0 {
                let m = ground_cell_margin(slots, qx, qy, k);
                clip = vec4<f32>(
                    clip.x + m.x / psx_stage_w() * 2.0 * clip.w,
                    clip.y - m.y / PSX_STAGE_H * 2.0 * clip.w,
                    clip.zw,
                );
            }
        }
    }
    let apart = !ground && clip.w > 0.0
        && pcsx_halves_apart(prim_c0, prim_c1, prim_c2, prim_c3, cba_tsb_in.y, normal_in.x >= 0.0);
    if apart {
        let a = quad_corner_stage(prim_c0.xyz, false);
        let b = quad_corner_stage(prim_c1, false);
        let c = quad_corner_stage(prim_c2, false);
        let last = select(prim_c2, prim_c3, prim_c0.w > 3.5);
        let d = quad_corner_stage(last, false);
        let o = psx_stage_origin();
        let p = pcsx_half_corner(
            vec4<f32>(a.x, b.x, c.x, d.x) + o.x, vec4<f32>(a.y, b.y, c.y, d.y) + o.y,
            max(quad_corner_slot(position, prim_c0.xyz, prim_c1, prim_c2, last), 0),
        ) - o;
        // Its varyings are read back at these corners, so it stands where a
        // corner of the packet would.
        clip = psx_native_centre_stage(
            vec4<f32>(
                p.x / psx_stage_w() * 2.0 - 1.0, 1.0 - p.y / PSX_STAGE_H * 2.0, clip.z / clip.w, 1.0,
            ),
            u.psx_params.z,
        );
    } else if !ground {
        clip = pcsx_widened(clip, position, prim_c0, prim_c1, prim_c2, prim_c3);
    }
    // The same emulator's opaque flat triangle, whose spans no sample point
    // covers (`pcsx_tri_covers`): the three vertices cover the packet's box and
    // the fragment keeps the walk's pixels. A battle primitive has one depth.
    if pcsx_exact_spans() && prim_c0.w > 2.5 && prim_c0.w < 3.5 && normal_in.x >= 0.0
        && clip.w > 0.0 && !ground {
        let a = quad_corner_stage(prim_c0.xyz, false);
        let b = quad_corner_stage(prim_c1, false);
        let c = quad_corner_stage(prim_c2, false);
        var k = quad_corner_slot(position, prim_c0.xyz, prim_c1, prim_c2, prim_c2);
        if k >= 0 && min(a.z, min(b.z, c.z)) >= 0.0 {
            let lo = min(a.xy, min(b.xy, c.xy)) - vec2<f32>(1.0);
            let hi = max(a.xy, max(b.xy, c.xy)) + vec2<f32>(2.0);
            // Wound as the packet is.
            if k > 0 && quad_turn(a.xy, b.xy, c.xy) < 0.0 {
                k = 3 - k;
            }
            var at = lo;
            if k == 1 {
                at.x = 2.0 * hi.x - lo.x;
            } else if k == 2 {
                at.y = 2.0 * hi.y - lo.y;
            }
            clip = vec4<f32>(
                at.x / psx_stage_w() * 2.0 - 1.0, 1.0 - at.y / PSX_STAGE_H * 2.0, clip.z / clip.w, 1.0,
            );
        }
    }
    // The same emulator's outline-walked quad. Edge-on or folded, its walk fills
    // pixels neither of its triangles holds, so its four vertices cover the
    // packet's box, each pixel once, and the fragment keeps the walk's.
    if pcsx_quad_boxed(cba_tsb_in.y) && prim_c0.w > 3.5 && prim_c0.w < 5.5 && normal_in.x >= 0.0
        && clip.w > 0.0 && !ground {
        let a = quad_corner_stage(prim_c0.xyz, false);
        let b = quad_corner_stage(prim_c1, false);
        let c = quad_corner_stage(prim_c2, false);
        let d = quad_corner_stage(prim_c3, false);
        let k = quad_corner_slot(position, prim_c0.xyz, prim_c1, prim_c2, prim_c3);
        if k >= 0 && corners_distinct(prim_c0.xyz, prim_c1, prim_c2, prim_c3)
            && min(min(a.z, b.z), min(c.z, d.z)) >= 0.0 {
            let lo = min(min(a.xy, b.xy), min(c.xy, d.xy)) - vec2<f32>(1.0);
            let hi = max(max(a.xy, b.xy), max(c.xy, d.xy)) + vec2<f32>(2.0);
            // Wound as the packet's first half with an area is.
            var turn = quad_turn(a.xy, b.xy, c.xy);
            if turn == 0.0 {
                turn = quad_turn(b.xy, d.xy, c.xy);
            }
            var at = vec2<bool>((k & 1) != 0, (k & 2) != 0);
            if turn < 0.0 {
                at = at.yx;
            }
            let p = select(lo, hi, at);
            clip = vec4<f32>(
                p.x / psx_stage_w() * 2.0 - 1.0, 1.0 - p.y / PSX_STAGE_H * 2.0, clip.z / clip.w, 1.0,
            );
        }
    }
    // Each verdict sets a value and the position takes it once, below. With
    // the verdicts joined by `||` over a branch that moved the vertex, the
    // Adreno 830's compiler moved primitives no test rejects (a summon's light
    // beam). Docs: knobs-faithful.md.
    var gone = 0.0;
    if prim_near_rejected(u.mvp, prim_c0, prim_c1, prim_c2, prim_c3) {
        gone = 1.0;
    }
    if masked_flat_quad_dropped(u.mvp, prim_c0, prim_c1, prim_c2, cba_tsb_in.y) {
        gone = 1.0;
    }
    out.wound = vec4<u32>(overworld_unbent_winding(prim_c0, prim_c1, prim_c2, prim_c3, ground), 0u, 0u, 0u);
    let dropped = out.wound.x == WOUND_DROPPED;
    if apart {
        out.wound.x = out.wound.x | QUAD_HALVES_APART;
        if prim_c0.w > 3.5 && all(prim_c0.xyz == prim_c3) {
            out.wound.x = out.wound.x | QUAD_LONE_CORNERS_ONE;
        }
    }
    if dropped || (ground && overworld_ground_dropped(flat_a, flat_b)) {
        gone = 1.0;
    }
    out.clip_pos = select(clip, PRIM_REJECTED_CLIP, gone > 0.5);
    out.world_pos = position;
    out.uv_affine = vec2<f32>(f32(uv_in.x), f32(uv_in.y));
    // A corner that leaves the draw's cue out (`VERTEX_CUE_SKIP` in the third
    // UV byte: a Rot-dimmed battle limb, its colour carrying its own cue)
    // rides the TSB varying's bit 16, above every TSB bit, to the fragment.
    let cue_skip = uv_in.z != 0u;
    out.cba_tsb = vec2<u32>(cba_tsb_in.x, cba_tsb_in.y | select(0u, CUE_SKIP_TSB_BIT, cue_skip));
    out.normal = normal_in;
    out.prim_color = overworld_ground_cue(
        vec3<f32>(f32(color_in.x), f32(color_in.y), f32(color_in.z)),
        flat_a,
        flat_b,
        u.flags.w,
    );
    // The colour is read back into a local after each stage and the flat
    // channel is written from uniform-gated branches, here and after the
    // affine scaling. That GPU's compiler, given this stage whole, hands
    // corners a colour unrelated to the attribute (a fight's shadows as black
    // wedges), and which ones moves with every edit; this structure kept the
    // battle ground right and nothing else. The cure is the stage's size: every
    // platform builds one picture mode at a time (`renderer::look`). The desktop
    // compiles the same value either way. Docs: knobs-faithful.md, the Adreno
    // vertex-stage miscompile.
    let diag_after_overworld = out.prim_color;
    // Palette mode: retail rewrote the resident colour words, so the gold law
    // runs on each corner's word and the GPU interpolates the results. A
    // walk-ground cell's word is its kernel's, not a resident TMD's.
    if u.palette.w > 0.5 && (cba_tsb_in.y & 0x0800u) == 0u && all(flat_a == vec4<f32>(0.0)) {
        out.prim_color = palette_collapse_prim(out.prim_color, cba_tsb_in.y);
    }
    if cue_at_vertex() && !raised_cue_skipped(cba_tsb_in.y) && !cue_skip {
        out.prim_color = psx_cue_colour_gte(
            vertex_cue_near(out.prim_color), u.depth_cue.rgb * 255.0, vertex_ir0(position),
        );
    }
    out.prim_color_flat = out.prim_color;
    // The battle ground diagnostic's vertex-stage tests (`ground_diag_mode`,
    // zero outside a diagnostic build): 64 hands the colour attribute's bytes through the flat varying as
    // fetched, 128 a constant, so the fragment's raw view (256) tells the
    // fetch, the vertex arithmetic and the varying apart.
    let vs_diag = select(0u, ground_diag_mode(), is_battle_ground(cba_tsb_in.x, cba_tsb_in.y));
    if (vs_diag & 64u) != 0u {
        out.prim_color_flat = vec3<f32>(f32(color_in.x), f32(color_in.y), f32(color_in.z));
    }
    if (vs_diag & 128u) != 0u {
        out.prim_color_flat = vec3<f32>(192.0);
    }
    // 512: the colour straight after the overworld cue, ahead of the vertex
    // cue; 4096: the vertex stage's switches (red the vertex cue, green
    // `flags.w > 0`, blue the raised-cue skip).
    if (vs_diag & 512u) != 0u {
        out.prim_color_flat = diag_after_overworld;
    }
    if (vs_diag & 4096u) != 0u {
        out.prim_color_flat = vec3<f32>(
            select(0.0, 255.0, cue_at_vertex()),
            select(0.0, 255.0, u.flags.w > 0.0),
            select(0.0, 255.0, raised_cue_skipped(cba_tsb_in.y)),
        );
    }
    let diag_after_cue = out.prim_color;
    out.prim_bary = prim_corner_weight(position, prim_c0, prim_c1, prim_c2, prim_c3);
    out.quad_u = vec4<f32>(-1.0);
    if u.psx_params.z >= 1.5 {
        prim_corner_stage(&out, flat_a, flat_b, prim_c0, prim_c1, prim_c2, prim_c3);
    }
    if u.psx_params.z > 2.5 && out.prim_n == 4u && all(flat_a == vec4<f32>(0.0))
        && any(flat_b != vec4<f32>(0.0)) {
        let c = split_quad_corner_colours(
            flat_b, array<vec3<f32>, 4>(prim_c0.xyz, prim_c1, prim_c2, prim_c3), cba_tsb_in.y,
        );
        if c.x != 0u {
            let w = c - vec4<u32>(1u);
            out.wound = vec4<u32>(
                out.wound.x | QUAD_C_STAGED,
                (w.x << 8u) | (w.y >> 16u),
                ((w.y & 0xFFFFu) << 16u) | (w.z >> 8u),
                ((w.z & 0xFFu) << 24u) | w.w,
            );
        }
    }
    if u.psx_params.z > 2.5 {
        // The normal lane carries the quad's UVs under this rule
        // (`Renderer::upload_vram_mesh_with_flat_refs`).
        out.normal = vec3<f32>(0.0, 1.0, 0.0);
        if normal_in.x >= 0.0 && (prim_c0.w > 3.5 || (pcsx_exact_spans() && !ground)) {
            quad_walk_stage(&out, normal_in);
        }
    }
    // The affine emulation (`affine_inputs`): the three screen-linear
    // interpolants leave times the clip `w`.
    if AFFINE_EMULATION != 0u {
        let w = out.clip_pos.w;
        out.uv_affine = out.uv_affine * w;
        out.prim_color = out.prim_color * w;
        out.prim_bary = out.prim_bary * w;
    }
    // 1024: the colour after the vertex cue, written last; 2048: `192` times
    // the clip `w`, the value the affine scaling makes of the colour.
    if (vs_diag & 1024u) != 0u {
        out.prim_color_flat = diag_after_cue;
    }
    if (vs_diag & 2048u) != 0u {
        out.prim_color_flat = vec3<f32>(192.0 * out.clip_pos.w);
    }
    let p4 = vec4<f32>(position, 1.0);
    out.world_w = vec3<f32>(dot(u.model_r0, p4), dot(u.model_r1, p4), dot(u.model_r2, p4));
    return out;
}

// Whether a quad's vertices cover its packet's box under the PCSX-Redux walk
// (`vs_main`): a `POLY_FT4` (`TSB_FLAT_QUAD_BIT`) of a frame that links its
// primitives.
fn pcsx_quad_boxed(tsb: u32) -> bool {
    return pcsx_one_depth() && (tsb & 0x0400u) != 0u;
}

// Whether a textured primitive is drawn with each half's host triangle over the
// whole packet: not the flat quad or the opaque flat triangle whose vertices
// cover its box already.
fn pcsx_halves_apart(c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>, tsb: u32, staged: bool) -> bool {
    let quad = c0.w > 3.5;
    if !pcsx_drawn_apart() || c0.w < 2.5 || c0.w > 5.5
        || (quad && (tsb & 0x0400u) != 0u) || (!quad && staged) {
        return false;
    }
    let a = quad_corner_stage(c0.xyz, false);
    let b = quad_corner_stage(c1, false);
    let c = quad_corner_stage(c2, false);
    var d = c;
    if quad {
        d = quad_corner_stage(c3, false);
    }
    return min(min(a.z, b.z), min(c.z, d.z)) >= 0.0;
}

// How the vertex stage placed the fragment's primitive (`prim_drawn_at`).
fn prim_drawn(in: VsOut) -> u32 {
    if (in.wound.x & QUAD_HALVES_APART) != 0u {
        return DRAWN_APART;
    }
    return select(DRAWN_AT_PACKET, DRAWN_WIDENED, pcsx_exact_spans());
}

// Whether a fragment of a quad drawn apart is of its second half: the last
// corner weighs on no first half.
fn apart_second(in: VsOut) -> bool {
    return (in.wound.x & QUAD_HALVES_APART) != 0u && in.prim_bary.w != 0.0;
}

// Whether the host triangle of a blended quad's half stands for the other half.
// PCSX-Redux paints the second half first and the first over it, and the mesh's
// index list holds them the other way round. That shows where a folded quad's
// halves both blend one pixel: an average keeps half of whichever came last. A
// half drawn apart offers the whole packet's pixels and its texel is read from
// the packet's corners (`quad_split_known`), so either host triangle can draw
// either half. Not where the lone corners are one vertex: a vertex finds its
// corner by its place, so no fragment carries the last corner's weight there and
// both host triangles stand for one half (`apart_second`), the first. A blended
// quad of that shape is therefore not exact: its second half's colour never
// lands. Two corners that only share a screen point keep their own weights.
fn apart_swapped(in: VsOut) -> bool {
    return (in.wound.x & QUAD_HALVES_APART) != 0u && (in.cba_tsb.y & 0x8000u) != 0u
        && (in.wound.x & QUAD_LONE_CORNERS_ONE) == 0u
        && quad_split_known(in) && quad_folded(in.quad_x, in.quad_y, in.prim_n);
}

// The side the fragment's packet shows: the host's verdict, turned round on the
// half `pcsx_half_corner` winds the other way.
fn packet_facing(in: VsOut, front_facing: bool) -> bool {
    return front_facing != apart_second(in);
}

// Whether no two of a quad's corners are one point: a vertex knows its corner
// by its position (`quad_corner_slot`).
fn corners_distinct(a: vec3<f32>, b: vec3<f32>, c: vec3<f32>, d: vec3<f32>) -> bool {
    return any(a != b) && any(a != c) && any(a != d) && any(b != c) && any(b != d) && any(c != d);
}

// A battle primitive's corner a hair past its outline (`pcsx_edge_margin`).
fn pcsx_widened(
    clip: vec4<f32>,
    position: vec3<f32>,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    c3: vec3<f32>,
) -> vec4<f32> {
    let n = min(u32(c0.w + 0.5), 4u);
    if !pcsx_exact_spans() || n < 3u || clip.w <= 0.0 {
        return clip;
    }
    let a = quad_corner_stage(c0.xyz, false);
    let b = quad_corner_stage(c1, false);
    let c = quad_corner_stage(c2, false);
    var d = c;
    if n == 4u {
        d = quad_corner_stage(c3, false);
    }
    let k = quad_corner_slot(position, c0.xyz, c1, c2, select(c2, c3, n == 4u));
    if k < 0 || min(min(a.z, b.z), min(c.z, d.z)) < 0.0 {
        return clip;
    }
    let o = pcsx_edge_margin(
        vec4<f32>(a.x, b.x, c.x, d.x), vec4<f32>(a.y, b.y, c.y, d.y), n, k,
    );
    return vec4<f32>(
        clip.x + o.x / psx_stage_w() * 2.0 * clip.w, clip.y - o.y / PSX_STAGE_H * 2.0 * clip.w, clip.zw,
    );
}

// How far the walk-ground mesh sits under its authored heights
// (`legaia_engine_scene::coplanar_draws::GROUND_SINK`, raw Y-down units).
const GROUND_SINK: f32 = 0.4;

// The varying TSB's flag for a corner that skips the draw's cue
// (`VERTEX_CUE_SKIP`).
const CUE_SKIP_TSB_BIT: u32 = 0x10000u;

// A light-source row (`TSB_LIT_ROW_BIT`) under the dispatcher's raised weight
// alone (`IR0 = 1`, `DRAW_ORDER_CUE_RAISED`): its leaf writes the lit colour as
// it is.
fn raised_cue_skipped(tsb: u32) -> bool {
    return (tsb & 0x0200u) != 0u && cue_weight_raised();
}

// A mesh vertex's clip position ahead of the near reject.
fn mesh_vertex_clip(
    position: vec3<f32>,
    flat_a: vec4<f32>,
    flat_b: vec4<f32>,
    prim_c0: vec4<f32>,
    prim_c1: vec3<f32>,
    prim_c2: vec3<f32>,
    prim_c3: vec3<f32>,
) -> vec4<f32> {
    // The overworld's per-vertex screen-Y bend (see OVERWORLD_CURVE_WGSL),
    // ahead of the pixel snap - retail bends SY before the packet is written.
    var clip = overworld_curve_clip(u.mvp * vec4<f32>(position, 1.0), u.flags.w);
    clip = overworld_flat_depth(clip, flat_a, flat_b, u.flags.w);
    clip = field_far_bucket_depth(clip, flat_a, flat_b, u.flags.w, position.y);
    clip = field_sorted_cell_depth(clip, flat_a, flat_b, u.flags.w, position.y);
    // A ground cell carries its own bucket (the two above); only a mesh
    // primitive links at its corners.
    if (all(flat_a == vec4<f32>(0.0))) {
        clip = prim_mean_depth(clip, prim_c0, prim_c1, prim_c2, prim_c3);
    }
    // PSX mode: the GTE's register limits (a corner past `IR = 0x7FFF` or
    // `SZ = 0xFFFF` lands where retail's packet put it), then the snap.
    if u.psx_params.z >= 0.5 {
        // A ground cell stands on its authored height: the sink that keeps
        // it under coplanar floor art is the depth buffer's, and its depth
        // is a bucket here.
        let ground = any(flat_a != vec4<f32>(0.0));
        let sink = select(0.0, GROUND_SINK, ground);
        clip = gte_place_prim(
            clip, vec3<f32>(position.x, position.y - sink, position.z), ground,
            prim_c0, prim_c1, prim_c2, prim_c3,
        );
        // The ground grid's one entry in link order: the first tile linked
        // draws last. Tiles overlap where a corner behind the eye is seated
        // on screen, and one shared depth ties by the divide's rounding.
        if draw_far_pinned(u.mvp) {
            if gte_sat_params().z > 0.0 {
                clip.z = clip.w * far_pinned_entry_depth(prim_c0.w);
            } else {
                let ordinal = fract(prim_c0.w) * 2097152.0;
                clip.z = clip.w * 1.0e-6 * (1.0 - ordinal * 4.0e-6);
            }
        }
        clip = psx_snap_stage(clip);
    }
    if u.psx_params.z >= 1.5 {
        clip = psx_native_centre_stage(clip, u.psx_params.z);
    }
    return clip;
}

// One corner of a quad on the snapped stage, as `vs_main` places a vertex
// ahead of `psx_native_centre`; `z < 0` for a corner with no screen position.
fn quad_corner_stage(c: vec3<f32>, ground: bool) -> vec3<f32> {
    let clip = gte_place_clip(c, ground);
    if clip.w <= 0.0 {
        return vec3<f32>(0.0, 0.0, -1.0);
    }
    let s = psx_snap_stage(clip);
    return vec3<f32>(
        round((s.x / s.w * 0.5 + 0.5) * psx_stage_w()),
        round((0.5 - s.y / s.w * 0.5) * PSX_STAGE_H),
        1.0,
    );
}

// A walk-ground cell's four corners as its vertices carry them, in the
// emitter's order. A far-bucket cell swaps one of its pairs as a mark.
fn ground_cell_corners(fa: vec4<f32>, fb: vec4<f32>) -> array<vec3<f32>, 4> {
    let lo = min(fa.xy, fa.zw);
    let hi = max(fa.xy, fa.zw);
    return array<vec3<f32>, 4>(
        vec3<f32>(lo.x, fb.x, lo.y),
        vec3<f32>(hi.x, fb.y, lo.y),
        vec3<f32>(lo.x, fb.z, hi.y),
        vec3<f32>(hi.x, fb.w, hi.y),
    );
}

// Where the host had the corners of a walk-ground cell's half `t`, whose
// vertices stand in for the walk's outline (`ground_cell_walk_corners`): the
// cell's UV plane reads each corner's own UV there, not at the packet's corner.
fn ground_cell_host_at(second: bool, qx: vec4<f32>, qy: vec4<f32>) -> PrimAt {
    var at = PrimAt(vec3<f32>(0.0), vec3<f32>(0.0));
    let slots = ground_cell_walk_corners(qx, qy);
    for (var i = 0; i < 3; i = i + 1) {
        let k = i + select(0, 1, second);
        let m = ground_cell_margin(slots, qx, qy, k);
        at.x[i] = qx[slots[k]] + m.x;
        at.y[i] = qy[slots[k]] + m.y;
    }
    return at;
}

// How far slot `k` of a cell's stand-in corners is drawn past them, so the
// host offers every pixel the walk fills (`folded_cell_covered` keeps those):
// a chain's truncated 16.16 slope can stand a hair left of a whole pixel the
// exact edge passes through, and the span opens there. Frames held to the
// walk's own spans only.
fn ground_cell_margin(slots: vec4<i32>, qx: vec4<f32>, qy: vec4<f32>, k: i32) -> vec2<f32> {
    if !pcsx_exact_spans() {
        return vec2<f32>(0.0);
    }
    return pcsx_edge_margin(
        vec4<f32>(qx[slots.x], qx[slots.y], qx[slots.z], qx[slots.w]),
        vec4<f32>(qy[slots.x], qy[slots.y], qy[slots.z], qy[slots.w]),
        4u, k,
    );
}

// Hands the fragment stage its primitive's corners in whole stage pixels
// (`PSX_INTERP_WGSL`): the record's, or a ground cell's four off its flat
// reference, in the packet's order. None when a corner has no screen point.
fn prim_corner_stage(
    out: ptr<function, VsOut>,
    fa: vec4<f32>,
    fb: vec4<f32>,
    c0: vec4<f32>,
    c1: vec3<f32>,
    c2: vec3<f32>,
    c3: vec3<f32>,
) {
    var v = array<vec3<f32>, 4>(c0.xyz, c1, c2, c3);
    var n = min(u32(c0.w + 0.5), 4u);
    let ground = any(fa != vec4<f32>(0.0));
    if ground {
        v = ground_cell_corners(fa, fb);
        for (var i = 0; i < 4; i = i + 1) {
            v[i].y = v[i].y - GROUND_SINK;
        }
        n = 4u;
    }
    (*out).prim_n = 0u;
    if n < 3u {
        return;
    }
    let a = quad_corner_stage(v[0], ground);
    let b = quad_corner_stage(v[1], ground);
    let c = quad_corner_stage(v[2], ground);
    var d = c;
    if n == 4u {
        d = quad_corner_stage(v[3], ground);
    }
    if min(min(a.z, b.z), min(c.z, d.z)) < 0.0 {
        return;
    }
    // On the target's pixels, where the fragment reads them: a viewport
    // inset in its target (a pillarboxed shot) moves the stage with it.
    let o = psx_stage_origin();
    (*out).quad_x = vec4<f32>(a.x, b.x, c.x, d.x) + o.x;
    (*out).quad_y = vec4<f32>(a.y, b.y, c.y, d.y) + o.y;
    (*out).prim_n = select(n, PRIM_GROUND_CELL, ground);
}

// The kingdom overworld ground emitter's own drops (`FUN_801F89B8`,
// `legaia_engine_field::overworld_ground_link`): a cell whose `(x + 1, z)`
// corner sits nearer than `SZ = 0x40`, and one whose halves both face away on
// the bent corners - `NCLIP` over `(x + 1, z)`, `(x + 1, z + 1)`, `(x, z + 1)`
// above zero and over `(x + 1, z)`, `(x, z)`, `(x, z + 1)` below it, on the
// stage's `y`-down pixels as the GPU receives them. Its off-screen test is
// the rasteriser's own clip. Overworld frames only (`u.flags.w > 0`).
fn overworld_ground_dropped(fa: vec4<f32>, fb: vec4<f32>) -> bool {
    if (u.flags.w <= 0.0 || all(fa == vec4<f32>(0.0))) {
        return false;
    }
    let lo = min(fa.xy, fa.zw);
    let hi = max(fa.xy, fa.zw);
    if (ground_corner_sz(hi.x, fb.y, lo.y, u.flags.w) < 0x40) {
        return true;
    }
    let p0 = quad_corner_stage(vec3<f32>(lo.x, fb.x - GROUND_SINK, lo.y), true);
    let p1 = quad_corner_stage(vec3<f32>(hi.x, fb.y - GROUND_SINK, lo.y), true);
    let p2 = quad_corner_stage(vec3<f32>(lo.x, fb.z - GROUND_SINK, hi.y), true);
    let p3 = quad_corner_stage(vec3<f32>(hi.x, fb.w - GROUND_SINK, hi.y), true);
    if (min(min(p0.z, p1.z), min(p2.z, p3.z)) < 0.0) {
        return false;
    }
    let first = (p3.x - p1.x) * (p2.y - p1.y) - (p2.x - p1.x) * (p3.y - p1.y);
    let second = (p0.x - p1.x) * (p2.y - p1.y) - (p2.x - p1.x) * (p0.y - p1.y);
    return first > 0.0 && second < 0.0;
}

// `prim_n` of a walk-ground cell: four corners in its emitter's order, which
// is not the order the corner record lists them in.
const PRIM_GROUND_CELL: u32 = 5u;

// Hands the fragment stage the UVs of a quad PCSX-Redux walks, or of an opaque
// flat triangle (the fourth repeats the third). They arrive as
// three whole numbers of 24 bits each, which a float holds exactly: `u0 v0 u1`,
// `v1 u2 v2`, `u3 v3`.
fn quad_walk_stage(out: ptr<function, VsOut>, packed: vec3<f32>) {
    if (*out).prim_n != 4u && (*out).prim_n != 3u {
        return;
    }
    let n = vec3<u32>(packed);
    (*out).quad_u = vec4<f32>(
        f32(n.x >> 16u),
        f32(n.x & 0xFFu),
        f32((n.y >> 8u) & 0xFFu),
        f32(n.z >> 8u),
    );
    (*out).quad_v = vec4<f32>(
        f32((n.x >> 8u) & 0xFFu),
        f32(n.y >> 16u),
        f32(n.y & 0xFFu),
        f32(n.z & 0xFFu),
    );
}

fn bgr555_to_rgba(c: u32) -> vec4<f32> {
    let r = f32(c & 0x1Fu) / 31.0;
    let g = f32((c >> 5u) & 0x1Fu) / 31.0;
    let b = f32((c >> 10u) & 0x1Fu) / 31.0;
    let stp = (c >> 15u) & 1u;
    var alpha = 1.0;
    if c == 0u && stp == 0u {
        alpha = 0.0;
    }
    return vec4<f32>(r, g, b, alpha);
}

// Fetch the raw BGR555+STP VRAM word for one fragment: texture-window
// remap, texture-page origin, 4/8/15bpp decode + CLUT lookup.
fn fetch_vram_word(uv_affine: vec2<f32>, cba: u32, tsb: u32) -> u32 {
    // Convert linearly-interpolated affine UV float -> integer texel.
    // Truncate (PSX behaviour: GP0 G3 commands transmit signed 8-bit UV
    // bytes; the rasterizer takes the integer part of the interpolated
    // position).
    let u_pix = u32(max(uv_affine.x, 0.0)) & 0xFFu;
    let v_pix = u32(max(uv_affine.y, 0.0)) & 0xFFu;
    return vram_texel_word(u_pix, v_pix, cba, tsb);
}

// The raw BGR555+STP word of texel `(u_in, v_in)` (0..=255 each) of the
// prim's page: texture-window remap, page origin, 4/8/15bpp decode + CLUT
// lookup.
fn vram_texel_word(u_in: u32, v_in: u32, cba: u32, tsb: u32) -> u32 {
    var u_pix = u_in;
    var v_pix = v_in;
    // Apply GP0(0xE2) texture-window register, in pixel space:
    //   coord = (coord & ~(mask*8)) | ((offset & mask) * 8)
    // No-op when mask == 0 (the all-zero default) since the AND-NOT is
    // identity and the OR adds zero. Hardware reference: GPU command list
    // section "GP0(E2h) - Texture Window setting (Mask/Offset)".
    // `tex_window.x` packs (mask_x, mask_y, off_x, off_y) one byte each,
    // the texture filter in bits 5..6 above the 5-bit mask_x
    // (`tex_filter_mode`); the other three lanes are the object-effect clip
    // (`effect_clipped`).
    let tw = u.tex_window.x;
    let tw_mx = tw & 0x1Fu;
    let tw_my = (tw >> 8u) & 0xFFu;
    let mask_x = tw_mx * 8u;
    let mask_y = tw_my * 8u;
    let off_x = (((tw >> 16u) & 0xFFu) & tw_mx) * 8u;
    let off_y = (((tw >> 24u) & 0xFFu) & tw_my) * 8u;
    u_pix = (u_pix & (~mask_x & 0xFFu)) | (off_x & 0xFFu);
    v_pix = (v_pix & (~mask_y & 0xFFu)) | (off_y & 0xFFu);

    let tpage_x = (tsb & 0xFu) * 64u;
    let tpage_y = ((tsb >> 4u) & 1u) * 256u;
    let depth = (tsb >> 7u) & 0x3u; // 0=4bpp, 1=8bpp, 2=15bpp

    if depth == 0u {
        // 4bpp: 4 nibbles per VRAM word.
        let vx = i32(tpage_x + (u_pix >> 2u));
        let vy = i32(tpage_y + v_pix);
        let word = textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
        let nibble = u_pix & 3u;
        let pal_idx = (word >> (nibble * 4u)) & 0xFu;
        let cx = i32((cba & 0x3Fu) * 16u + pal_idx);
        let cy = i32((cba >> 6u) & 0x1FFu);
        return textureLoad(t_vram, vec2<i32>(cx, cy), 0).r;
    } else if depth == 1u {
        // 8bpp: 2 bytes per VRAM word.
        let vx = i32(tpage_x + (u_pix >> 1u));
        let vy = i32(tpage_y + v_pix);
        let word = textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
        let byte_sel = u_pix & 1u;
        let pal_idx = (word >> (byte_sel * 8u)) & 0xFFu;
        let cx = i32((cba & 0x3Fu) * 16u + pal_idx);
        let cy = i32((cba >> 6u) & 0x1FFu);
        return textureLoad(t_vram, vec2<i32>(cx, cy), 0).r;
    }
    // 15/16 bpp direct: one VRAM word per texel.
    let vx = i32(tpage_x + u_pix);
    let vy = i32(tpage_y + v_pix);
    return textureLoad(t_vram, vec2<i32>(vx, vy), 0).r;
}

// Which corner of its primitive record a vertex is, one-hot: the mesh
// builders give every vertex of a primitive the primitive's own corners
// (`legaia_render_kernels::prim_near_reject::prim_corner_refs`), so the vertex
// finds itself among them. A vertex two primitives share has no record
// (`c0.w == 0`) and weighs all ones, which no texel-row clamp ever moves.
fn prim_corner_weight(p: vec3<f32>, c0: vec4<f32>, c1: vec3<f32>, c2: vec3<f32>, c3: vec3<f32>) -> vec4<f32> {
    if c0.w < 2.5 {
        return vec4<f32>(1.0);
    }
    if all(p == c0.xyz) {
        return vec4<f32>(1.0, 0.0, 0.0, 0.0);
    }
    if all(p == c1) {
        return vec4<f32>(0.0, 1.0, 0.0, 0.0);
    }
    if all(p == c2) {
        return vec4<f32>(0.0, 0.0, 1.0, 0.0);
    }
    if c0.w > 3.5 && all(p == c3) {
        return vec4<f32>(0.0, 0.0, 0.0, 1.0);
    }
    return vec4<f32>(1.0);
}

// How far along a texel-row move the sample may go and stay on its own
// triangle: the fraction `t` of the move at which the first barycentric
// weight reaches zero (1 when none does). `bary` is the fragment's weights,
// `step` their change over the whole move.
fn psx_row_reach(bary: vec4<f32>, step: vec4<f32>) -> f32 {
    var t = 1.0;
    for (var i = 0; i < 4; i = i + 1) {
        let q = bary[i] + step[i];
        if q < 0.0 {
            t = min(t, max(bary[i], 0.0) / (bary[i] - q));
        }
    }
    return t;
}

// How far short of its triangle's edge the texel row stops, in stage rows.
// Retail's row point on a top edge reads the edge's own `V` exactly; the
// host's float interpolation lands a hair either side of it, and truncating
// the outside value takes the texel row above - on a leaf card packed under
// another, a line of the neighbour's texels.
const PSX_ROW_EDGE_MARGIN: f32 = 1.0 / 64.0;

// How far back along its row the PCSX-Redux texel rule looks for the
// fragment's left edge, in stage pixels: past any primitive that GPU draws
// (its size limit is 1023 columns).
const PCSX_SPAN_PROBE: f32 = 1024.0;

// PSX mode's texel sample row. The GPU walks a polygon one scanline at a
// time and takes each pixel's texel at the scanline's own row: the interpolated
// `V` of stage row `y` is the value at `y`, not at the row's centre `y + 0.5`
// that the host rasteriser samples (along a scanline the two agree - the span
// texel lands on the pixel centre). So in PSX mode the sample moves up half a
// stage row, `uv_dy` being the UV's per-framebuffer-row step and
// `psx_params.y / PSX_STAGE_H` the framebuffer rows per stage row. Identity
// off PSX mode.
//
// The move stops at the fragment's own triangle, `PSX_ROW_EDGE_MARGIN` inside
// it (`bary_dy` the barycentric weights' row step, `psx_row_reach`). Retail's
// row point is a point the primitive covers, so its texel never comes from
// outside the primitive's UVs. The host also covers pixels whose row point
// lies outside - the top sub-rows of every primitive, and the whole of a
// sliver thinner than a stage row, which a snapped edge-on leaf card becomes;
// on a sliver the UV's row step is huge, so half a row of it lands far
// outside the primitive's texels and draws them as a streak.
fn psx_sample_uv(uv: vec2<f32>, uv_dy: vec2<f32>, bary: vec4<f32>, bary_dy: vec4<f32>) -> vec2<f32> {
    // The clean frame truncates the UV, past the same tie bias: a texel
    // boundary the UV sits on exactly (a primitive whose corners share one
    // `V`) otherwise falls a hair either side by each host's interpolation -
    // the window's `linear` varying holds it, the page's `uv * w / w` does
    // not - and the hosts read a whole primitive a texel apart (Big Wave's
    // beams, which sample a two-texel strip).
    if u.psx_params.z < 0.5 {
        return uv + vec2<f32>(PSX_TEXEL_TIE_BIAS, PSX_TEXEL_TIE_BIAS);
    }
    let per_row = u.psx_params.y / PSX_STAGE_H;
    let rows = 0.5 * per_row;
    let margin = PSX_ROW_EDGE_MARGIN * per_row;
    let probe = rows + margin;
    let reach = psx_row_reach(bary, -bary_dy * probe) * probe;
    return uv - uv_dy * clamp(reach - margin, 0.0, rows);
}

// How far past the GPU's half-texel bias the native-target texel rule reads,
// in texels. The snapped corners and the byte UVs put a texel boundary
// exactly on many pixel centres (a ground grid tile's rows). A float
// interpolation lands a hair either side of it, differently on each host and
// each driver, and the two play hosts sampled whole rows a texel apart. A
// 256th of a texel is far above that noise and far below a texel's width, so
// both hosts take the texel the exact UV rounds to (the page's
// `PSX_TEXEL_TIE_BIAS` is the same). Against the mednafen states' frames the
// bias moves as many states up as down; the same bias below the boundary reads
// sixteen of eighteen moved states worse.
const PSX_TEXEL_TIE_BIAS: f32 = 0.00390625;

// PSX mode on the native target (`psx_params.z >= 1.5`,
// `Renderer::set_native_resolution`): the frame is the 320 x 240 display and
// the snapped geometry sits half a pixel down and right
// (`psx_native_centre`), so the host's pixel centre is the GPU's integer
// sample point and the interpolated UV is the GPU's at that point. The GPU
// then takes the texel with a half-texel bias on both axes - its UV
// interpolators start from the vertex value plus one half, so the texel is
// the UV rounded rather than truncated. Every other mode takes
// `psx_sample_uv`.
fn psx_texel_uv(
    uv: vec2<f32>,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    bary: vec4<f32>,
    bary_dx: vec4<f32>,
    bary_dy: vec4<f32>,
    frag_x: f32,
) -> vec2<f32> {
    if u.psx_params.z < 1.5 {
        return psx_sample_uv(uv, uv_dy, bary, bary_dy);
    }
    if u.psx_params.z < 2.5 {
        return uv + vec2<f32>(0.5 + PSX_TEXEL_TIE_BIAS, 0.5 + PSX_TEXEL_TIE_BIAS);
    }
    // PCSX-Redux's software GPU (`PsxTexelRule::PcsxRedux`, an instrument
    // for scoring against its captures): no texel bias, and each row's span
    // starts from its left edge's own `U` / `V` at pixel `left >> 16` and
    // steps a whole pixel's worth per pixel (`src/gpu/soft/soft.cc`, the
    // `drawPoly*` row loops: `posX = m_leftU`, `posX += difX`), so pixel `j`
    // takes the value at `j + fract(left)`. The host's pixel centre stands at
    // that GPU's span point `j + 1` (`psx_native_centre_rule`); the left edge
    // is where the row leaves the fragment's triangle going back, and the
    // move stops `PSX_ROW_EDGE_MARGIN` inside it, so a left-edge pixel reads
    // the edge's own texel. A fragment with no corner record (`bary_dx`
    // finding no edge) takes the value half a pixel back, as the row's
    // average. The row itself is the console's.
    let rows = psx_row_inset(bary, bary_dy, PSX_ROW_EDGE_MARGIN);
    return uv - uv_dx * pcsx_span_back(bary, bary_dx, frag_x) + uv_dy * rows;
}

// How far back along its row, in stage pixels, PCSX-Redux's software GPU
// takes a span value for the fragment at `frag_x`: its row loops start every
// interpolant (`U` / `V` and the Gouraud `R` / `G` / `B` alike, `posX =
// m_leftU`, `cR1 = m_leftR`) from the left edge's own value at pixel
// `left >> 16` and step a whole pixel's worth per pixel, so pixel `j` takes
// the value at `j + fract(left)` while the host's pixel centre stands at the
// span point `j + 1` (`psx_native_centre_rule`). The move stops
// `PSX_ROW_EDGE_MARGIN` inside the fragment's triangle; a fragment with no
// corner record (`bary_dx` finding no edge) moves half a pixel, the row's
// average.
fn pcsx_span_back(bary: vec4<f32>, bary_dx: vec4<f32>, frag_x: f32) -> f32 {
    let margin = PSX_ROW_EDGE_MARGIN;
    let t = psx_row_reach(bary, -bary_dx * PCSX_SPAN_PROBE);
    var back = 0.5 - PCSX_SPAN_EPS;
    if t < 1.0 {
        let g = floor(frag_x) + 1.0 - PCSX_SPAN_EPS;
        back = 1.0 - PCSX_SPAN_EPS - fract(g - t * PCSX_SPAN_PROBE);
    }
    let probe = back + margin;
    let reach = psx_row_reach(bary, -bary_dx * probe) * probe;
    return clamp(reach - margin, 0.0, back);
}

// The fragment's Gouraud packet colour where PCSX-Redux's software GPU takes
// it (`PsxTexelRule::PcsxRedux`, `psx_params.z >= 2.5`): the same span point
// as its texel (`pcsx_span_back`). Every other mode interpolates the colour
// at the host's pixel centre, which is the console's sample point.
fn pcsx_span_colour(
    colour: vec3<f32>,
    colour_dx: vec3<f32>,
    bary: vec4<f32>,
    bary_dx: vec4<f32>,
    frag_x: f32,
) -> vec3<f32> {
    if u.psx_params.z < 2.5 {
        return colour;
    }
    return colour - colour_dx * pcsx_span_back(bary, bary_dx, frag_x);
}

// How far down (in rows) a fragment on its triangle's top edge moves to sit
// `margin` rows inside it. The row point of a fragment on a top edge is the
// edge itself, whose `V` is the edge's own corner value; the host's float
// interpolation lands a hair either side of it, and truncating the outside
// value takes the texel row above the primitive's UVs. Zero for every
// fragment already `margin` inside, and for a vertex with no corner record
// (`bary_dy` all zero).
fn psx_row_inset(bary: vec4<f32>, bary_dy: vec4<f32>, margin: f32) -> f32 {
    var d = 0.0;
    for (var i = 0; i < 4; i = i + 1) {
        if bary_dy[i] > 0.0 {
            d = max(d, margin - bary[i] / bary_dy[i]);
        }
    }
    return min(d, 2.0 * margin);
}

// Whether the fragment is of an opaque flat triangle drawn by the PCSX-Redux
// walk, whose vertices cover its box (`vs_main`).
fn tri_walked(in: VsOut) -> bool {
    return u.psx_params.z > 2.5 && in.prim_n == 3u && in.quad_u.x >= 0.0;
}

// Whether a packet comes from the dispatcher's depth-cued leaves
// (`FUN_80043390`): its draw is cued, and no other renderer built it. An actor
// whose object effect is raised goes through the table renderer
// (`FUN_8002735C`, `jal` at `0x80048FE4`) and a shattered one through
// `FUN_80029888`; neither makes the leaves' off-screen test, and their packets
// carry `TSB_RUNTIME_PACKET_BIT`.
fn cued_leaf_packet(tsb: u32) -> bool {
    return cue_at_vertex() && (tsb & 0x0800u) == 0u && unpack2x16float(u.tex_window.z).y < 0.5;
}

// Whether the fragment is the one a flat packet's odd span ends on
// (`pcsx_span_odd_pixel`).
fn pcsx_odd_pixel(in: VsOut) -> bool {
    if !pcsx_exact_spans() || in.prim_n < 3u || in.prim_n > 4u {
        return false;
    }
    let p = vec2<i32>(floor(in.clip_pos.xy));
    if in.prim_n == 4u {
        return quad_walked(in)
            && pcsx_span_odd_pixel(quad_walk_span(in.quad_x, in.quad_y, p.y), p.x);
    }
    let t = PrimTri(vec3<i32>(in.quad_x.xyz), vec3<i32>(in.quad_y.xyz));
    return pcsx_span_odd_pixel(pcsx_tri_span(t, p.y), p.x);
}

// Retail's winding rejection of a fragment. A quad whose halves face opposite
// ways is linked whole (`quad_folded`); the console then draws both triangles,
// and PCSX-Redux's walk of a flat one fills only its outline, the first half
// less the fold.
fn winding_dropped(in: VsOut, front_facing: bool) -> bool {
    var back = (in.wound.x & 0xFFu) != WOUND_KEPT
        && ((u.flags.x >= 0.5 && u.flags.x < 1.5 && !front_facing)
            || (u.flags.x >= 1.5 && front_facing));
    if tri_walked(in) {
        // `bltz` on `NCLIP`: a packet with no area is not turned away.
        let edge_on = quad_turn(
            vec2<f32>(in.quad_x.x, in.quad_y.x),
            vec2<f32>(in.quad_x.y, in.quad_y.y),
            vec2<f32>(in.quad_x.z, in.quad_y.z),
        ) == 0.0;
        return (back && !edge_on) || (cued_leaf_packet(in.cba_tsb.y)
            && tri_past_left_edge(in.quad_x, psx_stage_origin().x)) || !pcsx_tri_covers(
            PrimTri(vec3<i32>(in.quad_x.xyz), vec3<i32>(in.quad_y.xyz)),
            vec2<i32>(floor(in.clip_pos.xy)),
        );
    }
    if (in.wound.x & QUAD_HALVES_APART) != 0u {
        // Each half offers the whole packet's pixels: its own walk keeps its own.
        // A folded quad is linked whole, and so is a `GT4` with a half of no area.
        let x = vec4<i32>(in.quad_x);
        let y = vec4<i32>(in.quad_y);
        var half = PrimTri(x.xyz, y.xyz);
        if apart_second(in) != apart_swapped(in) {
            half = PrimTri(x.yzw, y.yzw);
        }
        return !tri_span_has(half, vec2<i32>(floor(in.clip_pos.xy)))
            || (back && !quad_folded(in.quad_x, in.quad_y, in.prim_n) && !gt4_half_edge_on(in));
    }
    if !quad_folded(in.quad_x, in.quad_y, in.prim_n) {
        // Halves of no area. A Gouraud group's leaf links the quad on one,
        // whichever way the other faces (`bltz` / `bgtz` at
        // `0x80045A38..0x80045A6C`), and so its flat-bank `FT4`; a flat group's
        // wants a half that faces the eye (`blez` / `bgez` at
        // `0x80044E78..0x80044EAC`).
        if quad_walked(in) && pcsx_quad_boxed(in.cba_tsb.y) {
            let none = quad_halves_edge_on(in.quad_x, in.quad_y);
            if any(none) && (in.cba_tsb.y & 0x4000u) != 0u {
                return !quad_walk_covers(floor(in.clip_pos.xy), in.quad_x, in.quad_y);
            }
            if all(none) {
                return true;
            }
        }
        // A real `GT4` with a half of no area is linked on the same test
        // (`gt4_half_edge_on`): neither half is turned away, and the walk below
        // decides the pixels.
        if gt4_half_edge_on(in) {
            // The half with no area keeps the host's verdict: widened, it offers
            // some of the walk's pixels too. The first half holds no weight of
            // the last corner. (A quad closed to a triangle has two corners in
            // one place, and both carry the first one's weight.)
            let none = quad_halves_edge_on(in.quad_x, in.quad_y);
            let first = in.prim_bary.w == 0.0 && in.prim_bary.x != 0.0;
            if !((none.x && first) || (none.y && in.prim_bary.w != 0.0)) {
                back = false;
            }
        }
        // The spans the packet's walk fills, of the pixels `pcsx_widened` offers.
        if back || !pcsx_exact_spans() || in.prim_n < 3u || in.prim_n > 4u {
            return back;
        }
        if quad_walked(in) {
            return !quad_walk_covers(floor(in.clip_pos.xy), in.quad_x, in.quad_y);
        }
        return !pcsx_prim_covers(in.quad_x, in.quad_y, in.prim_n, vec2<i32>(floor(in.clip_pos.xy)));
    }
    if u.psx_params.z > 2.5 && quad_walked(in) {
        return !quad_walk_covers(floor(in.clip_pos.xy), in.quad_x, in.quad_y);
    }
    // A split one fills what its halves' walks fill, as an unfolded one does.
    return pcsx_exact_spans() && in.prim_n == 4u
        && !pcsx_prim_covers(in.quad_x, in.quad_y, in.prim_n, vec2<i32>(floor(in.clip_pos.xy)));
}

// The fragment as it stands at its unjittered pixel, for the texel lookup
// (an enhancement, NOT retail: the temporal pass's de-jittered texture
// sampling). A temporal frame moves the geometry by the jitter `j` pixels
// (`taa_texel_jitter`, `+y` down), so the surface a pixel centre `p` shows
// is the one the unjittered frame shows at `p - j`, and the attributes the
// unjittered frame has at `p` are the jittered frame's at `p + j`:
// `uv + dpdx(uv) * j.x + dpdy(uv) * j.y`, and the same for the corner
// weights the texel rule and the filters bound the primitive by. A pixel
// then takes the same texel every frame, so the resolve converges on the
// point-sampled texture rather than on its box-filtered average, while the
// coverage (the geometry's edges) still moves and is anti-aliased. Zero
// jitter (every frame the temporal pass does not run) returns `in`
// untouched. `taa_unjittered` is the step itself; the page's GLSL twin is
// held to it by `texture_filter_parity`.
fn taa_unjittered(v: vec4<f32>, v_dx: vec4<f32>, v_dy: vec4<f32>, j: vec2<f32>) -> vec4<f32> {
    return v + v_dx * j.x + v_dy * j.y;
}

fn taa_dejittered(
    in: VsOut,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    bary_dx: vec4<f32>,
    bary_dy: vec4<f32>,
) -> VsOut {
    let j = taa_texel_jitter();
    if all(j == vec2<f32>(0.0)) {
        return in;
    }
    var out = in;
    let z = vec2<f32>(0.0);
    out.uv_affine = taa_unjittered(
        vec4<f32>(in.uv_affine, z), vec4<f32>(uv_dx, z), vec4<f32>(uv_dy, z), j,
    ).xy;
    out.prim_bary = taa_unjittered(in.prim_bary, bary_dx, bary_dy, j);
    return out;
}

// Which of a quad's halves have no area on screen.
fn quad_halves_edge_on(qx: vec4<f32>, qy: vec4<f32>) -> vec2<bool> {
    let a = vec2<f32>(qx.x, qy.x);
    let b = vec2<f32>(qx.y, qy.y);
    let c = vec2<f32>(qx.z, qy.z);
    let d = vec2<f32>(qx.w, qy.w);
    return vec2<bool>(quad_turn(a, b, c) == 0.0, quad_turn(b, d, c) == 0.0);
}

// Whether the fragment's packet is a Gouraud group's textured quad one of whose
// halves has no area on the snapped stage. The Gouraud quad leaves drop a quad
// only when its first half faces away and its second one does too (`bltz` / `bgtz` at
// `0x80045A38..0x80045A6C`, `0x80045634..0x80045668`), so either half standing
// edge-on keeps the packet, whichever way the other faces: the two sides of a
// double-faced sheet are then both drawn. The backdrop's twins are one packet,
// and the pair rule in `fs_main` keeps one of them.
// The flat bank's leaf makes the same test (an after-image ghost's quads, tagged
// `0x4400`); the PCSX-Redux walk decides those by its own spans in
// `winding_dropped`.
fn gt4_half_edge_on(in: VsOut) -> bool {
    return u.psx_params.z >= 0.5 && in.prim_n == 4u
        && (in.cba_tsb.y & 0x4000u) != 0u
        && (u.psx_params.z < 2.5 || (in.cba_tsb.y & 0x0400u) == 0u)
        && any(quad_halves_edge_on(in.quad_x, in.quad_y));
}

// Whether the fragment is of the copy of a double-sided pair (CBA bit 15) that
// faces away. A pair whose halves face opposite ways on the snapped stage shows
// both copies: the quad leaves link a packet on either half, and each copy has
// one that faces the eye (`quad_folded`). The dance hall's light beams, seen
// near edge-on, are such pairs. The clean frame keeps one copy, as its
// per-pixel depth cannot order two coincident ones. So does a battle frame
// (`sz_per_w` 1): its backdrop's reversed twins are one packet, which the port
// uploads twice.
fn pair_copy_hidden(in: VsOut, front_facing: bool) -> bool {
    return (in.cba_tsb.x & 0x8000u) != 0u && front_facing
        && !(u.psx_params.z >= 0.5 && gte_sat_params().x > 1.5
            && quad_folded(in.quad_x, in.quad_y, in.prim_n));
}

// Whether the fragment's packet is a `POLY_FT4` the PCSX-Redux instrument
// walks along its outline, its corner UVs staged (`quad_walk_stage`), or an
// opaque flat triangle staged the same way. A split quad's UVs are staged too
// (`quad_split_known`), and its halves are walked as triangles.
fn quad_walked(in: VsOut) -> bool {
    return in.quad_u.x >= 0.0 && (in.prim_n != 4u || (in.cba_tsb.y & 0x0400u) != 0u);
}

// A split quad's corner colours as its packets carry them: the upload's
// bytes (`flat_b` with no flat refs, `r << 16 | g << 8 | b` plus one), each
// cued at its own corner the way the vertex stage cues its vertex's.
fn split_quad_corner_colours(fb: vec4<f32>, at: array<vec3<f32>, 4>, tsb: u32) -> vec4<u32> {
    var corners = at;
    var out = vec4<u32>(0u);
    for (var k = 0; k < 4; k = k + 1) {
        let w = u32(fb[k]);
        if w == 0u {
            return vec4<u32>(0u);
        }
        let raw = w - 1u;
        var c = vec3<f32>(f32(raw >> 16u), f32((raw >> 8u) & 0xFFu), f32(raw & 0xFFu));
        if u.palette.w > 0.5 && (tsb & 0x0800u) == 0u {
            c = palette_collapse_prim(c, tsb);
        }
        if cue_at_vertex() && !raised_cue_skipped(tsb) {
            c = psx_cue_colour_gte(vertex_cue_near(c), u.depth_cue.rgb * 255.0, vertex_ir0(corners[k]));
        }
        let b = vec3<u32>(clamp(round(c), vec3<f32>(0.0), vec3<f32>(255.0)));
        out[k] = ((b.x << 16u) | (b.y << 8u) | b.z) + 1u;
    }
    return out;
}

// The packet's triangle a fragment is drawn for. A folded quad's halves lie
// on one side of their shared edge and overlap, so no side test tells them
// apart there. The GPU draws each in turn, so a fragment is its own host
// triangle's half. PCSX-Redux draws the second half first: where both walks
// fill an opaque pixel it is the first's, unless `own` asks for the half the
// fragment came from (a blended pixel takes both, and a clear texel of the
// first shows the second).
fn fragment_tri(in: VsOut, host: vec2<f32>, own: bool) -> PrimTri {
    let p = vec2<i32>(floor(in.clip_pos.xy));
    if !quad_folded(in.quad_x, in.quad_y, in.prim_n) {
        return prim_tri_walked(in.quad_x, in.quad_y, in.prim_n, host, p, pcsx_exact_spans());
    }
    let first = PrimTri(vec3<i32>(in.quad_x.xyz), vec3<i32>(in.quad_y.xyz));
    let second = PrimTri(vec3<i32>(in.quad_x.yzw), vec3<i32>(in.quad_y.yzw));
    // A host triangle's corner weights hold a zero for the corner it lacks. A
    // ground cell's record lists its corners in another order, its first and
    // last in the same places.
    var take_second = in.prim_bary.x == 0.0 && in.prim_bary.w != 0.0;
    if apart_swapped(in) {
        take_second = !take_second;
    }
    if u.psx_params.z > 2.5 && in.prim_n == 4u {
        let a = tri_span_has(first, p);
        let b = tri_span_has(second, p);
        if take_second {
            take_second = !a || (b && own);
        } else {
            take_second = b && !a;
        }
    }
    if take_second {
        return second;
    }
    return first;
}

// Whether a folded walk-ground cell's second half covers this fragment of its
// first. The console draws the halves in turn, so the second is on top, where
// the depth test keeps the first of two equal links. The test leaves out the
// second half's own edges, which the host's fill rule decides. A cell's texels
// are opaque, so nothing of the first shows through; another mesh's folded quad
// can hold clear ones and keeps the depth test's order. PCSX-Redux walks the
// cell whole, and its walk leaves pixels of a folded one the halves cover. A
// frame held to that walk's spans holds every cell to them.
fn folded_cell_covered(in: VsOut) -> bool {
    if u.psx_params.z < 1.5 || in.prim_n != PRIM_GROUND_CELL
        || !(quad_folded(in.quad_x, in.quad_y, in.prim_n) || pcsx_exact_spans()) {
        return false;
    }
    if u.psx_params.z > 2.5 {
        return !quad_walk_covers(floor(in.clip_pos.xy), in.quad_x, in.quad_y);
    }
    if in.prim_bary.w != 0.0 {
        return false;
    }
    let p = prim_host_point(in.clip_pos.xy, u.psx_params.z);
    let a = vec2<f32>(in.quad_x.y, in.quad_y.y);
    let b = vec2<f32>(in.quad_x.w, in.quad_y.w);
    let c = vec2<f32>(in.quad_x.z, in.quad_y.z);
    let e = vec3<f32>(quad_turn(a, b, p), quad_turn(b, c, p), quad_turn(c, a, p));
    return all(e > vec3<f32>(0.0)) || all(e < vec3<f32>(0.0));
}

// The packet colour of a split quad's fragment (`quad_split_known`): the walked
// half's corners read from the packet, as `fragment_sample_uv` reads its UVs,
// where the fragment's own plane reads them a step apart: extrapolated to the
// corner it lacks (the walk handed the fragment from the other half's host
// triangle, at a battle ground cell's tip), or steep (a ray). `prim` otherwise.
fn split_quad_colour(
    in: VsOut, prim: vec3<f32>, dx: vec3<f32>, dy: vec3<f32>, z: f32, drawn: u32, own: bool,
) -> vec3<f32> {
    if !quad_split_known(in) || (in.wound.x & QUAD_C_STAGED) == 0u || z < 1.5 {
        return prim;
    }
    let p = in.wound.yzw;
    let quad_c = vec4<u32>(
        p.x >> 8u,
        ((p.x & 0xFFu) << 16u) | (p.y >> 16u),
        ((p.y & 0xFFFFu) << 8u) | (p.z >> 24u),
        p.z & 0xFFFFFFu,
    );
    let frag = in.clip_pos.xy;
    let host = prim_host_point(frag, z);
    let t = fragment_tri(in, host, own);
    let second = all(t.x == vec3<i32>(in.quad_x.yzw)) && all(t.y == vec3<i32>(in.quad_y.yzw))
        && !(all(t.x == vec3<i32>(in.quad_x.xyz)) && all(t.y == vec3<i32>(in.quad_y.xyz)));
    // A fragment on the shared edge itself weighs neither lone corner, so its
    // host triangle is unknown: the packet's corners serve it too. So do they
    // the walked half's own fragment, once its third corner reads back as well:
    // a ray's plane runs its whole colour across a pixel.
    let own_half = select(in.prim_bary.x, in.prim_bary.w, second) != 0.0;
    let lone = select(0, 2, second);
    let at = prim_drawn_at(t, in.quad_x, in.quad_y, in.prim_n, drawn);
    let words = select(quad_c.xyz, quad_c.yzw, second);
    let both = select(vec2<i32>(1, 2), vec2<i32>(0, 1), second);
    var raw = vec3<i32>(0);
    for (var i = 0; i < 3; i = i + 1) {
        let shift = u32(16 - 8 * i);
        let pc = vec3<i32>((words >> vec3<u32>(shift)) & vec3<u32>(0xFFu));
        let a = prim_corner_bytes(at, in.prim_color[i], dx[i], dy[i], host);
        // Only where the corners both halves share read back the packet's, to
        // the host's own precision: it snaps a corner to `1/256` of a pixel,
        // so a sliver one or two pixels wide reads its corners off by that
        // share of a gradient that runs its whole colour across a pixel.
        let slack = i32((abs(dx[i]) + abs(dy[i])) * PCSX_EDGE_MARGIN) + 1;
        if abs(a[both.x] - pc[both.x]) > slack || abs(a[both.y] - pc[both.y]) > slack
            || (own_half && abs(a[lone] - pc[lone]) > slack) {
            return prim;
        }
        raw[i] = prim_interp(t, pc, frag, z);
    }
    prim_raw = raw;
    return vec3<f32>(clamp(raw, vec3<i32>(0), vec3<i32>(255)));
}

// Whether the fragment's packet is a quad the instrument splits into two
// triangle walks, its corner UVs staged whole. The walk can hand a pixel to
// the half whose host triangle does not reach it (the widened halves meet a
// hair off the walk's shared edge, so at a quad's tip only the other host
// triangle offers the pixel); that fragment's own plane extrapolated to the
// walk's half reads its UVs off by a texel, where the packet's corners read
// them exactly (a battle ground cell's right tip took the texel beside
// retail's).
fn quad_split_known(in: VsOut) -> bool {
    return u.psx_params.z > 2.5 && in.prim_n == 4u && in.quad_u.x >= 0.0
        && (in.cba_tsb.y & 0x0400u) == 0u;
}

// Whether a ground cell's fragment is off its second half. On corners drawn
// past the packet's (`ground_cell_margin`) a pixel of the walk can lie outside
// both halves, where the side test `t` comes from names either: the corner
// weights name the host's own triangle, whose UV plane the fragment carries.
fn ground_cell_second(in: VsOut, t: PrimTri) -> bool {
    if ground_cell_bent(in.quad_x, in.quad_y) {
        return false;
    }
    if pcsx_exact_spans() {
        return in.prim_bary.x == 0.0 && in.prim_bary.w != 0.0;
    }
    return all(t.x == vec3<i32>(in.quad_x.yzw)) && all(t.y == vec3<i32>(in.quad_y.yzw));
}

// The fragment's sample UV: the quad walk on such a primitive, else the texel
// rule of its triangle.
fn fragment_sample_uv(
    in: VsOut,
    uv_dx: vec2<f32>,
    uv_dy: vec2<f32>,
    bary_dx: vec4<f32>,
    bary_dy: vec4<f32>,
    own: bool,
) -> vec2<f32> {
    if tri_walked(in) {
        let t = PrimTri(vec3<i32>(in.quad_x.xyz), vec3<i32>(in.quad_y.xyz));
        let p = vec2<i32>(floor(in.clip_pos.xy));
        let tex = vec2<i32>(
            pcsx_interp(t, vec3<i32>(in.quad_u.xyz), p, false), pcsx_interp(t, vec3<i32>(in.quad_v.xyz), p, false),
        );
        return vec2<f32>(tex & vec2<i32>(255)) + vec2<f32>(0.5);
    }
    if u.psx_params.z > 2.5 && quad_walked(in) {
        return quad_walk_page_uv(
            floor(in.clip_pos.xy), in.quad_x, in.quad_y, in.quad_u, in.quad_v, in.cba_tsb.y,
        );
    }
    if u.psx_params.z >= 1.5 && in.prim_n >= 3u {
        let z = u.psx_params.z;
        let host = prim_host_point(in.clip_pos.xy, z);
        let t = fragment_tri(in, host, own);
        var at = prim_drawn_at(t, in.quad_x, in.quad_y, in.prim_n, prim_drawn(in));
        if z > 2.5 && in.prim_n == PRIM_GROUND_CELL {
            let second = ground_cell_second(in, t);
            at = ground_cell_host_at(second, in.quad_x, in.quad_y);
        }
        var cu = prim_corner_bytes(at, in.uv_affine.x, uv_dx.x, uv_dy.x, host);
        var cv = prim_corner_bytes(at, in.uv_affine.y, uv_dx.y, uv_dy.y, host);
        if quad_split_known(in) {
            // The packet's own corner UVs, whichever half's host triangle the
            // fragment came from (`quad_split_known`).
            let second = all(t.x == vec3<i32>(in.quad_x.yzw)) && all(t.y == vec3<i32>(in.quad_y.yzw))
                && !(all(t.x == vec3<i32>(in.quad_x.xyz)) && all(t.y == vec3<i32>(in.quad_y.xyz)));
            let pu = vec3<i32>(select(in.quad_u.xyz, in.quad_u.yzw, second));
            let pv = vec3<i32>(select(in.quad_v.xyz, in.quad_v.yzw, second));
            // Only where the fragment's own UVs are the packet's: the two
            // corners both halves share read back the same from either plane,
            // and a draw whose vertex stage moves its UVs (a scrolling
            // backdrop) keeps its own.
            let both = select(vec2<i32>(1, 2), vec2<i32>(0, 1), second);
            // A host triangle's corner weights hold a zero for the corner it
            // lacks: `v3` on the first half, `v0` on the second. A fragment
            // on the shared edge weighs neither and may be either half's.
            let crossed = select(in.prim_bary.x, in.prim_bary.w, second) == 0.0;
            // Read to the host's own precision, as `split_quad_colour` reads
            // its corners: a one-pixel sliver runs tens of texels a pixel, so
            // its shared corners read back a texel or two off, and its own
            // plane then takes a texel from outside the quad. A plane under
            // half that steep still has to read them exactly.
            let slack_u = i32((abs(uv_dx.x) + abs(uv_dy.x)) * PCSX_EDGE_MARGIN + 0.5);
            let slack_v = i32((abs(uv_dx.y) + abs(uv_dy.y)) * PCSX_EDGE_MARGIN + 0.5);
            // The walked half's own fragment needs its third corner read back
            // as well: a ray's tip moved out in full (`pcsx_edge_margin`)
            // steepens that plane too.
            let lone = select(0, 2, second);
            let whole = crossed
                || (abs(cu[lone] - pu[lone]) <= slack_u && abs(cv[lone] - pv[lone]) <= slack_v);
            if whole && abs(cu[both.x] - pu[both.x]) <= slack_u && abs(cu[both.y] - pu[both.y]) <= slack_u
                && abs(cv[both.x] - pv[both.x]) <= slack_v && abs(cv[both.y] - pv[both.y]) <= slack_v {
                cu = pu;
                cv = pv;
            }
        }
        if z > 2.5 && in.prim_n == PRIM_GROUND_CELL {
            // The emitter's `FT4`, which the walk takes whole. A cell's UVs
            // are a rectangle's corners, so the three here give the fourth.
            let second = ground_cell_second(in, t);
            var qu = vec4<i32>(cu, cu.y + cu.z - cu.x);
            var qv = vec4<i32>(cv, cv.y + cv.z - cv.x);
            if second {
                qu = vec4<i32>(cu.x + cu.y - cu.z, cu);
                qv = vec4<i32>(cv.x + cv.y - cv.z, cv);
            }
            return quad_walk_page_uv(
                floor(in.clip_pos.xy), in.quad_x, in.quad_y, vec4<f32>(qu), vec4<f32>(qv), in.cba_tsb.y,
            );
        }
        let tex = vec2<i32>(prim_interp(t, cu, in.clip_pos.xy, z), prim_interp(t, cv, in.clip_pos.xy, z));
        return vec2<f32>(tex & vec2<i32>(255)) + vec2<f32>(0.5);
    }
    return psx_texel_uv(in.uv_affine, uv_dx, uv_dy, in.prim_bary, bary_dx, bary_dy, in.clip_pos.x);
}

// The battle ground grid's tile (`legaia_scene_formats::battle_backdrop`:
// CLUT `0x77C0`, 4bpp page `0x0D`).
fn is_battle_ground(cba: u32, tsb: u32) -> bool {
    return (cba & 0x7FFFu) == 0x77C0u && (tsb & 0x1FFu) == 0x00Du;
}

// The affine emulation, for a driver whose `linear` (`NoPerspective`)
// interpolation is not to be trusted (the Android build's default): off in
// the source, switched on where the shader module is made (`shaders::with_affine_emulation`, which also
// drops the three `@interpolate(linear)` attributes, so `uv_affine`,
// `prim_color` and `prim_bary` interpolate with perspective, and opens
// `fs_main` and `blend_pass_color` on `affine_inputs`). The vertex
// stage sends each times the clip `w`; `@builtin(position).w` is the
// interpolated `1 / w`, so `persp(a * w) * (1 / w)` is `a` interpolated
// linearly in screen space.
const AFFINE_EMULATION: u32 = 0u;

fn affine_inputs(in: VsOut) -> VsOut {
    if AFFINE_EMULATION == 0u {
        return in;
    }
    var o = in;
    let k = in.clip_pos.w;
    o.uv_affine = in.uv_affine * k;
    o.prim_color = in.prim_color * k;
    o.prim_bary = in.prim_bary * k;
    return o;
}

@fragment
fn fs_main(in: VsOut, @builtin(front_facing) host_facing: bool) -> @location(0) vec4<f32> {
    // affine entry
    let front_facing = packet_facing(in, host_facing);
    // Taken ahead of any discard, in uniform control flow.
    let uv_dy = dpdy(in.uv_affine);
    let bary_dy = dpdy(in.prim_bary);
    let uv_dx = dpdx(in.uv_affine);
    let bary_dx = dpdx(in.prim_bary);
    let prim_dx = dpdx(in.prim_color);
    let prim_dy = dpdy(in.prim_color);
    // Object-effect clip of a raised `+0x42` (see EFFECT_CLIP_WGSL).
    if effect_clipped(in.world_pos) {
        discard;
    }
    // Retail GTE NCLIP winding rejection (see MeshUniforms.flags).
    if winding_dropped(in, front_facing) || folded_cell_covered(in) {
        discard;
    }
    // Double-sided prim pairs (CBA bit 15, set by
    // `legaia_tmd::mesh::mark_double_sided_pairs`): draw only the
    // camera-facing copy - the per-prim NCLIP retail applies, which the
    // both-sided pipelines otherwise lose, leaving the two coincident copies
    // to z-fight. The field frame draws retail vertices under one net
    // reflection (camera-side Y flip), so retail's visible faces arrive CW
    // in framebuffer space = NOT front_facing under the pipelines' default
    // Ccw front-face (same parity as the cutscene NCLIP mode 2 above).
    if pair_copy_hidden(in, front_facing) {
        discard;
    }
    // Camera-occlusion fade (opt-in see-through-walls enhancement):
    // screen-door discard of fragments between the camera and the player.
    // Identity while disabled - `occl_keep` returns 1.0 and no threshold
    // reaches it (see the prelude's `occl_bayer`).
    let tsb = in.cba_tsb.y;
    let cba = in.cba_tsb.x;
    // The battle ground diagnostic (`Renderer::set_ground_diag`), a bit set
    // on the ground tile's fragments only: 1 drops the cue, 2 takes one
    // texel of the tile, 4 a fixed packet colour, 8 skips enhanced
    // lighting, 16 the occlusion fade, 32 shows the packet colour raw, 256
    // the flat packet colour raw (64 / 128 set it in the vertex stage).
    let ground_diag = select(0u, ground_diag_mode(), is_battle_ground(cba, tsb));
    if ((u.flags.z % 2.0) > 0.75 && (ground_diag & 16u) == 0u
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    // Prologue palette-collapse grade: retail rewrites the scene's uploaded
    // CLUTs (and TMD colour words) to the gold law at load; the engine's
    // VRAM carries the disc palettes, so the law applies per decoded texel
    // (exactly equivalent - see `palette_law_word`). Transparency is judged
    // on the word below, which the law preserves (0 -> 0, STP kept). The
    // texel is the nearest one, or the opt-in filter's (`sample_prim_texel`).
    let palette_on = u.palette.w > 0.5;
    var tin = taa_dejittered(in, uv_dx, uv_dy, bary_dx, bary_dy);
    var sample_uv = fragment_sample_uv(tin, uv_dx, uv_dy, bary_dx, bary_dy, false);
    if (ground_diag & 2u) != 0u {
        sample_uv = vec2<f32>(208.5);
        tin.uv_affine = sample_uv;
    }
    var texel = sample_prim_texel(
        sample_uv,
        tin.uv_affine, uv_dx, uv_dy, tin.prim_bary, bary_dx, bary_dy, cba, tsb, palette_on,
    );
    // Where a folded quad's first half has a clear texel its second, drawn
    // before it, shows through (`fragment_tri`).
    var own_half = false;
    if texel.color.a <= 0.0 && quad_split_known(in) {
        own_half = true;
        texel = sample_prim_texel(
            fragment_sample_uv(tin, uv_dx, uv_dy, bary_dx, bary_dy, true),
            tin.uv_affine, uv_dx, uv_dy, tin.prim_bary, bary_dx, bary_dy, cba, tsb, palette_on,
        );
    }
    let word = texel.word;
    let color = texel.color;

    // Discard fully transparent texels (PSX STP=0 with all-zero pixel) so
    // characters with cutout textures don't render solid black quads.
    if color.a <= 0.0 {
        discard;
    }

    // PSX semi-transparency, opaque pass: STP texels of a semi-transparent
    // prim (TSB bit 15 = the engine-packed ABE enable) belong to the blend
    // pass - defer them. Gated on the semi-blend flag (`flags.y`, default on),
    // the same flag the CPU-side blend pass keys off; when it is off the prim
    // draws fully opaque.
    // `flags.y >= 1.5`: the draw's colour word forces ABE on every prim.
    if u.flags.y >= 0.5 && ((tsb & 0x8000u) != 0u || u.flags.y >= 1.5)
        && ((word >> 15u) & 1u) == 1u {
        discard;
    }

    // Retail's lighting: modulate the texel by the prim's baked colour word
    // (`texel * colour / 128`), then apply the GTE depth cue. No light source,
    // no normals - see `psx_modulate`. The TMD normals are still carried on
    // the vertex (the lit descriptor rows do author them) but retail never
    // feeds them to the GTE on the field path; only the OPT-IN dynamic-light
    // enhancement below consumes them (identity when disabled, the default).
    // In palette mode the corners carry the gold collapse of the authored
    // words already (the vertex stage).
    var prim = in.prim_color;
    if in.prim_n >= 3u {
        prim = prim_colour_on(
            fragment_tri(in, prim_host_point(in.clip_pos.xy, u.psx_params.z), own_half),
            in.prim_color, prim_dx, prim_dy, in.quad_x, in.quad_y, in.prim_n,
            in.clip_pos.xy,
            prim_colour_rule(
                u.psx_params.z,
                draw_dither(in.clip_pos.z) < 0.5 && (tsb & 0x8000u) == 0u && u.flags.y < 1.5,
            ), prim_drawn(in),
        );
        prim = split_quad_colour(
            in, prim, prim_dx, prim_dy,
            prim_colour_rule(
                u.psx_params.z,
                draw_dither(in.clip_pos.z) < 0.5 && (tsb & 0x8000u) == 0u && u.flags.y < 1.5,
            ), prim_drawn(in), own_half,
        );
    } else {
        prim = psx_packet_colour(
            pcsx_span_colour(in.prim_color, prim_dx, tin.prim_bary, bary_dx, in.clip_pos.x),
            u.psx_params.z,
        );
    }
    if (ground_diag & 4u) != 0u {
        prim = vec3<f32>(160.0);
    }
    if (ground_diag & 32u) != 0u {
        return vec4<f32>(clamp(in.prim_color / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    if (ground_diag & 256u) != 0u {
        return vec4<f32>(clamp(in.prim_color_flat / 255.0, vec3<f32>(0.0), vec3<f32>(1.0)), 1.0);
    }
    // Retail order: DPCS blends the PACKET COLOUR toward the far colour, then
    // the GPU multiplies the texel by the result and saturates. A cued draw
    // therefore cues `prim` here, ahead of the modulate - see `psx_cue_colour`
    // for what the other order loses on a bright texture. The grade tint
    // models the amber modulation colour and belongs to the near term only;
    // the far colour is staged in absolute display units and is not re-tinted.
    //
    // Palette mode replaces the pixel multiply with the texel/packet collapse
    // above (`apply_grade` would double-grade), carries the global screen
    // tint in `palette.rgb`, and makes the view-depth cue ramp inert - the
    // opening capture shows every render node holds `IR0 = 0` across the
    // prologue, so the far-field crush is entirely the palette law + the
    // amber packet words, not a depth cue.
    var ir0 = select(u.depth_cue.a, 0.0, palette_on && cue_at_vertex());
    if !palette_on {
        ir0 = cue_ramp_ir0(u.depth_cue.a, u.cue_ramp, in.clip_pos.w);
        if (tsb & CUE_SKIP_TSB_BIT) != 0u {
            ir0 = 0.0;
        }
        if (ground_diag & 1u) != 0u {
            ir0 = 0.0;
        }
    }
    let cue_first = !palette_on && ir0 > 0.0;
    if cue_first && !cue_at_vertex() {
        prim = psx_cue_colour(apply_grade(prim, u.grade), u.depth_cue.rgb * 255.0, ir0);
    }
    // PSX mode blends at the GPU's precision, an 8-bit value the write then
    // cuts (`psx_write5`); the clean path keeps the continuous blend.
    var lit = psx_modulate(color.rgb, prim);
    if u.psx_params.z >= 0.5 {
        lit = psx_modulate_gpu(color.rgb, prim);
    }
    let geo_n = cross(dpdx(in.world_pos), dpdy(in.world_pos));
    let pg = scene_point_gain(in.world_w, in.normal, geo_n);
    var enhanced = dyn_window(
        dyn_light(
            lit, in.normal, geo_n, in.clip_pos.xy, u.psx_params.xy, u.light_dir, u.light_color, pg,
            (tsb & 0x2000u) != 0u,
        ),
        color.rgb, u.light_dir, (tsb & 0x1000u) != 0u,
    );
    if (ground_diag & 8u) != 0u {
        enhanced = lit;
    }
    var cued: vec3<f32>;
    if palette_on {
        cued = psx_depth_cue(
            enhanced * u.palette.rgb,
            dyn_far(psx_modulate(color.rgb, u.depth_cue.rgb * 255.0), u.light_dir, u.light_color),
            ir0,
        );
    } else if cue_first {
        cued = enhanced;
    } else {
        cued = apply_grade(enhanced, u.grade);
    }
    // The PCSX-Redux instrument (`dither >= 1.5`) dithers a Gouraud polygon
    // only: that emulator draws a flat-shaded textured one at 5 bits, the
    // modulate floored and nothing added (`getTextureTransColShade`). The
    // packet colour's derivative tells the two apart: zero across a flat
    // polygon's four-pixel quad, and across a Gouraud one whose corners
    // happen to agree, which that emulator still dithers: a draw-time
    // Gouraud packet carries `TSB_GOURAUD_BIT` for that case.
    let flat = pcsx_flat_shaded(fwidth(in.prim_color)) && (tsb & 0x4400u) != 0x4000u;
    var dither = draw_dither(in.clip_pos.z);
    if dither >= 1.5 && flat {
        dither = 0.0;
    }
    var rgb = psx_write5(cued, in.clip_pos.xy, u.psx_params.z, dither);
    // A channel stepped below zero is a negative product, which that emulator
    // takes for an overflow and stores at its full value.
    if u.psx_params.z > 2.5 {
        rgb = select(rgb, vec3<f32>(248.0 / 255.0), (prim_raw < vec3<i32>(0)) & (color.rgb > vec3<f32>(0.0)));
    }
    return vec4<f32>(rgb, color.a);
}

// PSX semi-transparency blend pass: re-draws the semi-transparent prims
// (the per-ABR-mode index tail) keeping ONLY texels whose STP bit is set -
// the exact complement of the opaque pass's deferral. `mode` is the ABR
// mode: the fragment writes that mode's foreground term and the rest of the
// equation is fixed-function blend state (`psx_blend`). The foreground is a
// texture-blended value like the opaque pass's, so in PSX mode it is dithered
// to 5 bits before the blend reads it; the 5-bit blend itself is not dithered.
// The draw mode's dither word as it reaches a primitive whose fragment
// depth is `frag_z` (its link's): `psx_params.w`, except nearer than the
// frame's dither cut (`dither_cut_depth`), behind a draw-mode packet that
// lowered the bit part of the way down the table.
fn draw_dither(frag_z: f32) -> f32 {
    if frag_z > 1.0 - dither_cut_depth() {
        return 0.0;
    }
    return u.psx_params.w;
}

// What the last `blend_pass_color` modulated, for `renderer::pcsx_wrap`: the
// 5-bit texel, and whether the emulator blends in 8 bits ahead of its dither.
var<private> wrap_texel: vec3<i32> = vec3<i32>(0);
var<private> wrap_dithered: bool = false;

fn blend_pass_color(in: VsOut, host_facing: bool, mode: u32) -> vec4<f32> {
    // affine entry
    let front_facing = packet_facing(in, host_facing);
    let uv_dy = dpdy(in.uv_affine);
    let bary_dy = dpdy(in.prim_bary);
    let uv_dx = dpdx(in.uv_affine);
    let bary_dx = dpdx(in.prim_bary);
    let prim_dx = dpdx(in.prim_color);
    let prim_dy = dpdy(in.prim_color);
    if effect_clipped(in.world_pos) {
        discard;
    }
    // Retail GTE NCLIP winding rejection, the same test as the opaque entry:
    // retail's prim leaves cull a semi prim's back face exactly as they cull
    // an opaque one, so without it an open translucent strand blends twice
    // wherever its far side faces the camera.
    if winding_dropped(in, front_facing) {
        discard;
    }
    // Double-sided pair copies: blend only the camera-facing one (see
    // fs_main - same rule so a flagged semi prim can't double-blend).
    if pair_copy_hidden(in, front_facing) {
        discard;
    }
    // Camera-occlusion fade: same screen-door as the opaque pass, so a
    // semi-transparent wall patch (water panes, glass) opens up too.
    if ((u.flags.z % 2.0) > 0.75
        && occl_bayer(in.clip_pos.xy) >= occl_keep(in.clip_pos.xy, in.clip_pos.w, u.flags.z)) {
        discard;
    }
    let tsb = in.cba_tsb.y;
    let cba = in.cba_tsb.x;
    // Same prologue palette-collapse and texel as the opaque pass (the law
    // preserves 0 and STP, so the discard test below reads the same).
    let palette_on = u.palette.w > 0.5;
    let tin = taa_dejittered(in, uv_dx, uv_dy, bary_dx, bary_dy);
    let texel = sample_prim_texel(
        fragment_sample_uv(tin, uv_dx, uv_dy, bary_dx, bary_dy, true),
        tin.uv_affine, uv_dx, uv_dy, tin.prim_bary, bary_dx, bary_dy, cba, tsb, palette_on,
    );
    let word = texel.word;
    // Texel 0x0000 never draws; STP=0 texels were already drawn opaque by
    // the first pass. 0x8000 (black + STP) correctly blends.
    if word == 0u || ((word >> 15u) & 1u) == 0u {
        discard;
    }
    let color = texel.color;
    // Semi-transparent prims are texture-blended by the GPU exactly like the
    // opaque ones - the modulation happens before the blend equation, so it
    // applies here too, and the opt-in dynamic light matches the opaque pass
    // (identity when disabled) so lit water/glass composites consistently.
    var prim = in.prim_color;
    if in.prim_n >= 3u {
        prim = prim_colour_on(
            fragment_tri(in, prim_host_point(in.clip_pos.xy, u.psx_params.z), true),
            in.prim_color, prim_dx, prim_dy, in.quad_x, in.quad_y, in.prim_n,
            in.clip_pos.xy, u.psx_params.z, prim_drawn(in),
        );
        prim = split_quad_colour(in, prim, prim_dx, prim_dy, u.psx_params.z, prim_drawn(in), true);
    } else {
        prim = psx_packet_colour(
            pcsx_span_colour(in.prim_color, prim_dx, tin.prim_bary, bary_dx, in.clip_pos.x),
            u.psx_params.z,
        );
    }
    // Same cue-then-modulate order as the opaque pass (see fs_main).
    var ir0 = select(u.depth_cue.a, 0.0, palette_on && cue_at_vertex());
    if !palette_on {
        ir0 = cue_ramp_ir0(u.depth_cue.a, u.cue_ramp, in.clip_pos.w);
        if (tsb & CUE_SKIP_TSB_BIT) != 0u {
            ir0 = 0.0;
        }
    }
    let cue_first = !palette_on && ir0 > 0.0;
    if cue_first && !cue_at_vertex() {
        prim = psx_cue_colour(apply_grade(prim, u.grade), u.depth_cue.rgb * 255.0, ir0);
    }
    var lit = psx_modulate(color.rgb, prim);
    let console = u.psx_params.z >= 0.5 && u.psx_params.z < 2.5;
    if console {
        lit = psx_modulate_gpu(color.rgb, prim);
    }
    // The modulate before its saturation: the PCSX-Redux instrument blends
    // it raw (`psx_blend::PCSX_MODULATE_MAX`), so a packet colour above
    // `0x80` reaches its blend at up to twice the texel.
    let raw_gain = select(
        vec3<f32>(1.0),
        max(color.rgb * prim / 128.0, vec3<f32>(0.0)) / max(lit, vec3<f32>(1e-6)),
        lit > vec3<f32>(0.0),
    );
    let geo_n = cross(dpdx(in.world_pos), dpdy(in.world_pos));
    let pg = scene_point_gain(in.world_w, in.normal, geo_n);
    let enhanced = dyn_window(
        dyn_light(
            lit, in.normal, geo_n, in.clip_pos.xy, u.psx_params.xy, u.light_dir, u.light_color, pg,
            (tsb & 0x2000u) != 0u,
        ),
        color.rgb, u.light_dir, (tsb & 0x1000u) != 0u,
    );
    var cued: vec3<f32>;
    if palette_on {
        cued = psx_depth_cue(
            enhanced * u.palette.rgb,
            dyn_far(psx_modulate(color.rgb, u.depth_cue.rgb * 255.0), u.light_dir, u.light_color),
            ir0,
        );
    } else if cue_first {
        cued = enhanced;
    } else {
        cued = apply_grade(enhanced, u.grade);
    }
    // The GPU reads the foreground as a saturated 5-bit channel
    // (`psx_blend_foreground`). Off PSX mode the blend state finishes the
    // equation with the mode's factor (`psx_blend::src_shader_scale`), as it
    // does on the browser play page.
    let flat = pcsx_flat_shaded(fwidth(in.prim_color)) && (tsb & 0x4400u) != 0x4000u;
    let pcsx_dithered = draw_dither(in.clip_pos.z) >= 1.5 && !flat;
    wrap_texel = vec3<i32>(round(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0));
    wrap_dithered = pcsx_dithered;
    if u.psx_params.z < 0.5 {
        var fg = psx_blend_foreground(cued);
        if pcsx_dithered {
            fg = psx_blend_foreground_pcsx(cued, in.clip_pos.xy);
        }
        return vec4<f32>(fg * psx_blend_scale(mode), 1.0);
    }
    // The console writes the modulated texel down to 5 bits, dithered or not,
    // and blends that, whatever the mode, as it writes an opaque texel.
    if console {
        let f = psx_write5(cued, in.clip_pos.xy, u.psx_params.z, draw_dither(in.clip_pos.z));
        return vec4<f32>(psx_blend_term_gpu(psx_bin5(f), mode), 1.0);
    }
    // PSX mode: the foreground term of the GPU's 5-bit result
    // (`psx_blend`, "The GPU's 5-bit arithmetic"). The PCSX-Redux instrument
    // blends a Gouraud foreground in 8 bits, `(t5 * c8) >> 4`, before its
    // dither. A flat textured polygon it walks in pixel pairs
    // (`getTextureTransColShade32`), whose mode 0 is the console's average
    // `(128 * B + t5 * c8) >> 8`; its mode 3 quarters the texel before the
    // modulate, `((t5 >> 2) * c8) >> 7`, as the console's `F >> 2` does not.
    if pcsx_dithered {
        // Unsaturated: `cued` is `texel5 / 31 * colour / 128`, up to
        // `255 / 128`, and the emulator blends the raw product.
        let m8 = floor(clamp(cued * raw_gain, vec3<f32>(0.0), vec3<f32>(255.0 / 128.0)) * 248.0 + 0.001);
        return vec4<f32>(psx_blend_term_pcsx_dithered(m8, psx_pcsx_dither_offset(in.clip_pos.xy), mode), 1.0);
    }
    let f5 = floor(clamp(cued, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0 + 0.001);
    // The texel's share of the modulate, `cued` over the texel.
    let t5 = round(clamp(color.rgb, vec3<f32>(0.0), vec3<f32>(1.0)) * 31.0);
    let gain = select(vec3<f32>(0.0), cued * raw_gain * 31.0 / max(t5, vec3<f32>(1.0)), t5 > vec3<f32>(0.0));
    // A Gouraud polygon behind the frame's dither cut walks a pixel at a time
    // (`getTextureTransColShadeX`), on the odd pixel's own arithmetic: its
    // mode-2 green and blue round the subtrahend up, so a drop shadow under an
    // armed wash takes a step more blue than red.
    if !flat || pcsx_odd_pixel(in) {
        let f = min(pcsx_odd_pixel_foreground(t5, gain, mode), vec3<f32>(31.0));
        return vec4<f32>(f * (8.0 / 255.0), 1.0);
    }
    if mode == 3u {
        // `(t5 >> 2) * c8 >> 7`.
        let fk = min(floor(floor(t5 / 4.0) * gain + 0.001), vec3<f32>(31.0));
        return vec4<f32>(fk * (8.0 / 255.0), 1.0);
    }
    if mode == 0u {
        // `(128 * B + t5 * c8) >> 8` takes the raw product: the emulator
        // saturates only the sum, so a packet colour above `0x80` carries a
        // foreground past 31 into the average (a slime under its white tint,
        // `0xFF`, reads up to four steps brighter than a saturated one).
        // Half a bin per step over the background's `K * B`, as the console
        // term, the product whole (`floor((B + p) / 2)` for an integer `B`
        // is `(B + floor(p)) >> 1`).
        let fu = min(floor(t5 * gain + 0.001), vec3<f32>(61.0));
        let f0 = select(f5, fu, fu > vec3<f32>(31.0));
        return vec4<f32>(f0 * (4.0 / 255.0), 1.0);
    }
    return vec4<f32>(psx_blend_term_gpu(f5, mode), 1.0);
}

// The blend pass's per-ABR entries (`psx_blend::blend_entry`).
@fragment
fn fs_blend_half(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 0u);
}

@fragment
fn fs_blend(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 1u);
}

@fragment
fn fs_blend_sub(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 2u);
}

@fragment
fn fs_blend_quarter(in: VsOut, @builtin(front_facing) front_facing: bool) -> @location(0) vec4<f32> {
    return blend_pass_color(in, front_facing, 3u);
}
"#,
    super::texture_filter::texture_filter_wgsl!()
);
