//! Field fog puffs - retail's `fog_set` particle system, the thing the
//! ambient emitter (`FUN_801D6058`) feeds.
//!
//! The emitter names tiles; nothing in it draws. What it calls per particle
//! is `FUN_801D629C`, and that routine is a **spawner**: it takes two
//! arguments (a tile X and a tile Z - the `a2`/`a3` the emitter also loads
//! are never read), looks the tile up in the scene's fog-region table, pops
//! a free slot off an 80-record pool and fills one `0x18`-byte record.
//! Drawing happens in SCUS: the field render pass (`0x80026EBC` in
//! `FUN_80026CE4`) stages the four UV rows of `0x8007322C` into scratchpad
//! `0x1F8002D0` and calls `FUN_8003F348`, which walks the pool and runs
//! `FUN_8003F3FC` on every live record - age, drift, colour, then **two
//! textured semi-transparent quads** per particle through `FUN_8003F86C`.
//! The dev trace the emitter can print is `fog_set %d %d`, and the two
//! numbers it prints are the pool's live count and its cap.
//!
//! Every constant below is read off the disassembly (`see
//! ghidra/scripts/funcs/overlay_cutscene_dialogue_801d629c.txt`,
//! `8003f348.txt`, `8003f3fc.txt`, `8003f86c.txt`, `8003f838.txt`,
//! `8001fa00.txt`, `8001fa34.txt`, `8001fa68.txt`, `80026ce4.txt`), not the
//! C. The `overlay_0896_801d629c.txt` dump at the same VA is a 71-instruction
//! fragment of some other routine (no prologue, `v0` used before it is set)
//! and is not this function; the field image `overlay_field_0897.bin` at
//! file `0x7A84` matches the cutscene-image dump instruction for instruction.
//!
//! # The pool (`_DAT_8007B7E0`)
//!
//! MAIN INIT `FUN_801D6704` allocates it at `0x801D7364`:
//! `FUN_80017888(0, 0x824)`, then `FUN_8001FA00(pool, pool + 4, 0x50)` seeds
//! the free stack and `pool[+2] = 0x50`. Layout:
//!
//! ```text
//! +0x00  i16   free-stack top index (the count `FUN_8001FA34` decrements)
//! +0x02  u16   capacity (0x50 = 80) - what the per-frame walk iterates
//! +0x04  i16[80] free-stack entries, seeded 0..79 (so the first pop is 79)
//! +0xA4  record[80] x 0x18 bytes
//! ```
//!
//! One record:
//!
//! ```text
//! +0x00  u16  age            (0 at spawn; += rate * dt per rendered frame)
//! +0x02  u16  rate           ((rand & 7) + 8)
//! +0x04  u8   slot index
//! +0x05  u8   alive
//! +0x06  i8   vx  = -(sin[angle] * region.speed >> 14)
//! +0x07  i8   vz  = -(cos[angle] * region.speed >> 14)
//! +0x08  i32  x << 4         (tile x << 11)
//! +0x0C  i32  z << 4         (tile z << 11)
//! +0x10  i16  y              (-(rand & 0x7F); world-map bit subtracts 0x28)
//! +0x12  i16  1
//! +0x14  u8x3 grey           (rand & 0x7F, one value in all three bytes)
//! ```
//!
//! # The region table (MAN section 4, `DAT_80073ED8`)
//!
//! `[u8 count][record x 0xB]` after the section's `u24` length: the byte at
//! section `+3` is the count (`DAT_80073EDC`), records start at `+4`. Per
//! record: `+0` enable, `+1..+4` the **open** tile box `(x0, z0, x1, z1)`,
//! `+5` angle base, `+6` angle spread (both in sixteenths of the 4096-step
//! circle), `+7` speed, `+9..+10` a story-flag index whose inverse the field
//! VM's op `0x4C` nibble-C sub-1 writes back into `+0`. Byte `+8` is not read
//! by anything traced here.
//!
//! # What "drawn" means
//!
//! Each half of a particle is one `POLY_FT4` (tag `0x09` words, command
//! `0x2E` = textured, semi-transparent, texture-blended) linked at OT bucket
//! `view_z >> 5`, sampling texture page `0x27` (VRAM `(448, 0)`, 4bpp, ABR
//! `1` = additive) through CLUT `0x7640` (`(0, 473)`). As a GP0 texpage the
//! halfword's bits `0..3` give X `7 * 64 = 448` and bit 4 - the Y-base bit -
//! is clear; the set bit 5 is the low bit of ABR, not a Y offset. The left half takes
//! UV row 1 of the staged table (`v 0x58..0x6F`), the right half row 0
//! (`v 0x40..0x57`); rows 2 and 3 are staged too but this routine never
//! reads them. Each half is a **view-space billboard**: `FUN_8003F3FC`
//! transforms the particle through the field view (`0x1F8003C8`) into the
//! translation of the matrix at `0x1F800334`, whose rotation is the base
//! matrix `_DAT_8007BF10` (`S * I`, `S = 6`) with `RotMatrixX(0x400)` folded
//! in (`0x8003F374..0x8003F394`) - `[[S,0,0],[0,0,-S],[0,S,0]]` in the
//! capture. `FUN_8003F86C` then `RTPT`s `(dx0, 0, 0x80)` and `(dx1, 0, 0)`
//! through it, so the corners are the particle's view point offset by
//! `(dx0 * S, -0x80 * S, 0)` and `(dx1 * S, 0, 0)`: screen-aligned, both at
//! the particle's depth, `H * 0x80 * S / vz` pixels tall whatever the camera
//! pitch. Each half is `2 * half_width` wide ([`FogParticle::half_width`]).
//! The port runs both transforms through the integer GTE camera
//! ([`legaia_render_kernels::gte::FieldGteView`], [`FogView::gte`]): the
//! `MVMVA` of `FUN_8003D344` into the translation, then the two `RTPT` points
//! with retail's divide and saturation, so a corner lands on retail's `SXY` to
//! the pixel and a particle at or behind the eye is drawn with the saturated
//! corners retail draws, not dropped. On the overworld (`_DAT_1F800394 & 1`) the routine also
//! culls a half whose depth is under `0x310`, links it at `(SZ - 0x10) >> 5`,
//! and adds the per-depth screen-Y table `*_DAT_8007BB04` (the curvature
//! table `FUN_800271A8` builds, [`legaia_render_kernels::overworld_curvature`]) to both
//! corners. The overworld's mesh dispatch hands the same table to its prim
//! leaves, and both hosts' mesh shaders bend the continent by it per vertex.
//! The link key puts the sheet in the one ordering table the continent's
//! cells link into; [`crate::overworld_draw_order`] turns both keys into the
//! flat depths the hosts draw with.

use legaia_engine_camera::psx_camera::FieldCameraView;
use legaia_engine_system::rotation_lut::RotationLut;
use legaia_render_kernels::fog_volume::FogRegion;
use legaia_render_kernels::gte::{FieldGteView, GteMat3};

/// Pool capacity - `pool[+2]`, `addiu a2,zero,0x50` at `0x801D7374`.
pub const FOG_POOL_SLOTS: usize = 0x50;

/// The pool walk's blocks ([`FogPool::walk_cycles`]): the wrapper and its
/// calls, a slot, what a live one adds round its call, the record routine's
/// entry (`0x8003F3FC..0x8003F470` with the light-matrix load `FUN_8003D1A4`)
/// and epilogue, the straight run of a sheet inside the window up to its first
/// player-box test (`0x8003F4D0..0x8003F668` less the grey's branches, with
/// `FUN_8003D344` and `FUN_8003D1A4`), the two halves' set-up
/// (`0x8003F730..0x8003F7EC` with `FUN_8003F838`), and the free
/// (`0x8003F7F0..0x8003F808` with `FUN_8001FA68`).
const FOG_WALK_FIXED_CYCLES: u32 = 75 + 2 * 72 + 126 + 2 * 44;
const FOG_SLOT_CYCLES: u32 = 15;
const FOG_LIVE_SLOT_CYCLES: u32 = 14;
const FOG_RECORD_ENTRY_CYCLES: u32 = 73 + 44 + 30;
const FOG_INSIDE_CYCLES: u32 = 32 + 23 + 44 + 5 + 163;
const FOG_HALVES_CYCLES: u32 = 103 + 28 + 9;
const FOG_FREE_CYCLES: u32 = 15 + 19 + 2;

/// Live-particle cap the spawner tests the pool population against
/// (`_DAT_8007BCA8 < _DAT_8007BCB0`) in an ordinary field scene - see
/// [`fog_cap_for_man`] for who writes it.
pub const FOG_CAP_DEFAULT: u16 = 0x18;
/// The raised cap (`li a0,0x48` at `0x8003B6DC`): the kingdom overworlds and
/// any scene whose MAN sets bit 2 of its header byte `+1`.
pub const FOG_CAP_RAISED: u16 = 0x48;

/// The cap the MAN installer `FUN_8003AEB0` seats for a scene, from the MAN it
/// just loaded.
///
/// ```text
/// 8003af48  lbu  v0,0x1(v1)        ; v1 = _DAT_8007B898, the resident MAN
/// 8003af50  andi v0,v0,0x1
/// 8003af54  sb   v0,-0x4958(a0)    ; _DAT_8007B6A8 = MAN[1] & 1
///   ...
/// 8003b6bc  lw   v0,-0x4768(v0)    ; the MAN again
/// 8003b6c4  lbu  v0,0x1(v0)
/// 8003b6c8  lbu  v1,-0x4958(v1)    ; _DAT_8007B6A8
/// 8003b6cc  andi v0,v0,0x4
/// 8003b6d0  or   v0,v0,v1
/// 8003b6d4  beq  v0,zero,0x8003b6e0
/// 8003b6d8  _li  a0,0x18
/// 8003b6dc  li   a0,0x48
/// 8003b6e8  sw   a0,-0x4350(v0)    ; _DAT_8007BCB0
/// ```
///
/// So the cap is `0x48` exactly when `MAN[1] & 5` is non-zero. Bit 0 is the
/// per-scene save-allow / overworld flag (`_DAT_8007B6A8`, set on the three
/// kingdom overworlds), which is why every PCSX-Redux `map01` / `map03`
/// state reads `0x48` there; neither input is a debug switch. A MAN shorter
/// than two bytes seats the default.
///
/// PORT: FUN_8003AEB0 (`0x8003B6BC..0x8003B6E8`, the fog-cap arm)
pub fn fog_cap_for_man(man: &[u8]) -> u16 {
    match man.get(1) {
        Some(b) if b & 0x05 != 0 => FOG_CAP_RAISED,
        _ => FOG_CAP_DEFAULT,
    }
}

/// The overworld spawner's eye-space depth limit (`slti v0,v0,0x4001` at
/// `0x801D6470`): a particle whose tile transforms deeper than this through
/// the camera is not spawned.
pub const FOG_OVERWORLD_MAX_DEPTH: i32 = 0x4000;
/// The overworld spawner's extra height (`addiu v0,v0,-0x28` at `0x801D6538`).
pub const FOG_OVERWORLD_LIFT: i16 = 0x28;

/// GP0 texpage word every fog quad carries (`0x8007322C` row word 1, high
/// halfword): page `(448, 0)` (bit 4, the Y-base bit, is clear), 4bpp, ABR 1.
pub const FOG_TPAGE: u16 = 0x0027;
/// GP0 CLUT word (`0x8007322C` row word 0, high halfword): `(0, 473)`.
pub const FOG_CLUT: u16 = 0x7640;

/// The four staged UV rows at `0x8007322C` (16 bytes each, copied verbatim
/// to `0x1F8002D0` by the field render pass). Word `k` is vertex `k`'s
/// `(u, v)` in its low halfword; word 0 carries the CLUT and word 1 the
/// texpage in the high halfword, the `POLY_FT4` packet layout.
pub const FOG_UV_ROWS: [[u32; 4]; 4] = [
    [0x7640_4000, 0x0027_403F, 0x0000_5700, 0x0000_573F],
    [0x7640_5800, 0x0027_583F, 0x0000_6F00, 0x0000_6F3F],
    [0x7640_7800, 0x0027_782F, 0x0000_8F00, 0x0000_8F2F],
    [0x7640_6000, 0x0027_6027, 0x0000_7700, 0x0000_7727],
];

/// Staged row the **left** half samples (`addiu a3,s5,0x10` at `0x8003F758`).
pub const FOG_LEFT_UV_ROW: usize = 1;
/// Staged row the **right** half samples (`move a3,s5` at `0x8003F7C0`).
pub const FOG_RIGHT_UV_ROW: usize = 0;

/// Age below which the brightness ramps up (`sltiu v0,a0,0x400`).
pub const FOG_FADE_IN_END: u16 = 0x400;
/// Age above which it ramps down (`sltiu v0,a0,0xc01`).
pub const FOG_FADE_OUT_START: u16 = 0xC00;
/// Vertical extent of each sheet above the particle (`addi a2,a2,0x80`), in
/// the units of the base matrix's unscaled space: on screen it is
/// `H * FOG_SHEET_HEIGHT * S / vz` (see the module docs).
pub const FOG_SHEET_HEIGHT: i32 = 0x80;
/// Overworld near cull (`addi t7,t7,-0x310` / `bltz` at `0x8003F978`): a
/// half whose view depth (retail's scaled space) is under this is dropped.
pub const FOG_OVERWORLD_NEAR_Z: f32 = 0x310 as f32;
/// Overworld OT bias (`addi t7,t7,0x300` after the near test): the bucket is
/// `(SZ - 0x10) >> 5`.
pub const FOG_OVERWORLD_OT_BIAS: f32 = 0x10 as f32;
/// Base of the half-width term (`addiu v0,v0,0x180`).
pub const FOG_WIDTH_BASE: i32 = 0x180;
/// NCLIP tolerance (`addi t6,t6,0x1f40`): a half is culled once the signed
/// screen area it would cover reaches this many quarter-pixels.
pub const FOG_NCLIP_TOLERANCE: i32 = 0x1F40;
/// Half-extents of the player proximity box that ages a particle twice
/// (`+-0x180` in X, `+-0x80` in Y and Z).
pub const FOG_PLAYER_BOX: [i32; 3] = [0x180, 0x80, 0x80];
/// D-pad bits of the held pad word (`andi v1,v1,0xf000`): while any is held
/// the proximity boost is three times stronger again.
pub const FOG_DPAD_MASK: u32 = 0xF000;

/// One pool record.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct FogParticle {
    pub age: u16,
    pub rate: u16,
    pub slot: u8,
    pub alive: bool,
    pub vx: i8,
    pub vz: i8,
    /// World X `<< 4`.
    pub x: i32,
    /// World Z `<< 4`.
    pub z: i32,
    /// World Y (raw retail Y-down; negative is up).
    pub y: i16,
    /// The one grey value stored in `+0x14..+0x16`.
    pub grey: u8,
}

impl FogParticle {
    /// Brightness from age (`0x8003F4F4..0x8003F550`): a `0..0xFF` ramp up over
    /// the first `0x400`, full until `0xC00`, then down; `None` once the ramp
    /// has gone negative, which is the age-out kill.
    pub fn brightness(age: u16) -> Option<i32> {
        let a = i32::from(age);
        let s = if a < i32::from(FOG_FADE_IN_END) {
            a >> 2
        } else if a <= i32::from(FOG_FADE_OUT_START) {
            0x100
        } else {
            0xFF - ((a - i32::from(FOG_FADE_OUT_START)) >> 2)
        };
        if s < 0 {
            return None;
        }
        Some(s.min(0xFF))
    }

    /// The modulation colour both halves of this record's sheet carry this
    /// frame (`0x8003F4F4..0x8003F5DC`): `grey * tint[k] * brightness >> 15`
    /// per channel, from the **pre-update** age - the colour is taken before
    /// the same pass advances the age. `None` when the age has run past the
    /// fade-out tail (the kill).
    ///
    /// Pinned record for record against a retail frame by
    /// `crates/parity/tests/fog_sheet_colour_retail_capture_disc.rs`.
    pub fn sheet_rgb(&self, tint: [u8; 3]) -> Option<[u8; 3]> {
        let bright = Self::brightness(self.age)?;
        Some(tint.map(|t| ((i32::from(self.grey) * i32::from(t) * bright) >> 15) as u8))
    }

    /// Half-width of each sheet half, from the post-update age and the rate
    /// (`0x8003F714..0x8003F748`).
    ///
    /// Retail stores `rate` into the PRNG word `0x1F8002A8` and calls
    /// `FUN_8003F838`, whose step is `v = state * 12 + 2; state = (v << 16) +
    /// (v >> 16)`, and keeps the new state's low byte (`andi s0,v0,0xff`):
    /// the low byte of `v >> 16`, zero for every rate the spawner draws
    /// (`(rand & 7) + 8`) and non-zero only from rate `0x1556` up. The width
    /// is `(byte + (age >> 4) + 0x180) >> 1`.
    pub fn half_width(age: u16, rate: u16) -> i32 {
        let v = u32::from(rate) * 12 + 2;
        let byte = ((v << 16).wrapping_add(v >> 16) & 0xFF) as i32;
        (byte + FOG_WIDTH_BASE + (i32::from(age) >> 4)) >> 1
    }
}

/// One drawn half-sheet: the `POLY_FT4` fields `FUN_8003F86C` writes.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogQuad {
    /// Corners in PSX screen pixels, `POLY_FT4` order: `(x0,y0) (x1,y0)
    /// (x0,y1) (x1,y1)`.
    pub xy: [(i16, i16); 4],
    /// Per-vertex texels from the staged row.
    pub uv: [(u8, u8); 4],
    pub clut: u16,
    pub tpage: u16,
    /// The modulation colour written into the command word.
    pub rgb: [u8; 3],
    /// `SZ >> 5` of the particle (`SZ2`, the `RTPT`'s second point), with
    /// `SZ` retail's scaled view depth; `(SZ - 0x10) >> 5` on the overworld.
    pub ot_index: u32,
    /// The particle's `SZ`, retail's scaled view depth - the one depth the
    /// billboard has and the one [`Self::ot_index`] is taken from.
    pub sz: f32,
    /// The sheet's scene depth for a depth-tested draw, in the mesh frame's
    /// normalised depth (`legaia_render_kernels::screen_prim::CornerDepth`'s
    /// convention): its **bucket's**, flat across the sheet
    /// ([`crate::overworld_draw_order::fog_flat_sz`]), so the continent -
    /// which draws at its own cells' bucket depths - covers it exactly where
    /// retail's ordering table draws a cell after it.
    /// That bucket depth is the overworld arm's ([`FogPool::overworld`]),
    /// where the sheets float over a continent whose ridges retail's
    /// ordering table draws in front of the fog behind them. On the field
    /// it is the particle's own `SZ`: the sheet links at `SZ >> 5` in the
    /// same table as the field meshes, so a ledge or trunk nearer than a
    /// buried particle covers it (`vell`'s band under the party HUD). `None`
    /// only when the depth does not project (`SZ <= 0`).
    pub depth: Option<f32>,
    /// The depth the half sorts at among the host's blended scene primitives
    /// (`legaia_render_kernels::screen_prim::CornerDepth::with_scene_key`):
    /// the particle's `SZ` as the mesh frame's clip `w`, on the field only.
    /// Retail links the sheet into the ordering table the field's
    /// semi-transparent primitives link into, so one linked nearer blends
    /// over it: `conc3`'s light shaft over the fountain (clut `0x7F84`, ABR
    /// `0`, bucket `151`) averages the sheets behind it (buckets
    /// `156..261`). Composited after the 3D pass, every sheet stood over the
    /// shaft at full strength.
    pub scene_key: Option<f32>,
    /// The half as the pass emitted it, so a draw through a camera that has
    /// moved since the pass can project it again ([`Self::reproject`]);
    /// `None` for a quad built at draw time.
    pub source: Option<FogSheetSource>,
}

/// One half-sheet's inputs to [`emit_half`]: the particle's world position,
/// the half's view-space span, its texel row and the overworld curvature
/// bias.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FogSheetSource {
    pub p: [i32; 3],
    pub dx: [i32; 2],
    pub row: usize,
    pub curve_bias: Option<i16>,
}

impl FogQuad {
    /// The half as a frame that draws each ordering-table entry in link order
    /// keys it (`camera_frame::prim_link_entries`): at the far edge of its
    /// entry, behind every mesh primitive linked there.
    ///
    /// The field render pass emits the pool after the actor lists and the
    /// decoration sweep, so a sheet is the last link of its entry and
    /// `AddPrim`'s prepend draws it first: a ledge or a cell on the same
    /// entry paints over it. A retail table of `nilboa2` holds every sheet
    /// packet above the terrain's in the frame's arena. On its exact `SZ`
    /// the sheet stood in front of whichever primitive of the entry linked
    /// behind its fraction.
    pub fn linked_at_entry(mut self, view: &FogView) -> FogQuad {
        if self.scene_key.is_none() {
            return self;
        }
        // An entry spans `32` of `SZ` ([`Self::ot_index`] is `SZ >> 5`). The
        // last mesh primitive of a frame of `total` stands `0.5 / total` of
        // an entry short of the edge, and a sorted ground cell half that.
        let sz = (self.ot_index + 1) as f32 * 32.0 - 1.0 / 1024.0;
        self.depth = view.ndc_at_sz(sz);
        self.scene_key = Some(view.w_at_sz(sz)).filter(|w| w.is_finite() && *w > 0.0);
        self
    }

    /// This sheet half through `view`, a camera that has moved since the
    /// pass that emitted it: the smooth camera's draw between two passes
    /// (the pool walks once a game pass, the camera the frame draws through
    /// moves every vsync). The same [`emit_half`] over the same inputs, so
    /// the pass's own view gives the pass's quad back; `None` where the
    /// half culls through `view`, and `self` for a quad with no
    /// [`Self::source`].
    ///
    /// `extra` widens the screen the half culls against each side, as in
    /// [`emit_half_in_view`]: `0` for a 4:3 frame, [`FOG_MARGIN_EXTRA`] for a
    /// widened one, whose margin quads all lie past the 4:3 edge. Culled
    /// there against the 4:3 screen, the margins' fog blinked out on every
    /// vsync between two passes while the camera moved.
    pub fn reproject(&self, view: &FogView, extra: i32) -> Option<FogQuad> {
        let Some(src) = self.source else {
            return Some(*self);
        };
        emit_half_in_view(
            view,
            src.p,
            src.dx[0],
            src.dx[1],
            src.row,
            self.rgb,
            src.curve_bias,
            extra,
        )
        .1
    }
}

/// The camera this frame's fog is projected through - the same
/// view-projection both hosts upload for the scene meshes, so the sheets
/// land where the geometry does.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FogView {
    vp: [f32; 16],
    /// GTE `H`, which scales the sheets' view-space extents onto the screen.
    h: f32,
    /// The mesh frame's `clip.w` per unit of this view's `w`: `1` where the
    /// hosts draw the meshes through this very matrix (the field follow and
    /// cutscene poses), `legaia_engine_field::camera_frame::WORLD_MAP_WORLD_SCALE` on the
    /// overworld walk frame, which composes the 6x world scale into its
    /// matrix (`camera_frame::world_map_walk_vp`) while the fog projects
    /// through the `1x` field view of the same pose. Screen positions are
    /// the same either way; a depth handed to the meshes' depth buffer is
    /// not.
    depth_scale: f32,
    /// The integer GTE camera the field render pass leaves loaded
    /// (`0x1F8003C8`, `FUN_800172C0`): what the sheets' corners are projected
    /// through. `None` only for a view built from a bare matrix
    /// ([`Self::from_vp`]), which projects through the `f32` matrix instead.
    gte: Option<FieldGteView>,
}

/// PSX stage size the projection maps NDC back onto.
const STAGE_W: f32 = 320.0;
const STAGE_H: f32 = 240.0;

impl FogView {
    /// From a resolved field camera, at the retail 4:3 aspect (so the NDC to
    /// stage-pixel map is exact).
    pub fn from_field_view(view: &FieldCameraView) -> Self {
        Self {
            vp: view.vp(4.0 / 3.0),
            h: view.h,
            depth_scale: 1.0,
            gte: Some(FieldGteView::from_field_view(
                view,
                legaia_engine_camera::projection::GTE_OFY as i32,
            )),
        }
    }

    /// The same view, handing depths to a mesh frame whose `clip.w` is
    /// `scale` times this view's (see [`Self::depth_scale`]).
    pub fn with_depth_scale(self, scale: f32) -> Self {
        Self {
            depth_scale: scale,
            ..self
        }
    }

    /// From any column-major view-projection that takes the hosts' Y-up
    /// render frame (raw retail points are Y-negated before multiplying).
    ///
    /// `H` is read back off the matrix: the rotation rows are unit length and
    /// the projection scales X by `H / 160` at the 4:3 aspect.
    pub fn from_vp(vp: [f32; 16]) -> Self {
        let h = 160.0 * (vp[0] * vp[0] + vp[4] * vp[4] + vp[8] * vp[8]).sqrt();
        Self {
            vp,
            h,
            depth_scale: 1.0,
            gte: None,
        }
    }

    /// The same view projecting through `gte` (see [`Self::gte`]).
    pub fn with_gte(self, gte: FieldGteView) -> Self {
        Self {
            gte: Some(gte),
            ..self
        }
    }

    /// The integer GTE camera the corners project through, if any.
    pub fn gte(&self) -> Option<&FieldGteView> {
        self.gte.as_ref()
    }

    /// A raw retail world point's normalised depth (`clip.z / clip.w`) in
    /// the mesh frame - this matrix's depth row at the point's `w` times
    /// [`Self::depth_scale`]; `None` at or behind the eye.
    pub fn ndc_depth(&self, p: [i32; 3]) -> Option<f32> {
        let m = &self.vp;
        let v = [p[0] as f32, -(p[1] as f32), p[2] as f32, 1.0];
        let w = m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15] * v[3];
        (w.is_finite() && w > 0.5)
            .then(|| crate::overworld_draw_order::ndc_at_w(m, w * self.depth_scale))
    }

    /// [`Self::ndc_depth`] taken `pull` world units nearer the eye along the
    /// view axis (the point's `w` less `pull`), so a primitive lying on a
    /// surface wins the depth tie with it under any camera pitch. `None` at
    /// or behind the eye.
    pub fn ndc_depth_toward_eye(&self, p: [i32; 3], pull: f32) -> Option<f32> {
        let m = &self.vp;
        let v = [p[0] as f32, -(p[1] as f32), p[2] as f32, 1.0];
        let w = m[3] * v[0] + m[7] * v[1] + m[11] * v[2] + m[15] * v[3] - pull;
        (w.is_finite() && w > 0.5)
            .then(|| crate::overworld_draw_order::ndc_at_w(m, w * self.depth_scale))
    }

    /// The `(a, b)` of `ndc = a + b / w` that [`Self::ndc_at_sz`] and
    /// [`Self::ndc_depth`] evaluate, bit for bit
    /// ([`crate::overworld_draw_order::depth_affine`] of this matrix).
    /// A host that compares depths in `w` rather than in normalised depth
    /// inverts a depth it was handed through exactly this pair: the browser
    /// play page, whose 24-bit depth buffer cannot hold the quarter-bucket
    /// margin between a fog sheet and the overworld cells of its bucket.
    pub fn depth_affine(&self) -> (f32, f32) {
        crate::overworld_draw_order::depth_affine(&self.vp)
    }

    /// The mesh frame's normalised depth of a point at retail view depth
    /// `sz` (the base matrix's scaled space, `1x` eye depth times
    /// [`crate::camera::CUTSCENE_WORLD_SCALE`]); `None` for `sz <= 0`.
    pub fn ndc_at_sz(&self, sz: f32) -> Option<f32> {
        let w = self.w_at_sz(sz);
        (w.is_finite() && w > 0.5).then(|| crate::overworld_draw_order::ndc_at_w(&self.vp, w))
    }

    /// The mesh frame's clip `w` of a point at retail view depth `sz`, the
    /// scale its blended primitives are keyed on for the far-to-near sort.
    pub fn w_at_sz(&self, sz: f32) -> f32 {
        sz / crate::camera::CUTSCENE_WORLD_SCALE * self.depth_scale
    }

    /// Project a raw retail world point (Y-down). Returns `(sx, sy, sz)` in
    /// PSX screen pixels + view depth, saturated to the GTE's `SX/SY` range
    /// (`-1024..=1023`); `None` when the point is at or behind the eye, which
    /// the GTE would report as a divide overflow - the caller treats that as
    /// a cull.
    pub fn project(&self, p: [i32; 3]) -> Option<(i32, i32, i32)> {
        let (sx, sy, w) = self.project_f(p)?;
        Some((
            (sx.round() as i32).clamp(-1024, 1023),
            (sy.round() as i32).clamp(-1024, 1023),
            w.round() as i32,
        ))
    }

    /// [`Self::project`] in the GTE's own output registers: `SX/SY`
    /// saturated to `-1024..=1023` and `SZ` retail's **scaled** view depth
    /// (the engine's `1x` eye depth times the base matrix's `S`), saturated
    /// to `0..=0xFFFF`. `None` at or behind the eye.
    pub fn project_gte(&self, p: [i32; 3]) -> Option<(i16, i16, u16)> {
        let (sx, sy, w) = self.project_f(p)?;
        let px = |v: f32| (v.round() as i32).clamp(-1024, 1023) as i16;
        let sz = (w * crate::camera::CUTSCENE_WORLD_SCALE).round();
        Some((px(sx), px(sy), sz.clamp(0.0, 65535.0) as u16))
    }

    /// [`Self::project`] unrounded: stage pixels and the eye depth (the
    /// engine's `1x` eye space, `clip.w`).
    fn project_f(&self, p: [i32; 3]) -> Option<(f32, f32, f32)> {
        let m = &self.vp;
        // Y-up render frame: the hosts' meshes carry the PSX flip in their
        // model matrices; a raw point flips here.
        let v = [p[0] as f32, -(p[1] as f32), p[2] as f32, 1.0];
        let mut clip = [0.0f32; 4];
        for (r, out) in clip.iter_mut().enumerate() {
            *out = m[r] * v[0] + m[4 + r] * v[1] + m[8 + r] * v[2] + m[12 + r] * v[3];
        }
        let w = clip[3];
        if w.is_nan() || w <= 0.5 {
            return None;
        }
        let ndc_x = clip[0] / w;
        let ndc_y = clip[1] / w;
        let sx = (ndc_x + 1.0) * 0.5 * STAGE_W;
        let sy = (1.0 - ndc_y) * 0.5 * STAGE_H;
        Some((sx, sy, w))
    }
}

/// Per-frame inputs of the render step, gathered by `legaia_engine_core::world::World`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FogFrameEnv {
    /// `DAT_1F800393` - frames since the last rendered frame.
    pub dt: u8,
    /// The player actor's `+0x14 / +0x16 / +0x18`.
    pub player: [i32; 3],
    /// `_DAT_8007B850 & 0xF000 != 0`.
    pub dpad_held: bool,
    /// `_DAT_8007BCAC` - the camera vertical offset the particle Y is
    /// measured against.
    pub y_offset: i32,
    /// `_DAT_8007BCB8..BA` - the global multiply screen tint (op `0x4C`
    /// `0x12`; `0x80` neutral).
    pub tint: [u8; 3],
    /// The walk-region box `0x1F800384..87` as `[x0, z0, x1, z1]` tiles.
    pub window: [u8; 4],
}

/// The pool, its free stack, and the per-frame bookkeeping the spawner reads.
#[derive(Debug, Clone, PartialEq)]
pub struct FogPool {
    pub records: Vec<FogParticle>,
    free_table: Vec<i16>,
    free_top: i16,
    /// `_DAT_8007BCB0`.
    pub cap: u16,
    /// `_DAT_8007BCA8` - live count after the last render step.
    pub live: u16,
    /// MAN section-4 records for the current scene.
    pub regions: Vec<FogRegion>,
    /// `_DAT_8007B854` - the master gate the render pass and the emitter
    /// both test.
    pub gate: bool,
    /// Cycles the spawner's calls have cost since the caller last cleared it
    /// ([`Self::spawn`], [`spawn_cost`]).
    pub spawn_cycles: u32,
    /// Frame ticks accumulated since the last render step.
    pub pending_dt: u32,
    /// The `dt` the last render step ran with - what the capture harness
    /// gives an installed snapshot when it re-runs the frame's step
    /// (`World::restep_fog_render`).
    pub last_dt: u8,
    /// The quads the last render step produced.
    pub quads: Vec<FogQuad>,
    /// The records the last render step walked, and the half-sheets it kept
    /// (on screen, or under its visible rows and so not linked): what the
    /// frame's price counts.
    pub walked: u16,
    pub kept_halves: u16,
    /// The cycles the last walk's path takes on PCSX-Redux's interpreter scale
    /// (`2` an instruction and `1` a data access), counted off the listings of
    /// `FUN_8003F348`, `FUN_8003F3FC` and what they call: a free slot, a sheet
    /// off the window or too old, the player's box, and each half by its exit
    /// ([`emit_half_counted`]).
    pub walk_cycles: u32,
    /// `_DAT_1F800394 & 1` - the overworld bit. Set on every non-battle
    /// kingdom-overworld state in the save library and clear on every other
    /// state; the spawner's world-map arm keys on it (see [`Self::spawn`]).
    pub overworld: bool,
    /// The curvature table's build offset in screen rows
    /// ([`legaia_render_kernels::overworld_curvature::REBUILD_BIAS`] once
    /// the map display has rebuilt the table, else `0`), which the overworld
    /// half-sheets take with the table entry. Unread off the overworld.
    pub curve_bias: i16,
    /// The camera the last render step projected through, field frame. The
    /// overworld arm's depth test transforms the new particle through the
    /// GTE's resident camera matrix; this is the port's copy of it.
    pub depth_view: Option<FieldCameraView>,
    /// The camera [`Self::quads`] were projected through (the pass's own,
    /// field frame), which [`Self::depth_view`] is only on the vsync the
    /// pass ran: a draw through another camera re-projects them
    /// ([`FogQuad::reproject`]).
    pub quads_view: Option<FieldCameraView>,
    /// The camera's visible-tile window (`0x1F8003E8..EB`) as the host's
    /// camera last published it - the span the ambient emitter's burst arm
    /// samples. `None` until a camera has published one; the emitter then
    /// keeps the span it was installed with.
    pub view_window: Option<[i8; 4]>,
    /// Widescreen (draw-only, not retail): sheets the render step freed only
    /// because both halves left the 4:3 screen, carried on by the same drift,
    /// age and window rules until they leave [`FOG_MARGIN_EXTRA`] past it.
    /// They hold no pool slot and never touch [`Self::live`], so the
    /// spawner's cap test - and the `rand()` draws behind it - and the
    /// frame-cost count of [`Self::quads`] keep their 4:3 result.
    pub margin: Vec<FogParticle>,
    /// The half-sheets [`Self::margin`] drew on the last render step; a
    /// widened host draws them beside [`Self::quads`].
    pub margin_quads: Vec<FogQuad>,
    /// Widescreen (draw-only): the halves the 4:3 screen test left out of
    /// [`Self::quads`] of sheets still on it by their other half. A widened
    /// host draws them whole, the rest of the sheet beside the display.
    pub beside_quads: Vec<FogQuad>,
    /// The margin sheets' own random stream ([`Self::spawn_beside`]).
    margin_seed: u32,
}

/// How far past each side of the 4:3 screen, in stage pixels, a margin
/// sheet ([`FogPool::margin`]) keeps drawing: wider than any widened view
/// up to three times the display's width.
pub const FOG_MARGIN_EXTRA: i32 = 0x140;

/// The most margin sheets kept at once: a pool's worth for the sheets the
/// 4:3 screen test frees and one for each side's own.
pub const FOG_MARGIN_MAX: usize = 3 * FOG_POOL_SLOTS;

/// Cycles `FUN_801D629C` runs between its marks, on PCSX-Redux's clock (two an
/// instruction, one a data access). Every figure is a path's own: over the
/// cutscene films' states each stretch between two of its branches costs one
/// number (`retail-exec marks`), and the instruction count gives the same.
///
/// REF: FUN_801D629C
mod spawn_cost {
    use super::FogRegion;

    /// The call down to the exit of the box test's first arm
    /// (`0x801D629C..0x801D62DC`, then `0x801D65B0`).
    pub const BOX: u32 = 73;
    /// One more compare of a box, the walk region's or a fog region's.
    pub const TEST: u32 = 11;
    /// A call past the box, without its search and what follows it.
    const INSIDE: u32 = 128;
    /// What an empty region table spares of the loop's setup
    /// (`0x801D6330..0x801D633C`).
    const LOOP_SETUP: u32 = 9;
    /// A region failed on its first test, less that test; the table's last
    /// falls out of the loop two cycles sooner.
    const MISS: u32 = 10;
    const LAST: u32 = 2;
    /// A region holding the tile: enabled, and disabled (`0x801D6390`).
    const HELD: u32 = 57;
    const DISABLED: u32 = 53;
    /// The population cap refused it (`0x801D63C0..0x801D63DC`).
    pub const CAPPED: u32 = 21;
    /// The cap passed, down to the first draw (`0x801D63C0..0x801D6404`).
    pub const DRAWS: u32 = 42;
    /// The overworld's depth transform behind its two draws
    /// (`0x801D6408..0x801D6468`), and the exits of its limit.
    pub const DEPTH: u32 = 156 + 29;
    pub const DEPTH_REFUSED: u32 = 11;
    pub const DEPTH_KEPT: u32 = 13;
    /// The field's draws, which run straight to the pop.
    pub const FIELD: u32 = 158;
    /// An empty slot stack (`FUN_8001FA34` returns `-1`).
    pub const NO_SLOT: u32 = 34;
    /// The slot pop, the record and its three draws.
    pub const SEATED: u32 = 38 + 17 + 187 + 119;
    /// The overworld's lift of the sheet (`0x801D6530..0x801D653C`).
    pub const LIFT: u32 = 10;

    /// The call past its box test, down to the end of the region search.
    pub fn search(regions: &[FogRegion], x: i32, z: i32) -> u32 {
        if regions.is_empty() {
            return INSIDE - LOOP_SETUP;
        }
        let mut cycles = INSIDE;
        for r in regions {
            let tests = [
                i32::from(r.x0) >= x,
                x >= i32::from(r.x1),
                i32::from(r.z0) >= z,
                z >= i32::from(r.z1),
            ];
            match tests.iter().position(|&t| t) {
                Some(k) => cycles += MISS + (k as u32 + 1) * TEST,
                None if r.enabled => return cycles + HELD,
                None => return cycles + DISABLED,
            }
        }
        cycles - LAST
    }
}

impl Default for FogPool {
    fn default() -> Self {
        Self::new()
    }
}

/// A sheet's drift heading for the spawner's draw `r` (`0..=0xFFF`):
/// `base * 16 + ((r * spread * 16) >> 12)`, masked to the LUT
/// (`0x801D6404..0x801D6440`).
fn heading(region: &FogRegion, r: i32) -> i32 {
    let base = i32::from(region.angle_base) << 4;
    let spread = i32::from(region.angle_spread) << 4;
    (base + ((r * spread) >> 12)) & 0xFFF
}

/// A sheet as the spawner fills it (`0x801D649C..0x801D6540`): seated on
/// `tile`, drifting along `angle` at the region's speed.
#[allow(clippy::too_many_arguments)]
fn new_sheet(
    region: &FogRegion,
    tile: [i32; 2],
    angle: i32,
    y: i16,
    grey: u8,
    rate: u16,
    overworld: bool,
    trig: &dyn RotationLut,
) -> FogParticle {
    let speed = i32::from(region.speed);
    let (s, c) = (trig.b(angle), trig.a(angle));
    FogParticle {
        age: 0,
        rate,
        slot: 0,
        alive: true,
        vx: (-((s * speed) >> 14)) as i8,
        vz: (-((c * speed) >> 14)) as i8,
        x: (tile[0] << 7) << 4,
        z: (tile[1] << 7) << 4,
        // 0x801D651C..0x801D653C: the overworld lift.
        y: if overworld {
            y.wrapping_sub(FOG_OVERWORLD_LIFT)
        } else {
            y
        },
        grey,
    }
}

impl FogPool {
    /// A freshly allocated pool: every slot free, the stack seeded so the
    /// first pop yields slot 79, nothing live.
    ///
    /// REF: FUN_801D6704 (`0x801D7364..0x801D73D4`, the allocation + seed +
    /// alive-byte clear), FUN_8001FA00 (the seeder)
    pub fn new() -> Self {
        let mut pool = Self {
            records: vec![FogParticle::default(); FOG_POOL_SLOTS],
            free_table: Vec::new(),
            free_top: -1,
            cap: FOG_CAP_DEFAULT,
            live: 0,
            walked: 0,
            kept_halves: 0,
            walk_cycles: 0,
            regions: Vec::new(),
            gate: false,
            spawn_cycles: 0,
            pending_dt: 0,
            last_dt: 0,
            quads: Vec::new(),
            overworld: false,
            curve_bias: 0,
            depth_view: None,
            quads_view: None,
            view_window: None,
            margin: Vec::new(),
            margin_quads: Vec::new(),
            beside_quads: Vec::new(),
            margin_seed: 1,
        };
        pool.reset();
        pool
    }

    /// Re-seed the free stack and clear every record - what the field reset
    /// does on every scene entry.
    pub fn reset(&mut self) {
        // MAIN_INIT's `jal 0x8001FA00` at `0x801D7384` seeds this stack:
        // `table[i] = i` for `i < n`, then `top = n - 1`.
        let mut seeded = [0u16; FOG_POOL_SLOTS];
        self.free_top = legaia_engine_system::scus_leaf_kernels::init_identity_index_list(
            &mut seeded,
            FOG_POOL_SLOTS as i16,
        );
        self.free_table = seeded.iter().map(|&i| i as i16).collect();
        for (i, r) in self.records.iter_mut().enumerate() {
            *r = FogParticle {
                slot: i as u8,
                ..FogParticle::default()
            };
        }
        self.live = 0;
        self.walked = 0;
        self.kept_halves = 0;
        self.walk_cycles = 0;
        self.pending_dt = 0;
        self.last_dt = 0;
        self.quads.clear();
        self.margin.clear();
        self.margin_quads.clear();
        self.beside_quads.clear();
    }

    /// Replace the pool's records with a captured snapshot - capture
    /// alignment for the retail comparison's frame, never a game path. A
    /// card-load seed cannot reproduce where a running pool's sheets drifted
    /// to or how old they are (every spawn draws the `rand()` stream), so the
    /// comparison's `play-window` child installs the retail state's own
    /// records (`LEGAIA_SEAT_FOG`) on the frame it captures. Each particle
    /// lands in its own slot; the free stack is rebuilt from the dead ones.
    pub fn install_snapshot(&mut self, particles: &[FogParticle]) {
        for r in &mut self.records {
            r.alive = false;
        }
        for p in particles {
            if let Some(r) = self.records.get_mut(usize::from(p.slot)) {
                *r = FogParticle { alive: true, ..*p };
            }
        }
        let free: Vec<i16> = (0..self.records.len())
            .filter(|&i| !self.records[i].alive)
            .map(|i| i as i16)
            .collect();
        self.free_top = free.len() as i16 - 1;
        self.free_table = free;
        self.free_table.resize(FOG_POOL_SLOTS, 0);
        self.live = particles.len() as u16;
    }

    /// The free stack as retail lays it out at `pool + 0` / `pool + 4`: the
    /// top index and the 80 entries.
    pub fn free_stack(&self) -> (i16, &[i16]) {
        (self.free_top, &self.free_table)
    }

    /// Slots currently allocated.
    pub fn allocated(&self) -> usize {
        FOG_POOL_SLOTS - (self.free_top + 1).max(0) as usize
    }

    /// Spawn one particle at tile `(tile_x, tile_z)` - `FUN_801D629C`.
    ///
    /// `rand` is the shared `FUN_80056798` stream - BIOS `rand()`, whose
    /// result is the high half of its LCG state, `(seed >> 16) & 0x7FFF`
    /// (the element channel shapes the world stream that way; a raw LCG
    /// state's low bits cycle and wreck the `& 7` / `& 0x7F` draws below).
    /// This consumes exactly the
    /// draws retail does on the path it takes (two before the slot pop, three
    /// after), so the emitter's own draws stay aligned around it. `trig` is
    /// the LUT pair behind `_DAT_8007B81C` (sine, [`RotationLut::b`]) and
    /// `_DAT_8007B7F8` (cosine, [`RotationLut::a`]).
    ///
    /// The overworld arm ([`Self::overworld`], `_DAT_1F800394 & 1`) adds two
    /// steps. Before the slot pop it transforms the particle's
    /// `(tile_x << 7, y, tile_z << 7)` through the resident camera matrix
    /// (`FUN_8003D344` at `0x801D6460`: one `MVMVA` of `V0` by `RT` plus
    /// `TR`) and drops the spawn when the eye-space depth exceeds `0x4000`
    /// (`slti v0,v0,0x4001` at `0x801D6470`) - only two draws are consumed
    /// on that path. After the record is filled it lifts the particle a
    /// further `0x28` (`addiu v0,v0,-0x28` at `0x801D6538`). The depth is
    /// measured in the GTE's own units, i.e. through the 6x world scale
    /// retail folds into the camera rotation; with no camera seen yet
    /// ([`Self::depth_view`] empty) the test is skipped.
    ///
    /// PORT: FUN_801D629C, overlay_field_0897_801d629c
    ///
    /// WIRED: `legaia_engine_core::world::World::tick_cutscene_elements` calls this for
    /// every tile the ambient emitter names, on both hosts.
    pub fn spawn(
        &mut self,
        tile_x: i32,
        tile_z: i32,
        window: [u8; 4],
        trig: &dyn RotationLut,
        rand: &mut dyn FnMut() -> u32,
    ) -> bool {
        // 0x801D62D0..0x801D6318: inside the walk-region box, half-open.
        // The tests run in this order, each a step dearer to fail.
        let [wx0, wz0, wx1, wz1] = window.map(i32::from);
        let outside = [tile_x < wx0, tile_x >= wx1, tile_z < wz0, tile_z >= wz1];
        if let Some(test) = outside.iter().position(|&o| o) {
            self.spawn_cycles += spawn_cost::BOX + test as u32 * spawn_cost::TEST;
            return false;
        }
        self.spawn_cycles += spawn_cost::search(&self.regions, tile_x, tile_z);
        // 0x801D6320..0x801D63B8: first region containing the tile wins;
        // a disabled hit ends the search without a match.
        let Some(region) = self
            .regions
            .iter()
            .find(|r| r.contains(tile_x, tile_z))
            .filter(|r| r.enabled)
            .copied()
        else {
            return false;
        };
        // 0x801D63C0..0x801D63DC: population under the cap. The count is
        // `_DAT_8007BCA8` as the last render walk left it (`sw v0,0x990(gp)`
        // at `0x8003F3C8`); nothing here increments it, so every spawn of
        // one frame compares the same stale value - `self.live` is written
        // only by `render_step` for the same reason.
        if self.live >= self.cap {
            self.spawn_cycles += spawn_cost::CAPPED;
            return false;
        }
        self.spawn_cycles += spawn_cost::DRAWS;
        // 0x801D6404..0x801D6440: angle = base*16 + ((rand & 0xFFF) *
        // spread*16 >> 12), masked to the LUT.
        let r1 = rand() & 0xFFF;
        let angle = heading(&region, r1 as i32);
        // 0x801D6444..0x801D6458: height, negative is up.
        let y = -((rand() & 0x7F) as i16);
        // 0x801D6448..0x801D6478: the overworld arm's depth test, through
        // the camera matrix, on the halfword SVECTOR the routine builds on
        // its stack (`sh` of `tile << 7`, so the coordinates wrap as i16).
        // The depth is the GTE's `MAC3`, an integer: a float eye-space depth
        // lands a few units either side of it, and a sheet refused or kept
        // on the wrong side of the limit spends two draws for five.
        if self.overworld
            && let Some(view) = self.depth_view
        {
            let gte = legaia_render_kernels::gte::FieldGteView::from_field_view(&view, 0);
            let depth = legaia_render_kernels::gte::mvmva(
                &gte.rot,
                gte.tr,
                [(tile_x << 7) as i16, y, (tile_z << 7) as i16],
            )[2];
            if depth > FOG_OVERWORLD_MAX_DEPTH {
                self.spawn_cycles += spawn_cost::DEPTH + spawn_cost::DEPTH_REFUSED;
                return false;
            }
        }
        self.spawn_cycles += if self.overworld {
            spawn_cost::DEPTH + spawn_cost::DEPTH_KEPT
        } else {
            spawn_cost::FIELD
        };
        // 0x801D647C..0x801D649C: pop a slot; none -> nothing spawns.
        let Some(slot) = legaia_engine_system::movie::cutscene::sprite_stack_pop(
            &mut self.free_top,
            &self.free_table,
        ) else {
            self.spawn_cycles += spawn_cost::NO_SLOT;
            return false;
        };
        self.spawn_cycles += spawn_cost::SEATED + if self.overworld { spawn_cost::LIFT } else { 0 };
        let Some(rec) = self.records.get_mut(slot as usize) else {
            return false;
        };
        let grey = (rand() & 0x7F) as u8;
        let rate = ((rand() & 7) + 8) as u16;
        // 0x801D6540: one more draw whose result nothing reads.
        let _ = rand();
        *rec = new_sheet(
            &region,
            [tile_x, tile_z],
            angle,
            y,
            grey,
            rate,
            self.overworld,
            trig,
        );
        rec.slot = slot as u8;
        true
    }

    /// The margins' share of a sheet the spawner just seated (widescreen,
    /// draw-only, not retail): one more each side of the view, past the
    /// ground the emitter samples.
    ///
    /// The emitter names tiles of the 4:3 view's window alone, so a widened
    /// view held only what drifted or was turned out of it, and the fog
    /// thinned from the old edge to a tenth at an ultrawide one. Each sheet
    /// seated on `tile` seats a margin sheet ([`Self::margin`]) one sampled
    /// rectangle on to either side, along the map axis nearer the view's
    /// sides: the rectangles tile the ground, so the margins get the sheets a
    /// tile the window gets, cap and all. They take the region and walk-box
    /// tests of [`Self::spawn`] and draw on a stream of their own, so no
    /// `rand()`, slot or count the game reads moves.
    ///
    /// `span` is the emitter's tile window, sampled one short of its extent
    /// (`0x801D6158`).
    pub fn spawn_beside(
        &mut self,
        tile: [i32; 2],
        span: [i8; 4],
        window: [u8; 4],
        trig: &dyn RotationLut,
    ) {
        let [x0, z0, x1, z1] = span.map(i32::from);
        let size = [(x1 - x0 - 1).max(1), (z1 - z0 - 1).max(1)];
        let yaw = self.depth_view.map_or(0.0, |v| v.yaw);
        let axis = usize::from(yaw.cos().abs() < yaw.sin().abs());
        let [wx0, wz0, wx1, wz1] = window.map(i32::from);
        for side in [-1, 1] {
            let mut rand = |n: i32| {
                self.margin_seed = self
                    .margin_seed
                    .wrapping_mul(0x41C6_4E6D)
                    .wrapping_add(0x3039);
                ((self.margin_seed >> 16) & 0x7FFF) as i32 % n
            };
            let mut tile = tile;
            tile[axis] += side * size[axis];
            let (r_angle, y) = (rand(0x1000), -(rand(0x80) as i16));
            let (grey, rate) = (rand(0x80) as u8, (rand(8) + 8) as u16);
            let [x, z] = tile;
            if !(wx0..wx1).contains(&x)
                || !(wz0..wz1).contains(&z)
                || self.margin.len() >= FOG_MARGIN_MAX
            {
                continue;
            }
            let Some(region) = self
                .regions
                .iter()
                .find(|r| r.contains(x, z))
                .filter(|r| r.enabled)
            else {
                continue;
            };
            let angle = heading(region, r_angle);
            let sheet = new_sheet(region, tile, angle, y, grey, rate, self.overworld, trig);
            self.margin.push(sheet);
        }
    }

    /// Return a record's slot to the free stack (`FUN_8001FA68` at
    /// `0x8003F800`).
    fn free_slot(&mut self, slot: u8) {
        legaia_engine_system::movie::cutscene::sprite_stack_push(
            &mut self.free_top,
            &mut self.free_table,
            slot as i16,
        );
    }

    /// One rendered frame of the pool - `FUN_8003F348` walking every slot and
    /// `FUN_8003F3FC` on each live one. Fills [`Self::quads`], updates
    /// [`Self::live`], and frees the records that died.
    ///
    /// The caller has already applied the pass's own gate (`game mode 3` and
    /// `_DAT_8007B854`); this does the walk unconditionally.
    ///
    /// PORT: FUN_8003F348, FUN_8003F3FC
    ///
    /// WIRED: `legaia_engine_core::world::World::fog_render_step` on both hosts.
    pub fn render_step(&mut self, view: &FogView, env: &FogFrameEnv) -> &[FogQuad] {
        self.quads.clear();
        self.beside_quads.clear();
        let mut live = 0u16;
        (self.walked, self.kept_halves) = (0, 0);
        // The wrapper's straight path (`75`), the GTE push and pop
        // `FUN_8005B268` / `FUN_8005B308` (`72` each), the turn `FUN_800461A4`
        // (`126`) between the light-matrix load and store (`44` each), and
        // every slot's `15`-cycle iteration.
        let mut cycles = FOG_WALK_FIXED_CYCLES + self.records.len() as u32 * FOG_SLOT_CYCLES;
        let dt = i32::from(env.dt);
        let [wx0, wz0, wx1, wz1] = env.window.map(|b| i32::from(b) << 7);
        for i in 0..self.records.len() {
            let mut rec = self.records[i];
            if !rec.alive {
                continue;
            }
            self.walked += 1;
            cycles += FOG_LIVE_SLOT_CYCLES + FOG_RECORD_ENTRY_CYCLES;
            // 0x8003F440..0x8003F4C8: pre-update position against the box.
            let sx = rec.x >> 4;
            let sz = rec.z >> 4;
            let sy = i32::from(rec.y) - env.y_offset;
            let tests = [sx < wx0, sx >= wx1, sz < wz0, sz >= wz1];
            let inside = !tests.contains(&true);
            let mut alive = inside;
            // The four window tests, each `15` past the first; a failing one
            // clears the byte and leaves by the free at `0x8003F7F0`.
            let failed = tests.iter().position(|&t| t).unwrap_or(3) as u32;
            cycles += failed * 15;
            if !inside {
                cycles += 5 + 9 + FOG_FREE_CYCLES;
            }
            let mut rgb = [0u8; 3];
            if alive {
                // 0x8003F4F4..0x8003F5DC: brightness, then the tinted grey.
                match rec.sheet_rgb(env.tint) {
                    Some(c) => rgb = c,
                    None => alive = false,
                }
                cycles += FOG_INSIDE_CYCLES
                    + match rec.age {
                        ..=0xC00 => 14,
                        0xC01..0x1000 => 22,
                        // `0x8003F534` clears the byte of a sheet past its
                        // last grey, and its negative grey is clamped.
                        0x1000.. => 29,
                    };
                // 0x8003F5E0..0x8003F648: drift + age.
                rec.x += i32::from(rec.vx) * dt;
                rec.z += i32::from(rec.vz) * dt;
                let step = i32::from(rec.rate) * dt;
                let mut age = i32::from(rec.age) + step;
                // 0x8003F64C..0x8003F710: the player's box ages it again,
                // three times more while the d-pad is held.
                let [px, py, pz] = env.player;
                let [bx, by, bz] = FOG_PLAYER_BOX;
                // Its six comparisons in retail's order, each with the block
                // it opens.
                let box_tests = [
                    (sx - bx < px, 6),
                    (px < sx + bx, 11),
                    (sz - bz < pz, 6),
                    (pz < sz + bz, 11),
                    (sy - by < py, 6),
                    (py < sy + by, 30),
                ];
                cycles += box_tests
                    .iter()
                    .take_while(|(inside, _)| *inside)
                    .map(|(_, c)| c)
                    .sum::<u32>();
                if box_tests.iter().all(|(inside, _)| *inside) {
                    age += step;
                    if env.dpad_held {
                        age += step * 3;
                        cycles += 23;
                    }
                }
                cycles += 18 + if alive { 0 } else { FOG_FREE_CYCLES };
                rec.age = age as u16;
            }
            if alive {
                // 0x8003F720..0x8003F7DC: the two halves; the particle stays
                // alive while either one is on screen.
                let hw = FogParticle::half_width(rec.age, rec.rate);
                let p = [sx, sy, sz];
                let ow = self.overworld.then_some(self.curve_bias);
                let (l_alive, l_quad, l_cycles) =
                    emit_half_counted(view, p, -2 * hw, 0, FOG_LEFT_UV_ROW, rgb, ow, 0);
                let (r_alive, r_quad, r_cycles) =
                    emit_half_counted(view, p, 0, 2 * hw, FOG_RIGHT_UV_ROW, rgb, ow, 0);
                cycles += FOG_HALVES_CYCLES + l_cycles + r_cycles;
                if !l_alive && !r_alive {
                    cycles += FOG_FREE_CYCLES;
                }
                self.quads.extend(l_quad);
                self.quads.extend(r_quad);
                alive = l_alive || r_alive;
                self.kept_halves += u16::from(l_alive) + u16::from(r_alive);
                let wide = |dx0, dx1, row| {
                    emit_half_in_view(view, p, dx0, dx1, row, rgb, ow, FOG_MARGIN_EXTRA)
                };
                if alive {
                    // The half the 4:3 screen test alone left out.
                    if !l_alive {
                        self.beside_quads
                            .extend(wide(-2 * hw, 0, FOG_LEFT_UV_ROW).1);
                    }
                    if !r_alive {
                        self.beside_quads
                            .extend(wide(0, 2 * hw, FOG_RIGHT_UV_ROW).1);
                    }
                } else if self.margin.len() < FOG_MARGIN_MAX
                    && (wide(-2 * hw, 0, FOG_LEFT_UV_ROW).0 || wide(0, 2 * hw, FOG_RIGHT_UV_ROW).0)
                {
                    // Freed by the 4:3 screen test alone: the sheet carries
                    // on as a draw-only margin sheet (widescreen).
                    self.margin.push(rec);
                }
            }
            rec.alive = alive;
            self.records[i] = rec;
            if alive {
                live += 1;
            } else {
                self.free_slot(rec.slot);
            }
        }
        self.live = live;
        self.walk_cycles = cycles;
        self.step_margin(view, env);
        &self.quads
    }

    /// One render step of the margin sheets ([`Self::margin`]): the same
    /// window test, brightness, drift, age and player-box ageing as a pool
    /// record, the halves drawn against the screen widened by
    /// [`FOG_MARGIN_EXTRA`], and a sheet dropped once neither half is on it.
    /// Reads nothing the game reads and draws no `rand()`.
    fn step_margin(&mut self, view: &FogView, env: &FogFrameEnv) {
        self.margin_quads.clear();
        let dt = i32::from(env.dt);
        let [wx0, wz0, wx1, wz1] = env.window.map(|b| i32::from(b) << 7);
        let ow = self.overworld.then_some(self.curve_bias);
        let mut quads = std::mem::take(&mut self.margin_quads);
        self.margin.retain_mut(|rec| {
            let sx = rec.x >> 4;
            let sz = rec.z >> 4;
            let sy = i32::from(rec.y) - env.y_offset;
            if !(sx >= wx0 && sx < wx1 && sz >= wz0 && sz < wz1) {
                return false;
            }
            let Some(rgb) = rec.sheet_rgb(env.tint) else {
                return false;
            };
            rec.x += i32::from(rec.vx) * dt;
            rec.z += i32::from(rec.vz) * dt;
            let step = i32::from(rec.rate) * dt;
            let mut age = i32::from(rec.age) + step;
            let [px, py, pz] = env.player;
            let [bx, by, bz] = FOG_PLAYER_BOX;
            if sx - bx < px
                && px < sx + bx
                && sz - bz < pz
                && pz < sz + bz
                && sy - by < py
                && py < sy + by
            {
                age += step;
                if env.dpad_held {
                    age += step * 3;
                }
            }
            rec.age = age as u16;
            let hw = FogParticle::half_width(rec.age, rec.rate);
            let p = [sx, sy, sz];
            let extra = FOG_MARGIN_EXTRA;
            let (l, lq) = emit_half_in_view(view, p, -2 * hw, 0, FOG_LEFT_UV_ROW, rgb, ow, extra);
            let (r, rq) = emit_half_in_view(view, p, 0, 2 * hw, FOG_RIGHT_UV_ROW, rgb, ow, extra);
            // Whole, at full light: the widened host draws only what lies
            // beside the display, ramped up from its edges
            // (`screen_passes::margin_sheet_pieces`). A sheet wholly over
            // the display draws nothing.
            if margin_share(&lq, &rq) > 0.0 {
                quads.extend([lq, rq].into_iter().flatten());
            }
            l || r
        });
        self.margin_quads = quads;
    }
}

/// The share of a margin sheet's width past the 4:3 display: `0` for one
/// wholly over the display, which draws nothing. The pool has spawned
/// another in its place by the time a turn or a cut of the camera brings one
/// back over the display, so a sheet drawn there doubles the fog of a shot
/// the 4:3 frame shows thin.
fn margin_share(left: &Option<FogQuad>, right: &Option<FogQuad>) -> f32 {
    let xs = [left, right].into_iter().flatten().flat_map(|q| q.xy);
    let (lo, hi) = xs.fold((i32::MAX, i32::MIN), |(lo, hi), (x, _)| {
        (lo.min(i32::from(x)), hi.max(i32::from(x)))
    });
    if hi <= lo {
        return 1.0;
    }
    let inside = (hi.min(0x140) - lo.max(0)).max(0);
    1.0 - inside as f32 / (hi - lo) as f32
}

/// The billboard rotation the field render pass leaves at `0x1F800334`
/// (`0x8003F374..0x8003F394`): the base matrix `_DAT_8007BF10` turned by
/// `FUN_800461A4(0x400)`, a quarter turn about X - its columns `c0, c2, -c1`.
/// `[[S,0,0],[0,0,-S],[0,S,0]]` for the field's `S * I`. The `MVMVA`s that
/// build it saturate each entry to `i16`.
pub fn fog_billboard_rotation(base: &GteMat3) -> GteMat3 {
    GteMat3 {
        m: base.m.map(|r| [r[0], r[2], r[1].saturating_neg()]),
    }
}

/// One half's two `RTPT` corners and `SZ` through the integer camera
/// (`FUN_8003F3FC` / `FUN_8003F86C`): the particle `p` (`(x >> 4, y - yoff,
/// z >> 4)` as halfwords) goes through the camera matrix by `FUN_8003D344`
/// (one `MVMVA`, the 32-bit `MAC` words) into the billboard matrix's
/// translation, and `(dx0, 0, 0x80)` / `(dx1, 0, 0)` go through that matrix.
/// Returns `SXY0`, `SXY1` and `SZ2` (the second point's depth, which is what
/// the link key reads).
pub fn fog_half_corners(
    cam: &FieldGteView,
    p: [i32; 3],
    dx0: i32,
    dx1: i32,
) -> ((i16, i16), (i16, i16), u16) {
    let eye = cam.rtps(p.map(|c| c as i16)).mac;
    let sheet = FieldGteView {
        rot: fog_billboard_rotation(&FieldGteView::field_base()),
        tr: eye,
        ..*cam
    };
    let v0 = sheet.rtps([dx0 as i16, 0, FOG_SHEET_HEIGHT as i16]);
    let v1 = sheet.rtps([dx1 as i16, 0, 0]);
    (v0.sxy, v1.sxy, v1.sz)
}

/// One half-sheet - `FUN_8003F86C`.
///
/// `p` is the particle's pre-update world position. The half is a
/// view-space billboard at `p`'s depth (see the module docs): it spans
/// `dx0 ..= dx1` and rises [`FOG_SHEET_HEIGHT`] in the base matrix's
/// unscaled units, which the engine's `1x` eye space (retail's view divided
/// by `S`) turns into `H * extent / w` pixels. The bool is what the routine
/// returns (`1` = keep the particle), the quad is present only when it drew.
///
/// REF: FUN_8003F86C ([`emit_half_counted`] is the port)
pub fn emit_half(
    view: &FogView,
    p: [i32; 3],
    dx0: i32,
    dx1: i32,
    row: usize,
    rgb: [u8; 3],
    curve_bias: Option<i16>,
) -> (bool, Option<FogQuad>) {
    emit_half_in_view(view, p, dx0, dx1, row, rgb, curve_bias, 0)
}

/// [`emit_half`] against a screen `extra` stage pixels wider each side
/// (widescreen's margin sheets, [`FogPool::margin`]): only the two column
/// tests move. `extra = 0` is `FUN_8003F86C`.
#[allow(clippy::too_many_arguments)]
pub fn emit_half_in_view(
    view: &FogView,
    p: [i32; 3],
    dx0: i32,
    dx1: i32,
    row: usize,
    rgb: [u8; 3],
    curve_bias: Option<i16>,
    extra: i32,
) -> (bool, Option<FogQuad>) {
    let (kept, quad, _) = emit_half_counted(view, p, dx0, dx1, row, rgb, curve_bias, extra);
    (kept, quad)
}

/// [`emit_half_in_view`] with the cycles `FUN_8003F86C`'s path takes on
/// PCSX-Redux's interpreter scale (`2` an instruction and `1` a data access),
/// each block of the listing counted once.
///
/// PORT: FUN_8003F86C
#[allow(clippy::too_many_arguments)]
pub fn emit_half_counted(
    view: &FogView,
    p: [i32; 3],
    dx0: i32,
    dx1: i32,
    row: usize,
    rgb: [u8; 3],
    curve_bias: Option<i16>,
    extra: i32,
) -> (bool, Option<FogQuad>, u32) {
    // The register restore either way out (`0x8003FA6C` / `0x8003FA94`).
    const EXIT: u32 = 28;
    let overworld = curve_bias.is_some();
    // The two corners before the overworld's curvature term, and `SZ`.
    let (x0, mut y0, x1, mut y1, sz) = match view.gte.as_ref() {
        Some(cam) => {
            let (c0, c1, sz) = fog_half_corners(cam, p, dx0, dx1);
            (
                i32::from(c0.0),
                i32::from(c0.1),
                i32::from(c1.0),
                i32::from(c1.1),
                f32::from(sz),
            )
        }
        None => {
            let Some((sx, sy, w)) = view.project_f(p) else {
                return (false, None, 111 + EXIT);
            };
            let k = view.h / w;
            let px = |v: f32| (v.round() as i32).clamp(-1024, 1023);
            (
                px(sx + dx0 as f32 * k),
                px(sy - FOG_SHEET_HEIGHT as f32 * k),
                px(sx + dx1 as f32 * k),
                px(sy),
                // Retail's view depth `SZ`, in the base matrix's scaled space.
                w * crate::camera::CUTSCENE_WORLD_SCALE,
            )
        }
    };
    // 0x8003F958..0x8003F984: the overworld near cull and OT bias.
    let near = overworld && sz < FOG_OVERWORLD_NEAR_Z;
    let bucket_z = if overworld {
        sz - FOG_OVERWORLD_OT_BIAS
    } else {
        sz
    };
    // 0x8003F98C..0x8003F9A0: the overworld's curvature term, added to both
    // corners' `SY` (the high halfword of each `SXY` word) before the row
    // tests.
    let y1_raw = y1;
    if let Some(bias) = curve_bias {
        let nudge =
            legaia_render_kernels::overworld_curvature::curvature_at(sz as i32) + i32::from(bias);
        y0 = i32::from((y0 + nudge) as i16);
        y1 = i32::from((y1 + nudge) as i16);
    }
    // 0x8003F91C..0x8003F954: both left of -8, or both at/right of 0x148.
    let mut cycles = 111;
    if x0 + 8 + extra <= 0 {
        cycles += 4;
        if x1 + 8 + extra <= 0 {
            return (false, None, cycles + 4 + EXIT);
        }
    }
    cycles += 8;
    if x0 >= 0x148 + extra {
        cycles += 4;
        if x1 >= 0x148 + extra {
            return (false, None, cycles + 4 + EXIT);
        }
    }
    cycles += 11 + if overworld { 13 } else { 0 };
    if near {
        return (false, None, cycles + EXIT);
    }
    cycles += 10 + if overworld { 17 } else { 0 };
    // 0x8003F9A4..0x8003F9D0: both above the top, or both below 0x190.
    if y0 <= 0 {
        cycles += 4;
        if y1 < 0 {
            return (false, None, cycles + EXIT);
        }
    }
    cycles += 6;
    if y0 >= 0x190 {
        cycles += 4;
        if y1 > 0x190 {
            return (false, None, cycles + EXIT);
        }
    }
    cycles += 6;
    // 0x8003F9D4..0x8003F9E4: below the visible 240 rows - kept, not drawn.
    if y0 >= 0xF0 {
        cycles += 4;
        if y1 > 0xF0 {
            return (true, None, cycles + EXIT);
        }
    }
    cycles += 45;
    // 0x8003FA08..0x8003FA30: NCLIP over `SXY0` / `SXY1` as the RTPT left
    // them and `SXY2 = (x1, y0)` written with the curvature term in, so on
    // the overworld the third corner alone is bent: `(x0 - x1) * (y1 - y0)`
    // over the raw `y1` and the bent `y0`.
    let mac0 = (x0 - x1) * (y1_raw - y0);
    if (mac0 >> 2) + FOG_NCLIP_TOLERANCE <= 0 {
        return (false, None, cycles + EXIT);
    }
    let words = FOG_UV_ROWS[row];
    let uv = words.map(|w| ((w & 0xFF) as u8, ((w >> 8) & 0xFF) as u8));
    let c = |v: i32| v.clamp(i16::MIN as i32, i16::MAX as i32) as i16;
    (
        true,
        Some(FogQuad {
            xy: [
                (c(x0), c(y0)),
                (c(x1), c(y0)),
                (c(x0), c(y1)),
                (c(x1), c(y1)),
            ],
            uv,
            clut: (words[0] >> 16) as u16,
            tpage: (words[1] >> 16) as u16,
            rgb,
            ot_index: (bucket_z.max(0.0) as u32) >> 5,
            sz,
            // Overworld: the bucket's flat depth, a quarter bucket behind
            // the cells that link there (crate::overworld_draw_order).
            // Field: the particle's own depth - retail links the sheet at
            // `SZ >> 5` in the ordering table the field meshes sort into,
            // so a nearer ledge, trunk or prop draws over it.
            depth: if overworld {
                view.ndc_at_sz(crate::overworld_draw_order::fog_flat_sz(
                    crate::overworld_draw_order::fog_ot_index(sz),
                ))
            } else {
                view.ndc_at_sz(sz)
            },
            scene_key: (!overworld)
                .then(|| view.w_at_sz(sz))
                .filter(|w| w.is_finite() && *w > 0.0),
            source: Some(FogSheetSource {
                p,
                dx: [dx0, dx1],
                row,
                curve_bias,
            }),
        }),
        cycles + 30 + EXIT,
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A snapshot lands each particle in its own slot, and the free stack
    /// pops only slots the snapshot left dead.
    #[test]
    fn an_installed_snapshot_owns_its_slots() {
        let mut pool = FogPool::new();
        let p = |slot: u8| FogParticle {
            slot,
            age: 0x200,
            rate: 9,
            x: 100 << 4,
            z: 200 << 4,
            grey: 0x40,
            ..FogParticle::default()
        };
        pool.install_snapshot(&[p(79), p(3)]);
        assert_eq!(pool.allocated(), 2);
        assert!(pool.records[79].alive && pool.records[3].alive);
        assert_eq!(pool.records[3].age, 0x200);
        assert_eq!(pool.live, 2);
        // A second snapshot replaces the first.
        pool.install_snapshot(&[p(5)]);
        assert!(!pool.records[79].alive && pool.records[5].alive);
        assert_eq!(pool.allocated(), 1);
    }

    #[test]
    fn cap_is_raised_by_man_header_bits_0_and_2_only() {
        assert_eq!(fog_cap_for_man(&[0, 0]), FOG_CAP_DEFAULT);
        assert_eq!(fog_cap_for_man(&[0, 0x01]), FOG_CAP_RAISED);
        assert_eq!(fog_cap_for_man(&[0, 0x04]), FOG_CAP_RAISED);
        assert_eq!(fog_cap_for_man(&[0xFF, 0xFA]), FOG_CAP_DEFAULT);
        assert_eq!(fog_cap_for_man(&[0x05]), FOG_CAP_DEFAULT);
    }

    fn lut() -> &'static legaia_engine_system::rotation_lut::RetailRotationLut {
        legaia_engine_system::rotation_lut::retail_rotation_lut()
    }

    /// A view that looks straight down -Z... expressed as the identity-ish
    /// projection: `sx = 160 + x * 512 / z`, `sy = 120 - y * 512 / z` for a
    /// Y-up render frame (the model negates raw Y before multiplying).
    fn plain_view() -> FogView {
        let h = 512.0f32;
        // column-major: clip.x = h/160 * x; clip.y = h/120 * y; clip.w = z.
        let mut m = [0.0f32; 16];
        m[0] = h / 160.0;
        m[5] = h / 120.0;
        m[11] = 1.0;
        m[10] = 1.0;
        FogView::from_vp(m)
    }

    fn region() -> FogRegion {
        FogRegion {
            enabled: true,
            x0: 0,
            z0: 0,
            x1: 0x7F,
            z1: 0x7F,
            angle_base: 0,
            angle_spread: 0,
            speed: 0x40,
            byte_8: 0,
            flag_index: 0,
        }
    }

    #[test]
    fn free_stack_pops_the_highest_slot_first_and_refills_lifo() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        assert_eq!(pool.allocated(), 1);
        assert!(pool.records[FOG_POOL_SLOTS - 1].alive);
        assert_eq!(pool.records[FOG_POOL_SLOTS - 1].x, 10 << 11);
        assert_eq!(pool.records[FOG_POOL_SLOTS - 1].rate, 8);
    }

    #[test]
    fn spawn_gates_on_window_region_and_cap() {
        let trig = lut();
        let mut pool = FogPool::new();
        let mut rand = || 0u32;
        // No region table at all.
        assert!(!pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        pool.regions = vec![FogRegion {
            enabled: false,
            ..region()
        }];
        // A disabled hit ends the search.
        assert!(!pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        pool.regions = vec![region()];
        // Outside the walk-region window (half-open upper bound).
        assert!(!pool.spawn(0x7F, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        assert!(!pool.spawn(10, 10, [20, 0, 0x7F, 0x7F], trig, &mut rand));
        // Cap: the spawner reads the last render step's live count.
        pool.live = FOG_CAP_DEFAULT;
        assert!(!pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        pool.live = 0;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
    }

    #[test]
    fn spawn_consumes_five_random_draws_on_the_full_path() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut n = 0;
        let mut rand = || {
            n += 1;
            0x55u32
        };
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        assert_eq!(n, 5);
        // Two draws happen before the window/region gates can be passed and
        // the pop; none when the window rejects the tile.
        let mut m = 0;
        let mut rand2 = || {
            m += 1;
            0u32
        };
        assert!(!pool.spawn(-1, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand2));
        assert_eq!(m, 0);
    }

    /// The overworld arm (`_DAT_1F800394 & 1`): a camera-space depth test
    /// before the slot pop that stops after two draws, and a `0x28` lift on
    /// the stored height.
    #[test]
    fn overworld_arm_depth_tests_then_lifts() {
        let trig = lut();
        // A straight-ahead camera: no rotation, eye trio (0, 0, d/6) in the
        // field frame, focus at the origin - so a point's retail depth is
        // `6 * (z + d/6)` = `6z + d`.
        let view = |d: f32| FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.0,
            yaw: 0.0,
            roll: 0.0,
            h: 368.0,
            tr_eye: [0.0, 0.0, d / 6.0],
        };
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        pool.overworld = true;
        // Tile z 10 sits at z = 1280 -> depth 7680 + d.
        pool.depth_view = Some(view(8700.0)); // 16380: kept
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let r = pool.records[FOG_POOL_SLOTS - 1];
        assert_eq!(r.y, -FOG_OVERWORLD_LIFT, "rand 0 height, lifted 0x28");
        // Past 0x4000 (16386): dropped after the two pre-pop draws.
        pool.depth_view = Some(view(8706.0));
        let mut n = 0;
        let mut rand2 = || {
            n += 1;
            0u32
        };
        let before = pool.allocated();
        assert!(!pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand2));
        assert_eq!(n, 2);
        assert_eq!(pool.allocated(), before, "no slot popped");
        // No camera seen yet: the test is skipped, the lift still applies.
        pool.depth_view = None;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        // The field arm never lifts and never depth-tests.
        let mut field = FogPool::new();
        field.regions = vec![region()];
        field.depth_view = Some(view(1.0e6));
        assert!(field.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        assert_eq!(field.records[FOG_POOL_SLOTS - 1].y, 0);
    }

    #[test]
    fn velocity_follows_the_region_angle_and_speed() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![FogRegion {
            angle_base: 0x40, // 0x400 = a quarter turn: sin 4096, cos 0
            ..region()
        }];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let r = pool.records[FOG_POOL_SLOTS - 1];
        assert_eq!(r.vx, -((4096 * 0x40) >> 14) as i8);
        assert_eq!(r.vz, 0);
    }

    #[test]
    fn brightness_ramps_and_kills_past_the_tail() {
        assert_eq!(FogParticle::brightness(0), Some(0));
        assert_eq!(FogParticle::brightness(0x3FF), Some(0xFF));
        assert_eq!(FogParticle::brightness(0x800), Some(0xFF));
        assert_eq!(FogParticle::brightness(0xC00), Some(0xFF));
        assert_eq!(FogParticle::brightness(0xC04), Some(0xFE));
        assert_eq!(FogParticle::brightness(0xC00 + 0x3FC), Some(0));
        assert_eq!(FogParticle::brightness(0x1000), None);
    }

    #[test]
    fn half_width_has_no_random_term_at_spawned_rates() {
        for rate in 8..16 {
            assert_eq!(FogParticle::half_width(0, rate), 0xC0);
            assert_eq!(FogParticle::half_width(0x1000, rate), 0xC0 + 0x80);
        }
        // `v = 0x1556 * 12 + 2 = 0x1000A`: the state's low byte is `v >> 16`.
        assert_eq!(FogParticle::half_width(0, 0x1556), (0x180 + 1) >> 1);
    }

    fn env() -> FogFrameEnv {
        FogFrameEnv {
            dt: 1,
            player: [-10_000, 0, -10_000],
            dpad_held: false,
            y_offset: 0,
            tint: [0x80; 3],
            window: [0, 0, 0x7F, 0x7F],
        }
    }

    #[test]
    fn render_step_emits_two_quads_per_live_particle_with_retail_packet_fields() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0x7Fu32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        // Put the particle in front of a camera at the origin looking down
        // +Z: the plain view is `sx = 160 + x*512/z`.
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].x = 0;
        pool.records[slot].z = 2000 << 4;
        pool.records[slot].age = 0x800;
        let quads = pool.render_step(&plain_view(), &env()).to_vec();
        assert_eq!(quads.len(), 2);
        for q in &quads {
            assert_eq!(q.tpage, FOG_TPAGE);
            assert_eq!(q.clut, FOG_CLUT);
            // The bucket is retail's `SZ >> 5`, and `SZ` is the engine's
            // `1x` eye depth times the base matrix's `S`.
            assert_eq!(q.ot_index, (2000 * 6) >> 5);
            // Axis-aligned rectangle in POLY_FT4 order.
            assert_eq!(q.xy[0].1, q.xy[1].1);
            assert_eq!(q.xy[2].1, q.xy[3].1);
            assert_eq!(q.xy[0].0, q.xy[2].0);
            assert_eq!(q.xy[1].0, q.xy[3].0);
        }
        // Left half samples row 1 (v 0x58..), right half row 0 (v 0x40..).
        assert_eq!(quads[0].uv[0], (0x00, 0x58));
        assert_eq!(quads[1].uv[0], (0x00, 0x40));
        // Left half ends at the particle's column, right half starts there.
        assert_eq!(quads[0].xy[1].0, 160);
        assert_eq!(quads[1].xy[0].0, 160);
        // Sheet rises above the particle: the top row is smaller than the
        // bottom row in screen space.
        assert!(quads[0].xy[0].1 < quads[0].xy[2].1);
        // A view-space billboard at the particle's depth: `H * 0x80 / w`
        // tall and `H * 2 * half_width / w` wide (the base matrix's `S`
        // cancels against the `1x` eye depth).
        let hw = FogParticle::half_width(0x800 + 15, 15);
        for q in &quads {
            let (w, h) = (q.xy[1].0 - q.xy[0].0, q.xy[2].1 - q.xy[0].1);
            assert!((i32::from(h) - 512 * FOG_SHEET_HEIGHT / 2000).abs() <= 1);
            assert!((i32::from(w) - 512 * 2 * hw / 2000).abs() <= 1);
        }
        // Grey 0x7F * tint 0x80 * bright 0xFF >> 15 = 126.
        assert_eq!(quads[0].rgb, [126; 3]);
        assert_eq!((pool.walked, pool.kept_halves), (1, 2));
        assert_eq!(pool.live, 1);
        assert!(pool.records[slot].alive);
        // `rand() == 0x7F` seeds rate `(0x7F & 7) + 8 = 15`.
        assert_eq!(pool.records[slot].rate, 15);
        assert_eq!(pool.records[slot].age, 0x800 + 15);
    }

    /// A sheet projected again through the pass's own camera is the pass's
    /// sheet, bit for bit; through a camera panned sideways it slides with
    /// the scene and keeps its shape.
    #[test]
    fn a_reprojected_sheet_follows_the_drawn_camera() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0x7Fu32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].x = 0;
        pool.records[slot].z = 2000 << 4;
        pool.records[slot].age = 0x800;
        let quads = pool.render_step(&plain_view(), &env()).to_vec();
        assert_eq!(quads.len(), 2);
        for q in &quads {
            assert_eq!(q.reproject(&plain_view(), 0), Some(*q));
        }
        // The camera panned: every world point at depth 2000 moves 64 px
        // left (`clip.x += -250 * h / 160` at `w = 2000`).
        let mut m = [0.0f32; 16];
        m[0] = 512.0 / 160.0;
        m[5] = 512.0 / 120.0;
        m[11] = 1.0;
        m[10] = 1.0;
        m[12] = -250.0 * 512.0 / 160.0;
        let panned = FogView::from_vp(m);
        for q in &quads {
            let r = q.reproject(&panned, 0).expect("still on screen");
            for (a, b) in q.xy.iter().zip(r.xy) {
                assert_eq!(b.0, a.0 - 64);
                assert_eq!(b.1, a.1);
            }
            assert_eq!((r.uv, r.rgb, r.ot_index), (q.uv, q.rgb, q.ot_index));
        }
    }

    /// Both arms' sheets carry a scene depth for the hosts' depth test:
    /// retail links a sheet into the ordering table the meshes sort into on
    /// the field as on the overworld, so a field sheet buried behind a
    /// nearer ledge must be covered by it. The field depth is the
    /// particle's own (the billboard's one depth).
    #[test]
    fn field_and_overworld_sheets_carry_a_scene_depth() {
        let trig = lut();
        for overworld in [false, true] {
            let mut pool = FogPool::new();
            pool.regions = vec![region()];
            let mut rand = || 0x7Fu32;
            assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
            pool.overworld = overworld;
            let slot = FOG_POOL_SLOTS - 1;
            pool.records[slot].x = 0;
            pool.records[slot].z = 2000 << 4;
            pool.records[slot].y = 0;
            pool.records[slot].age = 0x800;
            let view = plain_view();
            let quads = pool.render_step(&view, &env()).to_vec();
            assert_eq!(quads.len(), 2);
            for q in &quads {
                let d = q.depth.expect("a fog sheet is depth-tested");
                let want = view.ndc_depth([0, 0, 2000]).expect("in front of the eye");
                assert!(
                    (d - want).abs() < 1e-5,
                    "overworld {overworld}: {d} vs {want}"
                );
            }
        }
    }

    #[test]
    fn render_step_kills_off_window_aged_out_and_offscreen_particles() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        for _ in 0..3 {
            assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        }
        let a = FOG_POOL_SLOTS - 1;
        let b = FOG_POOL_SLOTS - 2;
        let c = FOG_POOL_SLOTS - 3;
        // a: outside the window (window shrinks to tiles 20..).
        pool.records[a].x = 0;
        pool.records[a].z = 2000 << 4;
        // b: aged past the tail.
        pool.records[b].z = 2000 << 4;
        pool.records[b].x = 30 << 11;
        pool.records[b].age = 0x1010;
        // c: behind the eye.
        pool.records[c].x = 30 << 11;
        pool.records[c].z = -(2000 << 4);
        let mut e = env();
        e.window = [20, 0, 0x7F, 0x7F];
        let quads = pool.render_step(&plain_view(), &e).to_vec();
        assert!(quads.is_empty());
        assert_eq!(pool.live, 0);
        assert_eq!(
            pool.allocated(),
            0,
            "every dead record went back on the stack"
        );
    }

    #[test]
    fn player_proximity_ages_faster_and_the_dpad_more_so() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].x = 0;
        pool.records[slot].z = 2000 << 4;
        let mut e = env();
        e.player = [0, 0, 2000];
        pool.render_step(&plain_view(), &e);
        assert_eq!(pool.records[slot].age, 16);
        e.dpad_held = true;
        pool.render_step(&plain_view(), &e);
        assert_eq!(pool.records[slot].age, 16 + 8 * 5);
    }

    #[test]
    fn below_the_screen_keeps_the_particle_without_drawing() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].x = 0;
        pool.records[slot].z = 2000 << 4;
        // Raw Y-down: +y is down; put it well below the frame but under 0x190.
        pool.records[slot].y = 800;
        let quads = pool.render_step(&plain_view(), &env()).to_vec();
        assert!(quads.is_empty());
        assert_eq!(pool.live, 1);
    }

    /// A seated sheet's margin share: one a side, a sampled rectangle on
    /// along the axis nearer the view's sides, inside the walk box only, and
    /// nothing the game reads moves.
    #[test]
    fn a_seated_sheet_seats_one_beside_the_window_on_each_side() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let (span, all) = ([-8, -6, 8, 12], [0, 0, 0x7F, 0x7F]);
        let tiles = |p: &FogPool| {
            p.margin
                .iter()
                .map(|r| (r.x >> 11, r.z >> 11))
                .collect::<Vec<_>>()
        };
        pool.spawn_beside([40, 50], span, all, trig);
        assert_eq!(tiles(&pool), [(25, 50), (55, 50)]);
        assert!(pool.margin.iter().all(|r| r.alive && r.age == 0));
        assert_eq!((pool.allocated(), pool.live), (0, 0));
        // A camera turned a quarter looks along X: its sides are in Z.
        pool.margin.clear();
        pool.depth_view = Some(FieldCameraView {
            focus: [0.0; 3],
            pitch: 0.0,
            yaw: std::f32::consts::FRAC_PI_2,
            roll: 0.0,
            h: 256.0,
            tr_eye: [0.0; 3],
        });
        pool.spawn_beside([40, 50], span, all, trig);
        assert_eq!(tiles(&pool), [(40, 33), (40, 67)]);
        // The walk box holds them as it holds the pool's.
        pool.margin.clear();
        pool.spawn_beside([40, 50], span, [0, 40, 0x7F, 0x7F], trig);
        assert_eq!(tiles(&pool), [(40, 67)]);
    }

    /// Widescreen: a sheet the 4:3 screen test frees carries on as a
    /// draw-only margin sheet - its slot is freed and the live count drops
    /// exactly as retail's, and the pool's own quads stay retail's.
    #[test]
    fn a_sheet_freed_past_the_4_3_edge_carries_on_in_the_margin() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].z = 2000 << 4;
        pool.records[slot].vx = 0;
        pool.records[slot].vz = 0;
        // Walk the sheet right until the 4:3 test frees it.
        let view = plain_view();
        let hw = FogParticle::half_width(pool.records[slot].age, pool.records[slot].rate);
        let mut x = 0;
        while emit_half(&view, [x, 0, 2000], 0, 2 * hw, 0, [1; 3], None).0
            || emit_half(&view, [x, 0, 2000], -2 * hw, 0, 1, [1; 3], None).0
        {
            x += 4;
        }
        pool.records[slot].x = x << 4;
        let quads = pool.render_step(&view, &env()).to_vec();
        assert!(quads.is_empty());
        assert_eq!(pool.live, 0);
        assert_eq!(pool.allocated(), 0);
        assert_eq!(pool.margin.len(), 1);
        assert!(!pool.margin_quads.is_empty());
        // A draw between two passes keeps it against the widened screen.
        let q = pool.margin_quads[0];
        assert_eq!(q.reproject(&view, FOG_MARGIN_EXTRA), Some(q));
        assert_eq!(q.reproject(&view, 0), None);
        // It keeps drawing on the next step, and a reset drops it.
        pool.render_step(&view, &env());
        assert!(!pool.margin_quads.is_empty());
        // Turned back over the display it draws nothing; its slot has gone to
        // another sheet there.
        let at = |x0: i16, x1: i16| {
            let mut q = pool.margin_quads[0];
            q.xy = [(x0, 0), (x1, 0), (x0, 9), (x1, 9)];
            margin_share(&Some(q), &None)
        };
        assert_eq!(
            [at(330, 400), at(280, 360), at(-60, 20), at(10, 90)],
            [1.0, 0.5, 0.75, 0.0]
        );
        pool.margin[0].x = 0;
        pool.render_step(&view, &env());
        assert!(pool.margin_quads.is_empty() && pool.margin.len() == 1);
        pool.reset();
        assert!(pool.margin.is_empty());
    }

    /// Widescreen: a sheet with one half off the 4:3 screen draws that half
    /// beside it, and the pool's own quads stay the 4:3 frame's.
    #[test]
    fn a_sheet_over_the_4_3_edge_has_its_other_half_beside() {
        let trig = lut();
        let mut pool = FogPool::new();
        pool.regions = vec![region()];
        let mut rand = || 0u32;
        assert!(pool.spawn(10, 10, [0, 0, 0x7F, 0x7F], trig, &mut rand));
        let slot = FOG_POOL_SLOTS - 1;
        pool.records[slot].z = 2000 << 4;
        pool.records[slot].vx = 0;
        pool.records[slot].vz = 0;
        let view = plain_view();
        // Right until the 4:3 test drops the right half alone.
        let mut x = 0;
        while emit_half(&view, [x, 0, 2000], 0, 2, FOG_RIGHT_UV_ROW, [1; 3], None).0 {
            x += 4;
        }
        pool.records[slot].x = x << 4;
        let own = pool.render_step(&view, &env()).to_vec();
        assert_eq!((own.len(), pool.beside_quads.len(), pool.live), (1, 1, 1));
        let (l, r) = (own[0], pool.beside_quads[0]);
        assert_eq!((l.xy[1], l.xy[3]), (r.xy[0], r.xy[2]), "the halves abut");
        assert_eq!(l.rgb, r.rgb);
    }
}
