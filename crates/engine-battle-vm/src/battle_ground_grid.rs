//! The battle backdrop's procedural ground grid.
//!
//! PORT: FUN_801D02C0
//!
//! The grass (or sand, or stone) under the combatants is not geometry from a
//! file - it is a flat tiled plane the battle overlay rasterises every frame,
//! and it is the sole draw call the mode-`0x15` render path makes for the
//! floor. See [`docs/subsystems/battle.md`](../../../docs/subsystems/battle.md)
//! for how it sits in the backdrop (grid + stage-TMD dome) and
//! [`docs/reference/functions/battle.md`](../../../docs/reference/functions/battle.md)
//! for the entry.
//!
//! Everything here is transcribed from the DISASSEMBLY in
//! `ghidra/scripts/funcs/overlay_battle_action_801d02c0.txt`. That dump's C is
//! unusable for this routine on its own - it renders the GTE `mtc2`/`cop2`/
//! `swc2` traffic as `setCopReg`/`getCopReg` with raw immediates, carries an
//! `Instruction at 0x801d06ec overlaps 0x801d06e8` warning where a branch
//! delay slot doubles as a jump target, and drops which shifted scratchpad
//! slot each store lands in.
//!
//! ## Shape
//!
//! A `width x height` cell grid on a flat plane, cell pitch `0x200`, centred on
//! the world origin, drawn in two passes:
//!
//! * **Pass 1** projects one probe point per cell (`RTPS`) and writes a
//!   three-valued visibility byte per cell into the `0x1000`-byte buffer at
//!   `_DAT_8007B814` - hence the ~64x64 ceiling on the grid.
//! * **Pass 2** walks the same cells, and for each *visible* one projects a
//!   **3x3 lattice** of its corners and midpoints (`RTPT`, three rows of three)
//!   and emits **four** `POLY_GT4` quads - the cell subdivided 2x2 at the
//!   `0x100` sub-step.
//!
//! ## Y is the sign bit of X, not a height
//!
//! Every vertex load is `mtc2 <x_word>, VXY<n>`, so the GTE's `VY` half takes
//! the **upper 16 bits of the same word** - which for a sign-extended `lh` of a
//! world X is `0x0000` when X is non-negative and `0xFFFF` (= -1) when it is.
//! The plane is therefore flat at `Y == 0` for the `X >= 0` half and `Y == -1`
//! for the other, which is the exact sense in which the grid is "Y ~ 0". There
//! is no height field and no per-cell Y at all.
//!
//! ## Sub-tiles
//!
//! The four sub-quads take the four `0x20 x 0x20` corners of the `(192..255)^2`
//! window in order, so a single 64x64 texture spans one whole `0x200` cell -
//! `tile = sub_row * 2 + sub_col`, u rising with the column and v with the row.
//! Nothing about the choice is random and no cell picks a single sub-tile.
//!
//! ## Depth cue
//!
//! The emitter runs **`DPCS`** (`cop2 0x780010`) once per projected lattice
//! vertex - four sites, `0x801d061c` / `0x801d063c` / `0x801d0654` /
//! `0x801d0688` - and immediately before each it loads `IR0` by hand:
//! `srl` of the vertex's `SZ` by 2, then `mtc2 .., IR0` (`0x801d0608..14`).
//! So the grid's blend factor is [`grid_ir0_raw`]`= SZ >> 2` in the GTE's
//! `0x1000 = 1.0` scale, **not** the `RTPS`-computed `IR0` the `DQA`/`DQB`
//! pair would produce - and `mtc2` does not saturate, so past `SZ = 0x4000`
//! the blend extrapolates beyond the far colour until the DPCS *output*
//! clamp catches it.
//!
//! The far colour (`RFC`/`GFC`/`BFC`, control regs 21-23) is **not written
//! here** - the function contains zero `ctc2` - so the grid draws with the
//! battle backdrop's staged far colour: the word at `0x8007BB48`, times 16
//! into the 28.4 control registers. Capture-pinned by exec breakpoints on
//! the emitter entry + the first DPCS site
//! (`scripts/pcsx-redux/autorun_grid_far_colour.lua`) across three battles:
//! the settled value is `(0x40, 0x40, 0x40)` on ordinary stages and
//! `(0xFE, 0xFE, 0xFE)` on the wide-open outdoor stages named by the SCUS
//! table at `DAT_80078C1C` - exactly [`grid_far_colour`] of the neutral
//! base `0x808080` through the two `FUN_80050120` derivation arms (`>> 1`
//! indoor at `0x800507fc`, `(c - 0x010101) * 2` outdoor at `0x80050834`).
//! The battle-intro fade ramps the staged word up from near-black over the
//! first ~28 frames before it settles. The field never runs the emitter
//! (zero entry hits on a field state - the negative control).
//!
//! # Wiring
//!
//! The drawn mesh is the shared builder `legaia_scene_formats::battle_backdrop::
//! build_ground_grid_rgbc` (imported by `engine-shell`'s `play-window` as
//! `build_battle_ground_grid` and drawn under the battle camera), coloured
//! with [`battle_ambient_colour`] of the live base
//! (`World::battle_ambient_base`, ramped by [`ambient_base_step`]) - the
//! ambient word the emitter's `RGBC` holds; [`GRID_RGBC_SETTLED`] outside a
//! cast.
//! This module carries the emitter's *laws* the hosts consume: both battle
//! draws fog the grid with [`grid_cue_far_z`] / [`grid_cue_max_ir0`]
//! and the [`grid_far_colour`] resolved through [`OutdoorCueTable`]. The
//! visibility culls ([`classify_cell`] / [`quad_on_screen`]) run per frame
//! through [`cell_mask`], which projects the probe points and lattice
//! corners under the live battle pose; both hosts apply its mask under PSX
//! mode (the native window's [`masked_indices`], the play page's collapsed
//! cells). The ordering-table link stays with the hosts.

/// World-space pitch of one grid cell (`0x200`).
pub const CELL_PITCH: i32 = 0x200;

/// World-space pitch of one sub-quad - the cell is subdivided 2x2 (`0x100`).
pub const SUB_STEP: i32 = 0x100;

/// Near bias added to the probe's projected depth before the sign test.
pub const NEAR_BIAS: i32 = 0x200;

/// Far cutoff on the biased depth: at or past this the cell is dropped.
pub const FAR_LIMIT: i32 = 0x6700;

/// Screen width the four-corner reject tests against (`0x140`).
pub const SCREEN_W: i32 = 0x140;

/// Screen height the four-corner reject tests against (`0xF0`).
pub const SCREEN_H: i32 = 0xF0;

/// CLUT base address word (`CBA`) the quads carry - CLUT at framebuffer
/// `(0, 479)`, i.e. `(479 << 6) | (0 >> 4)`.
pub const CLUT_ATTR: u16 = 0x77C0;

/// Texture-page attribute word the quads carry (4bpp page at fb `(832, 0)`).
pub const TPAGE_ATTR: u16 = 0x000D;

/// Low corner of the shared `64 x 64` UV window: `(192, 192)`.
pub const UV_WINDOW_ORIGIN: u8 = 0xC0;

/// GPU command byte the emit loop stamps while the quads are being built
/// (`0x3C`), restored to `0x2C` on the way out.
pub const CODE_WHILE_EMITTING: u8 = 0x3C;

/// GPU command byte the routine leaves behind (`0x2C`).
pub const CODE_AFTER_EMITTING: u8 = 0x2C;

/// Per-cell visibility class pass 1 writes into `_DAT_8007B814`.
///
/// Retail stores `-1` / `0` / `1`. Pass 2 emits for `Visible` only, so the
/// distinction between the two rejects is not consumed inside this routine -
/// it is preserved here because the buffer outlives the call.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CellVis {
    /// Behind the near plane (`depth + 0x200 <= 0`) - stored as `-1`.
    Behind,
    /// Past the far cutoff (`depth + 0x200 > 0x6700`) - stored as `0`.
    Far,
    /// In range - stored as `1`, the only class pass 2 draws.
    Visible,
}

impl CellVis {
    /// The signed byte retail writes for this class.
    pub const fn as_byte(self) -> i8 {
        match self {
            CellVis::Behind => -1,
            CellVis::Far => 0,
            CellVis::Visible => 1,
        }
    }
}

/// Pass 1's depth classifier.
///
/// `ir3` is the GTE `IR3` register after `RTPS` - the probe point's view-space
/// depth. Retail adds `NEAR_BIAS` first and then subtracts `FAR_LIMIT` from the
/// *biased* value inside a branch delay slot that both paths reach, so both
/// comparisons run against `ir3 + 0x200`.
pub fn classify_cell(ir3: i32) -> CellVis {
    let depth = ir3.wrapping_add(NEAR_BIAS);
    if depth <= 0 {
        CellVis::Behind
    } else if depth.wrapping_sub(FAR_LIMIT) > 0 {
        CellVis::Far
    } else {
        CellVis::Visible
    }
}

/// The grid's world-space minimum corner, as pass 1 computes it from the cell
/// counts at `_DAT_1F8003F8` / `_DAT_1F8003FA`.
///
/// Note the asymmetry, which is in the bytes and not a transcription slip: X is
/// `-(w/2) * 0x200` and Z is that minus a **whole extra cell**
/// (`addi t1, t1, -0x200`), so the plane is centred in X and biased one cell
/// toward the camera in Z.
pub fn grid_origin(width: i16, height: i16) -> (i32, i32) {
    let x_min = -(((width >> 1) as i32) << 9);
    let z_min = (-(((height >> 1) as i32) << 9)) - CELL_PITCH;
    (x_min, z_min)
}

/// Pass 1's probe point for cell `(col, row)` - the cell's centre in X and its
/// near edge plus a half-step in Z.
pub fn probe_point(width: i16, height: i16, col: i32, row: i32) -> (i32, i32) {
    let (x_min, z_min) = grid_origin(width, height);
    (
        x_min + SUB_STEP + col * CELL_PITCH,
        z_min + SUB_STEP + row * CELL_PITCH,
    )
}

/// The world-space `3 x 3` lattice pass 2 projects for cell `(col, row)`,
/// indexed `[z_index][x_index]` with both indices stepping by [`SUB_STEP`].
///
/// Retail feeds this to `RTPT` three vertices at a time (one lattice row per
/// `cop2 0x280030`), storing `SXY0`/`SZ1`/`SXY1`/`SZ2`/`SXY2`/`SZ3` per row.
pub fn cell_lattice(width: i16, height: i16, col: i32, row: i32) -> [[(i32, i32); 3]; 3] {
    let (x_min, z_min) = grid_origin(width, height);
    let x0 = x_min + col * CELL_PITCH;
    let z0 = z_min + row * CELL_PITCH;
    let mut out = [[(0, 0); 3]; 3];
    for (zi, lattice_row) in out.iter_mut().enumerate() {
        for (xi, slot) in lattice_row.iter_mut().enumerate() {
            *slot = (x0 + xi as i32 * SUB_STEP, z0 + zi as i32 * SUB_STEP);
        }
    }
    out
}

/// The GTE `VY` half a world X ends up supplying, given that retail packs the
/// X word straight into `VXY<n>` and never writes a separate Y.
pub fn implied_y(world_x: i32) -> i16 {
    ((world_x as u32) >> 16) as u16 as i16
}

/// Pass 2's four-corner screen reject, run on the outer corners of the
/// projected lattice - `[ (0,0), (0,2), (2,0), (2,2) ]` in `(x, y)` pairs.
///
/// Retail runs it as four "is any corner past this edge" scans, testing all
/// four Y values against the top edge, then the bottom, then all four X values
/// against the left edge, then the right; the conjunction is a screen-space AABB
/// overlap with the `0x140 x 0xF0` viewport under strict inequalities.
pub fn quad_on_screen(corners: [(i16, i16); 4]) -> bool {
    let any_y_below_top = corners.iter().any(|c| c.1 as i32 > 0);
    let any_y_above_bottom = corners.iter().any(|c| (c.1 as i32) - SCREEN_H < 0);
    let any_x_right_of_left = corners.iter().any(|c| c.0 as i32 > 0);
    let any_x_left_of_right = corners.iter().any(|c| (c.0 as i32) - SCREEN_W < 0);
    any_y_below_top && any_y_above_bottom && any_x_right_of_left && any_x_left_of_right
}

/// The four UV corners of sub-tile `index` (`0..4`), in the quad's vertex order
/// `uv0, uv1, uv2, uv3` = `(lo,lo), (hi,lo), (lo,hi), (hi,hi)`.
///
/// The tiles form a 2x2 layout inside the `(192..255)^2` window at a `0x20`
/// pitch: `index & 1` selects the U half, `index >> 1` the V half.
pub fn sub_tile_uv(index: usize) -> [(u8, u8); 4] {
    let u_lo = UV_WINDOW_ORIGIN + ((index as u8 & 1) << 5);
    let v_lo = UV_WINDOW_ORIGIN + ((index as u8 >> 1) << 5);
    let u_hi = u_lo + 0x1F;
    let v_hi = v_lo + 0x1F;
    [(u_lo, v_lo), (u_hi, v_lo), (u_lo, v_hi), (u_hi, v_hi)]
}

/// Which sub-tile a `(sub_row, sub_col)` sub-quad of a cell takes.
///
/// Retail walks the row pair in the outer loop and the column pair in the
/// inner, advancing the sub-tile row pointer by `0x10` per emit, so this is
/// just scan order.
pub const fn sub_tile_index(sub_row: usize, sub_col: usize) -> usize {
    sub_row * 2 + sub_col
}

/// The lattice indices a sub-quad reads, in the quad's vertex order.
///
/// Vertex order matches the sub-tile UV order: `(z, x)` pairs
/// `(row, col), (row, col+1), (row+1, col), (row+1, col+1)`.
pub const fn sub_quad_lattice(sub_row: usize, sub_col: usize) -> [(usize, usize); 4] {
    [
        (sub_row, sub_col),
        (sub_row, sub_col + 1),
        (sub_row + 1, sub_col),
        (sub_row + 1, sub_col + 1),
    ]
}

/// The GTE `IR0` the emitter loads before each of its four `DPCS` sites:
/// the vertex's projected `SZ` shifted right by [`GRID_IR0_SZ_SHIFT`]
/// (`srl s5, s5, 0x2` + `mtc2 s5, IR0` at `0x801d0608..0x801d060c`).
///
/// The value is in the GTE's `0x1000 = 1.0` blend scale and is **not**
/// saturated - `mtc2` writes the raw register, so depths past `0x4000`
/// yield `IR0 > 0x1000` and the blend extrapolates past the far colour
/// until the DPCS colour-FIFO clamp bounds the output.
pub fn grid_ir0_raw(sz: i32) -> i32 {
    sz >> GRID_IR0_SZ_SHIFT
}

/// Shift applied to `SZ` to form the grid's `IR0`.
pub const GRID_IR0_SZ_SHIFT: u32 = 2;

/// One (full blend) on the GTE's `IR0` scale.
pub const GRID_IR0_ONE: i32 = 0x1000;

/// [`grid_ir0_raw`] as a `0..` fraction of full blend: `sz / 0x4000`.
/// Deliberately unclamped above 1 - see [`grid_ir0_raw`].
pub fn grid_ir0(sz: i32) -> f32 {
    grid_ir0_raw(sz) as f32 / GRID_IR0_ONE as f32
}

/// The view depth at which the grid's cue reaches exactly 1.0
/// (`GRID_IR0_ONE << GRID_IR0_SZ_SHIFT`).
pub const GRID_IR0_FULL_DEPTH: i32 = GRID_IR0_ONE << GRID_IR0_SZ_SHIFT;

/// End point of the linear ramp a host stages for the grid's cue: one past the
/// `SZ` FIFO's saturation (`0xFFFF`). The ramp clamps at its end, and nothing
/// clamps retail's `IR0`, so the end stands past any depth a vertex can
/// project to.
///
/// It is not the far cull's depth. The cull tests a cell's probe point
/// ([`classify_cell`]), and a kept cell's far corners stand up to a cell
/// beyond it: a ramp that stopped at `FAR_LIMIT - NEAR_BIAS` left the horizon
/// row's far corners at colour `0x2A` where the packets read `0x28`.
pub const GRID_CUE_FAR_Z: i32 = 0x1_0000;

/// The ramp's far depth. With [`grid_cue_max_ir0`] at this depth,
/// `ir0(z) = z / 0x4000` holds for every `SZ` - i.e. the per-vertex `SZ >> 2`
/// law expressed as `(near_z, far_z, max_ir0) =
/// (0, GRID_CUE_FAR_Z, GRID_CUE_FAR_Z / 0x4000)`.
pub fn grid_cue_far_z() -> f32 {
    GRID_CUE_FAR_Z as f32
}

/// `IR0` at [`grid_cue_far_z`] - above 1.0, because retail's manual `mtc2`
/// load never saturates (the DPCS output clamp is what bounds the pixel).
pub fn grid_cue_max_ir0() -> f32 {
    GRID_CUE_FAR_Z as f32 / GRID_IR0_FULL_DEPTH as f32
}

/// The neutral far-colour *base* every capture shows an ordinary battle
/// settling on (`ctx + 0x890` after the intro fade): `0x808080`.
pub const GRID_FAR_BASE_NEUTRAL: [u8; 3] = [0x80; 3];

/// The far colour the grid (and backdrop) draw with, per stage class:
/// `FUN_80050120` derives the staged word at `0x8007BB48` from the base as
/// `c >> 1` per channel on ordinary stages (`0x800507fc`) and
/// `(c - 0x010101) * 2` per channel on the [`OutdoorCueTable`] stages
/// (`0x80050834`); the GTE control regs get that word times 16.
///
/// Channel arithmetic saturates here; retail's packed-word form can borrow
/// across channels when a channel is below the subtrahend, which the
/// observed neutral base never exercises.
pub fn grid_far_colour(base: [u8; 3], outdoor: bool) -> [u8; 3] {
    base.map(|c| {
        if outdoor {
            c.saturating_sub(1).saturating_mul(2)
        } else {
            c >> 1
        }
    })
}

/// The ambient word `0x8007B7B0` the same `FUN_80050120` pass stores beside
/// the far colour, on every stage class: the base plus `0x404040`
/// (`lui v0,0x40; ori v0,v0,0x4040; addu v0,s2,v0; sw v0,-0x4850(at)` at
/// `0x800507E0..0x800507F0`). `FUN_80026CE4` copies it into scratch
/// `0x1F800398` every frame, and that word is the `RGBC` the grid emitter
/// cues each vertex from (`lwc2` at `0x801d05f4`) - the floor's **near**
/// colour. Channel arithmetic saturates, as [`grid_far_colour`]'s does.
pub fn battle_ambient_colour(base: [u8; 3]) -> [u8; 3] {
    base.map(|c| c.saturating_add(0x40))
}

/// The grid's pre-cue vertex colour once the intro fade has settled:
/// [`battle_ambient_colour`] of the neutral base, `0xC0` per channel. A
/// capture of a running map01 fight holds `0x8007B7B0 = 0xC0C0C0`.
pub const GRID_RGBC_SETTLED: [u8; 3] = [0xC0; 3];

// ---------------------------------------------------------------------------
// The live base: `ctx + 0x890` and its per-frame ramp
// ---------------------------------------------------------------------------

/// `ctx + 0x890`'s floor, packed `10:10:10` (channel `c` at bits `2 + 10c`):
/// base `0x20` per channel. The stage loader `FUN_800513F0` seeds it here (`lui v1,0x802;
/// ori v1,v1,0x80; sw v1,0x890(v0)` at `0x80051C70..0x80051C84`), so every
/// fight's floor fades in from dark, and a cast's ramp clamps down to it
/// (`0x80050660..0x800506A4`).
pub const AMBIENT_BASE_FLOOR: u32 = 0x0802_0080;

/// `ctx + 0x890`'s ceiling: base `0x80` per channel, the settled neutral
/// the ramp climbs back to (`0x80050714..0x8005075C`).
pub const AMBIENT_BASE_CEIL: u32 = 0x2008_0200;

/// The base the summon band's `0x37` exit (`0x801E4E8C..0x801E4EA4`) and the
/// capture band's `0x71` exit (`0x801E5214..0x801E5248`) write while
/// clearing `ctx + 0x243`: `0x21` per channel, one step above the floor, so
/// the floor climbs back from dark after the creature leaves.
pub const AMBIENT_BASE_CAST_EXIT: u32 = 0x0842_1084;

/// One frame of `FUN_80050120`'s base ramp (`0x80050600..0x8005075C`).
///
/// While `ctx + 0x243` is set (`dimming`, `0x80050608`) the whole packed word
/// drops by `dt * 0x20` per channel lane - `8 * dt` per 8-bit channel - and a
/// result at or below [`AMBIENT_BASE_FLOOR`] (one unsigned word compare,
/// `sltu v0,a0,s2`) is clamped to it; while it is clear the word rises by
/// `dt * 8` per lane - `2 * dt` per channel - and a result above
/// [`AMBIENT_BASE_CEIL`] is clamped to that. A word already sitting on the
/// target is left alone (`beq s2,a0` at `0x80050668` / `0x8005071C`).
///
/// `dt` is the frame step `0x1F800393` - vsyncs per game frame. The port
/// ticks once a vsync, so its callers pass `1`.
pub fn ambient_base_step(base: u32, dimming: bool, dt: u8) -> u32 {
    // `v1 = ((dt * 0x401) << 10 + dt) << k` - `dt` in every lane.
    let lanes = u32::from(dt).wrapping_mul(0x0010_0401);
    if dimming {
        if base == AMBIENT_BASE_FLOOR {
            return base;
        }
        let next = base.wrapping_sub(lanes << 5);
        if next > AMBIENT_BASE_FLOOR {
            next
        } else {
            AMBIENT_BASE_FLOOR
        }
    } else {
        if base == AMBIENT_BASE_CEIL {
            return base;
        }
        let next = base.wrapping_add(lanes << 3);
        if next > AMBIENT_BASE_CEIL {
            AMBIENT_BASE_CEIL
        } else {
            next
        }
    }
}

/// The backdrop pair's depth-cue weight at which `FUN_80050120` takes the
/// pair off the draw: `+0x56 = 0` on both records when `+0x78` reads exactly
/// `0x1000` (`0x80050850..0x80050880`), `+0x56 = 3` otherwise.
pub const BACKDROP_CUE_FULL: u16 = 0x1000;

/// The `IR0` the backdrop's prims are cued with for a pair weight `+0x78`.
///
/// The backdrop arm of `FUN_8001ADA4` hands the dispatcher the node's colour
/// word ORed with `0x40000000` (copy A, `lui a1,0x4000` at `0x8001B014`) or
/// `0x48000000` (a mirrored copy, `0x8001AFFC`), and `FUN_80043390` raises the
/// low bit of the weight whenever that top byte is non-zero (`srl s7,a1,0x18`
/// / `ori a2,a2,0x1` at `0x800433C0..0x800433CC`) before storing it as the
/// leaves' `IR0` (`sw a2,-0x2dc(t2)` at `0x800433F0`, read back by the leaf's
/// `lwc2` ahead of its `DPCS`, `0x80044F5C..0x80044F74`). So a backdrop at
/// rest is cued by `IR0 = 1`, not `0`: the `DPCS` floors its sum, and every
/// baked `0x80` word reaches the GPU as `0x7F` (the `map02` sky's `POLY_FT4`
/// packets carry `0x7F7F7F`, its mountains' `0x788080` words `0x777F7F`), one
/// 5-bit step under the texel once the GPU modulates.
pub fn backdrop_draw_ir0(weight: u16) -> u16 {
    weight | 1
}

/// The ceiling `FUN_80050120` clamps the backdrop pair's rising `+0x78` to
/// (`0x800505B4..0x800505F4`): `0x800` indoors, `0xC00` on an outdoor stage
/// (the `DAT_80078C1C` table byte `0x8007BDA8`), and the full
/// [`BACKDROP_CUE_FULL`] whenever `ctx + 0x278` or `ctx + 0x243` is above `1`
/// - a cast module that wants the stage gone (PROT 0903 stores `2` / `3`
///   into `+0x278`).
pub fn backdrop_cue_ceiling(outdoor: bool, latch_243: u8, ctx_278: u8) -> u16 {
    if ctx_278 >= 2 || latch_243 >= 2 {
        BACKDROP_CUE_FULL
    } else if outdoor {
        0xC00
    } else {
        0x800
    }
}

/// One frame of the backdrop pair's depth-cue ramp, the block of
/// `FUN_80050120` beside the ambient one (`0x80050600..0x80050714`).
///
/// While `ctx + 0x243` is set the weight `+0x78` rises by `dt << 6` and a
/// result above [`backdrop_cue_ceiling`] stores the ceiling instead
/// (`sltu v0,a2,v1`) - so a weight already above a lowered ceiling snaps down
/// to it; while it is clear the weight falls by `dt << 6` and stops at `0`.
/// The record's colour word `+0x74` is `0` from battle init, so the weight
/// pulls the whole backdrop toward black (`FUN_8001ADA4` case 3 hands both to
/// `FUN_80043390`).
///
/// PORT: FUN_80050120 (the backdrop pair's `+0x78` ramp)
pub fn backdrop_cue_step(cue: u16, latch_243: u8, ctx_278: u8, outdoor: bool, dt: u8) -> u16 {
    let step = u16::from(dt) << 6;
    if latch_243 != 0 {
        let ceiling = backdrop_cue_ceiling(outdoor, latch_243, ctx_278);
        let next = cue.wrapping_add(step);
        if ceiling < next { ceiling } else { next }
    } else {
        cue.saturating_sub(step)
    }
}

/// The packed `10:10:10` base as three 8-bit channels
/// (`srl 2 / srl 4 / srl 6` + masks at `0x80050764..0x8005078C`).
pub fn ambient_base_rgb(base: u32) -> [u8; 3] {
    [(base >> 2) as u8, (base >> 12) as u8, (base >> 22) as u8]
}

/// Whether this frame's pass **skips** the two colour stores
/// (`0x80050790..0x800507D4`): only once the base sits on the floor
/// (`0x202020`), and then when `ctx + 0x278` bit 0 is set or
/// `ctx + 0x243 == 2`. The skip also clears the "draw the backdrop" bit 3 of
/// scratch `0x1F800394`; the ambient `0x8007B7B0` and the far colour
/// `0x8007BB48` keep whatever the last storing frame left.
pub fn ambient_store_skipped(base_rgb: [u8; 3], ctx_243: u8, ctx_278: u8) -> bool {
    base_rgb == [0x20; 3] && (ctx_278 & 1 != 0 || ctx_243 == 2)
}

/// Capture-pinned settled far colour on ordinary (indoor) stages.
pub const GRID_FAR_INDOOR: [u8; 3] = [0x40; 3];

/// Capture-pinned settled far colour on the outdoor-table stages.
pub const GRID_FAR_OUTDOOR: [u8; 3] = [0xFE; 3];

/// Virtual address of the outdoor depth-cue stage table in `SCUS_942.54` -
/// the sibling of the mirror-X table, scanned at `0x80051c1c..0x80051c6c`
/// into the flag byte `0x8007BDA8`.
pub const OUTDOOR_CUE_TABLE_VA: u32 = 0x8007_8C1C;

/// Byte offset of [`OUTDOOR_CUE_TABLE_VA`] inside the `SCUS_942.54` file
/// image (same `va - 0x8000F800` mapping as
/// `legaia_scene_formats::battle_backdrop::MIRROR_X_TABLE_SCUS_OFFSET`).
pub const OUTDOOR_CUE_TABLE_SCUS_OFFSET: usize = 0x6_941C;

/// Upper bound on the zero-terminated table walk, so a mis-aimed offset
/// cannot scan the whole executable.
const OUTDOOR_CUE_TABLE_MAX_SLOTS: usize = 64;

/// The `SCUS_942.54` table of wide-open outdoor stages whose backdrop far
/// colour takes the brightening `(c - 0x010101) * 2` arm (and whose
/// backdrop cue ceiling is `0xC00` rather than `0x800`). 13 ids on the
/// retail disc: the nine kingdom-overworld variants plus `retona`,
/// `deene`, `kor5` and `rikuroa`.
#[derive(Debug, Clone, Default)]
pub struct OutdoorCueTable {
    ids: Vec<u16>,
}

impl OutdoorCueTable {
    /// Parse the zero-terminated `u16` table out of a `SCUS_942.54` image.
    /// `None` when the buffer is short or unterminated - not the retail
    /// USA executable; fall back to the indoor arm rather than trust a
    /// garbage list.
    pub fn from_scus(scus: &[u8]) -> Option<Self> {
        let mut ids = Vec::new();
        let mut off = OUTDOOR_CUE_TABLE_SCUS_OFFSET;
        for _ in 0..OUTDOOR_CUE_TABLE_MAX_SLOTS {
            let raw = scus.get(off..off + 2)?;
            let v = u16::from_le_bytes([raw[0], raw[1]]);
            if v == 0 {
                return Some(Self { ids });
            }
            ids.push(v);
            off += 2;
        }
        None
    }

    /// Table slots in file order.
    pub fn ids(&self) -> &[u16] {
        &self.ids
    }

    /// Whether this runtime stage id takes the outdoor (brightened) arm.
    pub fn contains_runtime_id(&self, id: u16) -> bool {
        self.ids.contains(&id)
    }

    /// [`Self::contains_runtime_id`] keyed by PROT extraction index
    /// (`runtime id + 3`, the `battle_backdrop` mapping).
    pub fn contains_prot_index(&self, prot_index: u32) -> bool {
        legaia_scene_formats::battle_backdrop::runtime_stage_id(prot_index)
            .is_some_and(|id| self.contains_runtime_id(id))
    }

    /// The settled far colour for the stage at this PROT extraction index.
    pub fn far_colour_for_prot_index(&self, prot_index: u32) -> [u8; 3] {
        grid_far_colour(GRID_FAR_BASE_NEUTRAL, self.contains_prot_index(prot_index))
    }
}

/// Sub-quads emitted per visible cell (2x2).
pub const SUB_QUADS_PER_CELL: usize = 4;

/// Prim size in bytes retail advances the primitive cursor by per quad
/// (`0x34` = a 13-word `POLY_GT4`, tag plus twelve).
pub const QUAD_PRIM_BYTES: usize = 0x34;

/// Ordering-table tag word length field the emit loop ORs in (`0x0C000000`).
pub const QUAD_OT_TAG: u32 = 0x0C00_0000;

/// A whole grid's cell visibility buffer plus the emit count, as the two passes
/// produce them. `visible_cells * 4` is the quad count retail returns in `$v0`.
#[derive(Clone, Debug, Default)]
pub struct GroundGrid {
    /// Cell columns (`_DAT_1F8003F8`).
    pub width: i16,
    /// Cell rows (`_DAT_1F8003FA`).
    pub height: i16,
    /// Row-major visibility bytes, `width * height` long.
    pub vis: Vec<i8>,
}

impl GroundGrid {
    /// Run pass 1 with a caller-supplied projector: `project(x, z) -> IR3`.
    ///
    /// The caller owns the GTE, so the projector is where retail's
    /// `mtc2`/`RTPS`/`mfc2 IR3` triple lands. The Y each vertex implicitly
    /// carries is [`implied_y`] of the X passed in.
    pub fn classify(width: i16, height: i16, mut project: impl FnMut(i32, i32) -> i32) -> Self {
        let mut vis = Vec::with_capacity((width.max(0) as usize) * (height.max(0) as usize));
        for row in 0..height.max(0) as i32 {
            for col in 0..width.max(0) as i32 {
                let (x, z) = probe_point(width, height, col, row);
                vis.push(classify_cell(project(x, z)).as_byte());
            }
        }
        Self { width, height, vis }
    }

    /// The visibility class stored for a cell, or `None` when out of range.
    pub fn cell(&self, col: i32, row: i32) -> Option<i8> {
        if col < 0 || row < 0 || col >= self.width as i32 || row >= self.height as i32 {
            return None;
        }
        self.vis
            .get(row as usize * self.width as usize + col as usize)
            .copied()
    }

    /// Cells pass 2 emits for - the `1` class only.
    pub fn visible_cells(&self) -> usize {
        self.vis.iter().filter(|&&b| b == 1).count()
    }

    /// Quads pass 2 emits, before the screen-space reject: four per visible
    /// cell. This is the upper bound on retail's `$v0`.
    pub fn max_quads(&self) -> usize {
        self.visible_cells() * SUB_QUADS_PER_CELL
    }
}

/// The camera the grid's two culls run under: `IR1` / `IR2` / `IR3` of a grid
/// point, before their saturation, at retail's `320 x 240` framing, for a grid
/// the camera's focus moved by `shift` ([`grid_focus_shift`]). The lattice
/// words, and so the implied `VY`, stay grid-local; the shift rides the
/// translation.
struct GridCamera {
    /// The matrix `FUN_80026F50` sets for the grid, its translation floored
    /// with the shift in it: a probe point within a unit of the far bracket
    /// keeps or drops its cell on that floor.
    own: Option<legaia_engine_camera::psx_camera::GteOwnMatrix>,
    /// [`legaia_engine_camera::projection::battle_vp`], for a pose between two
    /// ticks or a camera off the GTE's precision.
    vp: [f32; 16],
    world_scale: f32,
    shift: (i32, i32, i32),
}

impl GridCamera {
    fn new(
        pose: &legaia_engine_camera::projection::BattleCamPose,
        world_scale: f32,
        shift: (i32, i32, i32),
    ) -> Self {
        Self {
            own: legaia_engine_camera::psx_camera::gte_own_matrix(
                [pose.pitch, pose.yaw, pose.roll].map(|u| u / 4096.0 * std::f32::consts::TAU),
                pose.tr,
                pose.focus,
                world_scale as i32,
                [shift.0, shift.1, shift.2],
            ),
            vp: legaia_engine_camera::projection::battle_vp(pose, world_scale, 320.0 / 240.0),
            world_scale,
            shift,
        }
    }

    fn view(&self, x: i32, z: i32) -> [f32; 3] {
        if let Some(own) = &self.own {
            return own.view([x, i32::from(implied_y(x)), z]).map(|m| m as f32);
        }
        use legaia_engine_camera::projection::{GTE_H, GTE_OFY_NDC_BIAS as B};
        let p = [
            (x + self.shift.0) as f32 * self.world_scale,
            (i32::from(implied_y(x)) + self.shift.1) as f32 * -self.world_scale,
            (z + self.shift.2) as f32 * self.world_scale,
            1.0,
        ];
        let clip: [f32; 4] =
            std::array::from_fn(|r| (0..4).map(|c| self.vp[c * 4 + r] * p[c]).sum());
        [
            clip[0] * 160.0 / GTE_H,
            -(clip[1] - B * clip[3]) * 120.0 / GTE_H,
            clip[3],
        ]
    }

    /// Pass 1's class of the cell whose probe point is (`x`, `z`).
    fn class(&self, (x, z): (i32, i32)) -> CellVis {
        if let Some(own) = &self.own {
            let mac3 = own.depth([x, i32::from(implied_y(x)), z]);
            return classify_cell(mac3.clamp(-0x8000, 0x7FFF) as i32);
        }
        let ir3 = self.view(x, z)[2].clamp(-32768.0, 32767.0);
        classify_cell(ir3.floor() as i32)
    }

    /// A grid point as `RTPT` writes its `SXY`: `IR1` / `IR2` saturated, the
    /// divide's quotient capped at `H / SZ = 2` (`SZ` saturated at `0`, so a
    /// corner behind the eye lands at `OF + 2 * IR`), `SX` / `SY` saturated.
    fn sxy(&self, (x, z): (i32, i32)) -> (i16, i16) {
        if let Some(own) = &self.own {
            return own.sxy([x, i32::from(implied_y(x)), z]);
        }
        use legaia_engine_camera::projection::{GTE_H, GTE_OFY_NDC_BIAS as B};
        let [mx, my, w] = self.view(x, z);
        let ir_x = mx.clamp(-32768.0, 32767.0);
        let ir_y = my.clamp(-32768.0, 32767.0);
        let d = w.clamp(0.0, 65535.0).max(GTE_H * 0.5);
        let sx = (160.0 + GTE_H * ir_x / d).clamp(-1024.0, 1023.0);
        let sy = (120.0 * (1.0 - B) + GTE_H * ir_y / d).clamp(-1024.0, 1023.0);
        (sx.floor() as i16, sy.floor() as i16)
    }
}

/// Where the battle camera's focus puts the grid in the world: whole cells
/// along X and Z, the focus itself along Y.
///
/// The frame's render pass `FUN_80026F50` draws the grid under its own
/// translation: it builds the camera matrix (`FUN_80026988`, the `4x` base
/// `0x8007BF10` folded in by `FUN_8005B3A8`), stands the eye trio
/// `0x800840B8` in its translation, then takes the stored focus words
/// `0x80089118` / `0x80089120` (the focus negated), keeps their low nine
/// bits (`(word - 0x8000) & 0x1FF`, `0x800270C8..0x800270E8`) and adds the
/// camera's rotation of that vector to the translation (`MVMVA` with `TR`,
/// `FUN_8003D344`, then `FUN_8005B6A8`) before calling `FUN_801D02C0`. The
/// vector's Y is zero (`sh zero,0x66(s1)` at `0x800270CC`): the focus word
/// `0x8008911C` never reaches the grid. Every other battle draw puts the
/// focus itself in its matrix. So the grid stands at its cells plus
/// `focus + (-focus & 0x1FF)` along X and Z, the focus rounded up to a whole
/// cell (the grid following the camera a cell at a time), and at the focus
/// height along Y: a camera that lifts its focus lifts the floor with it,
/// and the floor holds still on the screen while the bodies move. The
/// lattice words stay grid-local, so the plane's implied `VY`
/// ([`implied_y`]) flips at the grid's own centre line, which this shift
/// carries along with the cells.
///
/// `focus` is the un-negated world focus the engine holds
/// (`BattleCamPose::focus`); the stored word is its negation. The result is
/// `(x, y, z)` in raw battle units.
///
/// PORT: FUN_80026F50 (`0x80027064..0x80027110`, the grid's translation)
pub fn grid_focus_shift(focus: [f32; 3]) -> (i32, i32, i32) {
    let stored = |f: f32| i32::from((-f).round() as i16);
    let shift = |f: f32| -(stored(f) & !0x1FF);
    (shift(focus[0]), -stored(focus[1]), shift(focus[2]))
}

/// [`cell_mask_spanning`] for a grid standing [`grid_focus_shift`] off the
/// world origin: the culls project the shifted cells.
pub fn cell_mask_shifted(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    world_scale: f32,
    width: i16,
    height: i16,
    extra: i16,
    shift: (i32, i32, i32),
) -> Vec<bool> {
    mask_cells(pose, world_scale, width, height, extra, shift)
}

/// Which cells of a `width x height` grid the emitter draws under `pose`:
/// pass 1's depth bracket on the cell's probe point ([`classify_cell`] over
/// `MVMVA`'s `IR3`, saturated) and pass 2's screen reject on the outer
/// lattice corners ([`quad_on_screen`]). Row-major, `row * width + col` -
/// the order `legaia_scene_formats::battle_backdrop::build_ground_grid_sized`
/// emits its cells in, each as [`INDICES_PER_CELL`] indices.
///
/// The far bracket is what shows: a cell whose probe sits past `0x6500` is
/// not drawn, and the backdrop shell shows where it would lie.
pub fn cell_mask(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    world_scale: f32,
    width: i16,
    height: i16,
) -> Vec<bool> {
    cell_mask_spanning(pose, world_scale, width, height, 0)
}

/// [`cell_mask`] for a widescreen view `extra` pixels wider than the display
/// on each side: the screen reject's X edges move out by `extra`, so the
/// widened margins draw the cells retail's 320-wide reject drops. The far
/// bracket is unchanged; `extra = 0` is [`cell_mask`] exactly. Draw-side
/// only - the frame-cost count ([`grid_walk`]) keeps the 4:3 test.
pub fn cell_mask_spanning(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    world_scale: f32,
    width: i16,
    height: i16,
    extra: i16,
) -> Vec<bool> {
    mask_cells(pose, world_scale, width, height, extra, (0, 0, 0))
}

fn mask_cells(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    world_scale: f32,
    width: i16,
    height: i16,
    extra: i16,
    shift: (i32, i32, i32),
) -> Vec<bool> {
    let camera = GridCamera::new(pose, world_scale, shift);
    let mut mask = Vec::with_capacity(usize::from(width as u16) * usize::from(height as u16));
    for row in 0..i32::from(height) {
        for col in 0..i32::from(width) {
            if camera.class(probe_point(width, height, col, row)) != CellVis::Visible {
                mask.push(false);
                continue;
            }
            let l = cell_lattice(width, height, col, row);
            let corners = [l[0][0], l[0][2], l[2][0], l[2][2]].map(|p| camera.sxy(p));
            mask.push(if extra > 0 {
                quad_on_screen(corners.map(|(x, y)| {
                    (
                        ((i32::from(x) + i32::from(extra)) * SCREEN_W
                            / (SCREEN_W + 2 * i32::from(extra))) as i16,
                        y,
                    )
                }))
            } else {
                quad_on_screen(corners)
            });
        }
    }
    mask
}

/// What one call of the emitter did: the cells it linked and the cycles the
/// branches it took cost.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct GridWalk {
    pub kept: usize,
    /// On PCSX-Redux's clock (two an instruction, one a data access).
    pub cycles: u32,
}

/// The emitter's cycles by the instructions and accesses each of its paths
/// runs (`FUN_801D02C0`, `0x801D02C0..0x801D0744`).
mod walk_cost {
    /// The entry to pass 1's first row, pass 1's end to pass 2's first row,
    /// and the epilogue.
    pub const FIXED: u32 = 208 + 16 + 31;
    /// Pass 1's row head and tail (`0x801D0418`, `0x801D0474`) and pass 2's
    /// (`0x801D0498`, `0x801D070C`).
    pub const ROW: u32 = 11 + 17;
    /// Both passes over a cell pass 1 stores `-1` (behind), `0` (far).
    pub const BEHIND: u32 = 37 + 19;
    pub const FAR: u32 = 37 + 31;
    /// Both passes over a cell in range up to the screen tests: pass 1, the
    /// flag, the set-up and the three `RTPT` rows of the lattice, and the
    /// cell's exit behind them.
    pub const IN_RANGE: u32 = 39 + 11 + 4 + 19 + 3 * 42 + 9 + 8;
    /// An edge's test that loads its four coordinates (top, left) and one
    /// that reuses them (bottom, right), ended by the first corner; each
    /// corner more; a test no corner ends, over the fourth corner's.
    pub const TEST_LOADING: u32 = 14;
    pub const TEST: u32 = 6;
    pub const CORNER: u32 = 4;
    pub const REJECT: u32 = 4;
    /// The four `POLY_GT4` of a kept cell (`0x801D05EC..0x801D06DC`).
    pub const KEPT: u32 = 9 + 2 * 8 + 4 * (2 * 53 + 28);
}

/// Pass 2's screen reject as [`quad_on_screen`] decides it, with the cycles
/// its four scans run: each stops at the first corner inside its edge.
///
/// PORT: FUN_801D02C0 (`0x801D052C..0x801D05E8`)
fn screen_tests(c: [(i16, i16); 4]) -> (bool, u32) {
    use walk_cost::{CORNER, REJECT, TEST, TEST_LOADING};
    let first = |base: u32, inside: [bool; 4]| match inside.iter().position(|&p| p) {
        Some(k) => (true, base + CORNER * k as u32),
        None => (false, base + 3 * CORNER + REJECT),
    };
    let mut cycles = 0;
    for (base, inside) in [
        (TEST_LOADING, c.map(|p| p.1 > 0)),
        (TEST, c.map(|p| i32::from(p.1) < SCREEN_H)),
        (TEST_LOADING, c.map(|p| p.0 > 0)),
        (TEST, c.map(|p| i32::from(p.0) < SCREEN_W)),
    ] {
        let (inside, spent) = first(base, inside);
        cycles += spent;
        if !inside {
            return (false, cycles);
        }
    }
    (true, cycles)
}

impl GridWalk {
    /// The call's fixed part on a grid `rows` cells deep.
    pub fn open(rows: i16) -> Self {
        Self {
            kept: 0,
            cycles: walk_cost::FIXED + walk_cost::ROW * u32::from(rows.unsigned_abs()),
        }
    }

    /// One cell through both passes: the class pass 1 stores, and for a cell
    /// in range its lattice's outer corners on the screen.
    pub fn cell(&mut self, class: CellVis, corners: impl FnOnce() -> [(i16, i16); 4]) {
        self.cycles += match class {
            CellVis::Behind => walk_cost::BEHIND,
            CellVis::Far => walk_cost::FAR,
            CellVis::Visible => {
                let (kept, tests) = screen_tests(corners());
                self.kept += usize::from(kept);
                walk_cost::IN_RANGE + tests + if kept { walk_cost::KEPT } else { 0 }
            }
        };
    }
}

/// How many cells the emitter keeps this frame and what its walk costs,
/// without building the mask: the emitter links four `POLY_GT4` a kept cell,
/// so `kept` is a quarter of the grid's share of a battle frame's ordering
/// table.
///
/// The cells stand where retail's emitter finds them: `FUN_801D02C0` loads
/// no matrix of its own (no `ctc2` to the rotation or translation), so both
/// culls - pass 1's `MVMVA` (`cop2 0x480012`, `0x801D0430`) on each probe
/// point and pass 2's `RTPT` (`0x801D0504`) on the outer corners - run under
/// the matrix `FUN_80026F50` set just before the call, the one carrying the
/// focus shift ([`grid_focus_shift`] of `pose.focus`). So the walk prices
/// the shifted cells, the ones [`cell_mask_shifted`] keeps at 4:3.
///
/// Every cell pays for the class pass 1 gives it, and a cell in range for its
/// lattice's nine transforms whether or not the screen tests keep it, so two
/// stages that keep the same cells part by the cells their camera turns away
/// from.
///
/// PORT: FUN_801D02C0 (`0x801D03A4..0x801D0558`, the two culls)
pub fn grid_walk(
    pose: &legaia_engine_camera::projection::BattleCamPose,
    world_scale: f32,
    width: i16,
    height: i16,
) -> GridWalk {
    let camera = GridCamera::new(pose, world_scale, grid_focus_shift(pose.focus));
    let mut out = GridWalk::open(height);
    // A cell's outer corners are its neighbours' too: each is projected once,
    // by the first cell in range that asks for it.
    let (x0, z0) = grid_origin(width, height);
    let corner = |col: i32, row: i32| camera.sxy((x0 + col * CELL_PITCH, z0 + row * CELL_PITCH));
    let mut near = vec![None; usize::from(width.max(0) as u16) + 1];
    let mut far = near.clone();
    for row in 0..i32::from(height) {
        for (col, k) in (0..i32::from(width)).zip(0usize..) {
            out.cell(camera.class(probe_point(width, height, col, row)), || {
                let at = |line: &mut [Option<_>], i: usize, row| {
                    *line[k + i].get_or_insert_with(|| corner(col + i as i32, row))
                };
                [
                    at(&mut near, 0, row),
                    at(&mut near, 1, row),
                    at(&mut far, 0, row + 1),
                    at(&mut far, 1, row + 1),
                ]
            });
        }
        std::mem::swap(&mut near, &mut far);
        far.fill(None);
    }
    out
}

/// Quads the emitter links a kept cell (`POLY_GT4`, four a visible cell).
pub const QUADS_PER_CELL: usize = 4;

/// Indices one cell of the built grid carries: four quads of two triangles.
pub const INDICES_PER_CELL: usize = 24;

/// The built grid's index list with the cells `mask` drops left out.
pub fn masked_indices(indices: &[u32], mask: &[bool]) -> Vec<u32> {
    indices
        .chunks(INDICES_PER_CELL)
        .zip(mask.iter().chain(std::iter::repeat(&true)))
        .filter(|(_, keep)| **keep)
        .flat_map(|(c, _)| c.iter().copied())
        .collect()
}

#[cfg(test)]
mod tests;
