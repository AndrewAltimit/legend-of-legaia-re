//! Retail's per-primitive near reject: the `OTZ` cut every TMD prim handler
//! runs before it links a packet.
//!
//! Each handler behind the per-prim dispatcher `FUN_80043390` projects its
//! corners (`RTPT` / `RTPS`), runs `AVSZ3` / `AVSZ4`, reads `OTZ` back and
//! drops the primitive when it is below the scratch halfword `0x1F80037E`
//! (kind 13, `FUN_80043768`: `mfc2 s2,$7` / `sub s1,s2,t4` / `bltz s1` at
//! `0x80043868..0x80043874`; `t4` is `lhu 0x6A(0x1F800314)` loaded per group
//! at `0x8004359C`). The dispatcher stages `ZSF3 = 0x555 >> s` and
//! `ZSF4 = 0x400 >> s` with `s` the ordering-table shift byte `0x1F8003A4`
//! (`0x80043568..0x8004357C`), so `OTZ` is the mean corner `SZ` shifted right
//! by `s`, and the cut drops a primitive whose mean depth is under
//! `0x10 << s`.
//!
//! The scene init (`FUN_8001D424` at `0x8001D4E8`, `FUN_8001DCF8` at
//! `0x8001DD5C`) writes `0x10` to `0x1F80037E`; the shift reads `3` in every
//! catalogued field state and `2` in every battle state. There is no
//! near-plane clip anywhere on this path, so a primitive whose mean depth sits
//! near or behind the eye is simply not drawn - where a port that projects it
//! and clips per pixel paints a huge stretched surface across the frame (a
//! battle body standing next to the camera, a wall the cutscene camera grazes).
//!
//! `SZ` is the GTE's saturated screen depth: a corner behind the eye
//! contributes `0`, not a negative depth, which is why the mean is taken over
//! clamped corners rather than over the primitive's centroid.
//!
//! Both hosts read this through their mesh vertex stage: every vertex carries
//! its primitive's corners ([`prim_corner_refs`]), and the stage computes the
//! same integer `OTZ` from the frame's matrix. [`prim_near_rejected`] is the
//! CPU statement of that test, kept in lockstep with the shaders by tests.
//!
//! REF: FUN_80043390, FUN_80043768

/// The `OTZ` floor the scene init stores in scratch `0x1F80037E`.
pub const NEAR_OTZ: i32 = 0x10;

/// The `OTZ` floor of a field actor that draws ten buckets nearer
/// (`+0x10 & 0x80800000`). `FUN_8001ADA4` lowers the ordering-table base by
/// `0x28` for its draw (`0x8001B204..0x8001B21C`), and the leaf links a
/// primitive at `base + (OTZ & 0xFFFC)` (`0x80043D74..0x80043D78`). Under
/// `0x28` that slot lies in front of the table's first, which `DrawOTag`
/// never reaches: the packet is built and not drawn. A RAM image of the
/// Muscle Dome's arena holds such packets of the ring's fence at
/// `0x800A3030`, the table starting at `0x800A3040`.
///
/// The field's alone (`sz_per_w` `6`): no battle table was read for it.
/// Shader twins: `NEAR_BASE_OTZ`.
///
/// PORT: FUN_8001ADA4 (`0x8001B204..0x8001B21C`, the primitives it loses)
///
/// REPLACED-BY: the mesh shaders' `NEAR_BASE_OTZ` floor, which both hosts run
/// on every field primitive; this is the value the shaders are held to.
pub const NEAR_BASE_OTZ: i32 = 0x28;

/// The floor a field primitive is held to: [`NEAR_BASE_OTZ`] on an actor that
/// draws ten buckets nearer, [`NEAR_OTZ`] on any other.
pub const fn field_near_otz(near_buckets: bool) -> i32 {
    if near_buckets {
        NEAR_BASE_OTZ
    } else {
        NEAR_OTZ
    }
}

/// Floats per vertex in a [`prim_corner_refs`] record: `[c0.xyz, n, c1.xyz,
/// c2.xyz, c3.xyz]`.
pub const PRIM_REF_FLOATS: usize = 13;

/// One vertex's primitive-corner record. `n` (lane 3) is the corner count -
/// `3`, `4`, or `5` for a quad drawn both sides ([`MASKED_QUAD`]) - or `0` when the vertex has no single owning primitive, which
/// the shaders read as "never reject".
pub type PrimRef = [f32; PRIM_REF_FLOATS];

/// How far under an integer a port depth may fall and still floor to it
/// ([`screen_z`]). Retail's `SZ` is an integer the GTE computes from integer
/// inputs; the port's is a float composed through the camera's matrices, a
/// few thousandths off. A corner retail puts exactly on the cut - PROT
/// 0922's arm-12 glow ring, locked in view space at `SZ = 64`, whose mean
/// `OTZ` in battle is the floor `0x10` itself - otherwise floors to `63` on
/// some frames and the whole ring drops out. The shaders carry the same
/// constant (`PRIM_NEAR_WGSL`, the play page's `primSz`).
pub const SZ_FLOAT_SLACK: f32 = 1.0 / 64.0;

/// The GTE's `SZ` for a view depth: floored to an integer (within
/// [`SZ_FLOAT_SLACK`]) and saturated to `0..=0xFFFF`.
pub fn screen_z(view_depth: f32) -> i32 {
    if view_depth.is_nan() {
        return 0;
    }
    ((view_depth + SZ_FLOAT_SLACK).floor() as i64).clamp(0, 0xFFFF) as i32
}

/// The `SZ` of the model vertex `c` under the depth row `row` (a clip
/// matrix's `w` row) at `sz_per_w` units each: `RTPS` floors the rotated
/// vertex, over `q3.12` entries, apart from the matrix's whole translation.
/// The twin of the vertex stages' `prim_sz` / `primSz`, so a primitive the
/// host sorts links where one the stages place does. Whole entries over a
/// whole vertex run in integers: four corners each read a unit up through
/// [`SZ_FLOAT_SLACK`] move a sum past the next entry.
pub fn corner_sz(row: [f32; 4], c: [f32; 3], sz_per_w: f32) -> i32 {
    let row = row.map(|v| v * sz_per_w);
    let t = f64::from((row[3] + SZ_FLOAT_SLACK).floor());
    let q = [row[0] * 4096.0, row[1] * 4096.0, row[2] * 4096.0];
    let whole = q.iter().all(|v| (v - v.round()).abs() < 0.03)
        && c.iter().all(|v| (v - v.round()).abs() < 0.002);
    let r = if whole {
        let sum: i64 = q
            .iter()
            .zip(c)
            .map(|(q, c)| q.round() as i64 * c.round() as i64)
            .sum();
        (sum >> 12) as f64
    } else {
        let sum: f32 = q
            .iter()
            .zip(c)
            .map(|(q, c)| (q + 0.0625).floor() / 4096.0 * c)
            .sum();
        f64::from((sum + SZ_FLOAT_SLACK).floor())
    };
    // A corner with no number saturates low, as `screen_z`'s does.
    (r + t).clamp(0.0, 65535.0) as i32
}

/// `AVSZ3` / `AVSZ4` over the corners' `SZ`, with the dispatcher's
/// `ZSF3 = 0x555 >> shift` / `ZSF4 = 0x400 >> shift`.
pub fn otz(sz: &[i32], ot_shift: u32) -> i32 {
    let sum: i64 = sz.iter().map(|&z| i64::from(z.clamp(0, 0xFFFF))).sum();
    let zsf: i64 = if sz.len() == 4 {
        0x400 >> ot_shift
    } else {
        0x555 >> ot_shift
    };
    ((zsf * sum) >> 12) as i32
}

/// Whether retail drops a primitive whose corners sit at `view_depths`.
pub fn prim_near_rejected(view_depths: &[f32], ot_shift: u32) -> bool {
    let sz: Vec<i32> = view_depths.iter().map(|&w| screen_z(w)).collect();
    otz(&sz, ot_shift) < NEAR_OTZ
}

/// The per-frame parameters both hosts' vertex stages read: `[enable,
/// sz_per_w, ot_shift, near_otz]`. `sz_per_w` converts the frame's clip `w`
/// into GTE `SZ` units (`1.0` for the field and battle cameras, whose `w` is
/// the eye-space depth). `None` is off.
///
/// `span_h` arms the GPU's polygon-size limit on top ([`gpu_span_rejected`]):
/// the `enable` lane then carries the projection's `H` (any value above `1.5`
/// reads as armed), which the span test needs for the GTE's divide.
pub fn shader_params(cut: Option<(f32, u32)>, span_h: Option<f32>) -> [f32; 4] {
    match cut {
        Some((sz_per_w, shift)) => [
            span_h.filter(|&h| h > 1.5).unwrap_or(1.0),
            sz_per_w,
            shift as f32,
            NEAR_OTZ as f32,
        ],
        None => [0.0; 4],
    }
}

/// [`shader_params`] for a frame that links by ordering-table entry
/// without the near reject: with no `cut`, `link` (`(sz_per_w, ot_shift)`)
/// fills the scale lanes and leaves `enable` at `0`, so the entry key has
/// its `SZ` scale and nothing is rejected (the overworld,
/// `camera_frame::prim_link_scale`). With a `cut`, the cut's own lanes win.
pub fn shader_params_linked(
    cut: Option<(f32, u32)>,
    span_h: Option<f32>,
    link: Option<(f32, u32)>,
) -> [f32; 4] {
    match (cut, link) {
        (None, Some((sz_per_w, shift))) => [0.0, sz_per_w, shift as f32, NEAR_OTZ as f32],
        _ => shader_params(cut, span_h),
    }
}

/// The depth (`SZ`) the farthest corner of a primitive must reach for a wide
/// clean frame to keep it past the polygon-size limit ([`keep_long`]).
///
/// A long panel beside the camera - the walls of `juui1`'s tunnel, for
/// one - runs from behind the eye far into the
/// scene, so its near corners are garbled and its span is past the limit.
/// Retail skips it, and the hole mostly falls outside the 4:3 picture; a
/// wider or pulled-back view shows it as a black wedge that comes and goes
/// with the camera. What the limit is there to keep off (a pillar at the
/// lens) stands wholly near the eye. The shortest panel measured, at the end of
/// that tunnel, reaches between `832` and `1024`.
/// Shader twins: `PRIM_LONG_REACH`.
pub const LONG_REACH_SZ: i32 = 800;

/// [`LONG_REACH_SZ`] for a wide view of a shot a script stages
/// ([`LongReach::Sky`]). The script framed the shot against the limit, which
/// keeps a room's near wall off the picture, so only a panel of a sky that
/// far off stays. `korout`'s dome surrounds the bridge: the panel beside the
/// lens is skipped, and a wide view of the shot showed black there.
/// Shader twins: `PRIM_SKY_REACH`.
pub const SKY_REACH_SZ: i32 = 8192;

/// Which primitives past the polygon-size limit a clean frame keeps because
/// it shows more of the scene than retail's (`field_view_window::long_reach`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum LongReach {
    /// None: retail's picture.
    #[default]
    Off,
    /// Those reaching [`LONG_REACH_SZ`] ahead.
    Panels,
    /// Those reaching [`SKY_REACH_SZ`] ahead.
    Sky,
}

/// [`shader_params`] for a frame that keeps the oversize primitives `reach`
/// names. Carried in the near floor's lane: its sign, and a half on top for
/// [`LongReach::Sky`]. A PSX-mode frame ignores it, and the near reject
/// itself is unchanged.
pub fn keep_long(params: [f32; 4], reach: LongReach) -> [f32; 4] {
    let floor = match reach {
        LongReach::Off => params[3],
        LongReach::Panels => -params[3],
        LongReach::Sky => -params[3] - 0.5,
    };
    [params[0], params[1], params[2], floor]
}

/// Whether [`keep_long`] keeps a primitive whose corners sit at
/// `view_depths` past the polygon-size limit.
pub fn long_kept(params: [f32; 4], view_depths: &[f32]) -> bool {
    let reach = if params[3].fract() == 0.0 {
        LONG_REACH_SZ
    } else {
        SKY_REACH_SZ
    };
    params[3] < 0.0
        && view_depths
            .iter()
            .any(|&w| screen_z(w * params[1]) >= reach)
}

/// The view depth (clip `w`) that `buckets` ordering-table slots span under
/// [`shader_params`]' parameters: a slot is `4 << ot_shift` `SZ` (the leaves'
/// `OTZ = (ZSF * sum) >> 12` with `ZSF4 = 0x400 >> ot_shift`, then `andi
/// 0xFFFC` on the byte offset), so `16` `SZ` in battle and `32` on the field,
/// over the frame's `sz_per_w`. Parameters that are off (`enable` zero) read
/// as the battle camera's (`sz_per_w = 1`, shift [`BATTLE_SHIFT_DEFAULT`]).
pub fn ot_buckets_view_depth(params: [f32; 4], buckets: u32) -> f32 {
    let (sz_per_w, shift) = if params[0] >= 0.5 && params[1] > 0.0 {
        (params[1], params[2] as u32)
    } else {
        (1.0, BATTLE_SHIFT_DEFAULT)
    };
    (buckets * (4 << shift)) as f32 / sz_per_w
}

/// The battle ordering table's shift (`0x1F8003A4 = 2` in every catalogued
/// battle state), the default [`ot_buckets_view_depth`] reads with.
pub const BATTLE_SHIFT_DEFAULT: u32 = 2;

/// The GPU's polygon-size limit: it skips a polygon whose screen corners lie
/// more than `1023` pixels apart horizontally or `511` vertically
/// ([`crate::prim_near_reject`]'s sibling cut, documented with the dance hall
/// in `minigame-dance.md`). Retail's prim leaves hand it the GTE's `SXY`
/// with no clip of their own, so a primitive with a corner just in front of
/// or behind the eye - a battle body seated between the camera and the
/// caster - projects across the screen and is not drawn, where a port that
/// clips per pixel paints it as long shards over the frame.
pub const GPU_MAX_SPAN: [f32; 2] = [1023.0, 511.0];

/// One corner's GTE screen offset from the projection centre, from its clip
/// coordinates, as the `SXY` the GPU receives: `RTPS` saturates `IR1` /
/// `IR2` to `-0x8000..=0x7FFF` and divides by `SZ` saturated to
/// `0..=0xFFFF` with its quotient saturated at `0x1FFFF` (`H / SZ` capped at
/// `2`, so a corner at or behind the eye lands at twice its eye-space
/// offset), and `SX` / `SY` saturate to `-0x400..=0x3FF` around the centre
/// ([`gte_saturated_clip`]'s limits). `half` is the logical screen's half
/// extent (`[160, 120]`); `sz_per_w` and `h` as in [`shader_params`].
///
/// The polygon-size limit reads these saturated corners, not the eye-space
/// projection: `vozz`'s backdrop trunks stand `10349` units tall, so on the
/// Thunder Break close-up a trunk top's `IR2` reads `-40216` unsaturated and
/// its `SY` would sit at `-398`, `527` rows over its foot. The GTE writes
/// `-0x8000`, the corner lands at `-303`, and the GPU draws the trunk
/// (`battle_vozz_viguro_thunder_break_mid_cast`'s older table holds it at
/// `-280..128`).
pub fn gte_screen_offset(clip: [f32; 4], sz_per_w: f32, h: f32, half: [f32; 2]) -> [f32; 2] {
    let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
    let w = clip[3];
    // GTE units: `IR1 = S * Ex`, `IR2 = S * Ey` (Y down), `SZ = S * Ez`.
    let ir_x = (clip[0] * half[0] * sz_per_w / h).clamp(-32768.0, 32767.0);
    let ir_y = (-(clip[1] - bias * w) * half[1] * sz_per_w / h).clamp(-32768.0, 32767.0);
    let sz = (w * sz_per_w).clamp(0.0, 65535.0);
    let d = sz.max(h * 0.5);
    let ofy = half[1] - bias * half[1];
    let sx = (half[0] + h * ir_x / d).clamp(-1024.0, 1023.0);
    let sy = (ofy + h * ir_y / d).clamp(-1024.0, 1023.0);
    [sx - half[0], half[1] - sy]
}

/// The per-frame parameters of the GTE's register limits
/// ([`gte_saturated_clip`]) both hosts' vertex stages read under PSX mode:
/// `[sz_per_w, h, 0, 0]`, all zero for `None` (off).
pub fn gte_saturation_params(gte: Option<(f32, f32)>) -> [f32; 4] {
    match gte {
        Some((sz_per_w, h)) if sz_per_w > 0.0 && h > 0.0 => [sz_per_w, h, 0.0, 0.0],
        _ => [0.0; 4],
    }
}

/// The PSX stage's width in stage pixels for a scene viewport `(x, y, w, h)`:
/// the display's 240 lines at the viewport's ratio when that is wider than
/// 4:3 (a widened view draws more pixels at the stage's own scale), `0` -
/// the PSX screen's own `320`, which the vertex stages substitute - for a
/// 4:3 view or none. Staged as the fourth word of [`gte_saturation_params`]'s
/// block; PSX mode snaps every corner on this grid and rebuilds a
/// primitive's UVs and colours from those corners, so it must be the
/// target's own pixel grid.
pub fn psx_stage_width(scene_viewport: Option<(u32, u32, u32, u32)>) -> f32 {
    match scene_viewport {
        Some((_, _, w, h)) if h > 0 && w * 3 > h * 4 => 240.0 * w as f32 / h as f32,
        _ => 0.0,
    }
}

/// An eye depth, in GTE units, no vertex reaches: three halfword coordinates
/// under entries of at most `8` and the translation stay well under it. What
/// stands past it is a host's own stand-in for a 2D backdrop (the fishing
/// sky's strip), which the register limits do not touch.
pub const GTE_REACH: f32 = 1_048_576.0;

/// One vertex's clip position as retail's `RTPS` places it, with the GTE's
/// register limits applied: `IR1` / `IR2` saturate to `-0x8000..=0x7FFF`,
/// `SZ` to `0..=0xFFFF`, the divide's quotient at `0x1FFFF` (`H / SZ` capped
/// at `2`) and `SX` / `SY` to `-0x400..=0x3FF`. `clip` is the vertex under a
/// [`legaia_engine_camera::psx_camera::psx_projection`] matrix (clip `x` =
/// `H * Ex / 160`, clip `y` = `-H * Ey / 120 + bias * w`, `w` = `Ez`), and
/// `sz_per_w` converts its eye space into GTE units: the field folds a 6x
/// world scale into its camera rotation (base matrix `_DAT_8007BF10 = 24576
/// * I`), so a field corner's `IR` is six times its eye-space offset.
///
/// A corner inside every limit comes back unchanged. One outside them moves
/// to where the GTE wrote it: `noaru`'s ice-floor bowl, `20 000` world units
/// across round the camera focus, reaches `SZ = 0xFFFF` on its far rim and
/// `IR = 0x7FFF` on its off-screen corners, so retail's packets hold the far
/// rim pushed outward (`6 * w / 0xFFFF`) and the off-screen corners pulled
/// in, which an unclamped projection draws `25` pixels off on average.
///
/// The rasteriser keeps `w`: retail's screen coordinates are affine across a
/// polygon, and the port interpolates its texture affinely in screen space
/// too, so only the corners' screen positions matter.
///
/// A corner at or behind the eye has `SZ = 0`, so the capped divide puts it
/// at `OF + 2 * IR`: a real screen point the GPU draws the primitive to, not
/// a point a near-plane clip trims the primitive at. It comes back at the
/// depth the cap stands for (`w = H / 2 / sz_per_w`, positive), its depth
/// word `clip.z / clip.w` when that lies in `0..=1` (the primitive's mean
/// depth) and the nearest (`1`) otherwise.
///
/// `None` when nothing saturates. This is the limits alone, in real numbers;
/// the vertex stages (`gte_place_prim` in `engine-render`, `gteSaturateClip` on
/// the page) also take the registers' whole units inside them.
// REF: FUN_80044DC8
pub fn gte_saturated_clip(clip: [f32; 4], sz_per_w: f32, h: f32) -> Option<[f32; 4]> {
    let w = clip[3];
    if sz_per_w <= 0.0 || h <= 0.0 || w * sz_per_w >= GTE_REACH {
        return None;
    }
    let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
    // GTE units: `IR1 = S * Ex`, `IR2 = S * Ey` (Y down), `SZ = S * Ez`.
    let ir_x = clip[0] * 160.0 * sz_per_w / h;
    let ir_y = -(clip[1] - bias * w) * 120.0 * sz_per_w / h;
    let sz = w * sz_per_w;
    let ir_xc = ir_x.clamp(-32768.0, 32767.0);
    let ir_yc = ir_y.clamp(-32768.0, 32767.0);
    let szc = sz.clamp(0.0, 65535.0);
    let d = szc.max(h * 0.5);
    let ofy = 120.0 - bias * 120.0;
    let (sx_raw, sy_raw) = (160.0 + h * ir_xc / d, ofy + h * ir_yc / d);
    let sx = sx_raw.clamp(-1024.0, 1023.0);
    let sy = sy_raw.clamp(-1024.0, 1023.0);
    if w <= 0.0 {
        let wc = d / sz_per_w;
        let z = Some(clip[2] / w)
            .filter(|z| w < 0.0 && (0.0..=1.0).contains(z))
            .unwrap_or(1.0);
        return Some([
            (sx - 160.0) / 160.0 * wc,
            (120.0 - sy) / 120.0 * wc,
            z * wc,
            wc,
        ]);
    }
    if ir_xc == ir_x && ir_yc == ir_y && d == sz && sx == sx_raw && sy == sy_raw {
        return None;
    }
    Some([
        (sx - 160.0) / 160.0 * w,
        (120.0 - sy) / 120.0 * w,
        clip[2],
        w,
    ])
}

/// Whether the GPU skips a triangle with these clip-space corners
/// ([`GPU_MAX_SPAN`], [`gte_screen_offset`]).
pub fn gpu_span_rejected(clips: [[f32; 4]; 3], sz_per_w: f32, h: f32) -> bool {
    let s = clips.map(|c| gte_screen_offset(c, sz_per_w, h, [160.0, 120.0]));
    (0..2).any(|a| {
        let lo = s.iter().map(|p| p[a]).fold(f32::MAX, f32::min);
        let hi = s.iter().map(|p| p[a]).fold(f32::MIN, f32::max);
        hi - lo > GPU_MAX_SPAN[a]
    })
}

/// Whether the GTE garbles a corner's screen point: its divide is capped
/// (`SZ` under `H / 2`, a corner at, behind or just in front of the eye) or
/// its `SX` / `SY` saturates. Such a corner lands where the scene does not
/// put it, which is what makes a polygon spanning past [`GPU_MAX_SPAN`] from
/// it a projection artefact.
///
/// A clean frame (no PSX snap) is not bound by the console's limit and
/// skips an oversize polygon only when one of its corners is garbled
/// ([`clean_span_rejected`]); a long polygon drawn wholly in front of the
/// eye stays, as the Genesis Tree burst's rays do in `vozz_tree_burst`.
pub fn gte_corner_garbled(clip: [f32; 4], sz_per_w: f32, h: f32) -> bool {
    let sz = clip[3] * sz_per_w;
    if sz < h * 0.5 {
        return true;
    }
    let sx = 160.0 + clip[0] * 160.0 * sz_per_w / sz;
    let sy = 120.0 - clip[1] * 120.0 * sz_per_w / sz;
    !(-1024.0..=1023.0).contains(&sx) || !(-1024.0..=1023.0).contains(&sy)
}

/// The clean frame's span test on one triangle: [`gpu_span_rejected`] only
/// when the triangle is an artefact the limit keeps off a retail screen -
/// one of its corners is [`gte_corner_garbled`], or a corner pair runs past
/// `1024 x 512` from a corner with a negative screen coordinate (the pairs
/// PCSX-Redux's limit measures, `SoftRenderer::checkCoord3`), which is what
/// keeps a pillar beside the camera out of `conc3_ceremony_mist_pillar`.
pub fn clean_span_rejected(clips: [[f32; 4]; 3], sz_per_w: f32, h: f32) -> bool {
    if !gpu_span_rejected(clips, sz_per_w, h) {
        return false;
    }
    if clips.iter().any(|&c| gte_corner_garbled(c, sz_per_w, h)) {
        return true;
    }
    // The packet's own screen corners, Y down.
    let p = clips.map(|c| {
        let o = gte_screen_offset(c, sz_per_w, h, [160.0, 120.0]);
        [160.0 + o[0], 120.0 - o[1]]
    });
    (0..2).any(|k| {
        let lim = [1024.0, 512.0][k];
        (0..3).any(|i| p[i][k] < 0.0 && (0..3).any(|j| p[j][k] - p[i][k] > lim))
    })
}

/// One corner's GTE `SXY` as `RTPS` writes it, from its clip coordinates:
/// `IR1` / `IR2` saturated to `-0x8000..=0x7FFF`, `SZ` to `0..=0xFFFF`, the
/// divide's quotient at `0x1FFFF` (`H / SZ` capped at `2`), `SX` / `SY` the
/// integer part of `OF + IR * H / SZ` saturated to `-0x400..=0x3FF`.
/// `aspect_fix` undoes the X correction a host's projection carries for a
/// viewport that is not 4:3 ([`legaia_engine_camera::psx_camera::psx_projection`]),
/// so `SX` is in retail's 320-wide frame whatever the window.
pub fn gte_sxy(clip: [f32; 4], sz_per_w: f32, h: f32, aspect_fix: f32) -> [i32; 2] {
    let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
    let w = clip[3];
    let ir_x = (clip[0] / aspect_fix.max(1e-6) * 160.0 * sz_per_w / h).clamp(-32768.0, 32767.0);
    let ir_y = (-(clip[1] - bias * w) * 120.0 * sz_per_w / h).clamp(-32768.0, 32767.0);
    let d = (w * sz_per_w).clamp(0.0, 65535.0).max(h * 0.5);
    let ofy = 120.0 - bias * 120.0;
    let s = |of: f32, ir: f32| ((of + h * ir / d).floor() as i32).clamp(-0x400, 0x3FF);
    [s(160.0, ir_x), s(ofy, ir_y)]
}

/// `NCLIP` over three `SXY`: `MAC0 = SX0*SY1 + SX1*SY2 + SX2*SY0 - SX0*SY2
/// - SX1*SY0 - SX2*SY1`, negative for a face that turns its back on the eye.
pub fn nclip(a: [i32; 2], b: [i32; 2], c: [i32; 2]) -> i64 {
    let [ax, ay] = a.map(i64::from);
    let [bx, by] = b.map(i64::from);
    let [cx, cy] = c.map(i64::from);
    ax * by + bx * cy + cx * ay - ax * cy - bx * ay - cx * by
}

/// Whether all four corners of a quad lie off one edge of the 320x240
/// frame: every `SY < 0`, every `SY >= 240`, every `SX <= 0` or every
/// `SX >= 320` (the left edge counts a corner on `0` as off, the top edge
/// does not).
///
/// PORT: FUN_80044798
pub fn quad_off_screen(sxy: [[i32; 2]; 4]) -> bool {
    sxy.iter().all(|p| p[1] < 0)
        || sxy.iter().all(|p| p[1] >= 240)
        || sxy.iter().all(|p| p[0] <= 0)
        || sxy.iter().all(|p| p[0] >= 320)
}

/// Whether handler bank 3's kind-19 leaf drops a whole `GT4` before it
/// splits it: `RTPT` over corners `0..=2` and `NCLIP`, the result masked by
/// the dispatcher's word (`-0x2D8`: `0xFFFFFFFF`, or `0x7FFFFFFF` for a colour
/// word carrying `0x08000000`, `0x80043520..0x80043540`) and the quad dropped
/// when it is negative (`0x80045C30..0x80045C54`); then `RTPS` over corner
/// `3` and [`quad_off_screen`] over the four (`0x80045C60..0x80045C70`).
/// `cull_back` is the unlowered mask. The sixteen triangles a kept quad
/// splits into take no winding test of their own, only the near reject
/// ([`prim_near_rejected`], `AVSZ3` / `OTZ` at `0x80046000..0x8004601C`).
///
/// PORT: FUN_80045BB4 (the whole-quad rejects, 0x80045C30..0x80045C78)
pub fn bank3_quad_rejected(sxy: [[i32; 2]; 4], cull_back: bool) -> bool {
    (cull_back && nclip(sxy[0], sxy[1], sxy[2]) < 0) || quad_off_screen(sxy)
}

/// A draw's view for [`bank3_quad_rejected`]: the matrix that takes the
/// mesh's local positions to clip space and the frame's GTE terms.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct QuadView {
    /// Column-major local-to-clip matrix.
    pub mvp: [f32; 16],
    /// Eye-space units per GTE unit of depth (`1` in battle).
    pub sz_per_w: f32,
    /// The projection distance `H`.
    pub h: f32,
    /// [`projection_aspect_fix`] of the camera.
    pub aspect_fix: f32,
    /// The winding test runs (the colour word does not carry `0x08000000`).
    pub cull_back: bool,
}

impl QuadView {
    /// The local corner `p`'s screen halfwords, scaled by `scale`.
    fn sxy(&self, p: [f32; 3], scale: f32) -> [i32; 2] {
        let m = &self.mvp;
        let p = p.map(|v| v * scale);
        let c: [f32; 4] =
            std::array::from_fn(|r| m[r] * p[0] + m[4 + r] * p[1] + m[8 + r] * p[2] + m[12 + r]);
        gte_sxy(c, self.sz_per_w, self.h, self.aspect_fix)
    }

    /// The table renderer's winding test on a primitive's first three local
    /// corners: `NCLIP`, kept at zero and above (`bltz` at `0x8002755C`).
    pub fn front(&self, corners: &[[f32; 3]; 3], scale: f32) -> bool {
        self.front_at(corners.map(|p| self.sxy(p, scale)))
    }

    /// [`Self::front`] on screen words the caller has from the GTE.
    pub fn front_at(&self, [a, b, c]: [[i32; 2]; 3]) -> bool {
        !self.cull_back || nclip(a, b, c) >= 0
    }

    /// Whether the leaf drops the quad with these local corners, scaled by
    /// `scale` (the part's render scale, which retail carries in its object
    /// matrix).
    pub fn rejects(&self, corners: &[[f32; 3]; 4], scale: f32) -> bool {
        self.rejects_at(corners.map(|p| self.sxy(p, scale)))
    }

    /// [`Self::rejects`] on screen words the caller has from the GTE.
    pub fn rejects_at(&self, sxy: [[i32; 2]; 4]) -> bool {
        // Widescreen: a view wider than 4:3 projects at `aspect_fix < 1`,
        // and its screen runs `extra` pixels past each side of the display.
        // The draw-side reject keeps a quad that lands in those margins;
        // at 4:3 it is retail's test exactly.
        let widen = if self.aspect_fix > 0.0 {
            1.0 / self.aspect_fix
        } else {
            1.0
        };
        if widen <= 1.001 {
            return bank3_quad_rejected(sxy, self.cull_back);
        }
        let extra = (160.0 * (widen - 1.0)).ceil() as i32;
        (self.cull_back && nclip(sxy[0], sxy[1], sxy[2]) < 0)
            || sxy.iter().all(|p| p[1] < 0)
            || sxy.iter().all(|p| p[1] >= 240)
            || sxy.iter().all(|p| p[0] <= -extra)
            || sxy.iter().all(|p| p[0] >= 320 + extra)
    }
}

/// The `aspect_fix` a host's camera projection carries
/// ([`gte_sxy`]): the ratio of its clip-`x` row to its `w` row, both scaled
/// by the view's uniform scale, over `H / 160`. `vp` is column-major.
pub fn projection_aspect_fix(vp: &[f32; 16], h: f32) -> f32 {
    let row = |r: usize| (vp[r].powi(2) + vp[4 + r].powi(2) + vp[8 + r].powi(2)).sqrt();
    let w = row(3);
    if w <= 0.0 || h <= 0.0 {
        return 1.0;
    }
    row(0) / w * 160.0 / h
}

/// Per-vertex primitive-corner records for a triangle list.
///
/// A primitive is a triangle, or two consecutive triangles that share an
/// edge (the mesh builders split a quad `[0,1,2, 1,3,2]`). Every vertex of a
/// primitive gets the primitive's corners, so the vertex stage reaches the
/// same verdict on each and the whole primitive drops together. A vertex
/// that two primitives share (a welded heightfield) has no single owner;
/// every primitive touching such a vertex is written with `n = 0` and is never
/// rejected, which keeps a shared edge from tearing.
pub fn prim_corner_refs(positions: &[[f32; 3]], indices: &[u32]) -> Vec<PrimRef> {
    let plan = prim_corner_plan(positions.len(), indices);
    let mut marks = vec![0; plan.len()];
    mark_masked_quads(&plan, indices, positions, &mut marks);
    plan.iter()
        .zip(marks)
        .map(|(&entry, mark)| {
            let mut rec = prim_corner_ref(entry, positions);
            rec[3] = prim_ref_count_lane(rec[3], mark);
            rec
        })
        .collect()
}

/// One vertex's [`PrimRef`] off its [`prim_corner_plan`] entry: what
/// [`prim_corner_refs`] holds for it.
pub fn prim_corner_ref([c0, c1, c2, c3, n]: [u32; 5], positions: &[[f32; 3]]) -> PrimRef {
    if n == 0 {
        return [0.0; PRIM_REF_FLOATS];
    }
    let (a, b, c, d) = (
        positions[c0 as usize],
        positions[c1 as usize],
        positions[c2 as usize],
        positions[c3 as usize],
    );
    [
        a[0], a[1], a[2], n as f32, b[0], b[1], b[2], c[0], c[1], c[2], d[0], d[1], d[2],
    ]
}

/// [`prim_corner_refs`]'s half that depends on the indices alone, per vertex:
/// its primitive's four corner vertices and corner count (`n = 0` for a vertex
/// with no single owner). A mesh that re-poses keeps its plan and re-reads only
/// the positions - the browser host does, per mesh per frame.
pub fn prim_corner_plan(vertex_count: usize, indices: &[u32]) -> Vec<[u32; 5]> {
    let mut plan = Vec::new();
    prim_corner_plan_into(
        vertex_count,
        indices,
        &mut plan,
        &mut PrimPlanScratch::default(),
    );
    plan
}

/// The working buffers [`prim_corner_plan_into`] reuses between calls.
#[derive(Default)]
pub struct PrimPlanScratch {
    groups: Vec<([u32; 4], u8)>,
    owner: Vec<usize>,
    shared: Vec<bool>,
}

/// [`prim_corner_plan`] into a caller's buffers: `plan` is cleared and refilled,
/// and a caller that keeps `plan` and `scratch` between frames allocates nothing
/// once they have grown to its largest mesh.
pub fn prim_corner_plan_into(
    vertex_count: usize,
    indices: &[u32],
    plan: &mut Vec<[u32; 5]>,
    scratch: &mut PrimPlanScratch,
) {
    plan.clear();
    plan.resize(vertex_count, [0u32; 5]);
    let tris = indices.as_chunks::<3>().0;
    // Group the triangles into primitives (three or four corners, held inline).
    let groups = &mut scratch.groups;
    groups.clear();
    groups.reserve(tris.len());
    let mut i = 0;
    while i < tris.len() {
        let a = tris[i];
        if let Some(b) = tris.get(i + 1) {
            let shared = b.iter().filter(|v| a.contains(v)).count();
            let mut extras = b.iter().copied().filter(|v| !a.contains(v));
            if let (2, Some(extra), None) = (shared, extras.next(), extras.next()) {
                // Retail corner order for a quad: v0, v1, v2, v3.
                groups.push(([a[0], a[1], a[2], extra], 4));
                i += 2;
                continue;
            }
        }
        groups.push(([a[0], a[1], a[2], 0], 3));
        i += 1;
    }
    // A primitive and its reversed twin are two draws of one packet, so both
    // records hold the corners in the packet's order, the order a mesh writes
    // its vertices in (a mirrored copy turns its triangles round, not its
    // vertices): the walks break ties by it.
    for g in 1..groups.len() {
        let (first, twin) = (groups[g - 1], groups[g]);
        if first.1 == twin.1 && is_reversed_twin(&first.0, &twin.0, twin.1) {
            for (corners, _) in &mut groups[g - 1..=g] {
                if corners[1] > corners[2] {
                    corners.swap(1, 2);
                }
            }
        }
    }
    // A vertex owned by more than one primitive disqualifies all of them.
    let owner = &mut scratch.owner;
    owner.clear();
    owner.resize(vertex_count, usize::MAX);
    let shared = &mut scratch.shared;
    shared.clear();
    shared.resize(groups.len(), false);
    for (g, (corners, n)) in groups.iter().enumerate() {
        for &v in &corners[..*n as usize] {
            let Some(o) = owner.get_mut(v as usize) else {
                continue;
            };
            if *o == usize::MAX || *o == g {
                *o = g;
            } else {
                shared[g] = true;
                shared[*o] = true;
            }
        }
    }
    for (g, (corners, n)) in groups.iter().enumerate() {
        let verts = &corners[..*n as usize];
        if shared[g] || verts.iter().any(|&v| v as usize >= vertex_count) {
            continue;
        }
        let c = |k: usize| verts[k.min(verts.len() - 1)];
        let rec = [c(0), c(1), c(2), c(3), verts.len() as u32];
        for &v in verts {
            plan[v as usize] = rec;
        }
    }
}

/// Whether the `n` corners `twin` are `first`'s one constant further on in the
/// vertex list with the middle two swapped: a mesh that writes a primitive
/// drawn both sides once a winding (`engine-scene-host`'s
/// `backdrop_shell_mesh`).
fn is_reversed_twin(first: &[u32; 4], twin: &[u32; 4], n: u8) -> bool {
    let step = twin[0].wrapping_sub(first[0]);
    let at = |v: u32| v.wrapping_add(step);
    step != 0
        && twin[1] == at(first[2])
        && twin[2] == at(first[1])
        && (n < 4 || twin[3] == at(first[3]))
}

/// The ordinal of each vertex's primitive in its mesh, in draw order, and how
/// many primitives there are: the order retail's leaf links them in. A
/// primitive is a [`prim_corner_plan`] record of the same `indices`; a run of
/// triangles with no single owner counts one per triangle and its vertices
/// keep `0`.
pub fn prim_link_ordinals(plan: &[[u32; 5]], indices: &[u32]) -> (Vec<u32>, u32) {
    let mut ordinals = Vec::new();
    let count = prim_link_ordinals_into(plan, indices, &mut ordinals);
    (ordinals, count)
}

/// [`prim_link_ordinals`] into a caller's buffer.
pub fn prim_link_ordinals_into(plan: &[[u32; 5]], indices: &[u32], ordinals: &mut Vec<u32>) -> u32 {
    ordinals.clear();
    ordinals.resize(plan.len(), 0);
    let mut next = 0u32;
    let mut last: Option<[u32; 5]> = None;
    for tri in indices.as_chunks::<3>().0 {
        let rec = plan.get(tri[0] as usize).copied().unwrap_or([0; 5]);
        if rec[4] == 0 {
            next += 1;
            last = None;
            continue;
        }
        if last != Some(rec) {
            for &v in &rec[..rec[4] as usize] {
                if let Some(o) = ordinals.get_mut(v as usize) {
                    *o = next;
                }
            }
            next += 1;
            last = Some(rec);
        }
    }
    next
}

/// The bit of a link ordinal that marks its vertex's quad as one drawn both
/// sides ([`mark_masked_quads`]); [`prim_ref_count_lane`] reads it.
pub const MASKED_QUAD: u32 = 1 << 31;

/// Set [`MASKED_QUAD`] on the ordinal of every vertex of a quad that is
/// followed by its own reversed twin, and of the twin: how a mesh writes a
/// primitive retail draws under the double-sided `NCLIP` mask
/// (`engine-scene-host`'s `backdrop_shell_mesh`). The twin's corners are the
/// quad's, one constant further on in the vertex list; its triangles take the
/// middle two the other way round, and the two records do not
/// ([`prim_corner_plan_into`]).
///
/// A flat textured one drops whole when its first half has no area on screen
/// ([`masked_flat_quad_dropped`]). A host marks after it places the ordinals.
pub fn mark_masked_quads(
    plan: &[[u32; 5]],
    indices: &[u32],
    positions: &[[f32; 3]],
    ordinals: &mut [u32],
) {
    let tris = indices.as_chunks::<3>().0;
    let mut i = 0;
    while i + 3 < tris.len() {
        let rec = |t: usize| plan.get(tris[t][0] as usize).copied().unwrap_or([0; 5]);
        let quad = rec(i);
        if quad[4] != 4 {
            i += 1;
            continue;
        }
        let twin = rec(i + 2);
        let [a, b, c, d, _] = quad;
        let step = twin[0].wrapping_sub(a);
        let paired = twin[4] == 4
            && step != 0
            && tris[i + 2] == [0, 2, 1].map(|k| tris[i][k].wrapping_add(step))
            && [b, c, d].map(|v| v.wrapping_add(step)) == [twin[1], twin[2], twin[3]]
            && [a, b, c, d].iter().all(|&v| {
                let at = |v: u32| positions.get(v as usize);
                at(v).is_some() && at(v) == at(v.wrapping_add(step))
            });
        if !paired {
            i += 2;
            continue;
        }
        for &v in quad[..4].iter().chain(&twin[..4]) {
            if let Some(o) = ordinals.get_mut(v as usize) {
                *o |= MASKED_QUAD;
            }
        }
        i += 4;
    }
}

/// Whether the flat-textured quad leaf drops a quad drawn under the
/// double-sided mask, from its first three corners' packet points: only when
/// they span no area.
///
/// The leaf tests the first half's `NCLIP` area and, unless it is above zero,
/// the second's, each `and`ed with the dispatcher's mask first: `blez` at
/// `0x80044E78`, `bgez` to the exit at `0x80044EAC`. Under the double-sided
/// mask `0x7FFFFFFF` an area is never negative, so one of zero falls through
/// to a second test that always leaves. The Gouraud leaves branch the other
/// way on a tie and keep such a quad.
///
/// Both hosts' vertex stages hold the same test (`masked_flat_quad_dropped`,
/// `maskedFlatQuadDropped`) on a PSX-mode frame.
///
/// REF: FUN_80044DC8 (the winding test of a masked quad)
pub fn masked_flat_quad_dropped(a: [i32; 2], b: [i32; 2], c: [i32; 2]) -> bool {
    nclip(a, b, c) & 0x7FFF_FFFF == 0
}

/// Ordinals per unit of a [`PrimRef`]'s count lane: the lane holds
/// `n + ordinal / PRIM_ORDINAL_SCALE` ([`prim_ref_count_lane`]), so the
/// fraction stays under a half up to a million primitives and every test of
/// the corner count (`< 2.5`, `> 3.5`) reads as before. `2^21` is the last
/// step an `f32` in `4..8` resolves.
pub const PRIM_ORDINAL_SCALE: f32 = 2_097_152.0;

/// A [`PrimRef`]'s count lane carrying its primitive's link ordinal
/// ([`prim_link_ordinals`]), a [`MASKED_QUAD`]'s count one up at `5`. `n = 0`
/// stays `0`.
pub fn prim_ref_count_lane(n: f32, ordinal: u32) -> f32 {
    if n < 2.5 {
        return n;
    }
    let masked = if ordinal & MASKED_QUAD != 0 { 1.0 } else { 0.0 };
    n + masked + (ordinal & !MASKED_QUAD).min(0x7_FFFF) as f32 / PRIM_ORDINAL_SCALE
}

/// The view depth `place` of the way through ordering-table entry `entry` of a
/// battle frame drawn by entry, the shaders' `prim_entry_w` at `SZ` scale `1`
/// (`primEntryW` on the page): `4 << ot_shift` `SZ` an entry, and room of `256`
/// entries for each from the one `SZ 0xFFFF` links a triangle at.
pub fn entry_view_depth(entry: i32, place: f32, ot_shift: u32) -> f32 {
    let full = ((0x555 >> ot_shift) * 3 * 0xFFFF) >> 14;
    let at = if entry < full {
        entry as f32 + place
    } else {
        full as f32 + 256.0 * ((entry - full) as f32 + 0.5 + 0.5 * place)
    };
    at * (4 << ot_shift) as f32
}

/// The ordering-table entry a primitive links at, from its corners' view
/// depths: `OTZ & 0xFFFC` as a word index, `OTZ` from [`otz`] (its farthest
/// corner's `SZ >> shift` when `far_corner`).
pub fn ot_entry(view_depths: &[f32], far_corner: bool, sz_per_w: f32, ot_shift: u32) -> i32 {
    let mut sz = [0i32; 4];
    let n = view_depths.len().min(4);
    for (s, &w) in sz.iter_mut().zip(view_depths) {
        *s = screen_z(w * sz_per_w);
    }
    ot_entry_sz(&sz[..n], far_corner, ot_shift)
}

/// [`ot_entry`] from the corners' `SZ` ([`corner_sz`]).
pub fn ot_entry_sz(sz: &[i32], far_corner: bool, ot_shift: u32) -> i32 {
    if far_corner {
        return (sz.iter().copied().max().unwrap_or(0) >> ot_shift) >> 2;
    }
    otz(sz, ot_shift) >> 2
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The Muscle Dome's fence quad beside the lens: past the leaf's floor,
    /// and linked in front of the table's first slot.
    #[test]
    fn a_near_actors_primitive_is_lost_in_front_of_the_table() {
        let z = otz(&[354, 422, 0, 51], 3);
        assert_eq!(z, 25);
        assert!(z >= field_near_otz(false));
        assert!(z < field_near_otz(true));
        // The slot, in bytes from the table's start.
        assert_eq!(
            i64::from((z & 0xFFFC) - NEAR_BASE_OTZ),
            0x800A_3030_i64 - 0x800A_3040
        );
    }

    /// The Korb battle's backdrop wall in `kor_party_vahn`'s closing shot:
    /// four corners whose sum is `40191`, on entry `627` with the mist behind
    /// it. The third corner's product is `7065.989`; read a unit up, the wall
    /// went to `628` and the mist drew over it.
    #[test]
    fn a_product_just_under_a_unit_keeps_its_entry() {
        let row = [
            14268.0 / 4096.0,
            3196.0 / 4096.0,
            7372.0 / 4096.0,
            3544.9016,
        ];
        let wall = [
            [542.0, 0.0, 2253.0],
            [542.0, -967.0, 2253.0],
            [1081.0, 0.0, 2253.0],
            [1081.0, -967.0, 2253.0],
        ];
        let sz = wall.map(|c| corner_sz(row, c, 1.0));
        assert_eq!(sz, [9486, 8732, 11364, 10609]);
        assert_eq!(ot_entry_sz(&sz, false, 2), 627);
        assert_eq!(corner_sz([f32::NAN; 4], wall[0], 1.0), 0);
        assert_eq!(corner_sz([0.0, 0.0, -1.0, 0.0], wall[0], 1.0), 0);
        // Off the grid: entries floor to q3.12, the sum and the translation
        // each to a whole unit.
        let off = corner_sz([1.00013, 0.0, 0.0, 10.75], [100.5, 0.0, 0.0], 1.0);
        assert_eq!(off, 110);
    }

    /// A 4:3 view (or none) keeps the PSX screen's 320 (staged as `0`); a
    /// widened native target is its own width at 240 lines.
    #[test]
    fn the_stage_width_is_the_widened_viewport_at_240_lines() {
        assert_eq!(psx_stage_width(None), 0.0);
        assert_eq!(psx_stage_width(Some((0, 0, 320, 240))), 0.0);
        assert_eq!(psx_stage_width(Some((0, 0, 960, 720))), 0.0);
        assert_eq!(psx_stage_width(Some((0, 0, 426, 240))), 426.0);
        assert_eq!(psx_stage_width(Some((0, 0, 534, 240))), 534.0);
        assert_eq!(
            psx_stage_width(Some((0, 0, 1280, 720))),
            240.0 * 1280.0 / 720.0
        );
    }

    /// A mesh's primitives number in index order, a quad's two triangles as
    /// one, and the count lane gives the count and the ordinal back.
    #[test]
    fn link_ordinals_number_primitives_in_draw_order() {
        // A triangle on vertices 4..=6 drawn first, then a quad on 0..=3.
        let indices = [4, 5, 6, 0, 1, 2, 1, 3, 2];
        let plan = prim_corner_plan(7, &indices);
        let (ord, count) = prim_link_ordinals(&plan, &indices);
        assert_eq!(count, 2);
        assert_eq!(ord, [1, 1, 1, 1, 0, 0, 0]);
        for n in [3.0f32, 4.0] {
            for o in [0u32, 1, 2, 4095, 0x7_FFFF] {
                let lane = prim_ref_count_lane(n, o);
                assert_eq!(lane > 3.5, n > 3.5);
                assert_eq!(lane.floor(), n);
                assert_eq!((lane.fract() * PRIM_ORDINAL_SCALE) as u32, o);
            }
        }
        assert_eq!(prim_ref_count_lane(0.0, 9), 0.0);
    }

    /// A quad and its reversed twin are marked, whichever primitives stand
    /// round them; a quad beside another quad, a twin that moved and a
    /// triangle pair are not. The lane then counts `5` over the same ordinal.
    #[test]
    fn a_quad_beside_its_reversed_twin_is_marked() {
        let quad = [
            [0.0, 0.0, 0.0],
            [9.0, 0.0, 0.0],
            [0.0, 9.0, 0.0],
            [9.0, 9.0, 1.0],
        ];
        // A triangle, a lone quad, then a quad and its twin.
        let mut pos = vec![[1.0, 2.0, 3.0], [4.0, 5.0, 6.0], [7.0, 8.0, 0.0]];
        for _ in 0..3 {
            pos.extend(quad);
        }
        let fwd = |b: u32| [b, b + 1, b + 2, b + 1, b + 3, b + 2];
        let rev = |b: u32| [b, b + 2, b + 1, b + 1, b + 2, b + 3];
        let mut idx = vec![0, 1, 2];
        idx.extend(fwd(3));
        idx.extend(fwd(7));
        idx.extend(rev(11));
        let marked = |pos: &[[f32; 3]], idx: &[u32]| -> Vec<bool> {
            let refs = prim_corner_refs(pos, idx);
            refs.iter().map(|r| r[3] == 5.0).collect()
        };
        let want: Vec<bool> = (0..15).map(|v| v >= 7).collect();
        assert_eq!(marked(&pos, &idx), want);
        let mut moved = pos.clone();
        moved[14][2] += 1.0;
        assert!(marked(&moved, &idx).iter().all(|m| !m));
        assert!(marked(&pos, &idx[..15]).iter().all(|m| !m));
        // Both records are the packet's, whichever of the two is turned, so
        // both draws walk one outline.
        let mut turned = rev(0).to_vec();
        turned.extend(fwd(4));
        assert!(marked(&pos[3..11], &turned).iter().all(|&m| m));
        let plan = prim_corner_plan(8, &turned);
        assert_eq!((plan[0], plan[4]), ([0, 1, 2, 3, 4], [4, 5, 6, 7, 4]));
        let refs = prim_corner_refs(&pos, &idx);
        assert_eq!(refs[7], refs[11]);
        let plan = prim_corner_plan(6, &[0, 1, 2, 3, 5, 4]);
        assert_eq!(plan[4], [3, 4, 5, 5, 3]);
        // Two triangles, each beside its twin.
        let tris = [0, 1, 2, 3, 5, 4];
        let tri_pos = [pos[0], pos[1], pos[2], pos[0], pos[1], pos[2]];
        assert!(marked(&tri_pos, &tris).iter().all(|m| !m));

        let lane = prim_ref_count_lane(4.0, 0x7_FFFF | MASKED_QUAD);
        assert_eq!(lane.floor(), 5.0);
        assert_eq!((lane.fract() * PRIM_ORDINAL_SCALE) as u32, 0x7_FFFF);
    }

    /// The table renderer's winding test on screen words: `bltz` keeps an area
    /// of zero, and the sliver of a Neo Star Slash pillar that faces away by
    /// one pixel goes.
    #[test]
    fn a_far_arm_quad_is_judged_on_whole_pixels() {
        let mut view = QuadView {
            mvp: [0.0; 16],
            sz_per_w: 1.0,
            h: 256.0,
            aspect_fix: 1.0,
            cull_back: true,
        };
        let turned = [[66, 143], [66, 142], [61, 106]];
        assert!(view.front_at([[66, 142], [66, 142], [61, 106]]));
        assert!(!view.front_at(turned));
        view.cull_back = false;
        assert!(view.front_at(turned));
    }

    /// Only a first half of no area drops a masked quad, whichever way it
    /// winds.
    #[test]
    fn a_masked_flat_quad_drops_on_an_edge_on_first_half() {
        assert!(masked_flat_quad_dropped([199, 18], [177, 18], [231, 18]));
        assert!(!masked_flat_quad_dropped([199, 18], [177, 18], [231, 19]));
        assert!(!masked_flat_quad_dropped([199, 18], [231, 19], [177, 18]));
    }

    /// A battle entry is sixteen `SZ` of mean depth: a triangle and a quad of
    /// one depth share it.
    /// The last entry of a battle's table stands behind every link of the
    /// entry before it, `4096` `SZ` an entry out there.
    #[test]
    fn the_far_entries_of_a_battle_table_stand_apart() {
        assert_eq!(entry_view_depth(0x400, 0.0, 2), 16384.0);
        // The ground grid holds the near half of its entry's room, `2048` `SZ`.
        assert_eq!(entry_view_depth(4091, 0.0, 2), 65456.0 + 2048.0);
        let last = entry_view_depth(4095, 0.0, 2);
        assert_eq!(last - entry_view_depth(4094, 1.0, 2), 2048.0);
    }

    #[test]
    fn a_battle_entry_spans_sixteen_sz() {
        assert_eq!(ot_entry(&[11072.0; 4], false, 1.0, 2), 692);
        assert_eq!(ot_entry(&[11087.9; 4], false, 1.0, 2), 692);
        assert_eq!(ot_entry(&[11088.0; 4], false, 1.0, 2), 693);
        assert_eq!(ot_entry(&[100.0, 200.0, 11072.0], true, 1.0, 2), 692);
    }

    /// Twenty battle slots are `320` `SZ` (`16` each, shift `2`), ten field
    /// slots `320` `SZ` too (`32` each, shift `3`) over the field's `6` `SZ`
    /// per port unit; parameters that are off read as battle's.
    #[test]
    fn ot_slots_span_four_sz_shifted_by_the_table_shift() {
        let battle = shader_params(Some((1.0, 2)), None);
        assert_eq!(ot_buckets_view_depth(battle, 20), 320.0);
        let field = shader_params(Some((6.0, 3)), None);
        assert_eq!(ot_buckets_view_depth(field, 10), 320.0 / 6.0);
        assert_eq!(ot_buckets_view_depth(shader_params(None, None), 20), 320.0);
    }

    #[test]
    fn a_quad_off_one_edge_is_dropped_and_one_across_two_is_not() {
        let on = [[10, 10], [300, 10], [10, 200], [300, 200]];
        assert!(!quad_off_screen(on));
        assert!(quad_off_screen([[0, 10], [-5, 20], [0, 30], [-1, 40]]));
        assert!(!quad_off_screen([[1, 10], [-5, 20], [0, 30], [-1, 40]]));
        assert!(!quad_off_screen([[10, 0], [20, -5], [30, 0], [40, -1]]));
        assert!(quad_off_screen([
            [10, 240],
            [20, 300],
            [30, 241],
            [40, 999]
        ]));
        assert!(quad_off_screen([
            [320, 10],
            [400, 20],
            [330, 30],
            [1023, 40]
        ]));
        // Off the top on two corners and off the left on the others: no one
        // edge holds all four.
        assert!(!quad_off_screen([[10, -5], [20, -5], [-5, 30], [-5, 40]]));
    }

    #[test]
    fn the_winding_test_reads_corners_zero_to_two_and_honours_the_mask() {
        // Screen Y down: 0 -> 1 -> 2 clockwise on screen is a front face.
        let front = [[10, 10], [100, 10], [10, 100], [100, 100]];
        assert!(nclip(front[0], front[1], front[2]) > 0);
        assert!(!bank3_quad_rejected(front, true));
        let back = [front[1], front[0], front[3], front[2]];
        assert!(bank3_quad_rejected(back, true));
        assert!(!bank3_quad_rejected(back, false));
    }

    #[test]
    fn a_corner_on_screen_projects_where_the_gte_puts_it() {
        let h = 256.0;
        let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
        // Eye-space (64, -32, 512): SX = 160 + 256 * 64 / 512, SY = 114 + 256 * -32 / 512.
        let (ex, ey, ez) = (64.0f32, -32.0f32, 512.0f32);
        let clip = [h * ex / 160.0, -h * ey / 120.0 + bias * ez, 0.0, ez];
        assert_eq!(gte_sxy(clip, 1.0, h, 1.0), [192, 98]);
        // Behind the eye the capped divide puts it at OF + 2 * IR.
        let behind = [-(h * ex / 160.0), bias * -10.0, 0.0, -10.0];
        assert_eq!(gte_sxy(behind, 1.0, h, 1.0)[0], 160 - 128);
    }

    /// A field corner under `H = 608` (the `noaru` camera), eye offset
    /// `(x, y)` (Y down) and depth `z`, all in the engine's 1x eye units.
    fn field_clip(x: f32, y: f32, z: f32) -> [f32; 4] {
        let h = 608.0;
        let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
        [h / 160.0 * x, -h / 120.0 * -y + bias * z, 0.5, z]
    }

    #[test]
    fn an_unsaturated_corner_is_left_alone() {
        assert_eq!(
            gte_saturated_clip(field_clip(100.0, -50.0, 3000.0), 6.0, 608.0),
            None
        );
    }

    /// `noaru_field_card_walk`'s bowl rim: the far corners pass `SZ =
    /// 0xFFFF` (`6 * w > 65535`) and land further out, the off-screen ones
    /// reach `IR = 0x7FFF` and land further in - the retail packets' corners
    /// to within the engine's own pose error.
    #[test]
    fn the_noaru_bowl_saturates_like_its_packets() {
        let h = 608.0;
        let px = |c: [f32; 4]| {
            (
                (c[0] / c[3] * 0.5 + 0.5) * 320.0,
                (0.5 - c[1] / c[3] * 0.5) * 240.0,
            )
        };
        // From screen pixel + depth back to a clip corner.
        let corner =
            |sx: f32, sy: f32, w: f32| [(sx - 160.0) / 160.0 * w, (120.0 - sy) / 120.0 * w, 0.5, w];
        // Far rim: SZ saturates, the corner moves away from the centre.
        let far = gte_saturated_clip(corner(166.0, 306.0, 12347.0), 6.0, h).unwrap();
        let (x, y) = px(far);
        assert!(
            (x - 166.8).abs() < 1.0 && (y - 330.2).abs() < 1.5,
            "{x} {y}"
        );
        // Off-screen right: IR1 saturates, the corner moves in (retail 468).
        let side = gte_saturated_clip(corner(524.1, 133.0, 10728.2), 6.0, h).unwrap();
        let (x, _) = px(side);
        assert!((x - 470.0).abs() < 2.0, "{x}");
    }

    /// A corner behind the eye lands where the capped divide puts it,
    /// `OF + 2 * IR`, at the cap's depth and in front of the eye - the
    /// screen point retail's packet holds, which a near-plane clip would
    /// trim the primitive at instead.
    #[test]
    fn a_corner_behind_the_eye_lands_at_twice_its_offset() {
        let (h, k) = (608.0, 6.0);
        // Eye offset (10, 40) units, 5 units behind the eye.
        let c = field_clip(10.0, 40.0, -5.0);
        let out = gte_saturated_clip(c, k, h).unwrap();
        assert!((out[3] - h * 0.5 / k).abs() < 1e-3, "{out:?}");
        let sx = 160.0 + out[0] / out[3] * 160.0;
        let sy = 120.0 - out[1] / out[3] * 120.0;
        let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
        let ofy = 120.0 - bias * 120.0;
        assert!((sx - (160.0 + 2.0 * 10.0 * k)).abs() < 1e-2, "{sx}");
        let ir_y = -(c[1] - bias * c[3]) * 120.0 * k / h;
        assert!((ir_y.abs() - 40.0 * k).abs() < 1e-2, "{ir_y}");
        assert!((sy - (ofy + 2.0 * ir_y)).abs() < 1e-2, "{sy} {ir_y}");
        // The depth word: nearest, as no mean depth rode in.
        assert!((out[2] / out[3] - 1.0).abs() < 1e-6);
    }

    /// A battle-frame clip corner at eye offset `(x, y)` and depth `z`
    /// under `H = 256` on the 320 x 240 screen.
    fn clip(x: f32, y: f32, z: f32) -> [f32; 4] {
        [x * 256.0 / 160.0, y * 256.0 / 120.0, 0.0, z]
    }

    /// `vozz`'s backdrop trunk on the Thunder Break close-up: its top
    /// corners stand `40 216` units over the eye, past `IR2`'s `-0x8000`, so
    /// the GTE writes them `303` rows up rather than `398`, and the trunk's
    /// `432` rows pass the GPU's limit where the unsaturated `527` did not.
    #[test]
    fn the_span_limit_reads_the_gte_saturated_corners() {
        let bias = legaia_engine_camera::projection::GTE_OFY_NDC_BIAS;
        // Eye space `(Ex, Ey)` (Y down) at depth `Ez`, battle `H = 256`.
        let eye = |ex: f32, ey: f32, ez: f32| {
            [ex * 256.0 / 160.0, -ey * 256.0 / 120.0 + bias * ez, 0.0, ez]
        };
        let top = eye(-1700.0, -40216.0, 20500.0);
        let foot = eye(-1700.0, 1179.0, 20000.0);
        let foot_r = eye(-1500.0, 1175.0, 20050.0);
        let sy = |c: [f32; 4]| 120.0 - gte_screen_offset(c, 1.0, 256.0, [160.0, 120.0])[1];
        assert!(
            (sy(top) - (114.0 - 256.0 * 32768.0 / 20500.0)).abs() < 0.5,
            "{}",
            sy(top)
        );
        assert!((sy(foot) - (114.0 + 256.0 * 1179.0 / 20000.0)).abs() < 0.5);
        assert!(!gpu_span_rejected([top, foot, foot_r], 1.0, 256.0));
    }

    #[test]
    fn the_gpu_skips_a_triangle_wider_than_its_span_limit() {
        // A body-sized triangle in front of the eye is drawn.
        assert!(!gpu_span_rejected(
            [
                clip(0.0, 0.0, 1000.0),
                clip(300.0, 0.0, 1000.0),
                clip(0.0, 300.0, 1000.0)
            ],
            1.0,
            256.0
        ));
        // A leg running from mid-stage to just past the eye: the near corner
        // lands at twice its eye offset, saturated, and the span passes 511
        // rows - the GPU skips it.
        assert!(gpu_span_rejected(
            [
                clip(0.0, 0.0, 1500.0),
                clip(40.0, 0.0, 1500.0),
                clip(0.0, -400.0, -50.0)
            ],
            1.0,
            256.0
        ));
        // The clean frame skips the leg too: its near corner is garbled.
        assert!(clean_span_rejected(
            [
                clip(0.0, 0.0, 1500.0),
                clip(40.0, 0.0, 1500.0),
                clip(0.0, -400.0, -50.0)
            ],
            1.0,
            256.0
        ));
        // A ray `855` rows tall wholly in front of the eye: the console skips
        // it, the clean frame draws it.
        let ray = [
            clip(0.0, 0.0, 1000.0),
            clip(20.0, 0.0, 1000.0),
            clip(10.0, -3340.0, 1000.0),
        ];
        assert!(gpu_span_rejected(ray, 1.0, 256.0));
        assert!(!clean_span_rejected(ray, 1.0, 256.0));
        // The same ray thrown up off the screen's top: a corner pair runs
        // past the limit from a negative `y`, and the clean frame skips it.
        let up = ray.map(|c| [c[0], -c[1], c[2], c[3]]);
        assert!(clean_span_rejected(up, 1.0, 256.0));
        // Off unless the enable lane carries `H`.
        assert_eq!(shader_params(Some((1.0, 2)), None)[0], 1.0);
        assert_eq!(shader_params(Some((1.0, 2)), Some(256.0))[0], 256.0);
        assert_eq!(shader_params(None, Some(256.0)), [0.0; 4]);
        assert_eq!(
            shader_params_linked(None, None, Some((1.0, 3))),
            [0.0, 1.0, 3.0, NEAR_OTZ as f32]
        );
        assert_eq!(
            shader_params_linked(Some((6.0, 3)), None, Some((1.0, 2))),
            shader_params(Some((6.0, 3)), None)
        );
    }

    #[test]
    fn the_field_cut_drops_a_quad_whose_mean_depth_is_under_128() {
        assert!(prim_near_rejected(&[127.0; 4], 3));
        assert!(!prim_near_rejected(&[128.0; 4], 3));
        // Mean, not minimum: one near corner does not drop a far quad.
        assert!(!prim_near_rejected(&[0.0, 200.0, 200.0, 200.0], 3));
    }

    #[test]
    fn the_battle_cut_drops_under_64() {
        assert!(prim_near_rejected(&[63.0; 4], 2));
        assert!(!prim_near_rejected(&[64.0; 4], 2));
        assert!(prim_near_rejected(&[63.0; 3], 2));
    }

    #[test]
    fn a_corner_behind_the_eye_counts_as_zero_not_negative() {
        // Centroid depth 100 (rejected on the field), but the behind-the-eye
        // corner saturates to 0, lifting the mean to 175.
        assert!(!prim_near_rejected(&[-500.0, 300.0, 300.0, 300.0], 3));
    }

    #[test]
    fn triangles_use_zsf3() {
        // (0xAA * sum) >> 12 < 16  <=>  sum <= 385.
        assert!(prim_near_rejected(&[128.0, 128.0, 129.0], 3));
        assert!(!prim_near_rejected(&[128.0, 129.0, 129.0], 3));
    }

    #[test]
    fn a_split_quad_shares_one_record_and_a_welded_vertex_disables() {
        let pos = vec![[0.0; 3], [1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [1.0, 1.0, 0.0]];
        let refs = prim_corner_refs(&pos, &[0, 1, 2, 1, 3, 2]);
        assert!(refs.iter().all(|r| r[3] == 4.0));
        assert_eq!(&refs[0][10..13], &[1.0, 1.0, 0.0]);
        // Two triangles sharing only one vertex: separate prims, shared vertex.
        let pos = vec![[0.0; 3]; 5];
        let refs = prim_corner_refs(&pos, &[0, 1, 2, 2, 3, 4]);
        assert!(refs.iter().all(|r| r[3] == 0.0));
        // Two independent triangles.
        let pos = vec![[0.0; 3]; 6];
        let refs = prim_corner_refs(&pos, &[0, 1, 2, 3, 4, 5]);
        assert!(refs.iter().all(|r| r[3] == 3.0));
    }
}
