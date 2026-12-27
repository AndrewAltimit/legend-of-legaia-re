//! Screen-space PSX primitives: the draw record `SpriteDraw` cannot express,
//! plus the ordering-table sort and the vertex builder both hosts run.
//!
//! REF: FUN_8003d2c4 (retail `AddPrim` - links a packet into the software
//! ordering table at a depth bucket) / `DrawOTag` (walks the OT back-to-front)
//!
//! # Why this is not a [`SpriteDraw`]
//!
//! `legaia_engine_ui::SpriteDraw` is a semantic alias of
//! `legaia_engine_ui::TextDraw`: an axis-aligned destination rect, an atlas
//! source rect and one flat RGBA tint.
//!
//! Every screen-space effect retail draws (the field-to-battle transition
//! styles, the move-FX afterimage streak, any `screen_fx` sprite) is instead a
//! PSX primitive: four **independent** corners, four `(u, v)` pairs, a
//! `(cba, tsb)` pair selecting a CLUT and a texture page out of VRAM,
//! per-vertex colour, one of four fixed semi-transparency (ABR) equations, and
//! an ordering-table bucket instead of a depth test. None of those six fit in a
//! rect-plus-tint, which is why a builder returning `SpriteDraw` can be on the
//! host-drift gate's surface while this whole *capability* is not.
//!
//! # What the retail ordering table does, and how this mirrors it
//!
//! Retail links each drawn packet into `OT[depth]` with `AddPrim`
//! (`FUN_8003d2c4`); a bucket is a LIFO singly-linked list (`AddPrim`
//! prepends). `DrawOTag` then walks the table so **higher-index (farther)
//! buckets draw first** - the classic PSX back-to-front painter's order, which
//! is what makes additive/blended prims composite correctly with no depth
//! buffer. [`order_primitives`] reproduces exactly that: primitives sort by
//! `ot_index` **descending** (farthest first), ties broken by submission order
//! **descending** (later-submitted draws first - the LIFO bucket).
//!
//! # Why the sort lives here rather than in a host
//!
//! Two hosts sorting one primitive list differently is a divergence that shows
//! up as a compositing bug on one host only, under whichever camera angle
//! happens to stack two blended quads - which is to say, a divergence no diff
//! and no single screenshot catches. So neither host is handed a primitive
//! list to order: [`build_geometry`] is the only public route from a
//! `&[ScreenPrim]` to something drawable, and it runs [`order_primitives`]
//! itself. The native renderer uploads [`OverlayGeometry`] to wgpu; the browser
//! play page uploads the same three arrays to WebGL2. Neither can re-order,
//! because by the time either sees the data the order is baked into the index
//! buffer.
//!
//! # The coordinate space is the PSX display, not the window
//!
//! Every retail emitter authors screen coordinates in 320x240
//! ([`PSX_DISPLAY_W`] x [`PSX_DISPLAY_H`]) and clamps against it, so
//! [`build_geometry`] takes that space as its argument and the overlay
//! stretches over the whole surface. Handing it the window size instead pins a
//! 320x240 overlay into the top-left corner of a 960x720 frame.
//!
//! # Semi-transparency is per texel
//!
//! A semi-transparent *textured* PSX prim honours the per-texel STP bit (STP=0
//! texels draw opaque even inside a blended prim). The prim record carries no
//! per-texel state, so the split happens at draw time on every consumer: the
//! native overlay draws a semi run twice (`fs_semi_opaque`, then the ABR
//! pipeline), the play page's pass does the same through `u_stp_pass`, and
//! [`crate::screen_prim_raster`] tests the bit per pixel. An untextured semi
//! prim blends every pixel. Texel `0x0000` is never drawn.

/// PSX display width in pixels - the space every retail screen-space emitter
/// authors its corners in.
///
/// `legaia-engine-render`'s `vram_capture` carries the same pair for the
/// framebuffer readback, and `screen_overlay` pins the two together with a
/// compile-time assertion rather than a comment.
pub const PSX_DISPLAY_W: i16 = 320;

/// PSX display height in pixels. See [`PSX_DISPLAY_W`].
pub const PSX_DISPLAY_H: i16 = 240;

/// ABR blend mode (0..=3) from texpage (TSB) bits 5..=6 - which fixed-function
/// blend equation a primitive uses when it is semi-transparent.
///
/// | ABR | equation        |
/// |-----|-----------------|
/// | 0   | `0.5*B + 0.5*F` |
/// | 1   | `B + F`         |
/// | 2   | `B - F`         |
/// | 3   | `B + 0.25*F`    |
///
/// This is the same bit field the 3D VRAM-mesh path reads out of its
/// per-vertex TSB attribute (`legaia_engine_render::psx_blend::abr_mode`); the
/// two paths pack the word identically because both take it straight off the
/// GP0 texpage.
pub fn abr_mode(tsb: u16) -> u8 {
    ((tsb >> 5) & 0x3) as u8
}

/// How a CLUT's STP bits (bit 15 of each entry) split its non-zero colours.
/// Entry `0x0000` is never drawn, so it does not count either way.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PaletteStp {
    /// Every non-zero entry has STP set: a semi-transparent packet sampling
    /// this palette blends every texel it draws.
    All,
    /// No entry has STP set: a semi-transparent packet sampling this palette
    /// draws **opaque** - the packet's ABE bit has no texel to act on.
    None,
    /// Some do, some do not: the packet blends per texel.
    Mixed,
}

/// Classify a palette's STP bits ([`PaletteStp`]).
pub fn palette_stp(palette: &[u16]) -> PaletteStp {
    let mut set = false;
    let mut clear = false;
    for &e in palette {
        if e == 0 {
            continue;
        }
        if e & 0x8000 != 0 {
            set = true;
        } else {
            clear = true;
        }
    }
    match (set, clear) {
        (true, false) => PaletteStp::All,
        (true, true) => PaletteStp::Mixed,
        _ => PaletteStp::None,
    }
}

/// The ABR equation a **textured** packet's texels go through, or `None`
/// when it draws opaque: a semi-transparent packet (`semi`, GP0 bit 1) whose
/// palette carries STP on its texels blends with the texpage's
/// [`abr_mode`]; one whose palette carries none draws opaque whatever its
/// ABE bit says. A [`PaletteStp::Mixed`] palette is treated as fully
/// blended, the same simplification the module header records for
/// [`ScreenQuad`].
pub fn textured_semi_abr(semi: bool, tpage: u16, stp: PaletteStp) -> Option<u8> {
    (semi && stp != PaletteStp::None).then(|| abr_mode(tpage))
}

/// One screen-space textured quad (PSX `POLY_FT4`) sampling PSX VRAM.
///
/// `xy` are the four corners in PSX screen pixels in the retail `POLY_FT4`
/// vertex order (`v0..v3`); [`build_geometry`] converts them to NDC against the
/// space its caller names. `uv`/`clut`/`tpage` drive the same VRAM CLUT decode
/// as the 3D VRAM-mesh path; `color` is the 24-bit modulation colour
/// (`0x00RRGGBB`); `ot_index` is the ordering-table bucket this quad links at
/// (larger = farther = drawn earlier).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenQuad {
    pub xy: [(i16, i16); 4],
    pub uv: [(u8, u8); 4],
    /// GP0 CLUT field (CBA).
    pub clut: u16,
    /// GP0 texpage field (TSB) - carries the 4/8/15-bpp depth, page origin,
    /// and (bits 5..=6) the ABR blend mode used when `semi_transparent`.
    pub tpage: u16,
    /// 24-bit modulation colour `0x00RRGGBB` (`0x808080` = passthrough).
    /// Ignored when [`Self::gouraud`] is set.
    pub color: u32,
    /// Per-vertex 24-bit modulation colours, in the same `v0..v3` order as
    /// [`Self::xy`] - i.e. a `POLY_GT4` rather than a `POLY_FT4`.
    ///
    /// The field-to-battle transition styles need this: their quad carries a
    /// separate top-edge and bottom-edge colour, and "top and bottom differing
    /// is what makes the quad a gradient". The afterimage streak is the flat
    /// case and leaves this `None`.
    pub gouraud: Option<[u32; 4]>,
    pub semi_transparent: bool,
    pub ot_index: u32,
    /// Per-corner scene depth for a depth-tested draw ([`CornerDepth`]).
    /// `None` for every retail emitter but the overworld fog sheets, which
    /// retail sorts into the ordering table with the continent.
    pub depth: Option<CornerDepth>,
}

impl ScreenQuad {
    /// ABR blend mode (0..=3) from TSB bits 5..=6 - which fixed-function
    /// blend equation this quad uses when `semi_transparent`.
    pub fn abr_mode(&self) -> u8 {
        abr_mode(self.tpage)
    }
}

/// Per-corner depth of a depth-tested screen quad, in the **shared
/// view-projection's** normalised depth: `clip.z / clip.w` of the corner's
/// world point through the same matrix the scene meshes draw with
/// (`legaia_engine_camera::psx_camera::psx_projection` maps the near plane to
/// `0` and the far plane to `1`). Each host maps it exactly the way its 3D
/// pass maps that matrix's output - the native renderer through its
/// reversed-Z remap (`1 - z`), the play page straight into `gl_Position.z` -
/// so a corner at a mesh vertex's depth compares equal to it.
///
/// Stored as `f32` bit patterns so the primitive types keep `Eq`.
///
/// A quad may also carry a **scene sort key** ([`Self::with_scene_key`]): the
/// depth retail links it at, on the scale the hosts key their blended 3D
/// primitives by (the mesh frame's clip `w`). Such a quad is not composited
/// after the 3D pass but sorted into its semi-transparent primitives
/// ([`split_scene_sorted`]), because retail's ordering table interleaves the
/// two: an additive effect linked nearer than the quad draws over it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CornerDepth {
    bits: [u32; 4],
    scene_key: Option<u32>,
}

impl CornerDepth {
    pub fn new(depth: [f32; 4]) -> Self {
        Self {
            bits: depth.map(f32::to_bits),
            scene_key: None,
        }
    }

    pub fn get(&self) -> [f32; 4] {
        self.bits.map(f32::from_bits)
    }

    /// The same depth, sorted into the scene's blended primitives at view
    /// depth `key` (see the type docs).
    pub fn with_scene_key(self, key: f32) -> Self {
        Self {
            scene_key: Some(key.to_bits()),
            ..self
        }
    }

    /// The scene sort key, when the quad carries one.
    pub fn scene_key(&self) -> Option<f32> {
        self.scene_key.map(f32::from_bits)
    }
}

/// One screen-space **flat** (untextured, solid) quad. Used for letterbox
/// bars, iris fills, transition fades, and solid UI panels (the engine-core
/// `screen_fx` widget family's non-sprite draws).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct FlatQuad {
    pub xy: [(i16, i16); 4],
    /// RGBA colour, 0..=255 per channel.
    pub color: [u8; 4],
    /// Per-vertex RGBA colours in the same `v0..v3` order as [`Self::xy`] -
    /// i.e. an untextured `POLY_G4` rather than a `POLY_F4`. Overrides
    /// [`Self::color`] when set.
    ///
    /// The weapon-trail bands need this: retail's `FUN_800485BC` emits
    /// `0x3B`-command gouraud quads whose leading and trailing edges carry
    /// different colours, and edge colours differing is what makes a band a
    /// gradient. Everything flat leaves it `None`.
    pub gouraud: Option<[[u8; 4]; 4]>,
    pub semi_transparent: bool,
    /// ABR blend mode 0..=3 (only consulted when `semi_transparent`), with
    /// [`ABR_DITHER_DOWN`] added where the quad's draw-mode packet clears the
    /// dither bit.
    pub abr_mode: u8,
    pub ot_index: u32,
    /// Per-corner scene depth, for the one screen primitive that must hide
    /// behind the 3D scene rather than composite over it: the overworld
    /// markers (a port marker, not a retail primitive - retail draws each
    /// placement's actor model, OT-sorted with the terrain). `None` for
    /// every retail screen-space emitter, which composites in ordering-table
    /// order over the finished frame. See [`CornerDepth`].
    pub depth: Option<CornerDepth>,
}

/// A primitive linked into the screen-space ordering table.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ScreenPrim {
    /// Textured `POLY_FT4` sampling PSX VRAM.
    Textured(ScreenQuad),
    /// Flat solid/blended quad.
    Flat(FlatQuad),
}

impl ScreenPrim {
    /// OT bucket this primitive links at (larger = farther = drawn earlier).
    pub fn ot_index(&self) -> u32 {
        match self {
            ScreenPrim::Textured(q) => q.ot_index,
            ScreenPrim::Flat(q) => q.ot_index,
        }
    }

    /// The four screen-space corners, whichever variant this is.
    pub fn corners(&self) -> [(i16, i16); 4] {
        match self {
            ScreenPrim::Textured(q) => q.xy,
            ScreenPrim::Flat(q) => q.xy,
        }
    }

    /// Whether this primitive is a **backdrop**: every corner at the
    /// far-plane depth (`1.0`, [`CornerDepth`]). Retail links such a packet
    /// into the farthest ordering-table bucket, so it is the first thing the
    /// frame draws and every scene primitive - opaque or blended - lands
    /// over it: PROT 0898's colour wash (`ot + 0x3FFC`), the overworld sky
    /// band. A host composites screen primitives after its 3D pass, where a
    /// far-plane depth test keeps a backdrop off opaque geometry but not off
    /// a blended primitive (which writes no depth), so the hosts draw these
    /// ahead of the scene instead ([`split_backdrop`]).
    pub fn is_backdrop(&self) -> bool {
        let depth = match self {
            ScreenPrim::Textured(q) => q.depth,
            ScreenPrim::Flat(q) => q.depth,
        };
        depth.is_some_and(|d| d.get().iter().all(|&z| z >= 1.0))
    }

    /// The view depth this primitive sorts at among the scene's blended 3D
    /// primitives ([`CornerDepth::with_scene_key`]), `None` for a primitive
    /// composited after the 3D pass.
    pub fn scene_key(&self) -> Option<f32> {
        let depth = match self {
            ScreenPrim::Textured(q) => q.depth,
            ScreenPrim::Flat(q) => q.depth,
        };
        depth.and_then(|d| d.scene_key())
    }

    /// Whether this primitive samples any texel of the VRAM rect
    /// `(x, y, w, h)`: a textured quad whose page-relative UV box, placed on
    /// its texture page at the page's colour depth, overlaps the rect. Flat
    /// quads sample nothing.
    pub fn samples_vram_rect(&self, rect: (u16, u16, u16, u16)) -> bool {
        let ScreenPrim::Textured(q) = self else {
            return false;
        };
        let page_x = u32::from(q.tpage & 0x0F) * 64;
        let page_y = if q.tpage & 0x10 != 0 { 256 } else { 0 };
        // Texels per VRAM halfword: 4bpp packs four, 8bpp two, 15bpp one.
        let per_word = match (q.tpage >> 7) & 0x3 {
            0 => 4,
            1 => 2,
            _ => 1,
        };
        let (u0, u1) = q.uv.iter().fold((u32::MAX, 0), |(lo, hi), &(u, _)| {
            (lo.min(u32::from(u)), hi.max(u32::from(u)))
        });
        let (v0, v1) = q.uv.iter().fold((u32::MAX, 0), |(lo, hi), &(_, v)| {
            (lo.min(u32::from(v)), hi.max(u32::from(v)))
        });
        let (sx0, sx1) = (page_x + u0 / per_word, page_x + u1 / per_word);
        let (sy0, sy1) = (page_y + v0, page_y + v1);
        let (rx, ry) = (u32::from(rect.0), u32::from(rect.1));
        let (rx1, ry1) = (rx + u32::from(rect.2), ry + u32::from(rect.3));
        sx0 < rx1 && rx <= sx1 && sy0 < ry1 && ry <= sy1
    }

    /// The blend class that groups this primitive into a [`DrawRun`].
    pub fn blend_class(&self) -> BlendClass {
        match self {
            ScreenPrim::Textured(q) if q.semi_transparent => BlendClass::Semi(q.abr_mode()),
            ScreenPrim::Flat(q) if q.semi_transparent => BlendClass::Semi(q.abr_mode & 0x3),
            _ => BlendClass::Opaque,
        }
    }
}

/// Split a list into its backdrops ([`ScreenPrim::is_backdrop`]) and the
/// rest, each in its original order. Both hosts draw the first list before
/// the 3D scene and the second after it.
pub fn split_backdrop(prims: &[ScreenPrim]) -> (Vec<ScreenPrim>, Vec<ScreenPrim>) {
    prims.iter().cloned().partition(|p| p.is_backdrop())
}

/// Split a list into its scene-sorted primitives ([`ScreenPrim::scene_key`])
/// and the rest, each in its original order. A host that sorts its blended 3D
/// primitives far to near draws the first list inside that sort, at each
/// primitive's key; a host that does not draws both after the 3D pass, as
/// one list.
pub fn split_scene_sorted(prims: &[ScreenPrim]) -> (Vec<ScreenPrim>, Vec<ScreenPrim>) {
    prims.iter().cloned().partition(|p| p.scene_key().is_some())
}

/// Which pipeline draws a run of quads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BlendClass {
    /// Opaque pipeline (replace).
    Opaque,
    /// Per-ABR semi-transparency blend pipeline (mode 0..=3).
    Semi(u8),
}

impl BlendClass {
    /// A host-transport encoding: `0` = opaque, `1 + mode` = semi-transparent.
    ///
    /// The browser play page reads its run table out of a flat `u32` array, so
    /// the class has to survive the trip through a WASM boundary that carries
    /// no enums. Keeping the encoding here rather than at the call site is what
    /// stops the page and the exporter from disagreeing about which code means
    /// "additive".
    pub fn code(self) -> u32 {
        match self {
            BlendClass::Opaque => 0,
            BlendClass::Semi(m) => 1 + u32::from(m & 0x3),
        }
    }
}

/// A full display-rect flat quad - the shape every whole-screen wash, backdrop
/// and fade in the transition family is.
///
/// Retail authors these from the scratchpad display-rect words
/// (`_DAT_1F800378` / `_DAT_1F80037A`), i.e. the whole PSX display, in the
/// same `v0..v3` corner order as every other quad here.
pub fn display_rect_flat_quad(
    color: [u8; 4],
    semi_transparent: bool,
    abr_mode: u8,
    ot_index: u32,
) -> ScreenPrim {
    let (w, h) = (PSX_DISPLAY_W, PSX_DISPLAY_H);
    ScreenPrim::Flat(FlatQuad {
        xy: [(0, 0), (w, 0), (0, h), (w, h)],
        color,
        gouraud: None,
        semi_transparent,
        abr_mode,
        ot_index,
        depth: None,
    })
}

/// The full-screen fade quad a resolved intro fade emits.
///
/// `rgb` is the ramp level smeared across all three channels
/// (`level + (level << 8) + (level << 16)`), `abr_mode` is what decides whether
/// the fade darkens (`2`, `B - F`) or brightens (`1`, `B + F`) - not the
/// colour - and `ot_index` is the OT layer the emitter links it at.
///
/// Both hosts call this. A host that hand-rolls the quad instead is how the
/// ABR mode gets quietly read as an OT depth, which puts every style's fade on
/// `0.5B + 0.5F`: the additive styles then top out at washed grey instead of a
/// white-out and the subtractive ones never reach black.
pub fn fade_prim(rgb: u32, abr_mode: u8, ot_index: u32) -> ScreenPrim {
    display_rect_flat_quad(
        [
            ((rgb >> 16) & 0xFF) as u8,
            ((rgb >> 8) & 0xFF) as u8,
            (rgb & 0xFF) as u8,
            0xFF,
        ],
        true,
        abr_mode,
        ot_index,
    )
}

/// One half of a field fog sheet as the `POLY_FT4` retail's `FUN_8003F86C`
/// links: textured, semi-transparent, texture-blended (command `0x2E`),
/// the flat `rgb` in the command word, at the OT bucket of the sheet's
/// bottom-right depth. The fields are exactly the engine-core
/// `fog_particles::FogQuad` the pool's render step emits; both hosts wrap
/// through this so the blend class and the vertex order cannot differ.
/// `depth` is the quad's `FogQuad::depth` - set on the overworld, where the
/// sheet is depth-tested against the continent ([`FLAG_DEPTH_TESTED`]).
///
/// REF: FUN_8003F86C
pub fn fog_puff_prim(
    xy: [(i16, i16); 4],
    uv: [(u8, u8); 4],
    clut: u16,
    tpage: u16,
    rgb: [u8; 3],
    ot_index: u32,
    depth: Option<f32>,
) -> ScreenPrim {
    ScreenPrim::Textured(ScreenQuad {
        xy,
        uv,
        clut,
        tpage,
        color: (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]),
        gouraud: None,
        semi_transparent: true,
        ot_index,
        depth: depth.map(|d| CornerDepth::new([d; 4])),
    })
}

/// One cell of a field actor's drop shadow as the `POLY_FT4` retail's
/// `FUN_8001C394` links: textured, semi-transparent, texture-blended
/// (command `0x2E`, colour `0x808080`), texpage `0x001F` - ABR 0, so the
/// blob's grey averages with the ground under it. The cell is the
/// `drop_shadow::DropShadowQuad` both hosts take from
/// `World::field_drop_shadows`; both wrap through this so the blend class and
/// vertex order cannot differ.
///
/// Its `depth` is the per-corner scene depth ([`CornerDepth`]): retail's
/// blob sorts behind the actor standing on it and in front of the far-bucket
/// ground, which a host with a depth buffer gets by testing it against the
/// scene it already drew ([`FLAG_DEPTH_TESTED`]).
///
/// Its `scene_key` is the depth of the cell's link (the `+0xA0` bias
/// included) as the mesh frame's clip `w`, which sorts it among the scene's blended primitives
/// ([`CornerDepth::with_scene_key`]): retail links the blob into the same
/// table as every effect packet, so an additive effect nearer than the blob
/// lands over it and one farther lands under it.
///
/// REF: FUN_8001C394
pub fn drop_shadow_prim(cell: &crate::drop_shadow::DropShadowQuad) -> ScreenPrim {
    let depth = cell.depth.map(|d| {
        let d = CornerDepth::new(d);
        cell.scene_key.map_or(d, |k| d.with_scene_key(k))
    });
    let rgb = cell.rgb;
    ScreenPrim::Textured(ScreenQuad {
        xy: cell.xy,
        uv: cell.uv,
        clut: cell.clut,
        tpage: cell.tpage,
        color: (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]),
        gouraud: None,
        semi_transparent: true,
        ot_index: cell.ot_index,
        depth,
    })
}

/// OT bucket a field attached light links at: retail's `FUN_801E3984` links
/// every packet into `*0x1F8003F4 + 8`, slot `2` of the field overlay table.
pub const FIELD_LIGHT_POOL_OT: u32 = 2;

/// A field attached light's primitives - the op `0x34` sub-1 light pool,
/// `legaia_engine_vm::field_actor_billboard::light_pool_polys` - as untextured
/// semi-transparent gouraud quads at blend mode `abr`, in the link order the
/// kernel returns them (the ordering-table sort draws one slot LIFO, as
/// retail's does). The three-vertex fan triangles repeat their last corner,
/// so the quad split's second triangle is degenerate. Both play hosts wrap
/// through this, so neither can pick its own blend or vertex order.
///
/// REF: FUN_801e3984
pub fn light_pool_prims(
    abr: u8,
    polys: &[legaia_engine_vm::field_actor_billboard::LightPoly],
) -> Vec<ScreenPrim> {
    let rgba = |c: u32| [(c >> 16) as u8, (c >> 8) as u8, c as u8, 0xFF];
    polys
        .iter()
        .map(|p| {
            let mut xy = p.xy;
            let mut rgb = p.rgb;
            if p.verts == 3 {
                xy[3] = xy[2];
                rgb[3] = rgb[2];
            }
            ScreenPrim::Flat(FlatQuad {
                xy,
                color: rgba(rgb[0]),
                gouraud: Some(rgb.map(rgba)),
                semi_transparent: true,
                abr_mode: abr & 0x3,
                ot_index: FIELD_LIGHT_POOL_OT,
                depth: None,
            })
        })
        .collect()
}

/// OT bucket the overworld markers link at: the nearest bucket, so they sit
/// over every other screen primitive the world map carries.
pub const WORLD_MAP_MARKER_OT: u32 = 0;

/// One overworld marker segment, already projected and widened by
/// `legaia_engine_world_views::world_map_markers` (a port marker, not a retail
/// primitive): an opaque flat quad at [`WORLD_MAP_MARKER_OT`]. Both hosts wrap
/// the kernel's quads through this, so the blend class and bucket are decided
/// once.
///
/// `depth` is the kernel's per-corner scene depth ([`CornerDepth`]): with it
/// the quad is depth-tested against the terrain the frame already drew, so a
/// marker behind a mountain is hidden the way retail's OT-sorted actor model
/// is. `None` (the top-view debug camera) composites over everything.
pub fn world_map_marker_prim(
    xy: [(i16, i16); 4],
    rgba: [u8; 4],
    depth: Option<[f32; 4]>,
) -> ScreenPrim {
    ScreenPrim::Flat(FlatQuad {
        xy,
        color: rgba,
        gouraud: None,
        semi_transparent: false,
        abr_mode: 0,
        ot_index: WORLD_MAP_MARKER_OT,
        depth: depth.map(CornerDepth::new),
    })
}

/// OT bucket the overworld sky band links at: retail links it into the
/// farthest bucket of the frame's table (`FUN_801F73E4`), so it is the first
/// primitive drawn.
pub const WORLD_MAP_SKY_OT: u32 = u32::MAX;

/// The overworld sky band's `SPRT`s ([`crate::world_map_sky`]) as
/// opaque textured quads, both hosts' one wrapper.
///
/// Retail draws the band first and the terrain over it. A screen primitive
/// composites after the scene, so each quad carries the **far-plane** depth
/// (`1.0`) and is depth-tested: it lands only where the scene left the depth
/// clear, i.e. behind every primitive the frame drew.
///
/// A sprite reads texel `v + row` on each row, and the band's second tile
/// runs to the page's last row: its `v + h` is `256`, one past a `u8`
/// corner. Held at `255`, the quad squeezed `h` rows of texels into `h - 1`
/// and every row but the first sampled one texel short of retail's
/// (`map01_tree_revival_cutscene`'s middle sprite, `v = 167` over `89` rows).
/// Such a sprite goes out as two quads instead: its rows but the last at one
/// texel a row, ending on `255`, and the last row on `255` alone. The same
/// holds across `u + w`.
pub fn sky_band_prims(sprites: &[crate::world_map_sky::SkySprite]) -> Vec<ScreenPrim> {
    use crate::world_map_sky::{SKY_CLUT, SKY_TPAGE};
    // One axis of a sprite as runs of (screen start, length, texel start,
    // texel end): the whole run when its end fits a `u8`, else the run up to
    // texel `255` and a one-pixel run on it. At most two, so no allocation.
    type Run = (i16, i16, u8, u8);
    fn runs(at: i16, len: i16, tex: u8) -> [Option<Run>; 2] {
        let end = i32::from(tex) + i32::from(len);
        if end <= 255 || len <= 1 {
            return [Some((at, len, tex, end.clamp(0, 255) as u8)), None];
        }
        let head = (255 - i32::from(tex)) as i16;
        let tail = Some((at.saturating_add(head), len - head, 255, 255));
        if head > 0 {
            [Some((at, head, tex, 255)), tail]
        } else {
            [tail, None]
        }
    }
    let mut out = Vec::with_capacity(sprites.len() + 4);
    for s in sprites {
        let cols = runs(s.x, s.w, s.u);
        for (y0, h, v0, v1) in runs(s.y, s.h, s.v).into_iter().flatten() {
            for (x0, w, u0, u1) in cols.into_iter().flatten() {
                let (x1, y1) = (x0.saturating_add(w), y0.saturating_add(h));
                out.push(ScreenPrim::Textured(ScreenQuad {
                    xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
                    uv: [(u0, v0), (u1, v0), (u0, v1), (u1, v1)],
                    clut: SKY_CLUT,
                    tpage: SKY_TPAGE,
                    color: s.color,
                    gouraud: None,
                    semi_transparent: false,
                    ot_index: WORLD_MAP_SKY_OT,
                    depth: Some(CornerDepth::new([1.0; 4])),
                }));
            }
        }
    }
    out
}

/// The sky band's last texel row carried down to stage row `bottom`, under
/// every sprite that ends above it. For a camera pulled back past retail's,
/// from which the terrain's far edge can stand below the band's foot. Depth
/// tested as the band is, so it shows only where nothing else drew.
pub fn sky_band_foot_prims(
    sprites: &[crate::world_map_sky::SkySprite],
    bottom: i16,
) -> Vec<ScreenPrim> {
    let mut out = Vec::new();
    for s in sprites {
        let foot = s.y.saturating_add(s.h);
        if foot >= bottom || s.h <= 0 {
            continue;
        }
        let row = crate::world_map_sky::SkySprite {
            y: foot,
            v: s.v.wrapping_add((s.h - 1) as u8),
            h: 1,
            ..*s
        };
        for mut prim in sky_band_prims(&[row]) {
            if let ScreenPrim::Textured(q) = &mut prim {
                q.xy[2].1 = bottom;
                q.xy[3].1 = bottom;
                q.uv[2].1 = row.v;
                q.uv[3].1 = row.v;
            }
            out.push(prim);
        }
    }
    out
}

/// The **screen-effect push** the field overlay's colour-tween actor emits
/// once per frame - retail's `FUN_80024EE4(layer, blend, packed)` call, in
/// retail's own argument order.
///
/// REF: FUN_80024EE4 (`see ghidra/scripts/funcs/80024ee4.txt`)
///
/// The three arguments, read off that body rather than off their port names:
///
/// - `layer` (`a0`) is the **ordering-table bucket**, not a quad selector:
///   the routine clamps it to `0` when negative (`bgez s1` at `0x80024F00`)
///   and to `OT_len - 1` above, then links the packet at `OT + layer*4`
///   twice (`FUN_8003D2C4` at `0x80024FA4` and `0x80024FDC`). There is one
///   quad in this emitter and its geometry is fixed; the argument only
///   decides where in the table it lands.
/// - `blend` (`a1`) is the **ABR mode**: the routine builds the draw-mode
///   packet as `(blend << 5) | 0xE` (`sll a3,s3,0x5; ori a3,a3,0xe` at
///   `0x80024FB0`), and bits 5..6 of a `GP0(0xE1)` word are the
///   semi-transparency equation. `2` is `B - F` (the wash darkens), `1` is
///   `B + F` (it brightens).
/// - `packed` (`a2`) is a **GP0 colour word** - red in bits 0..7, green in
///   8..15, blue in 16..23, masked to 24 bits and OR-ed under the `0x2B`
///   command byte at `0x80024F54`. That is the opposite channel order from
///   the `0xRRGGBB` every other kernel here takes, which is exactly why the
///   swap lives in this one function: a host that forwarded the word as-is
///   would draw every fade in its complement and nothing would look wrong
///   on a grey ramp.
///
/// Both hosts composite the pool's pushes through this. A host that
/// hand-rolled the quad would have three independent chances to get it
/// backwards (the argument order, the ABR/OT split, the channel order), and
/// a grey fade - which is what a scene entry ramps - hides the third.
pub fn screen_effect_push_prim(layer: i16, blend: i16, packed: u32) -> ScreenPrim {
    let (r, g, b) = (packed & 0xFF, (packed >> 8) & 0xFF, (packed >> 16) & 0xFF);
    fade_prim(
        (r << 16) | (g << 8) | b,
        (blend & 3) as u8,
        layer.max(0) as u32,
    )
}

/// Every screen-effect push of one frame, as primitives - the plural
/// [`screen_effect_push_prim`] both hosts call with the pool's own
/// `(layer, blend, packed)` triples
/// (`legaia_engine_core::world::World::screen_tint_push_args`).
///
/// Taking the triples rather than a host-built list is the point: the two
/// arguments that decide what a wash looks like are both small integers of
/// the same type, so a host assembling the call itself can swap them and
/// still compile.
pub fn screen_effect_push_prims(pushes: &[(i16, i16, u32)]) -> Vec<ScreenPrim> {
    pushes
        .iter()
        .map(|&(layer, blend, packed)| screen_effect_push_prim(layer, blend, packed))
        .collect()
}

/// OT bucket every MES text glyph is linked at: the glyph renderer
/// `FUN_80036888` adds each sprite and its draw-mode packet at
/// `*(0x1F8003F4) + 4` (`0x80036B88..0x80036B98`), and the opening crawl
/// roller `FUN_80037174` - which draws its lines through that renderer - adds
/// its clip-window packets at the same `+4` (`0x800374C8..0x800374D4`).
///
/// The table is cleared with `ClearOTagR` and drawn from its last entry, so a
/// lower bucket draws **later**, on top. A screen-effect push
/// ([`screen_effect_push_prim`]) linked at bucket `0` therefore washes over
/// the text; one at bucket `2` or deeper draws under it.
pub const TEXT_OT_BUCKET: i16 = 1;

/// Whether a screen-effect push at `layer` draws over the text layer - the
/// one bucket in front of [`TEXT_OT_BUCKET`] (the routine floors a negative
/// layer to `0`).
///
/// A push that shares the text's own bucket is ordered by `AddPrim`
/// sequence; it is kept under the text, so this is `true` for bucket `0`
/// only. The one such tie a capture has read is the field's entry fade over
/// the place-name plate, where the fade covers the glyphs
/// (`engine-screens::screen_layers` makes that exception).
pub const fn push_covers_text(layer: i16) -> bool {
    layer < TEXT_OT_BUCKET
}

/// A frame's screen-effect pushes split at the text layer: `(under, over)`.
/// A host that composites its text on a separate layer above the scene draws
/// `under` beneath that layer and `over` above it; both lists keep the
/// pool's order.
pub fn screen_effect_push_prims_split(
    pushes: &[(i16, i16, u32)],
) -> (Vec<ScreenPrim>, Vec<ScreenPrim>) {
    let (over, under): (Vec<_>, Vec<_>) = pushes
        .iter()
        .copied()
        .partition(|&(layer, _, _)| push_covers_text(layer));
    (
        screen_effect_push_prims(&under),
        screen_effect_push_prims(&over),
    )
}

/// The pushes that wash over the text layer, as `(abr, [r, g, b])` - the
/// form a host applies to a text layer it cannot draw a primitive over (the
/// browser play page's 2D overlay canvas sits above its GL canvas, so it
/// applies the wash to that canvas's own pixels instead). Channel order is
/// resolved here exactly as [`screen_effect_push_prim`] resolves it.
pub fn text_layer_washes(pushes: &[(i16, i16, u32)]) -> Vec<(u8, [u8; 3])> {
    pushes
        .iter()
        .filter(|&&(layer, _, _)| push_covers_text(layer))
        .map(|&(_, blend, packed)| {
            (
                (blend & 3) as u8,
                [
                    (packed & 0xFF) as u8,
                    ((packed >> 8) & 0xFF) as u8,
                    ((packed >> 16) & 0xFF) as u8,
                ],
            )
        })
        .collect()
}

/// One channel of a text pixel under a [`text_layer_washes`] entry: the PSX
/// semi-transparency equations `0` `(B + F) / 2`, `1` `B + F`, `2` `B - F`,
/// `3` `B + F / 4`, saturated.
pub fn wash_channel(abr: u8, b: u8, f: u8) -> u8 {
    let (b, f) = (i32::from(b), i32::from(f));
    let v = match abr & 3 {
        0 => (b + f) / 2,
        1 => b + f,
        2 => b - f,
        _ => b + f / 4,
    };
    v.clamp(0, 255) as u8
}

/// OT bucket the cinematic bar emitter links its two quads at - retail's
/// literal `*(0x1F8003F4) + 8`, i.e. eight buckets in front of the scene's
/// own base, which is what puts the bars over everything.
pub const CINEMATIC_BAR_OT: u32 = 8;

/// The two black bars of the field overlay's cinematic wipe, as screen
/// primitives.
///
/// REF: FUN_801DD784 (`0x801DD8F8..0x801DD9B4`) - two `POLY_F4` (`GP0 0x28`)
/// packets whose colour bytes are zeroed after the immediate is stored, so
/// the fill is black; the envelope that feeds `bar` is
/// [`legaia_engine_field::field_actor_timers::ShutterBars`].
///
/// **Both hosts call this.** The bars are the one draw a cinematic beat is
/// made of, so a host that hand-rolls the two rects is how one of them ends
/// up wiping to black while the other plays the beat in the clear.
///
/// `bar` of `0` (or less) draws nothing, which is what an idle envelope and a
/// retired one both report. `screen_h` is the stage bottom the lower bar sits
/// flush with; retail's literal is `0xE0` and the engine's overlay stage is
/// [`PSX_DISPLAY_H`].
pub fn cinematic_bar_prims(bar: i16, screen_h: i16) -> Vec<ScreenPrim> {
    if bar <= 0 {
        return Vec::new();
    }
    crate::shutter_bars::shutter_bar_rects(bar, screen_h)
        .into_iter()
        .map(|r| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(r.x0, r.y0), (r.x1, r.y0), (r.x0, r.y1), (r.x1, r.y1)],
                color: [0, 0, 0, 0xFF],
                gouraud: None,
                semi_transparent: false,
                abr_mode: 0,
                ot_index: CINEMATIC_BAR_OT,
                depth: None,
            })
        })
        .collect()
}

/// The screen frame field-VM op `43 0D` / `43 0F` spawns (template
/// `0x801F2870`, tick `FUN_801DD9D4`): eight opaque `POLY_F4` packets
/// (`GP0 0x28`, colour bytes from the actor's `+0xB8` / `+0xBA` / `+0xBC`)
/// built off the width `w = +0x72` - the top band `y -4 .. w-4`, the bottom
/// band from `0xE0 - w`, the side bands between them `w` wide, and an 8-unit
/// bevel at each inner corner (`0x801DDA90..0x801DDBC4`, one jump-table case
/// per packet) - each into OT entry `+0x50` (`FUN_8003D2C4` at
/// `0x801DDBE0`). Retail's `0x140` / `0xE0` literals are the stage `w` / `h`
/// here.
///
/// **Both hosts call this** through `engine-screens`' screen layers.
pub fn screen_frame_prims(
    width: i16,
    rgb: [u8; 3],
    ot_index: u32,
    stage_w: i16,
    stage_h: i16,
) -> Vec<ScreenPrim> {
    let w = width;
    let (s1, s3, s0, s5) = (w - 4, stage_w - w, stage_h - w, stage_w);
    let quads: [[(i16, i16); 4]; 8] = [
        [(0, -4), (s5, -4), (0, s1), (s5, s1)],
        [(0, s0), (s5, s0), (0, stage_h), (s5, stage_h)],
        [(0, s1), (w, s1), (0, s0), (w, s0)],
        [(s3, s1), (s5, s1), (s3, s0), (s5, s0)],
        [(w, s1), (w, s1), (w, s1 + 8), (w + 8, s1)],
        [(s3, s1), (s3, s1), (s3 - 8, s1), (s3, s1 + 8)],
        [(w, s0 - 8), (w + 8, s0), (w, s0), (w, s0)],
        [(s3 - 8, s0), (s3, s0 - 8), (s3, s0), (s3, s0)],
    ];
    quads
        .into_iter()
        .map(|xy| {
            ScreenPrim::Flat(FlatQuad {
                xy,
                color: [rgb[0], rgb[1], rgb[2], 0xFF],
                gouraud: None,
                semi_transparent: false,
                abr_mode: 0,
                ot_index,
                depth: None,
            })
        })
        .collect()
}

/// The full-screen quad the **fade actor** draws for a live screen fade -
/// `FUN_80025000`'s per-frame `FUN_80024EE4(layer, kind, rgb)` call, the
/// same emitter the intro styles go through ([`fade_prim`]). The template's
/// **kind** word is the emitter's second argument, and the emitter folds
/// that argument into the draw-mode packet's ABR bits (`sll a3,a1,0x5; ori
/// a3,a3,0xe` at `0x80024FB0`, `see ghidra/scripts/funcs/80024ee4.txt`), so
/// the kind IS the blend: kind `2` is `B - F`, and the battle-end / escape
/// template (kind `2`, black -> white) fades the scene to **black** as its
/// ramp rises - not to white. `layer` is the first argument, the OT bucket
/// (the template's trailing id word).
///
/// Both hosts push this into their screen-overlay pass while
/// `World::presentation.fade` is live; a host that hand-rolls the quad is how the
/// blend mode gets lost.
// REF: FUN_80024EE4, FUN_80025000
pub fn screen_fade_prim(rgb: [u8; 3], kind: u8, layer: u8) -> ScreenPrim {
    let packed = (u32::from(rgb[0]) << 16) | (u32::from(rgb[1]) << 8) | u32::from(rgb[2]);
    fade_prim(packed, kind & 3, u32::from(layer))
}

/// Carry a primitive authored in the 320-wide display space onto a display
/// `display_w` wide: its x corners scale by `display_w / 320`, so a
/// full-screen quad still covers the screen. The one wider display retail
/// runs a frame of screen primitives in is the slot machine's 640-wide mode
/// (`FUN_8001DAF8(0x280)`); a width of `320` or less leaves the primitive as
/// it is.
pub fn scale_display_x(p: &mut ScreenPrim, display_w: u32) {
    let k = (display_w / PSX_DISPLAY_W as u32).max(1) as i16;
    if k == 1 {
        return;
    }
    let xy = match p {
        ScreenPrim::Textured(q) => &mut q.xy,
        ScreenPrim::Flat(q) => &mut q.xy,
    };
    for c in xy.iter_mut() {
        c.0 = c.0.saturating_mul(k);
    }
}

/// Return the draw order (indices into `prims`) that reproduces the retail
/// ordering-table walk: farthest OT bucket first, LIFO within a bucket.
///
/// Ties on `ot_index` resolve to **descending** submission order
/// (later-submitted draws first), matching `AddPrim`'s prepend-into-bucket +
/// `DrawOTag`'s head-first walk.
pub fn order_primitives(prims: &[ScreenPrim]) -> Vec<usize> {
    let mut order: Vec<usize> = (0..prims.len()).collect();
    order.sort_by(|&a, &b| {
        prims[b]
            .ot_index()
            .cmp(&prims[a].ot_index())
            .then(b.cmp(&a))
    });
    order
}

/// A CPU-side vertex matching the screen-overlay pipeline's vertex layout.
/// `pos` is NDC, `uv` texel coordinates (float, truncated in the shader),
/// `cba_tsb` the CLUT/texpage words (flat-interpolated), `color` the
/// **per-vertex** modulation (textured: a `/128` factor; flat: a `/255`
/// colour), and `flags` bit 0 = textured. The shader interpolates `color`,
/// which is what makes a `POLY_GT4` gradient work; a flat `POLY_FT4` writes
/// the same value to all four corners.
///
/// The layout is `repr(C)` and `Pod` because both hosts read it as bytes: the
/// native renderer maps it straight into a wgpu vertex buffer, and the browser
/// play page reads the same byte stream out of WASM memory into a WebGL2
/// `ARRAY_BUFFER` with [`SCREEN_VERTEX_STRIDE`] and the field offsets below.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, bytemuck::Pod, bytemuck::Zeroable)]
pub struct ScreenVertex {
    pub pos: [f32; 2],
    pub uv: [f32; 2],
    pub cba_tsb: [u32; 2],
    pub color: [f32; 4],
    pub flags: u32,
    /// Scene depth ([`CornerDepth`]'s convention), read only when `flags`
    /// carries [`FLAG_DEPTH_TESTED`]. `0` otherwise.
    pub depth: f32,
}

/// Whether the PCSX-Redux instrument walks a quad of these vertex `flags`
/// whole, along its outline: a flat textured one (`drawPoly4TEx4` /
/// `drawPoly4TEx8`; a Gouraud one splits).
pub fn walks_whole(flags: u32) -> bool {
    flags & (FLAG_TEXTURED | FLAG_GOURAUD | FLAG_PCSX_BLEND) == FLAG_TEXTURED | FLAG_PCSX_BLEND
}

/// One quad's packet as its four corners share it, for PSX mode on the native
/// target: the fragment runs the GPU's integer interpolation over it, where the
/// host's float varyings land a hair either side of a texel or colour step the
/// packet puts exactly on a pixel. A cast backdrop drawn as one-line strips
/// at one texel a pixel read whole rows a texel off that way.
#[repr(C)]
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, bytemuck::Pod, bytemuck::Zeroable)]
pub struct QuadPacket {
    /// Screen columns and rows, whole stage pixels, packet order.
    pub x: [i16; 4],
    pub y: [i16; 4],
    pub u: [u8; 4],
    pub v: [u8; 4],
    /// The corner colour bytes, by channel.
    pub r: [u8; 4],
    pub g: [u8; 4],
    pub b: [u8; 4],
    /// `4` for a whole packet, `0` for a quad with none (a corner the
    /// widened view put between pixels): the host's interpolation stands.
    /// [`PACKET_TEXEL_BOX`] and [`PACKET_TEXEL_CLAMP`] carry only the texels a
    /// clean frame's quad may read ([`texel_bounds`]).
    pub n: u32,
}

/// A [`QuadPacket::n`] of texel bounds alone, on a stage magnified by an odd
/// fraction: the fragment stays inside them and box-filters between them.
pub const PACKET_TEXEL_BOX: u32 = 5;
/// A [`QuadPacket::n`] of texel bounds alone: the fragment stays inside them.
pub const PACKET_TEXEL_CLAMP: u32 = 6;

/// The first and last texels a textured quad draws, as a packet of kind `n`
/// whose `u` and `v` open with them; an empty packet for an untextured one.
///
/// A corner is a whole stage pixel, so at a stage scale such as 4.5 (a window
/// 1080 lines high) every other one stands on a pixel centre. The fill rule
/// gives that pixel to the quad and its texel coordinate is the corner's own,
/// which the interpolation rounds to either side: the texel before the first
/// is the sprite packed beside this one. A fog sheet read the row above its
/// wisp cell there, a bright line along the sheet's edge. Whole scales have no
/// centre on a corner.
pub fn texel_bounds(quad: &[ScreenVertex], n: u32) -> QuadPacket {
    let mut p = QuadPacket::default();
    if quad.first().is_none_or(|v| v.flags & FLAG_TEXTURED == 0) {
        return p;
    }
    let span = |axis: usize| {
        let (lo, hi) = quad.iter().fold((f32::MAX, f32::MIN), |(lo, hi), v| {
            (lo.min(v.uv[axis]), hi.max(v.uv[axis]))
        });
        let byte = |v: f32| v.clamp(0.0, 255.0) as u8;
        [byte(lo.floor()), byte((hi.ceil() - 1.0).max(lo.floor()))]
    };
    p.u[..2].copy_from_slice(&span(0));
    p.v[..2].copy_from_slice(&span(1));
    p.n = n;
    p
}

/// Byte stride of a [`QuadPacket`].
pub const QUAD_PACKET_STRIDE: u64 = std::mem::size_of::<QuadPacket>() as u64;

/// The packet of one built quad (four vertices in packet order, ahead of any
/// host's pixel-centre move) on a `w x h` stage.
pub fn quad_packet(quad: &[ScreenVertex], w: u32, h: u32) -> QuadPacket {
    let mut out = QuadPacket::default();
    let [a, b, c, d] = quad else {
        return out;
    };
    let one = if a.flags & FLAG_TEXTURED != 0 {
        128.0
    } else {
        255.0
    };
    for (i, q) in [a, b, c, d].into_iter().enumerate() {
        let x = (q.pos[0] + 1.0) * 0.5 * w as f32;
        let y = (1.0 - q.pos[1]) * 0.5 * h as f32;
        if (x - x.round()).abs() > 0.01 || (y - y.round()).abs() > 0.01 {
            return QuadPacket::default();
        }
        out.x[i] = x.round() as i16;
        out.y[i] = y.round() as i16;
        out.u[i] = q.uv[0] as u8;
        out.v[i] = q.uv[1] as u8;
        let byte = |c: f32| (c * one).round().clamp(0.0, 255.0) as u8;
        out.r[i] = byte(q.color[0]);
        out.g[i] = byte(q.color[1]);
        out.b[i] = byte(q.color[2]);
    }
    out.n = 4;
    out
}

/// Byte stride of [`ScreenVertex`] in a host vertex buffer.
pub const SCREEN_VERTEX_STRIDE: u64 = std::mem::size_of::<ScreenVertex>() as u64;

/// Byte offset of [`ScreenVertex::pos`] within the vertex.
pub const SCREEN_VERTEX_OFF_POS: u64 = 0;
/// Byte offset of [`ScreenVertex::uv`].
pub const SCREEN_VERTEX_OFF_UV: u64 = 8;
/// Byte offset of [`ScreenVertex::cba_tsb`].
pub const SCREEN_VERTEX_OFF_CBA_TSB: u64 = 16;
/// Byte offset of [`ScreenVertex::color`].
pub const SCREEN_VERTEX_OFF_COLOR: u64 = 24;
/// Byte offset of [`ScreenVertex::flags`].
pub const SCREEN_VERTEX_OFF_FLAGS: u64 = 40;
/// Byte offset of [`ScreenVertex::depth`].
pub const SCREEN_VERTEX_OFF_DEPTH: u64 = 44;

/// `flags` bit set when a [`ScreenVertex`] belongs to a textured quad.
pub const FLAG_TEXTURED: u32 = 1;
/// `flags` bit set when a [`ScreenVertex`] is **depth-tested** against the
/// scene: its [`ScreenVertex::depth`] is the corner's scene depth. Without
/// it a host places the vertex at its near plane, so it passes the test
/// against any scene depth - every retail screen-space emitter's behaviour,
/// unchanged. Both hosts run the whole pass with the test armed (compare
/// "nearer or equal", no depth write); this bit is the only thing that
/// makes a quad take part.
pub const FLAG_DEPTH_TESTED: u32 = 2;
/// `flags` bit set on a quad drawn with per-corner colours (a `POLY_GT4` or
/// an untextured `POLY_G4`). The GPU dithers a Gouraud primitive's shading
/// and writes a flat one undithered, so PSX mode's dither reads it. A
/// textured one the GPU also splits into two triangles where a flat
/// `POLY_FT4` can be walked whole, which only an emulator's texel rule tells
/// apart (`PsxTexelRule::PcsxRedux` in `engine-render`).
pub const FLAG_GOURAUD: u32 = 4;
/// `flags` bit set on a flat textured quad linked behind the 2D chrome
/// (bucket [`CHROME_OT_BUCKETS`] and up): a `POLY_FT4` drawn while the draw
/// mode's dither is up. The console dithers every texture-blended polygon,
/// flat or Gouraud, so PSX mode's console rule reads it; the chrome's own
/// draw-mode packets lower the bit ahead of buckets `0` and `1`.
pub const FLAG_BLENDED_POLY: u32 = 8;
/// A [`ScreenQuad::tpage`] bit a flat textured quad in a chrome bucket carries
/// when its packet is drawn ahead of the chrome's first draw-mode packet, with
/// the frame's dither still up: bit `9`, the draw-mode word's own dither bit,
/// which a polygon's texture-page attribute leaves unused. The battle popup's
/// digits are the case: `FUN_801DF6B8` links them at `ot + 4` after the HUD,
/// so they head bucket `1` and draw before the HUD's `0xE100001E`. Such a
/// quad takes [`FLAG_BLENDED_POLY`] as one behind the chrome does; the bit
/// never reaches a vertex.
pub const TPAGE_DITHER_UP: u16 = 1 << 9;
/// A [`FlatQuad::abr_mode`] bit on a semi-transparent Gouraud quad whose own
/// draw-mode packet leaves the dither bit clear: the pause wipe's bands
/// (`0xE100005E`, `FUN_8003479C`) and the Baka cabinet's gradient wipe
/// (`0xE1000046`, `FUN_801D6480`). The other blended Gouraud fills on record
/// raise it.
pub const ABR_DITHER_DOWN: u8 = 4;
/// The ordering-table buckets the 2D chrome links in, behind a draw-mode
/// packet that lowers the dither bit: retail's `0` and `1`, and the one the
/// port stands a window box in to keep it behind its own words.
pub const CHROME_OT_BUCKETS: u32 = 3;
/// `flags` bit set on a Gouraud quad linked with the 2D chrome: drawn behind
/// that packet, so neither dither table reaches it (the slot machine's rules
/// page fills its window with `POLY_GT4` tiles in bucket `1`, behind
/// `0xE100001E`).
pub const FLAG_CHROME: u32 = 16;
/// `flags` bit PSX mode stamps on every vertex: the blend passes run the
/// GPU's 5-bit arithmetic ([`psx_rule_flags`]).
pub const FLAG_PSX_BLEND: u32 = 0x100;
/// `flags` bit for the PCSX-Redux instrument's blend rule (that emulator's
/// software GPU, an instrument for its captures).
pub const FLAG_PCSX_BLEND: u32 = 0x200;
/// `flags` bit for the PCSX-Redux instrument's dither table (offsets `0..7`).
pub const FLAG_PCSX_DITHER: u32 = 0x400;
/// `flags` bit for the console's dither table (offsets `-4..3`): a
/// [`FLAG_GOURAUD`] quad's opaque write takes it.
pub const FLAG_CONSOLE_DITHER: u32 = 0x800;
/// `flags` bit on a quad linked at or nearer than a draw-mode packet that
/// lowered the dither bit part of the way down the table
/// ([`DitherCut`]): neither dither table reaches it, whatever PSX mode's rule
/// stamps ([`stamp_rule_flags`]).
pub const FLAG_UNDITHERED: u32 = 0x1000;

/// `flags` bit set when a quad's vertices stand on its packet's box, for the
/// fragment to keep the pixels the PCSX-Redux walk fills ([`walks_whole`]).
pub const FLAG_WALK_BOXED: u32 = 0x2000;

/// `flags` bit set when each half of a quad the PCSX-Redux instrument splits
/// covers its packet's box on its own, for the fragment to keep the pixels
/// that half's walk fills. A shared edge standing on a whole column opens its
/// span there under the emulator's truncated slope, a pixel ahead of the host's
/// fill rule, and a folded quad's halves overlap.
pub const FLAG_HALVES_BOXED: u32 = 0x4000;

/// The nearest-drawn stretch of a frame's ordering table that a draw-mode
/// packet with the dither bit down leaves undithered: every entry from `0`
/// through `through`. Such a packet links at the head of its entry, so the
/// entry's own primitives draw after it, and nothing nearer sets the bit
/// again. A frame with none passes `None` to the builders.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DitherCut {
    /// The farthest entry drawn undithered.
    pub through: u32,
}

impl DitherCut {
    /// Whether a primitive linked at entry `ot` draws undithered.
    pub fn covers(cut: Option<Self>, ot: u32) -> bool {
        cut.is_some_and(|c| ot <= c.through)
    }
}

/// `rule` (a [`psx_rule_flags`] word) as it stands on one vertex: without
/// either dither bit on a [`FLAG_UNDITHERED`] quad.
pub fn stamp_rule_flags(flags: u32, rule: u32) -> u32 {
    if flags & FLAG_UNDITHERED != 0 {
        flags | (rule & !(FLAG_CONSOLE_DITHER | FLAG_PCSX_DITHER))
    } else {
        flags | rule
    }
}

/// A packet coordinate as the GPU reads it: a signed 11-bit field, so
/// `-1026` draws at `1022`.
pub fn gpu_vertex_field(v: i16) -> i16 {
    ((i32::from(v) + 1024).rem_euclid(2048) - 1024) as i16
}

/// Whether the GPU draws a quad on these (wrapped) corners. The console
/// skips a triangle wider than `1023` or taller than `511`; taken here for
/// the quad whole. The PCSX-Redux software GPU (`redux`) measures a corner
/// pair only from a negative corner, and for the first and last corner only
/// where both are negative on `x` (`SoftRenderer::checkCoord4`, the rule
/// `engine-render`'s `pcsx_quad_rejected` carries for the scene), so a quad
/// the wrap stretched across the screen can be drawn there.
pub fn gpu_draws_quad(q: [(i16, i16); 4], redux: bool) -> bool {
    let axis = |k: usize| -> [i32; 4] { q.map(|p| i32::from(if k == 0 { p.0 } else { p.1 })) };
    if redux {
        let [x0, x1, x2, x3] = axis(0);
        let past = |a: i32, b: i32, c: i32, lim: i32| a < 0 && (b - a > lim || c - a > lim);
        if (past(x0, x1, x2, 1024) && past(x3, x1, x2, 1024))
            || (x1 < 0 && (x0 - x1 > 1024 || x2 - x1 > 1024 || x3 - x1 > 1024))
            || (x2 < 0 && (x0 - x2 > 1024 || x1 - x2 > 1024 || x3 - x2 > 1024))
        {
            return false;
        }
        let [y0, y1, y2, y3] = axis(1);
        return !(past(y0, y1, y2, 512)
            || (y1 < 0 && (y0 - y1 > 512 || y2 - y1 > 512 || y3 - y1 > 512))
            || (y2 < 0 && (y0 - y2 > 512 || y1 - y2 > 512 || y3 - y2 > 512))
            || past(y3, y1, y2, 512));
    }
    [(0, 1023), (1, 511)].into_iter().all(|(k, lim)| {
        let p = axis(k);
        [[p[0], p[1], p[2]], [p[1], p[2], p[3]]]
            .iter()
            .all(|t| t.iter().max().unwrap() - t.iter().min().unwrap() <= lim)
    })
}

/// The frame's screen packets as the GPU takes them: a coordinate outside the
/// signed 11-bit field is wrapped onto it ([`gpu_vertex_field`]), and every
/// quad is then drawn or skipped by the rule the frame is drawn under
/// ([`gpu_draws_quad`]). Retail's emitters store whole
/// halfwords, so a point the projector clamped to `-1024` and a builder
/// then offset (Theeder's beam core glow, `x - 2`) reaches the GPU on the
/// far side of the screen. A quad inside the field can be past the size limit
/// too: Turning Laser's glow runs from `(183, 130)` to `(-1024, 1023)`. PSX
/// mode only: the clean frame keeps the geometry the emitter meant.
pub fn gpu_wrap_packets(prims: &mut Vec<ScreenPrim>, redux: bool) {
    prims.retain_mut(|p| {
        let xy = match p {
            ScreenPrim::Flat(q) => &mut q.xy,
            ScreenPrim::Textured(q) => &mut q.xy,
        };
        *xy = xy.map(|(x, y)| (gpu_vertex_field(x), gpu_vertex_field(y)));
        gpu_draws_quad(*xy, redux)
    });
}

/// The semi-transparency rule PSX mode runs, as a host knows it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PsxScreenRule {
    /// PSX mode off: no rule bit, every quad drawn as the host's clean path.
    Off,
    /// The console's 5-bit arithmetic and dither table.
    Gpu,
    /// The PCSX-Redux software GPU's (an instrument for that emulator's
    /// captures, the native target's `PsxTexelRule::PcsxRedux`).
    PcsxRedux,
}

/// The rule bits PSX mode stamps on every screen vertex, one decision both
/// hosts read: the native renderer's overlay staging and the play page's
/// screen-prim stream ([`OverlayGeometry::vertex_bytes_with_flags`]). The
/// dither bit stands only with the draw mode's dither up (`dither`, the
/// game's dither word): the GPU dithers a Gouraud quad's shading as it writes
/// it, and a flat quad never ([`dithers_opaque_write`]).
pub fn psx_rule_flags(rule: PsxScreenRule, dither: bool) -> u32 {
    match (rule, dither) {
        (PsxScreenRule::Off, _) => 0,
        (PsxScreenRule::Gpu, true) => FLAG_PSX_BLEND | FLAG_CONSOLE_DITHER,
        (PsxScreenRule::Gpu, false) => FLAG_PSX_BLEND,
        (PsxScreenRule::PcsxRedux, true) => FLAG_PSX_BLEND | FLAG_PCSX_BLEND | FLAG_PCSX_DITHER,
        (PsxScreenRule::PcsxRedux, false) => FLAG_PSX_BLEND | FLAG_PCSX_BLEND,
    }
}

/// A Gouraud quad's `flags` in ordering-table bucket `ot_index`.
fn gouraud_flags(ot_index: u32) -> u32 {
    if ot_index < CHROME_OT_BUCKETS {
        FLAG_GOURAUD | FLAG_CHROME
    } else {
        FLAG_GOURAUD
    }
}

/// Whether a vertex's opaque write takes the ordered dither: a Gouraud quad
/// (`POLY_G4` / `POLY_GT4`) behind the 2D chrome under either dither table,
/// and under the console's a flat textured one too ([`FLAG_BLENDED_POLY`]).
/// The shaders on both hosts (`opaque_out` natively, `opaqueOut` on the page)
/// test the same bits.
pub fn dithers_opaque_write(flags: u32) -> bool {
    flags & (FLAG_GOURAUD | FLAG_CHROME) == FLAG_GOURAUD
        && flags & (FLAG_CONSOLE_DITHER | FLAG_PCSX_DITHER) != 0
        || flags & FLAG_BLENDED_POLY != 0 && flags & FLAG_CONSOLE_DITHER != 0
}

/// One contiguous run of quads sharing a [`BlendClass`], expressed as an
/// index-buffer range. A host binds the run's pipeline / blend state once and
/// issues a single indexed draw over `index_start..index_start + index_count`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DrawRun {
    pub class: BlendClass,
    pub index_start: u32,
    pub index_count: u32,
}

/// The CPU-built geometry for one screen-overlay frame: a flat NDC vertex
/// buffer, a triangle index buffer, and the ordered list of draw runs.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct OverlayGeometry {
    pub vertices: Vec<ScreenVertex>,
    pub indices: Vec<u32>,
    pub runs: Vec<DrawRun>,
}

impl OverlayGeometry {
    /// True when there is nothing to draw.
    pub fn is_empty(&self) -> bool {
        self.indices.is_empty()
    }

    /// The vertex stream as raw bytes in the [`ScreenVertex`] layout
    /// ([`SCREEN_VERTEX_STRIDE`] + the `SCREEN_VERTEX_OFF_*` offsets).
    ///
    /// Lives here rather than at the call site so the one crate that owns the
    /// layout is also the one that hands it out as bytes: a host reading the
    /// stream into a GPU buffer never has to name `bytemuck` or restate the
    /// stride.
    pub fn vertex_bytes(&self) -> Vec<u8> {
        bytemuck::cast_slice(&self.vertices).to_vec()
    }

    /// [`Self::vertex_bytes`] with `bits` ORed into every vertex's `flags`:
    /// PSX mode's rule bits ([`psx_rule_flags`]) for a host that stages them
    /// as the stream leaves, not into the cached geometry.
    pub fn vertex_bytes_with_flags(&self, bits: u32) -> Vec<u8> {
        let mut out = self.vertex_bytes();
        if bits != 0 {
            let (stride, off) = (
                SCREEN_VERTEX_STRIDE as usize,
                SCREEN_VERTEX_OFF_FLAGS as usize,
            );
            for v in out.chunks_exact_mut(stride) {
                let f = &mut v[off..off + 4];
                let word = stamp_rule_flags(u32::from_ne_bytes([f[0], f[1], f[2], f[3]]), bits);
                f.copy_from_slice(&word.to_ne_bytes());
            }
        }
        out
    }

    /// The run table flattened for a host that cannot carry the enum across
    /// its boundary: `[class_code, index_start, index_count]` per run, with
    /// `class_code` as [`BlendClass::code`].
    pub fn run_words(&self) -> Vec<u32> {
        let mut out = Vec::with_capacity(self.runs.len() * 3);
        for r in &self.runs {
            out.push(r.class.code());
            out.push(r.index_start);
            out.push(r.index_count);
        }
        out
    }
}

/// [`build_geometry`] for a 3D viewport `widen` times wider than the stage
/// (widescreen, `legaia_engine_camera::widescreen::widen_factor`): the host
/// draws the overlay in the widened viewport, and every primitive keeps its
/// 4:3 place in the centred stage column - its NDC `x` divided by `widen` -
/// except where an untextured primitive is drawn *to the display's edge*,
/// which reaches the widened frame's edge instead ([`reaches_display_edge`]):
/// a fade, a wash, a flash, a screen tint, a backdrop gradient spanning the
/// display, and a fill that runs from a shape out to one edge (the darkness
/// mask round a lantern's lit hole, `FUN_801E3894`'s side fill). The shape
/// itself keeps its stage place. A textured quad stays in the column:
/// stretching its texels would distort them. `widen <= 1` is
/// [`build_geometry`] exactly.
pub fn build_geometry_widened(
    prims: &[ScreenPrim],
    surf_w: u32,
    surf_h: u32,
    widen: f32,
) -> OverlayGeometry {
    build_geometry_widened_cut(prims, surf_w, surf_h, widen, None)
}

/// [`build_geometry_widened`] for a frame whose table lowers the dither bit
/// part of the way down ([`DitherCut`]): the quads it covers carry
/// [`FLAG_UNDITHERED`].
pub fn build_geometry_widened_cut(
    prims: &[ScreenPrim],
    surf_w: u32,
    surf_h: u32,
    widen: f32,
    cut: Option<DitherCut>,
) -> OverlayGeometry {
    if widen <= 1.0 {
        let mut geo = build_geometry_in_order(prims, &order_primitives(prims), surf_w, surf_h, cut);
        batch_runs(&mut geo);
        return geo;
    }
    // A backdrop that repeats across the display (the cast wash's scanline
    // strips) continues its pattern into the margins.
    let extra = (surf_w as f32 * (widen - 1.0) / 2.0).ceil() as i16;
    let extended = crate::cast_colour_wash::scanline_margin_strips(prims, extra, surf_w as i16);
    let prims: &[ScreenPrim] = if extended.is_empty() {
        prims
    } else {
        &[prims, &extended[..]].concat()
    };
    // One ordering-table walk serves the build and the widening.
    let order = order_primitives(prims);
    let mut geo = build_geometry_in_order(prims, &order, surf_w, surf_h, cut);
    let span = surf_w as i32;
    for (k, &pi) in order.iter().enumerate() {
        widen_quad(&mut geo.vertices[k * 4..], &prims[pi], span, widen);
    }
    batch_runs(&mut geo);
    geo
}

/// Place one built quad's four corners (`verts[..4]`) in a viewport `widen`
/// times wider than the stage ([`build_geometry_widened`]).
fn widen_quad(verts: &mut [ScreenVertex], prim: &ScreenPrim, span: i32, widen: f32) {
    let edge = reaches_display_edge(prim, span);
    let xs = prim.corners().map(|c| c.0 as i32);
    for (i, v) in verts.iter_mut().take(4).enumerate() {
        if !edge[i] {
            v.pos[0] /= widen;
        } else if xs[i] <= 0 {
            v.pos[0] = v.pos[0].min(-1.0);
        } else {
            v.pos[0] = v.pos[0].max(1.0);
        }
    }
}

/// Append `prims` to `geo` one run each, in list order: what building each
/// primitive alone with [`build_geometry_widened`] and appending its tail
/// gives, without the build's per-call lists. A host staging primitives it
/// draws one at a time (the scene-sorted ones, [`split_scene_sorted`]) calls
/// it once a frame. `each(k, runs)` receives primitive `k`'s span of
/// `geo.runs`.
pub fn append_geometry_each(
    geo: &mut OverlayGeometry,
    prims: &[ScreenPrim],
    surf_w: u32,
    surf_h: u32,
    widen: f32,
    each: impl FnMut(usize, std::ops::Range<usize>),
) {
    append_geometry_each_cut(geo, prims, surf_w, surf_h, widen, None, each);
}

/// [`append_geometry_each`] under a [`DitherCut`] ([`build_geometry_widened_cut`]).
pub fn append_geometry_each_cut(
    geo: &mut OverlayGeometry,
    prims: &[ScreenPrim],
    surf_w: u32,
    surf_h: u32,
    widen: f32,
    cut: Option<DitherCut>,
    mut each: impl FnMut(usize, std::ops::Range<usize>),
) {
    let (sw, sh) = (surf_w.max(1) as f32, surf_h.max(1) as f32);
    let extra = (surf_w as f32 * (widen - 1.0) / 2.0).ceil() as i16;
    geo.vertices.reserve(prims.len() * 4);
    geo.indices.reserve(prims.len() * 6);
    geo.runs.reserve(prims.len());
    for (k, p) in prims.iter().enumerate() {
        let from = geo.runs.len();
        let one = std::slice::from_ref(p);
        if widen > 1.0
            && !crate::cast_colour_wash::scanline_margin_strips(one, extra, surf_w as i16)
                .is_empty()
        {
            // A wash strip grows margin strips of its own: the full build.
            let tail = build_geometry_widened_cut(one, surf_w, surf_h, widen, cut);
            let (vbase, ibase) = (geo.vertices.len() as u32, geo.indices.len() as u32);
            geo.vertices.extend(tail.vertices);
            geo.indices.extend(tail.indices.iter().map(|i| i + vbase));
            geo.runs.extend(tail.runs.into_iter().map(|mut r| {
                r.index_start += ibase;
                r
            }));
        } else {
            let (vstart, run_start) = (geo.vertices.len(), geo.indices.len() as u32);
            push_prim(&mut geo.vertices, &mut geo.indices, p, sw, sh, cut);
            if widen > 1.0 {
                widen_quad(&mut geo.vertices[vstart..], p, surf_w as i32, widen);
            }
            geo.runs.push(DrawRun {
                class: p.blend_class(),
                index_start: run_start,
                index_count: geo.indices.len() as u32 - run_start,
            });
        }
        each(k, from..geo.runs.len());
    }
}

/// Join each stretch of [`append_geometry_each`]'s primitives that one draw
/// paints alike: neighbours in the list, at one [`ScreenPrim::scene_key`],
/// untextured, of one adding or subtracting blend. Such a blend gives the same
/// pixel in any order, so the stretch is one run at one place in the sort. A
/// rain streak's line walk is some hundred one-pixel quads, and a host that
/// orders every sorted primitive against the others takes the streak as one.
/// So do a scanline wash's strips, which are opaque and share no pixel.
///
/// `spans` holds each primitive's index and runs, the last of `geo.runs` in
/// order; a joined stretch keeps its first primitive's index.
pub fn join_plain_sorted(
    geo: &mut OverlayGeometry,
    prims: &[ScreenPrim],
    spans: &mut Vec<(usize, std::ops::Range<usize>)>,
) {
    let Some(first) = spans.first().map(|(_, r)| r.start) else {
        return;
    };
    let plain = |k: usize| match (&prims[k], prims[k].blend_class()) {
        (ScreenPrim::Flat(_), c @ BlendClass::Semi(1..=3)) => {
            Some((c, prims[k].scene_key()?.to_bits()))
        }
        (p, c) if crate::cast_colour_wash::is_scanline_strip(p) => {
            Some((c, p.scene_key()?.to_bits()))
        }
        _ => None,
    };
    let tail = geo.runs.split_off(first);
    let mut open = None;
    for (k, runs) in std::mem::take(spans) {
        let own = &tail[runs.start - first..runs.end - first];
        let state = plain(k).filter(|_| own.len() == 1);
        if state.is_some()
            && state == open
            && let Some(last) = geo.runs.last_mut()
            && last.index_start + last.index_count == own[0].index_start
        {
            last.index_count += own[0].index_count;
            continue;
        }
        open = state;
        let from = geo.runs.len();
        geo.runs.extend_from_slice(own);
        spans.push((k, from..geo.runs.len()));
    }
}

/// Which of an untextured primitive's corners are drawn to the display's
/// edge, so a widened view carries them to its own edge
/// ([`build_geometry_widened`]): the edge corners of an upright-sided quad
/// spanning the whole display width (`0` to `319` or `320`), and otherwise a
/// side standing exactly on column `0` or column `span` - the clamp a fill
/// runs out to - of a quad in one flat colour. A
/// projected shape's corner lands on those columns only by chance, so moving
/// geometry, and any shaded quad that is not full-width, keeps its place; a
/// depth-tagged primitive (a scene marker, not an overlay) and every
/// textured one keep theirs (a repeating textured backdrop continues its
/// pattern instead: `cast_colour_wash::scanline_margin_strips`).
pub fn reaches_display_edge(p: &ScreenPrim, span: i32) -> [bool; 4] {
    let ScreenPrim::Flat(q) = p else {
        return [false; 4];
    };
    let xs = q.xy.map(|c| i32::from(c.0));
    // Retail spans the display as `0..=319` as often as `0..=320` (the cast
    // wash's bands end at `0x13F`).
    let (lo, hi) = (xs.into_iter().min().unwrap(), xs.into_iter().max().unwrap());
    if lo <= 0 && hi >= span - 1 {
        // A wash has upright sides: every corner on its left or right edge.
        // A shape that happens to be wider than the display (a light pool's
        // ring segment close to the camera) does not, and keeps its place.
        if xs.iter().all(|&x| x == lo || x == hi) {
            return xs.map(|x| x <= 0 || x >= span - 1);
        }
    }
    if q.depth.is_some() {
        return [false; 4];
    }
    // A fill run out to one edge is one flat colour (`FUN_801E3894`'s side
    // fill is a `POLY_F4` in colour B). A shaded primitive is a shape: the
    // attached light's fan (`FUN_801E3658`, a `POLY_G3` whose apex is the
    // light's centre) and ring (`FUN_801E3764`) touch column `0` whenever the
    // light stands on it, and carried to the widened edge they drew long
    // wedges out of the light.
    let corners = q.gouraud.unwrap_or([q.color; 4]);
    if corners.iter().any(|c| c[..3] != corners[0][..3]) {
        return [false; 4];
    }
    // The fill's whole side stands on the edge; one corner there is a shape
    // passing by.
    let on = |edge: i32| {
        let on = xs.map(|x| x == edge);
        match on.iter().filter(|&&c| c).count() {
            0 | 1 => [false; 4],
            2 => on,
            // The shape's rim stands on the edge column as well: only the
            // fill's outer side, its last two corners (`FUN_801E3894` packs
            // the rim first), goes out. With a rim corner carried along the
            // fill shrank to a triangle, and `jiji`'s lit hole, its rim on
            // column `320`, left the margin's scenery bare of the darkness.
            _ => [false, false, on[2], on[3]],
        }
    };
    let (left, right) = (on(0), on(span));
    std::array::from_fn(|i| left[i] || right[i])
}

fn to_ndc(x: i16, y: i16, surf_w: f32, surf_h: f32) -> [f32; 2] {
    [
        (x as f32 / surf_w) * 2.0 - 1.0,
        1.0 - (y as f32 / surf_h) * 2.0,
    ]
}

/// Emit the four vertices of one quad (retail `v0..v3` order) into `verts`
/// and its two triangles into `idx`. `color` is per-corner, so one flat
/// `POLY_FT4` colour is passed as four copies and a `POLY_GT4` gradient as
/// four distinct entries.
#[allow(clippy::too_many_arguments)]
fn push_quad(
    verts: &mut Vec<ScreenVertex>,
    idx: &mut Vec<u32>,
    xy: [(i16, i16); 4],
    uv: [(u8, u8); 4],
    cba_tsb: [u32; 2],
    color: [[f32; 4]; 4],
    flags: u32,
    depth: Option<CornerDepth>,
    surf_w: f32,
    surf_h: f32,
) {
    let base = verts.len() as u32;
    let (flags, depth) = match depth {
        Some(d) => (flags | FLAG_DEPTH_TESTED, d.get()),
        None => (flags, [0.0; 4]),
    };
    for c in 0..4 {
        verts.push(ScreenVertex {
            pos: to_ndc(xy[c].0, xy[c].1, surf_w, surf_h),
            uv: [uv[c].0 as f32, uv[c].1 as f32],
            cba_tsb,
            color: color[c],
            flags,
            depth: depth[c],
        });
    }
    // POLY_FT4 = two triangles (v0,v1,v2) + (v1,v2,v3). Cull is disabled in
    // both hosts' pipelines so winding is irrelevant.
    idx.extend_from_slice(&[base, base + 1, base + 2, base + 1, base + 2, base + 3]);
}

/// Convert a 24-bit `0x00RRGGBB` modulation colour into the per-vertex `/128`
/// factor the textured shader multiplies the sampled texel by. PSX texture
/// modulation is `texel * (colour / 128)`, so the neutral `0x808080` maps to
/// factor `1.0`.
fn tex_mod_factor(color: u32) -> [f32; 4] {
    let r = ((color >> 16) & 0xFF) as f32 / 128.0;
    let g = ((color >> 8) & 0xFF) as f32 / 128.0;
    let b = (color & 0xFF) as f32 / 128.0;
    [r, g, b, 1.0]
}

/// A flat (unshaded, untextured) quad's colour as the PSX GPU draws it: the
/// packet's 24-bit colour truncated to the framebuffer's 5 bits a channel
/// (`c8 >> 3`), since the GPU dithers only shaded and texture-blended
/// polygons, and presented as the 5-bit value (`/ 31`). Alpha passes
/// through.
///
/// Additive screen fades are where it shows: a fade adds whole 5-bit steps
/// to the frame, so a dim one adds less than its byte value says.
/// `vera_summon_mid_cast` composites PROT 0905's white rise (`31`, three
/// steps: `25` presented) over the band's flash-out (`106`, thirteen steps:
/// `107`), both `POLY_F4` `0x2B` at OT bucket `1`; the unquantised pair added
/// `137` where retail's added `132`, and the whole frame sat five levels
/// bright.
pub fn flat_gpu_color(c: [u8; 4]) -> [f32; 4] {
    let ch = |v: u8| f32::from(v >> 3) / 31.0;
    [ch(c[0]), ch(c[1]), ch(c[2]), f32::from(c[3]) / 255.0]
}

/// One channel of the PSX GPU's **texture blend** on a 5-bit texel: the
/// GPU multiplies the texel by the packet colour over `128` and writes the
/// result back at the framebuffer's 5-bit depth, so the fraction is dropped
/// (`(t5 * c8) >> 7`, saturated at `31`). A neutral `0x80` colour is exact;
/// a dim one rounds every faint texel to zero. Both hosts' screen-primitive
/// shaders run this per channel on a textured quad (`psx_texture_blend` in
/// `engine-render`'s `screen_overlay_shader_src`, `psxTextureBlend` in the
/// play page's `FS_SCREEN_PRIM`).
///
/// It is what keeps retail's overworld fog sparse: the sheets are additive
/// (ABR `1`) with a median packet colour near `39` over a wisp whose texels
/// are mostly `1..4` of `31`, so most of each sheet contributes nothing to
/// the frame, where an unquantised blend adds a faint film for every one of
/// a hundred overlapping sheets (`docs/subsystems/field-ambient-fx.md`).
pub fn psx_texture_blend(t5: u8, c8: u8) -> u8 {
    ((u32::from(t5.min(31)) * u32::from(c8)) >> 7).min(31) as u8
}

/// Build one frame's screen-overlay geometry from a primitive list and the
/// **coordinate space the primitives are authored in**. Primitives are drawn
/// in [`order_primitives`] order and coalesced into [`DrawRun`]s of
/// consecutive same-[`BlendClass`] quads.
///
/// `surf_w` / `surf_h` are what a corner of `(surf_w, surf_h)` maps to the
/// bottom-right of the frame; they are *not* the window size. Every retail
/// emitter authors in the [`PSX_DISPLAY_W`] x [`PSX_DISPLAY_H`] display space
/// and clamps against it, so a host passes that pair and the overlay stretches
/// over the whole surface.
///
/// The runs are then merged where the picture allows ([`batch_runs`]): a quad
/// drawn later joins an earlier run of its class when nothing it would move
/// ahead of touches it, so a grid of separate quads (the battle-entry shatter)
/// draws in a handful of runs and every pixel still sees its primitives in
/// ordering-table order.
pub fn build_geometry(prims: &[ScreenPrim], surf_w: u32, surf_h: u32) -> OverlayGeometry {
    let mut geo = build_geometry_ordered(prims, surf_w, surf_h);
    batch_runs(&mut geo);
    geo
}

/// [`build_geometry`] before [`batch_runs`]: quad `k` of the vertex stream is
/// the `k`-th primitive of [`order_primitives`].
pub(crate) fn build_geometry_ordered(
    prims: &[ScreenPrim],
    surf_w: u32,
    surf_h: u32,
) -> OverlayGeometry {
    build_geometry_in_order(prims, &order_primitives(prims), surf_w, surf_h, None)
}

/// Push one primitive's quad onto `verts` / `idx` (the build's per-primitive
/// step, shared by [`build_geometry_in_order`] and [`append_geometry_each`]).
fn push_prim(
    verts: &mut Vec<ScreenVertex>,
    idx: &mut Vec<u32>,
    prim: &ScreenPrim,
    sw: f32,
    sh: f32,
    cut: Option<DitherCut>,
) {
    let from = verts.len();
    match prim {
        ScreenPrim::Textured(q) => push_quad(
            verts,
            idx,
            q.xy,
            q.uv,
            [q.clut as u32, (q.tpage & !TPAGE_DITHER_UP) as u32],
            match q.gouraud {
                Some(c) => std::array::from_fn(|i| tex_mod_factor(c[i])),
                None => [tex_mod_factor(q.color); 4],
            },
            if q.gouraud.is_some() {
                FLAG_TEXTURED | gouraud_flags(q.ot_index)
            } else if q.ot_index >= CHROME_OT_BUCKETS || q.tpage & TPAGE_DITHER_UP != 0 {
                FLAG_TEXTURED | FLAG_BLENDED_POLY
            } else {
                FLAG_TEXTURED
            },
            q.depth,
            sw,
            sh,
        ),
        ScreenPrim::Flat(q) => {
            let corner = |c: [u8; 4]| {
                [
                    c[0] as f32 / 255.0,
                    c[1] as f32 / 255.0,
                    c[2] as f32 / 255.0,
                    c[3] as f32 / 255.0,
                ]
            };
            push_quad(
                verts,
                idx,
                q.xy,
                [(0, 0); 4],
                [0, 0],
                match q.gouraud {
                    Some(g) => std::array::from_fn(|i| corner(g[i])),
                    None => [flat_gpu_color(q.color); 4],
                },
                // A semi-transparent quad with no texture brings a draw mode of
                // its own for the blend, and every Gouraud one on record keeps
                // the dither up there, in the chrome buckets too: the attached
                // lights (`0xE100023E`), the credits' fade bands
                // (`0xE1000255`), the dialog fill. The pause wipe's bands and
                // the Baka cabinet's gradient wipe are the exceptions
                // ([`ABR_DITHER_DOWN`]).
                match (q.gouraud.is_some(), q.semi_transparent) {
                    (false, _) => 0,
                    (true, true) if q.abr_mode & ABR_DITHER_DOWN != 0 => {
                        FLAG_GOURAUD | FLAG_UNDITHERED
                    }
                    (true, true) => FLAG_GOURAUD,
                    (true, false) => gouraud_flags(q.ot_index),
                },
                q.depth,
                sw,
                sh,
            )
        }
    }
    if DitherCut::covers(cut, prim.ot_index()) {
        for v in &mut verts[from..] {
            v.flags |= FLAG_UNDITHERED;
        }
    }
}

/// [`build_geometry_ordered`] over an [`order_primitives`] order the caller
/// already holds.
fn build_geometry_in_order(
    prims: &[ScreenPrim],
    order: &[usize],
    surf_w: u32,
    surf_h: u32,
    cut: Option<DitherCut>,
) -> OverlayGeometry {
    let sw = surf_w.max(1) as f32;
    let sh = surf_h.max(1) as f32;

    let mut verts: Vec<ScreenVertex> = Vec::with_capacity(order.len() * 4);
    let mut idx: Vec<u32> = Vec::with_capacity(order.len() * 6);
    let mut runs: Vec<DrawRun> = Vec::new();

    for &pi in order {
        let class = prims[pi].blend_class();
        let run_start = idx.len() as u32;
        push_prim(&mut verts, &mut idx, &prims[pi], sw, sh, cut);
        let added = idx.len() as u32 - run_start;
        match runs.last_mut() {
            Some(last) if last.class == class => last.index_count += added,
            _ => runs.push(DrawRun {
                class,
                index_start: run_start,
                index_count: added,
            }),
        }
    }

    OverlayGeometry {
        vertices: verts,
        indices: idx,
        runs,
    }
}

/// One staged quad's two triangles in NDC, as its run draws them: the shape
/// [`merge_disjoint_runs`] tests for a shared pixel.
pub type QuadTris = [[f32; 2]; 6];

/// Append `runs` to `out` in order, extending the last run where the picture
/// allows: a run joins it when it is of the same class, starts where it ends
/// in the index buffer, carries its quad's triangles (`runs`' second field,
/// [`run_tris`]), and - semi-transparent - none of them overlaps a triangle
/// already in it. A semi run draws in two passes (STP-clear texels, then the
/// blend), so quads that share no pixel draw the same in one run as in two;
/// opaque quads draw in order within one draw as across several, and so do
/// untextured semi ones (`true` in the third field), which the first pass
/// leaves out: a stretch of those joins with no test. Overlap is
/// the triangles' interiors (a separating axis), so two cells of one drop
/// shadow that only share an edge merge: the rasteriser's fill rule gives
/// each pixel on it to one of them either way. A host drawing primitives
/// staged one run each (the scene-sorted ones, [`append_geometry_each`])
/// draws a stretch of them with one draw per merged run. `chain` is working
/// storage.
pub fn merge_disjoint_runs(
    runs: impl IntoIterator<Item = (DrawRun, Option<QuadTris>, bool)>,
    out: &mut Vec<DrawRun>,
    chain: &mut Vec<QuadTris>,
) {
    let mut open = false;
    let mut plain = false;
    for (r, tris, untextured) in runs {
        if open
            && let Some(t) = tris
            && let Some(last) = out.last_mut()
            && last.class == r.class
            && last.index_start + last.index_count == r.index_start
            && (r.class == BlendClass::Opaque
                || (plain && untextured)
                || !chain.iter().any(|c| quads_meet(c, &t)))
        {
            plain &= untextured;
            last.index_count += r.index_count;
            chain.push(t);
            continue;
        }
        out.push(r);
        chain.clear();
        chain.extend(tris);
        open = tris.is_some();
        plain = untextured;
    }
}

/// The two triangles of a run that draws one quad (six indices), `None` for
/// any other run.
pub fn run_tris(geo: &OverlayGeometry, run: &DrawRun) -> Option<QuadTris> {
    if run.index_count != 6 {
        return None;
    }
    let i = run.index_start as usize;
    let idx = geo.indices.get(i..i + 6)?;
    let mut out = [[0.0; 2]; 6];
    for (o, &v) in out.iter_mut().zip(idx) {
        *o = geo.vertices.get(v as usize)?.pos;
    }
    Some(out)
}

/// Whether a staged quad lies wholly off the clip square, so draws no pixel.
pub fn quad_off_screen(q: &QuadTris) -> bool {
    tri_off_screen(&[q[0], q[1], q[2]]) && tri_off_screen(&[q[3], q[4], q[5]])
}

/// Whether a triangle lies wholly off the clip square (all its corners past
/// one of its edges), so draws no pixel.
fn tri_off_screen(t: &[[f32; 2]; 3]) -> bool {
    (0..2).any(|k| t.iter().all(|v| v[k] >= 1.0) || t.iter().all(|v| v[k] <= -1.0))
}

/// Whether two quads' triangles share interior (touching is not sharing).
fn quads_meet(a: &QuadTris, b: &QuadTris) -> bool {
    let tri = |q: &QuadTris, k: usize| [q[k * 3], q[k * 3 + 1], q[k * 3 + 2]];
    (0..2).any(|i| (0..2).any(|j| tris_meet(&tri(a, i), &tri(b, j))))
}

/// Whether two triangles' interiors meet: no edge normal of either separates
/// them, projections that only touch counting as separated. A triangle wholly
/// off the clip square or of zero area draws no pixel and meets nothing; a
/// corner that is not finite meets everything.
fn tris_meet(a: &[[f32; 2]; 3], b: &[[f32; 2]; 3]) -> bool {
    if a.iter().chain(b).flatten().any(|c| !c.is_finite()) {
        return true;
    }
    // A triangle wholly off the clip square draws no pixel.
    if tri_off_screen(a) || tri_off_screen(b) {
        return false;
    }
    let span = |t: &[[f32; 2]; 3], n: [f32; 2]| {
        t.iter()
            .map(|v| v[0] * n[0] + v[1] * n[1])
            .fold((f32::INFINITY, f32::NEG_INFINITY), |(lo, hi), x| {
                (lo.min(x), hi.max(x))
            })
    };
    for t in [a, b] {
        for i in 0..3 {
            let (p, q) = (t[i], t[(i + 1) % 3]);
            let n = [q[1] - p[1], p[0] - q[0]];
            let (alo, ahi) = span(a, n);
            let (blo, bhi) = span(b, n);
            if ahi <= blo || bhi <= alo {
                return false;
            }
        }
    }
    true
}

/// Merge an ordered overlay's [`DrawRun`]s where the picture allows: a host
/// binds a pipeline and issues a draw per run, so a list whose quads alternate
/// between blend classes (each shatter tile is four blended faces and six
/// opaque ones, sorted by depth among every other tile's) costs a draw per
/// quad or two.
///
/// Each unit takes the first run of its class at or after the earliest run
/// its overlaps allow: the run of every earlier quad it overlaps, or the run
/// after it where the two may not share one (a different class, or two
/// semi-transparent units). A unit is one quad of an opaque run and a whole
/// original run of a semi-transparent one: a semi run draws in two passes (its
/// STP-clear texels, then the blend), so the quads that shared one keep
/// sharing it, and quads from different ones that cover the same pixel never
/// come to share one. Overlap is read off each quad's corner box in the
/// geometry's own NDC (so a widened edge corner counts where it lands), and two
/// boxes that only touch do not overlap: the rasteriser's fill rule gives a
/// pixel on a shared boundary to one side, and a vertex snap moves every corner
/// the same way. Every pixel therefore sees its primitives in the same order
/// and the same pass grouping as unmerged, so the frame is the same one; only
/// the number of draws changes.
///
/// A list whose classes never repeat across runs has nothing to merge and is
/// left as built, without allocating.
pub fn batch_runs(geo: &mut OverlayGeometry) {
    // Which classes appear in more than one run: no repeat, nothing to merge.
    let mut seen = 0u8;
    let mut repeats = false;
    for r in &geo.runs {
        let bit = 1u8 << r.class.code();
        repeats |= seen & bit != 0;
        seen |= bit;
    }
    if !repeats {
        return;
    }
    // The working lists live on between calls: a host builds several
    // overlays a frame, and the pass allocates nothing once they have grown.
    thread_local! {
        static SCRATCH: std::cell::RefCell<BatchScratch> = std::cell::RefCell::default();
    }
    SCRATCH.with(|s| batch_runs_in(geo, &mut s.borrow_mut()));
}

/// [`batch_runs`]' working lists.
#[derive(Default)]
struct BatchScratch {
    boxes: Vec<[f32; 4]>,
    start: Vec<u32>,
    fill: Vec<u32>,
    items: Vec<u32>,
    level: Vec<u32>,
    stamp: Vec<u32>,
    classes: Vec<BlendClass>,
    slots: Vec<u32>,
    old: Vec<ScreenVertex>,
}

fn batch_runs_in(geo: &mut OverlayGeometry, sc: &mut BatchScratch) {
    let quads = geo.vertices.len() / 4;
    sc.boxes.clear();
    sc.boxes
        .extend(geo.vertices.as_chunks::<4>().0.iter().map(|q| {
            q.iter().fold(
                [
                    f32::INFINITY,
                    f32::INFINITY,
                    f32::NEG_INFINITY,
                    f32::NEG_INFINITY,
                ],
                |b, v| {
                    [
                        b[0].min(v.pos[0]),
                        b[1].min(v.pos[1]),
                        b[2].max(v.pos[0]),
                        b[3].max(v.pos[1]),
                    ]
                },
            )
        }));
    let boxes = &sc.boxes;
    let meets =
        |a: &[f32; 4], b: &[f32; 4]| a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3];
    // A coarse grid over the quads' extent finds each unit's candidates.
    const GRID: usize = 16;
    let ext = boxes.iter().fold(
        [
            f32::INFINITY,
            f32::INFINITY,
            f32::NEG_INFINITY,
            f32::NEG_INFINITY,
        ],
        |e, b| {
            [
                e[0].min(b[0]),
                e[1].min(b[1]),
                e[2].max(b[2]),
                e[3].max(b[3]),
            ]
        },
    );
    let (sx, sy) = (
        GRID as f32 / (ext[2] - ext[0]).max(1e-6),
        GRID as f32 / (ext[3] - ext[1]).max(1e-6),
    );
    let cells = |b: &[f32; 4]| {
        let c = |v: f32, lo: f32, s: f32| (((v - lo) * s) as usize).min(GRID - 1);
        (
            c(b[0], ext[0], sx)..=c(b[2], ext[0], sx),
            c(b[1], ext[1], sy)..=c(b[3], ext[1], sy),
        )
    };
    // Cell lists, compressed: `start[c]..start[c + 1]` of `items`, quads in order.
    let start = &mut sc.start;
    start.clear();
    start.resize(GRID * GRID + 1, 0);
    for b in boxes {
        let (xs, ys) = cells(b);
        for y in ys {
            for x in xs.clone() {
                start[y * GRID + x + 1] += 1;
            }
        }
    }
    for c in 0..GRID * GRID {
        start[c + 1] += start[c];
    }
    let items = &mut sc.items;
    items.clear();
    items.resize(start[GRID * GRID] as usize, 0);
    let fill = &mut sc.fill;
    fill.clear();
    fill.extend_from_slice(start);
    for (q, b) in boxes.iter().enumerate() {
        let (xs, ys) = cells(b);
        for y in ys {
            for x in xs.clone() {
                items[fill[y * GRID + x] as usize] = q as u32;
                fill[y * GRID + x] += 1;
            }
        }
    }
    // Per quad: its batch, and the quad that last read it as a candidate.
    let level = &mut sc.level;
    level.clear();
    level.resize(quads, 0);
    let stamp = &mut sc.stamp;
    stamp.clear();
    stamp.resize(quads, u32::MAX);
    let classes = &mut sc.classes;
    classes.clear();
    let mut reader = 0u32;
    for run in &geo.runs {
        let first = run.index_start as usize / 6;
        let count = run.index_count as usize / 6;
        let semi = matches!(run.class, BlendClass::Semi(_));
        let step = if semi { count.max(1) } else { 1 };
        for at in (first..first + count).step_by(step) {
            let unit = at..at + step;
            let mut lowest = 0u32;
            for u in unit.clone() {
                let (xs, ys) = cells(&boxes[u]);
                for y in ys {
                    for x in xs.clone() {
                        let c = y * GRID + x;
                        for &q in &items[start[c] as usize..start[c + 1] as usize] {
                            let qi = q as usize;
                            if qi >= at {
                                break;
                            }
                            if stamp[qi] == reader {
                                continue;
                            }
                            stamp[qi] = reader;
                            if meets(&boxes[u], &boxes[qi]) {
                                let shares = !semi && classes[level[qi] as usize] == run.class;
                                lowest = lowest.max(level[qi] + u32::from(!shares));
                            }
                        }
                    }
                }
                // The unit's next quad reads every candidate again.
                reader += 1;
            }
            let k = (lowest as usize..classes.len())
                .find(|&k| classes[k] == run.class)
                .unwrap_or_else(|| {
                    classes.push(run.class);
                    classes.len() - 1
                });
            for u in unit {
                level[u] = k as u32;
            }
        }
    }
    if classes.len() == geo.runs.len() {
        return;
    }
    // Lay the quads out batch by batch, each in its original order. Every
    // quad's six indices are the same pattern on its slot, so the index
    // buffer stands as it is.
    let slots = &mut sc.slots;
    slots.clear();
    slots.resize(classes.len() + 1, 0);
    for &l in level.iter() {
        slots[l as usize + 1] += 1;
    }
    for k in 0..classes.len() {
        slots[k + 1] += slots[k];
    }
    geo.runs.clear();
    for (k, &class) in classes.iter().enumerate() {
        geo.runs.push(DrawRun {
            class,
            index_start: slots[k] * 6,
            index_count: (slots[k + 1] - slots[k]) * 6,
        });
    }
    let old = &mut sc.old;
    old.clear();
    old.extend_from_slice(&geo.vertices);
    for (q, &l) in level.iter().enumerate() {
        let slot = slots[l as usize] as usize;
        slots[l as usize] += 1;
        geo.vertices[slot * 4..slot * 4 + 4].copy_from_slice(&old[q * 4..q * 4 + 4]);
    }
}

/// A two-point screen-space **line** (GP0 `0x40..=0x43`, `LINE_F2`) in the
/// form every host's quad pass draws: a flat quad one display pixel across,
/// laid along the segment - the same pixels a PSX line rasterises, give or
/// take the end caps. `a` / `b` are display-space endpoints (the
/// `PSX_DISPLAY_W` x `PSX_DISPLAY_H` space every screen primitive is authored
/// in). A zero-length segment draws nothing.
///
/// The prim set has no two-point variant because no renderer needs one: this
/// constructor is the line kind, and the slot machine's paylines
/// (`legaia_engine_ui::slot_paylines`) are its first consumer.
pub fn line_quad(
    a: (f32, f32),
    b: (f32, f32),
    color: [u8; 4],
    semi_transparent: bool,
    abr_mode: u8,
    ot_index: u32,
) -> Option<FlatQuad> {
    let ((ax, ay), (bx, by)) = (a, b);
    let (dx, dy) = (bx - ax, by - ay);
    let len = (dx * dx + dy * dy).sqrt();
    if len < f32::EPSILON {
        return None;
    }
    // Half-pixel normal: the quad spans one display pixel across.
    let (nx, ny) = (-dy / len * 0.5, dx / len * 0.5);
    let p = |x: f32, y: f32| (x.round() as i16, y.round() as i16);
    // Keep the quad at least one pixel tall/wide after rounding, the way the
    // PSX rasteriser always lights one pixel per step.
    let (mut a0, mut a1) = (p(ax + nx, ay + ny), p(ax - nx, ay - ny));
    let (mut b0, mut b1) = (p(bx + nx, by + ny), p(bx - nx, by - ny));
    if a0 == a1 {
        if dx.abs() >= dy.abs() {
            a1.1 += 1;
            b1.1 += 1;
        } else {
            a1.0 += 1;
            b1.0 += 1;
        }
    }
    if a0.1 > a1.1 || (a0.1 == a1.1 && a0.0 > a1.0) {
        std::mem::swap(&mut a0, &mut a1);
        std::mem::swap(&mut b0, &mut b1);
    }
    Some(FlatQuad {
        xy: [a0, b0, a1, b1],
        color,
        gouraud: None,
        semi_transparent,
        abr_mode,
        ot_index,
        depth: None,
    })
}

#[cfg(test)]
mod gpu_wrap_tests {
    use super::*;

    /// The Theeder core's left glow on a tip clamped to `-1024`: the
    /// packet's `-1026` is the GPU's `1022`, a quad `2046` wide. The console
    /// skips it; PCSX-Redux asks the last corner only where the first is
    /// negative too, and draws it.
    #[test]
    fn a_wrapped_quad_is_the_emulators_wedge_and_the_consoles_skip() {
        let glow = |xy| {
            ScreenPrim::Flat(FlatQuad {
                xy,
                color: [0; 4],
                gouraud: None,
                semi_transparent: true,
                abr_mode: 1,
                ot_index: 0,
                depth: None,
            })
        };
        let left = [(180, 132), (182, 132), (-1026, 1023), (-1024, 1023)];
        let inside = [(10, 10), (20, 10), (10, 20), (20, 20)];
        let mut console = vec![glow(left), glow(inside)];
        gpu_wrap_packets(&mut console, false);
        assert_eq!(console.len(), 1);
        assert_eq!(console[0].corners(), inside);
        let mut redux = vec![glow(left), glow(inside)];
        gpu_wrap_packets(&mut redux, true);
        assert_eq!(redux.len(), 2);
        assert_eq!(redux[0].corners()[2], (1022, 1023));
        // Turning Laser's glow lies inside the field and past the limit, its
        // third corner negative: both skip it.
        let laser = [(183, 130), (185, 130), (-1024, 1023), (-1022, 1023)];
        for rule in [false, true] {
            let mut prims = vec![glow(laser)];
            gpu_wrap_packets(&mut prims, rule);
            assert!(prims.is_empty());
        }
        // A negative second corner past the limit drops it there too.
        assert!(!gpu_draws_quad(
            [(1022, 0), (-10, 0), (1022, 9), (0, 9)],
            true
        ));
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A 15-bpp quad on page `(512, 0)` samples the ending vignettes' grab
    /// rect `(512, 0, 320, 224)`; the same UVs on a page elsewhere, or a
    /// flat quad, do not.
    #[test]
    fn a_textured_quad_samples_the_rect_its_page_and_uvs_cover() {
        let quad = |tpage: u16| {
            ScreenPrim::Textured(ScreenQuad {
                xy: [(0, 0), (10, 0), (0, 10), (10, 10)],
                uv: [(0, 0), (63, 0), (0, 63), (63, 63)],
                clut: 0,
                tpage,
                color: 0x0080_8080,
                gouraud: None,
                semi_transparent: false,
                ot_index: 1,
                depth: None,
            })
        };
        let grab = (512, 0, 320, 224);
        // 15 bpp (depth 2), x = 8 * 64 = 512, y = 0.
        assert!(quad(0x108).samples_vram_rect(grab));
        // 15 bpp at (320, 256): below the rect.
        assert!(!quad(0x115).samples_vram_rect(grab));
        // 4 bpp at (448, 0): 64 texels are 16 halfwords, x 448..463.
        assert!(!quad(0x007).samples_vram_rect(grab));
        let flat = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (10, 0), (0, 10), (10, 10)],
            color: [1, 2, 3, 255],
            gouraud: None,
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 1,
            depth: None,
        });
        assert!(!flat.samples_vram_rect(grab));
    }

    /// A far-plane quad (the colour wash's band) is a backdrop and splits
    /// out ahead of the rest, order kept; a depth-less or nearer quad is not.
    #[test]
    fn drop_shadow_cells_with_a_key_sort_into_the_scene() {
        let cell = |key: Option<f32>, ot: u32| {
            drop_shadow_prim(&crate::drop_shadow::DropShadowQuad {
                xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
                uv: [(0xE0, 0), (0xE7, 0), (0xE0, 7), (0xE7, 7)],
                clut: 0x7F86,
                tpage: 0x001F,
                rgb: [0x80; 3],
                ot_index: ot,
                depth: Some([0.25; 4]),
                scene_key: key,
            })
        };
        let prims = [
            cell(None, 3),
            cell(Some(812.0), 203),
            cell(Some(790.0), 197),
        ];
        assert_eq!(prims[0].scene_key(), None);
        assert_eq!(prims[1].scene_key(), Some(812.0));
        // The key leaves the depth test alone.
        let depth = |p: &ScreenPrim| match p {
            ScreenPrim::Textured(q) => q.depth.map(|d| d.get()),
            ScreenPrim::Flat(q) => q.depth.map(|d| d.get()),
        };
        assert_eq!(depth(&prims[1]), Some([0.25; 4]));
        let (sorted, rest) = split_scene_sorted(&prims);
        assert_eq!(
            sorted.iter().map(|p| p.ot_index()).collect::<Vec<_>>(),
            [203, 197]
        );
        assert_eq!(rest.iter().map(|p| p.ot_index()).collect::<Vec<_>>(), [3]);
    }

    #[test]
    fn far_plane_quads_split_out_as_backdrops() {
        let quad = |depth: Option<[f32; 4]>, ot: u32| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(0, 0), (10, 0), (0, 10), (10, 10)],
                color: [1, 2, 3, 255],
                gouraud: None,
                semi_transparent: false,
                abr_mode: 0,
                ot_index: ot,
                depth: depth.map(CornerDepth::new),
            })
        };
        let prims = [
            quad(None, 1),
            quad(Some([1.0; 4]), 0xFFF),
            quad(Some([0.5, 1.0, 1.0, 1.0]), 7),
            quad(Some([1.0; 4]), 0xFFE),
        ];
        assert!(!prims[0].is_backdrop());
        assert!(prims[1].is_backdrop());
        assert!(!prims[2].is_backdrop());
        let (back, rest) = split_backdrop(&prims);
        assert_eq!(
            back.iter().map(|p| p.ot_index()).collect::<Vec<_>>(),
            [0xFFF, 0xFFE]
        );
        assert_eq!(
            rest.iter().map(|p| p.ot_index()).collect::<Vec<_>>(),
            [1, 7]
        );
    }

    /// The opening's `34 05 00 00 00 D2 00` push to black is kind `0` -
    /// bucket `0`, in front of the glyphs at bucket `1` - so it washes the
    /// crawl; the `34 01` pushes are kind `2` and draw under it. Both hosts
    /// split on this one predicate.
    #[test]
    fn the_text_layer_split_follows_the_ot_bucket() {
        let pushes = [
            (0i16, 2i16, 0x40_40_40u32),
            (2, 2, 0x80_80_80),
            (-3, 1, 0x00_00_FF),
        ];
        let (under, over) = screen_effect_push_prims_split(&pushes);
        assert_eq!(under.len(), 1, "bucket 2 draws under the text");
        assert_eq!(over.len(), 2, "bucket 0 and a floored negative wash it");
        assert!(!push_covers_text(TEXT_OT_BUCKET), "a tie stays under");
        let washes = text_layer_washes(&pushes);
        assert_eq!(washes, vec![(2, [0x40, 0x40, 0x40]), (1, [0xFF, 0, 0])]);
        // White text under the darken wash reads `255 - F`, and saturates.
        assert_eq!(wash_channel(2, 255, 0x40), 255 - 0x40);
        assert_eq!(wash_channel(2, 0x10, 0x40), 0);
        assert_eq!(wash_channel(1, 200, 100), 255);
        assert_eq!(wash_channel(0, 100, 50), 75);
        assert_eq!(wash_channel(3, 100, 40), 110);
    }

    #[test]
    fn texture_blend_truncates_to_the_framebuffer_depth() {
        // Neutral colour is exact for every texel.
        for t in 0..=31u8 {
            assert_eq!(psx_texture_blend(t, 0x80), t);
        }
        // The fog's median colour drops the faint texels entirely.
        assert_eq!(psx_texture_blend(1, 39), 0);
        assert_eq!(psx_texture_blend(3, 39), 0);
        assert_eq!(psx_texture_blend(4, 39), 1);
        assert_eq!(psx_texture_blend(14, 39), 4);
        // Brightening saturates at the 5-bit ceiling.
        assert_eq!(psx_texture_blend(31, 0xFF), 31);
    }

    /// A flat quad's colour reaches the frame in whole 5-bit steps; a
    /// shaded one keeps its bytes (the GPU dithers those).
    #[test]
    fn a_flat_quad_draws_its_colour_at_the_framebuffer_depth() {
        let step = |v: u8| f32::from(v) / 31.0;
        assert_eq!(
            flat_gpu_color([31, 106, 0xFF, 0x80]),
            [step(3), step(13), step(31), 128.0 / 255.0]
        );
        // Black and white are exact.
        assert_eq!(flat_gpu_color([0, 0, 0, 0xFF]), [0.0, 0.0, 0.0, 1.0]);
        let quad = |gouraud: Option<[[u8; 4]; 4]>| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(0, 0), (10, 0), (0, 10), (10, 10)],
                color: [31, 31, 31, 255],
                gouraud,
                semi_transparent: true,
                abr_mode: 1,
                ot_index: 1,
                depth: None,
            })
        };
        let flat = build_geometry(&[quad(None)], 320, 240);
        assert!(flat.vertices.iter().all(|v| v.color[0] == step(3)));
        let shaded = build_geometry(&[quad(Some([[31, 31, 31, 255]; 4]))], 320, 240);
        assert!(shaded.vertices.iter().all(|v| v.color[0] == 31.0 / 255.0));
    }

    #[test]
    fn palette_stp_ignores_the_never_drawn_zero_entry() {
        assert_eq!(palette_stp(&[0, 0x8001, 0xFFFF]), PaletteStp::All);
        assert_eq!(palette_stp(&[0, 0x0001, 0x7FFF]), PaletteStp::None);
        assert_eq!(palette_stp(&[0x8000, 0x0001]), PaletteStp::Mixed);
        assert_eq!(palette_stp(&[0, 0]), PaletteStp::None);
    }

    #[test]
    fn textured_semi_abr_draws_an_stp_free_palette_opaque() {
        // tpage 0x45 = page 5, ABR 2.
        assert_eq!(textured_semi_abr(true, 0x45, PaletteStp::All), Some(2));
        assert_eq!(textured_semi_abr(true, 0x45, PaletteStp::Mixed), Some(2));
        assert_eq!(textured_semi_abr(true, 0x45, PaletteStp::None), None);
        assert_eq!(textured_semi_abr(false, 0x45, PaletteStp::All), None);
    }

    fn tex(ot: u32) -> ScreenPrim {
        ScreenPrim::Textured(ScreenQuad {
            xy: [(0, 0); 4],
            uv: [(0, 0); 4],
            clut: 0,
            tpage: 0x27,
            color: 0x808080,
            gouraud: None,
            semi_transparent: true,
            ot_index: ot,
            depth: None,
        })
    }

    /// [`append_geometry_each`] stages what building each primitive alone and
    /// appending its tail stages, at the stage width and widened, with each
    /// primitive's run span reported in order.
    #[test]
    fn append_each_matches_one_build_per_primitive() {
        let mut prims: Vec<ScreenPrim> = (0..4)
            .map(|i| {
                let mut p = tex(100 - i * 10);
                if let ScreenPrim::Textured(q) = &mut p {
                    let x = 10 * i as i16;
                    q.xy = [(x, 0), (x + 8, 0), (x, 8), (x + 8, 8)];
                }
                p
            })
            .collect();
        prims.push(ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (320, 0), (0, 16), (320, 16)],
            color: [0, 0, 0, 255],
            gouraud: None,
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 1,
            depth: None,
        }));
        for widen in [1.0, 1.333] {
            let mut want = build_geometry_widened(&prims[..1], 320, 240, widen);
            let mut spans_want = Vec::new();
            spans_want.push(0..want.runs.len());
            for p in &prims[1..] {
                let tail = build_geometry_widened(std::slice::from_ref(p), 320, 240, widen);
                let (vbase, ibase) = (want.vertices.len() as u32, want.indices.len() as u32);
                let from = want.runs.len();
                want.vertices.extend(tail.vertices);
                want.indices.extend(tail.indices.iter().map(|i| i + vbase));
                want.runs.extend(tail.runs.into_iter().map(|mut r| {
                    r.index_start += ibase;
                    r
                }));
                spans_want.push(from..want.runs.len());
            }
            let mut got = build_geometry_widened(&prims[..1], 320, 240, widen);
            let mut spans = Vec::new();
            spans.push(0..got.runs.len());
            append_geometry_each(&mut got, &prims[1..], 320, 240, widen, |_, r| spans.push(r));
            assert_eq!(got, want, "widen {widen}");
            assert_eq!(spans, spans_want, "widen {widen}");
        }
    }

    /// One key's untextured additive quads join; another key, a textured quad
    /// and an averaging blend each keep their own run.
    #[test]
    fn join_plain_sorted_takes_a_streak_as_one() {
        let flat = |key: f32, abr_mode: u8| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(0, 0), (1, 0), (0, 1), (1, 1)],
                color: [0x40; 4],
                gouraud: None,
                semi_transparent: true,
                abr_mode,
                ot_index: 1,
                depth: Some(CornerDepth::new([0.5; 4]).with_scene_key(key)),
            })
        };
        let prims = [
            tex(10),
            flat(7.0, 1),
            flat(7.0, 1),
            flat(7.0, 1),
            flat(9.0, 1),
            flat(9.0, 0),
            flat(9.0, 0),
        ];
        let mut geo = OverlayGeometry::default();
        let mut spans = Vec::new();
        append_geometry_each(&mut geo, &prims, 320, 240, 1.0, |k, r| spans.push((k, r)));
        let quads = geo.indices.len();
        join_plain_sorted(&mut geo, &prims, &mut spans);
        assert_eq!(
            spans,
            vec![(0, 0..1), (1, 1..2), (4, 2..3), (5, 3..4), (6, 4..5)]
        );
        let counts: Vec<_> = geo.runs.iter().map(|r| r.index_count / 6).collect();
        assert_eq!(counts, vec![1, 3, 1, 1, 1]);
        assert_eq!(geo.indices.len(), quads);
    }

    /// Staged one run each, quads that share only an edge or a corner merge
    /// into one run; one that overlaps a quad already merged, a run of
    /// another class, or a run with no triangles starts a new one.
    #[test]
    fn merge_disjoint_runs_joins_what_shares_no_pixel() {
        let quad = |x: i16, y: i16, w: i16| {
            let mut p = tex(10);
            if let ScreenPrim::Textured(q) = &mut p {
                q.xy = [(x, y), (x + w, y), (x, y + w), (x + w, y + w)];
            }
            p
        };
        let prims = [
            quad(0, 0, 8),
            quad(8, 0, 8),  // shares an edge with the first
            quad(16, 8, 8), // shares a corner with the second
            quad(20, 4, 8), // overlaps the third
            quad(40, 0, 8),
        ];
        let mut geo = OverlayGeometry::default();
        let mut spans = Vec::new();
        append_geometry_each(&mut geo, &prims, 320, 240, 1.0, |_, r| spans.push(r));
        let runs: Vec<_> = geo
            .runs
            .iter()
            .map(|r| (*r, run_tris(&geo, r), false))
            .collect();
        assert!(runs.iter().all(|(_, t, _)| t.is_some()));
        let (mut out, mut chain) = (Vec::new(), Vec::new());
        merge_disjoint_runs(runs.iter().copied(), &mut out, &mut chain);
        assert_eq!(
            out.iter().map(|r| r.index_count / 6).collect::<Vec<_>>(),
            vec![3, 2]
        );
        // Untextured, the overlapping ones join too.
        let plain = runs.iter().map(|&(r, t, _)| (r, t, true));
        out.clear();
        merge_disjoint_runs(plain, &mut out, &mut chain);
        assert_eq!(out.len(), 1);
        // Two quads over each other wholly off the screen draw no pixel.
        let off = [quad(400, 0, 8), quad(402, 2, 8)];
        let mut g = OverlayGeometry::default();
        append_geometry_each(&mut g, &off, 320, 240, 1.0, |_, _| {});
        let r: Vec<_> = g
            .runs
            .iter()
            .map(|r| (*r, run_tris(&g, r), false))
            .collect();
        let mut o = Vec::new();
        merge_disjoint_runs(r, &mut o, &mut chain);
        assert_eq!(o.len(), 1);
        // No triangles: nothing merges into or onto it.
        let mut cut = runs.clone();
        cut[1].1 = None;
        out.clear();
        merge_disjoint_runs(cut.iter().copied(), &mut out, &mut chain);
        assert_eq!(
            out.iter().map(|r| r.index_count / 6).collect::<Vec<_>>(),
            vec![1, 1, 1, 2]
        );
    }

    #[test]
    fn ordering_is_back_to_front_lifo_ties() {
        // Three quads at OT depths 10, 30, 30 submitted in order 0,1,2.
        // Farthest bucket (30) first; within it, later-submitted (2) before
        // earlier (1); nearest bucket (10) last.
        let prims = [tex(10), tex(30), tex(30)];
        assert_eq!(order_primitives(&prims), vec![2, 1, 0]);
    }

    #[test]
    fn abr_mode_reads_tsb_bits_5_and_6() {
        // TSB 0x0027 -> bits 5..6 = 1 (additive) - the afterimage streak mode.
        assert_eq!(abr_mode(0x0027), 1);
        assert_eq!(abr_mode(0x0000), 0);
        assert_eq!(abr_mode(0x0040), 2);
        assert_eq!(abr_mode(0x0060), 3);
        // ...and the quad's accessor reads its own tpage word.
        let ScreenPrim::Textured(q) = tex(0) else {
            panic!("textured")
        };
        assert_eq!(q.abr_mode(), 1);
        assert_eq!(tex(0).blend_class(), BlendClass::Semi(1));
    }

    #[test]
    fn build_geometry_orders_and_coalesces_runs() {
        // Three additive textured quads at increasing depth plus a nearer
        // opaque flat panel. Draw order: farthest textured first (coalesced
        // into ONE semi run), opaque flat last.
        let mut prims: Vec<ScreenPrim> = (0..3).map(|i| tex(100 + i * 10)).collect();
        prims.push(ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (320, 0), (0, 16), (320, 16)],
            color: [0, 0, 0, 255],
            gouraud: None,
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 1, // nearest -> drawn last
            depth: None,
        }));

        let geo = build_geometry(&prims, 320, 240);
        // 4 prims -> 16 vertices, 24 indices.
        assert_eq!(geo.vertices.len(), 16);
        assert_eq!(geo.indices.len(), 24);
        // Two runs: one coalesced semi run (the 3 additive quads), then the
        // opaque flat run.
        assert_eq!(geo.runs.len(), 2);
        assert_eq!(geo.runs[0].class, BlendClass::Semi(1));
        assert_eq!(geo.runs[0].index_start, 0);
        assert_eq!(geo.runs[0].index_count, 18); // 3 quads * 6
        assert_eq!(geo.runs[1].class, BlendClass::Opaque);
        assert_eq!(geo.runs[1].index_start, 18);
        assert_eq!(geo.runs[1].index_count, 6);

        let v0 = geo.vertices[0];
        assert_eq!(v0.flags, FLAG_TEXTURED | FLAG_BLENDED_POLY);
        // Neutral 0x808080 modulation -> /128 factor of 1.0.
        assert_eq!(v0.color, [1.0, 1.0, 1.0, 1.0]);

        // The opaque flat panel's vertices carry flags=0 and its raw colour.
        let flat_v0 = geo.vertices[12];
        assert_eq!(flat_v0.flags, 0);
        assert_eq!(flat_v0.color, [0.0, 0.0, 0.0, 1.0]);
    }

    /// A flat textured quad in a chrome bucket is undithered unless it is
    /// marked as drawn ahead of the chrome's draw-mode packet
    /// ([`TPAGE_DITHER_UP`]); the mark stays off the vertex's page word.
    #[test]
    fn chrome_quad_drawn_ahead_of_the_draw_mode_packet_is_dithered() {
        let quad = |tpage| {
            ScreenPrim::Textured(ScreenQuad {
                xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
                uv: [(0, 0), (7, 0), (0, 7), (7, 7)],
                clut: 0x7703,
                tpage,
                color: 0x0080_8080,
                gouraud: None,
                semi_transparent: false,
                ot_index: 1,
                depth: None,
            })
        };
        let plain = build_geometry(&[quad(0x27)], 320, 240).vertices[0];
        assert_eq!(plain.flags, FLAG_TEXTURED);
        let ahead = build_geometry(&[quad(0x27 | TPAGE_DITHER_UP)], 320, 240).vertices[0];
        assert_eq!(ahead.flags, FLAG_TEXTURED | FLAG_BLENDED_POLY);
        assert_eq!(ahead.cba_tsb, plain.cba_tsb);
        assert!(dithers_opaque_write(stamp_rule_flags(
            ahead.flags,
            psx_rule_flags(PsxScreenRule::Gpu, true)
        )));
        assert!(!dithers_opaque_write(stamp_rule_flags(
            ahead.flags,
            psx_rule_flags(PsxScreenRule::PcsxRedux, true)
        )));
    }

    /// An untextured quad with per-corner colours is a `POLY_G4`: it carries
    /// [`FLAG_GOURAUD`], which PSX mode's dither reads, and a flat one does not.
    #[test]
    fn untextured_gouraud_quad_carries_the_gouraud_flag() {
        // The farther bucket draws first.
        let quad = |gouraud, ot_index| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
                color: [10, 5, 10, 255],
                gouraud,
                semi_transparent: false,
                abr_mode: 0,
                ot_index,
                depth: None,
            })
        };
        let g = [
            [10, 5, 10, 255],
            [10, 5, 10, 255],
            [10, 5, 20, 255],
            [10, 5, 20, 255],
        ];
        let geo = build_geometry(&[quad(Some(g), 900), quad(None, 0)], 320, 240);
        assert!(geo.vertices[..4].iter().all(|v| v.flags == FLAG_GOURAUD));
        assert!(geo.vertices[4..].iter().all(|v| v.flags == 0));
        // Among the 2D chrome the draw mode's dither is down.
        let geo = build_geometry(&[quad(Some(g), 1)], 320, 240);
        let on = psx_rule_flags(PsxScreenRule::Gpu, true);
        for v in &geo.vertices {
            assert_eq!(v.flags, FLAG_GOURAUD | FLAG_CHROME);
            assert!(!dithers_opaque_write(v.flags | on));
        }
        // A blended quad brings its own draw mode, dither up.
        let ScreenPrim::Flat(mut q) = quad(Some(g), 1) else {
            unreachable!()
        };
        q.semi_transparent = true;
        let geo = build_geometry(&[ScreenPrim::Flat(q)], 320, 240);
        assert!(geo.vertices.iter().all(|v| v.flags == FLAG_GOURAUD));
    }

    /// A dither cut marks the quads linked at or nearer than its entry, and
    /// the stamped rule leaves either dither table off them: PROT 0948's beam
    /// bodies at `0x400` and its heads at `2` both fall under the cut its
    /// draw-mode packet at `0x400` makes, a quad farther in the table does not.
    #[test]
    fn a_dither_cut_undithers_the_entries_nearer_than_its_packet() {
        let g = [[200, 40, 0, 255]; 4];
        let at = |ot| {
            ScreenPrim::Flat(FlatQuad {
                xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
                color: [0; 4],
                gouraud: Some(g),
                semi_transparent: true,
                abr_mode: 1,
                ot_index: ot,
                depth: None,
            })
        };
        let cut = Some(DitherCut { through: 0x400 });
        let prims = [at(0x401), at(0x400), at(2)];
        let geo = build_geometry_widened_cut(&prims, 320, 240, 1.0, cut);
        let marked: Vec<bool> = geo
            .vertices
            .chunks(4)
            .map(|q| q.iter().all(|v| v.flags & FLAG_UNDITHERED != 0))
            .collect();
        assert_eq!(marked, [false, true, true], "farthest first");
        let plain = build_geometry_widened(&prims, 320, 240, 1.0);
        assert!(
            plain
                .vertices
                .iter()
                .all(|v| v.flags & FLAG_UNDITHERED == 0)
        );
        for rule in [PsxScreenRule::Gpu, PsxScreenRule::PcsxRedux] {
            let bits = psx_rule_flags(rule, true);
            let far = stamp_rule_flags(FLAG_GOURAUD, bits);
            let near = stamp_rule_flags(FLAG_GOURAUD | FLAG_UNDITHERED, bits);
            assert_ne!(far & (FLAG_CONSOLE_DITHER | FLAG_PCSX_DITHER), 0);
            assert_eq!(near & (FLAG_CONSOLE_DITHER | FLAG_PCSX_DITHER), 0);
            assert_eq!(
                near & FLAG_PSX_BLEND,
                FLAG_PSX_BLEND,
                "the blend rule stays"
            );
            assert!(!dithers_opaque_write(near));
        }
        // The page's byte stream stamps the rule the same way.
        let bytes = geo.vertex_bytes_with_flags(psx_rule_flags(PsxScreenRule::Gpu, true));
        let off = SCREEN_VERTEX_OFF_FLAGS as usize;
        let dithered: Vec<bool> = bytes
            .as_chunks::<{ SCREEN_VERTEX_STRIDE as usize * 4 }>()
            .0
            .iter()
            .map(|q| {
                let f = u32::from_ne_bytes([q[off], q[off + 1], q[off + 2], q[off + 3]]);
                f & FLAG_CONSOLE_DITHER != 0
            })
            .collect();
        assert_eq!(dithered, [true, false, false]);
        let mut each = OverlayGeometry::default();
        append_geometry_each_cut(&mut each, &prims, 320, 240, 1.0, cut, |_, _| {});
        assert_eq!(
            each.vertices
                .iter()
                .filter(|v| v.flags & FLAG_UNDITHERED != 0)
                .count(),
            8
        );
    }

    /// The rule bits each host stamps: the dither table only with the draw
    /// mode's dither up, and only a Gouraud quad's opaque write takes it.
    #[test]
    fn psx_rule_flags_gate_the_dither_on_the_draw_mode() {
        assert_eq!(psx_rule_flags(PsxScreenRule::Off, true), 0);
        assert_eq!(
            psx_rule_flags(PsxScreenRule::Gpu, true),
            FLAG_PSX_BLEND | FLAG_CONSOLE_DITHER
        );
        assert_eq!(psx_rule_flags(PsxScreenRule::Gpu, false), FLAG_PSX_BLEND);
        assert_eq!(
            psx_rule_flags(PsxScreenRule::PcsxRedux, true),
            FLAG_PSX_BLEND | FLAG_PCSX_BLEND | FLAG_PCSX_DITHER
        );
        let on = psx_rule_flags(PsxScreenRule::Gpu, true);
        assert!(dithers_opaque_write(FLAG_GOURAUD | on));
        assert!(!dithers_opaque_write(on));
        assert!(!dithers_opaque_write(
            FLAG_GOURAUD | psx_rule_flags(PsxScreenRule::Gpu, false)
        ));
        // No rule bit lands on a kernel bit.
        for rule in [PsxScreenRule::Gpu, PsxScreenRule::PcsxRedux] {
            let bits = psx_rule_flags(rule, true);
            assert_eq!(bits & (FLAG_TEXTURED | FLAG_DEPTH_TESTED | FLAG_GOURAUD), 0);
        }
    }

    /// The stamped stream is the cached one with the bits ORed in, every
    /// other byte untouched.
    #[test]
    fn vertex_bytes_with_flags_ors_the_bits_into_each_vertex() {
        let quad = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
            color: [10, 5, 10, 255],
            gouraud: Some([[10, 5, 10, 255]; 4]),
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 0,
            depth: None,
        });
        let geo = build_geometry(&[quad], 320, 240);
        assert_eq!(geo.vertex_bytes_with_flags(0), geo.vertex_bytes());
        let bits = psx_rule_flags(PsxScreenRule::Gpu, true);
        let mut want = geo.clone();
        for v in want.vertices.iter_mut() {
            v.flags |= bits;
        }
        assert_eq!(geo.vertex_bytes_with_flags(bits), want.vertex_bytes());
    }

    #[test]
    fn mixed_blend_modes_split_runs() {
        let a = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
            color: [255, 0, 0, 128],
            gouraud: None,
            semi_transparent: true,
            abr_mode: 1,
            ot_index: 50,
            depth: None,
        });
        let b = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (8, 0), (0, 8), (8, 8)],
            color: [0, 255, 0, 128],
            gouraud: None,
            semi_transparent: true,
            abr_mode: 2,
            ot_index: 40,
            depth: None,
        });
        let geo = build_geometry(&[a, b], 320, 240);
        // Different ABR modes never coalesce, even back-to-back.
        assert_eq!(geo.runs.len(), 2);
        assert_eq!(geo.runs[0].class, BlendClass::Semi(1));
        assert_eq!(geo.runs[1].class, BlendClass::Semi(2));
    }

    #[test]
    fn empty_input_is_empty_geometry() {
        let geo = build_geometry(&[], 320, 240);
        assert!(geo.is_empty());
        assert!(geo.runs.is_empty());
        assert!(geo.run_words().is_empty());
    }

    #[test]
    fn a_gouraud_quad_gives_each_corner_its_own_modulation() {
        // The intro-transition shape: one colour on the top edge (v0/v1),
        // another on the bottom (v2/v3). A flat quad cannot express it, which
        // is why `gouraud` exists.
        let top = 0x0080_8080u32;
        let bottom = 0x0040_4040u32;
        let q = ScreenPrim::Textured(ScreenQuad {
            xy: [(0, 0), (32, 0), (0, 32), (32, 32)],
            uv: [(0, 0); 4],
            clut: 0,
            tpage: 2 << 7,
            color: 0x00FF_00FF, // must be ignored
            gouraud: Some([top, top, bottom, bottom]),
            semi_transparent: false,
            ot_index: 1,
            depth: None,
        });
        let geo = build_geometry(&[q], 320, 240);
        assert_eq!(geo.vertices[0].color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(geo.vertices[1].color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(geo.vertices[2].color, [0.5, 0.5, 0.5, 1.0]);
        assert_eq!(geo.vertices[3].color, [0.5, 0.5, 0.5, 1.0]);
    }

    #[test]
    fn the_geometry_space_is_the_argument_not_the_window() {
        // The same 320x240-authored quad must fill the frame whatever the
        // window is, which is only true if the caller passes the PSX display
        // size. Passing 960x720 instead pins it into the top-left corner -
        // that is the bug a host's staging pass has to avoid.
        let full = ScreenPrim::Flat(FlatQuad {
            xy: [(0, 0), (320, 0), (0, 240), (320, 240)],
            color: [255, 255, 255, 255],
            gouraud: None,
            semi_transparent: false,
            abr_mode: 0,
            ot_index: 1,
            depth: None,
        });
        let psx = build_geometry(&[full], 320, 240);
        assert_eq!(psx.vertices[0].pos, [-1.0, 1.0]);
        assert_eq!(psx.vertices[3].pos, [1.0, -1.0]);

        let windowed = build_geometry(&[full], 960, 720);
        assert_eq!(windowed.vertices[0].pos, [-1.0, 1.0]);
        assert!(windowed.vertices[3].pos[0] < -0.3);
    }

    #[test]
    fn a_live_screen_fade_keeps_its_kind_as_the_blend() {
        // The battle-end / escape template: kind 2 ramping black -> white
        // is `B - F` rising to a black-out, linked at the template's id 0.
        let p = screen_fade_prim([0x40, 0x41, 0x42], 2, 0);
        assert_eq!(p.blend_class(), BlendClass::Semi(2));
        assert_eq!(p.ot_index(), 0);
        assert_eq!(
            p.corners(),
            [
                (0, 0),
                (PSX_DISPLAY_W, 0),
                (0, PSX_DISPLAY_H),
                (PSX_DISPLAY_W, PSX_DISPLAY_H)
            ]
        );
        match p {
            ScreenPrim::Flat(q) => assert_eq!(q.color, [0x40, 0x41, 0x42, 0xFF]),
            _ => panic!("a fade is a flat quad"),
        }
        // A kind-1 template brightens instead; the kind is masked to ABR.
        assert_eq!(
            screen_fade_prim([0xFF; 3], 1, 2).blend_class(),
            BlendClass::Semi(1)
        );
        assert_eq!(
            screen_fade_prim([0; 3], 6, 0).blend_class(),
            BlendClass::Semi(2)
        );
    }

    #[test]
    fn the_fade_quad_is_the_whole_display_rect_and_carries_its_abr() {
        let p = fade_prim(0x0080_8080, 2, 2);
        assert_eq!(
            p.corners(),
            [
                (0, 0),
                (PSX_DISPLAY_W, 0),
                (0, PSX_DISPLAY_H),
                (PSX_DISPLAY_W, PSX_DISPLAY_H)
            ]
        );
        assert_eq!(p.blend_class(), BlendClass::Semi(2));
        assert_eq!(p.ot_index(), 2);
        let ScreenPrim::Flat(q) = p else {
            panic!("fade is a flat quad")
        };
        assert_eq!(q.color, [0x80, 0x80, 0x80, 0xFF]);
    }

    #[test]
    fn the_run_words_encoding_survives_a_host_boundary() {
        // A host that cannot carry the enum reads `[code, start, count]`
        // triples; `0` must stay reserved for opaque so a mode-0 semi run
        // (0.5B + 0.5F) is not read as "no blending".
        assert_eq!(BlendClass::Opaque.code(), 0);
        assert_eq!(BlendClass::Semi(0).code(), 1);
        assert_eq!(BlendClass::Semi(3).code(), 4);
        let geo = build_geometry(
            &[
                tex(10),
                ScreenPrim::Flat(FlatQuad {
                    xy: [(0, 0); 4],
                    color: [1, 2, 3, 4],
                    gouraud: None,
                    semi_transparent: false,
                    abr_mode: 0,
                    ot_index: 5,
                    depth: None,
                }),
            ],
            320,
            240,
        );
        assert_eq!(geo.run_words(), vec![2, 0, 6, 0, 6, 6]);
    }

    #[test]
    fn a_screen_effect_push_keeps_retails_argument_roles_apart() {
        // `FUN_80024EE4(layer, blend, packed)`: `a0` is the ordering-table
        // bucket, `a1` the ABR equation, `a2` a GP0 colour word with red in
        // the LOW byte. Three roles two `i16`s and a `u32` could carry in any
        // order, so this pins all three at once.
        let p = screen_effect_push_prim(8, 2, 0x0000_00FF);
        let ScreenPrim::Flat(q) = p else {
            panic!("the push is a flat quad");
        };
        assert_eq!(q.ot_index, 8, "`a0` is the OT bucket");
        assert_eq!(q.abr_mode, 2, "`a1` is the ABR equation");
        assert!(q.semi_transparent);
        // Red low in, red out - a forwarded word would read as pure blue.
        assert_eq!(q.color, [0xFF, 0, 0, 0xFF]);
        // ... and the whole display rect, which is what makes it a wash.
        assert_eq!(
            q.xy,
            [
                (0, 0),
                (PSX_DISPLAY_W, 0),
                (0, PSX_DISPLAY_H),
                (PSX_DISPLAY_W, PSX_DISPLAY_H)
            ]
        );
    }

    #[test]
    fn a_push_clamps_the_bucket_and_masks_the_equation_the_way_retail_does() {
        // `bgez s1` at `0x80024F00` floors a negative bucket at zero, and the
        // draw-mode word only carries two bits of `a1` (`(a1 << 5) | 0xE`).
        let ScreenPrim::Flat(q) = screen_effect_push_prim(-3, 6, 0x0080_8080) else {
            panic!("flat");
        };
        assert_eq!(q.ot_index, 0);
        assert_eq!(q.abr_mode, 2);
        assert_eq!(q.color, [0x80, 0x80, 0x80, 0xFF]);
        assert_eq!(screen_effect_push_prims(&[(0, 1, 0)]).len(), 1);
        assert!(screen_effect_push_prims(&[]).is_empty());
    }

    #[test]
    fn the_vertex_field_offsets_match_the_layout_hosts_read_as_bytes() {
        // The browser reads this struct as raw bytes with hand-written
        // attribute offsets, so a field reorder has to fail here rather than
        // in a shader that silently samples the wrong words.
        assert_eq!(SCREEN_VERTEX_STRIDE, 48);
        let v = ScreenVertex {
            pos: [0.0; 2],
            uv: [0.0; 2],
            cba_tsb: [0; 2],
            color: [0.0; 4],
            flags: 0,
            depth: 0.0,
        };
        let base = &v as *const _ as usize;
        let off = |p: *const u8| (p as usize - base) as u64;
        assert_eq!(off(v.pos.as_ptr() as *const u8), SCREEN_VERTEX_OFF_POS);
        assert_eq!(off(v.uv.as_ptr() as *const u8), SCREEN_VERTEX_OFF_UV);
        assert_eq!(
            off(v.cba_tsb.as_ptr() as *const u8),
            SCREEN_VERTEX_OFF_CBA_TSB
        );
        assert_eq!(off(v.color.as_ptr() as *const u8), SCREEN_VERTEX_OFF_COLOR);
        assert_eq!(
            off(&v.flags as *const u32 as *const u8),
            SCREEN_VERTEX_OFF_FLAGS
        );
        assert_eq!(
            off(&v.depth as *const f32 as *const u8),
            SCREEN_VERTEX_OFF_DEPTH
        );
    }

    /// Only a quad that carries a depth takes part in the depth test; every
    /// other emitter's vertices keep the flag clear and a zero depth, which
    /// is the behaviour they had before the channel existed.
    #[test]
    fn only_a_depth_carrying_quad_is_depth_tested() {
        let plain = fade_prim(0x102030, 0, 3);
        let marker = world_map_marker_prim(
            [(0, 0), (4, 0), (0, 4), (4, 4)],
            [1, 2, 3, 255],
            Some([0.25, 0.5, 0.75, 1.0]),
        );
        let bare = world_map_marker_prim([(0, 0), (4, 0), (0, 4), (4, 4)], [1, 2, 3, 255], None);
        let geo = build_geometry(&[plain, marker, bare], 320, 240);
        // OT order: fade (bucket 3) first, then the two markers (bucket 0)
        // later-submitted first.
        let (fade, rest) = geo.vertices.split_at(4);
        assert!(
            fade.iter()
                .all(|v| v.flags & FLAG_DEPTH_TESTED == 0 && v.depth == 0.0)
        );
        let (bare_v, marker_v) = rest.split_at(4);
        assert!(bare_v.iter().all(|v| v.flags & FLAG_DEPTH_TESTED == 0));
        assert!(marker_v.iter().all(|v| v.flags & FLAG_DEPTH_TESTED != 0));
        assert_eq!(
            marker_v.iter().map(|v| v.depth).collect::<Vec<_>>(),
            vec![0.25, 0.5, 0.75, 1.0]
        );
    }

    #[test]
    fn a_line_is_a_one_pixel_quad_along_its_segment() {
        let q = line_quad((10.0, 20.0), (60.0, 20.0), [1, 2, 3, 255], true, 0, 4).unwrap();
        let ys: Vec<i16> = q.xy.iter().map(|c| c.1).collect();
        assert_eq!(ys.iter().max().unwrap() - ys.iter().min().unwrap(), 1);
        assert_eq!(q.xy.iter().map(|c| c.0).max(), Some(60));
        assert!(line_quad((5.0, 5.0), (5.0, 5.0), [0; 4], false, 0, 0).is_none());
    }

    #[test]
    fn sky_band_quads_sit_on_the_far_plane_behind_the_scene() {
        use crate::world_map_sky::{SKY_CLUT, SKY_TPAGE, SkySprite};
        let s = SkySprite {
            x: 0,
            y: 0,
            u: 87,
            v: 188,
            w: 41,
            h: 68,
            color: 0x80_8080,
        };
        let prims = sky_band_prims(&[s]);
        let quads: Vec<_> = prims
            .iter()
            .map(|p| match p {
                ScreenPrim::Textured(q) => *q,
                ScreenPrim::Flat(_) => panic!("sky sprite is textured"),
            })
            .collect();
        // `v + h` = 256: the rows but the last read one texel a row up to
        // `255`, and the last row reads `255`, as the sprite does.
        assert_eq!(quads.len(), 2);
        assert_eq!(quads[0].xy, [(0, 0), (41, 0), (0, 67), (41, 67)]);
        assert_eq!(quads[0].uv, [(87, 188), (128, 188), (87, 255), (128, 255)]);
        assert_eq!(quads[1].xy, [(0, 67), (41, 67), (0, 68), (41, 68)]);
        assert_eq!(quads[1].uv, [(87, 255), (128, 255), (87, 255), (128, 255)]);
        for q in &quads {
            assert_eq!((q.clut, q.tpage), (SKY_CLUT, SKY_TPAGE));
            assert!(!q.semi_transparent);
            assert_eq!(q.depth.map(|d| d.get()), Some([1.0; 4]));
            assert_eq!(q.ot_index, WORLD_MAP_SKY_OT);
        }
        // A sprite whose edge fits a `u8` stays one quad.
        let first = SkySprite { v: 60, ..s };
        assert_eq!(sky_band_prims(&[first]).len(), 1);
        // The foot carries the last row on, and nothing where the band
        // already reaches.
        let end = s.y + s.h;
        assert!(sky_band_foot_prims(&[s], end).is_empty());
        for p in sky_band_foot_prims(&[s], end + 40) {
            let ScreenPrim::Textured(q) = p else {
                panic!("a textured quad")
            };
            assert_eq!((q.xy[0].1, q.xy[2].1), (end, end + 40));
            assert!(q.uv.iter().all(|c| c.1 == 255));
        }
    }
    /// A fill run out to one display edge (the darkness mask's side fill)
    /// reaches the widened frame's edge on that side; its inner edge, and a
    /// quad that only crosses the edge, keep their stage place.
    #[test]
    fn widened_geometry_carries_an_edge_fill_to_the_widened_edge() {
        let mut fill = display_rect_flat_quad([0, 0, 0, 128], true, 0, 0);
        if let ScreenPrim::Flat(q) = &mut fill {
            q.xy = [(200, 60), (320, 60), (200, 180), (320, 180)];
        }
        let mut crossing = fill;
        if let ScreenPrim::Flat(q) = &mut crossing {
            q.xy = [(-12, 60), (40, 60), (-12, 180), (40, 180)];
            q.ot_index = 1;
        }
        let prims = [fill, crossing];
        let base = build_geometry(&prims, 320, 240);
        let wide = build_geometry_widened(&prims, 320, 240, 2.0);
        let order = order_primitives(&prims);
        for (k, &pi) in order.iter().enumerate() {
            for i in 0..4 {
                let (b, w) = (base.vertices[k * 4 + i].pos, wide.vertices[k * 4 + i].pos);
                if pi == 0 && b[0] >= 1.0 {
                    assert_eq!(w[0], 1.0, "the fill's outer edge");
                } else {
                    assert!((w[0] - b[0] / 2.0).abs() < 1e-6, "stage place");
                }
            }
        }
    }

    /// An attached light standing on column `0` (Rim Elm's Genesis tree glow
    /// at night, `town0b`): its fan apex and its ring's first corners sit on
    /// the column, but they are a shape's corners, not an edge fill's - every
    /// corner of the additive pool keeps its stage place in a widened view.
    #[test]
    fn widened_geometry_keeps_a_light_pool_on_column_zero_in_place() {
        use legaia_engine_vm::field_actor_billboard::{SpriteRect, light_pool_polys};
        let rect = SpriteRect {
            centre_x: 0,
            centre_y: 58,
            width: 68,
            height: 108,
        };
        let prims = light_pool_prims(1, &light_pool_polys(&rect, 0x60_6000, 0));
        assert!(
            prims.iter().any(|p| p.corners().iter().any(|c| c.0 == 0)),
            "the pool touches column 0"
        );
        let base = build_geometry(&prims, 320, 240);
        let wide = build_geometry_widened(&prims, 320, 240, 1592.0 / 960.0);
        let order = order_primitives(&prims);
        let mut shapes = 0;
        for (k, &pi) in order.iter().enumerate() {
            // The bands above and below the ellipse span the display in
            // colour B: fills, which do reach the widened edge.
            let ScreenPrim::Flat(q) = &prims[pi] else {
                unreachable!()
            };
            if q.gouraud.is_some_and(|g| g.iter().all(|c| *c == g[0])) {
                continue;
            }
            shapes += 1;
            let (b, w) = (
                &base.vertices[k * 4..k * 4 + 4],
                &wide.vertices[k * 4..k * 4 + 4],
            );
            for (b, w) in b.iter().zip(w) {
                assert!(
                    (w.pos[0] - b.pos[0] * 960.0 / 1592.0).abs() < 1e-6,
                    "corner {:?} left its stage place for {:?}",
                    b.pos,
                    w.pos
                );
            }
        }
        assert_eq!(shapes, 32, "sixteen fan triangles and sixteen ring quads");
        // The darkness mask's side fills (flat colour B) still run out to the
        // widened edge.
        let mask = light_pool_prims(2, &light_pool_polys(&rect, 0, 0x30_3030));
        let edge = mask
            .iter()
            .filter(|p| reaches_display_edge(p, 320).iter().any(|&e| e))
            .count();
        assert!(edge > 0, "the mask's fills reach the edge");
    }

    /// A pool seen from close up is wider than the display. Its ring
    /// segments then cross both edges and keep their place, while the mask's
    /// side fills still run out to the edge from rims past the other one.
    #[test]
    fn widened_geometry_keeps_a_shape_wider_than_the_display_in_place() {
        let place = |q: [(i16, i16); 4], gouraud: bool| {
            let mut p = display_rect_flat_quad([10, 20, 30, 128], true, 1, 0);
            if let ScreenPrim::Flat(f) = &mut p {
                f.xy = q;
                if gouraud {
                    f.gouraud = Some([[9, 9, 9, 0], [9, 9, 9, 0], [0; 4], [0; 4]]);
                }
            }
            reaches_display_edge(&p, 320)
        };
        let ring = [(-30, 40), (330, 90), (-60, 20), (400, 80)];
        assert_eq!(place(ring, true), [false; 4], "a ring segment");
        assert_eq!(place(ring, false), [false; 4], "the same shape, flat");
        let on_edge = [(0, 40), (330, 90), (-60, 20), (400, 80)];
        assert_eq!(place(on_edge, false), [false; 4], "one corner passing by");
        let fill = [(-20, 40), (-8, 60), (320, 40), (320, 60)];
        assert_eq!(
            place(fill, false),
            [false, false, true, true],
            "a side fill"
        );
        let rim_on_edge = [(320, 40), (300, 60), (320, 40), (320, 60)];
        assert_eq!(
            place(rim_on_edge, false),
            [false, false, true, true],
            "the rim on the edge column holds it, and the fill goes out"
        );
        let rim_along_edge = [(0, 40), (0, 60), (0, 40), (0, 60)];
        assert_eq!(place(rim_along_edge, false), [false, false, true, true]);
        let wash = [(-8, 40), (328, 40), (-8, 60), (328, 60)];
        assert_eq!(place(wash, true), [true; 4], "a wash past both edges");
    }

    #[test]
    fn widened_geometry_keeps_the_column_and_stretches_full_width_washes() {
        let wash = display_rect_flat_quad([0, 0, 0, 128], true, 0, 0);
        let mut boxq = wash;
        if let ScreenPrim::Flat(q) = &mut boxq {
            q.xy = [(80, 40), (240, 40), (80, 200), (240, 200)];
            q.ot_index = 1;
        }
        let prims = [wash, boxq];
        let base = build_geometry(&prims, 320, 240);
        assert_eq!(build_geometry_widened(&prims, 320, 240, 1.0), base);
        let wide = build_geometry_widened(&prims, 320, 240, 1.5);
        let order = order_primitives(&prims);
        for (k, &pi) in order.iter().enumerate() {
            for i in 0..4 {
                let (b, w) = (base.vertices[k * 4 + i].pos, wide.vertices[k * 4 + i].pos);
                assert_eq!(b[1], w[1]);
                if pi == 0 {
                    assert_eq!(w[0], b[0], "the wash spans the widened frame");
                } else {
                    assert!(
                        (w[0] - b[0] / 1.5).abs() < 1e-6,
                        "the box keeps its stage place"
                    );
                }
            }
        }
    }

    /// Per pixel centre of a `w x h` grid, the draw events a host issues over
    /// it: each run in order, a semi run as its STP pass over its quads then
    /// its blend pass, each event naming the quad by its first vertex.
    fn pixel_events(geo: &OverlayGeometry, w: usize, h: usize) -> Vec<Vec<(u8, [u32; 2])>> {
        let id = |q: usize| {
            let v = &geo.vertices[q * 4];
            [v.pos[0].to_bits(), v.pos[1].to_bits()]
        };
        let covers = |q: usize, x: f32, y: f32| {
            let p = |i: usize| geo.vertices[q * 4 + i].pos;
            let tri = |a: [f32; 2], b: [f32; 2], c: [f32; 2]| {
                let e = |p0: [f32; 2], p1: [f32; 2]| {
                    (p1[0] - p0[0]) * (y - p0[1]) - (p1[1] - p0[1]) * (x - p0[0])
                };
                let (d0, d1, d2) = (e(a, b), e(b, c), e(c, a));
                (d0 >= 0.0 && d1 >= 0.0 && d2 >= 0.0) || (d0 <= 0.0 && d1 <= 0.0 && d2 <= 0.0)
            };
            tri(p(0), p(1), p(2)) || tri(p(1), p(2), p(3))
        };
        let mut out = vec![Vec::new(); w * h];
        for (pix, ev) in out.iter_mut().enumerate() {
            // Off the exact centre, so a centre on a shared boundary goes to
            // one side as a rasteriser's fill rule gives it.
            let x = ((pix % w) as f32 + 0.5013) / w as f32 * 2.0 - 1.0;
            let y = 1.0 - ((pix / w) as f32 + 0.4987) / h as f32 * 2.0;
            for r in &geo.runs {
                let qs = r.index_start as usize / 6..(r.index_start + r.index_count) as usize / 6;
                let passes: &[u8] = match r.class {
                    BlendClass::Opaque => &[0],
                    BlendClass::Semi(_) => &[1, 2],
                };
                for &pass in passes {
                    for q in qs.clone().filter(|&q| covers(q, x, y)) {
                        ev.push((pass, id(q)));
                    }
                }
            }
        }
        out
    }

    /// Random overlapping quads in random classes: the merged runs draw every
    /// pixel's primitives in the same order and pass grouping as the
    /// unmerged ones, and take fewer draws.
    #[test]
    fn merged_runs_draw_every_pixel_as_the_unmerged_runs_do() {
        let mut seed = 0x1234_5678u32;
        let mut rnd = |n: u32| {
            seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
            (seed >> 8) % n
        };
        let mut merged_any = false;
        for trial in 0..60 {
            let n = 4 + rnd(40) as usize;
            let size = 8 + rnd(if trial % 2 == 0 { 30 } else { 120 }) as i16;
            let prims: Vec<ScreenPrim> = (0..n)
                .map(|i| {
                    let (x, y) = (rnd(300) as i16, rnd(220) as i16);
                    let semi = rnd(2) == 0;
                    let abr = rnd(2) as u8;
                    ScreenPrim::Flat(FlatQuad {
                        xy: [(x, y), (x + size, y), (x, y + size), (x + size, y + size)],
                        color: [i as u8, 0, 0, 255],
                        gouraud: None,
                        semi_transparent: semi,
                        abr_mode: abr,
                        ot_index: rnd(8),
                        depth: None,
                    })
                })
                .collect();
            let plain = build_geometry_ordered(&prims, 320, 240);
            let merged = build_geometry(&prims, 320, 240);
            assert_eq!(plain.indices, merged.indices);
            assert!(merged.runs.len() <= plain.runs.len());
            merged_any |= merged.runs.len() < plain.runs.len();
            assert_eq!(
                pixel_events(&plain, 160, 120),
                pixel_events(&merged, 160, 120),
                "trial {trial}: a pixel's draw events moved"
            );
        }
        assert!(merged_any, "the trials merge some runs");
    }

    /// The shatter's shape: tiles apart from each other, each a semi face
    /// and an opaque face sorted together. Unmerged, the classes alternate
    /// quad by quad; merged, the whole grid draws in one run of each.
    #[test]
    fn a_grid_of_separate_tiles_draws_in_one_run_per_class() {
        let mut prims = Vec::new();
        for row in 0..6i16 {
            for col in 0..8i16 {
                let (x, y) = (col * 40, row * 40);
                let face = |semi: bool, ot: u32| {
                    ScreenPrim::Flat(FlatQuad {
                        xy: [(x, y), (x + 30, y), (x, y + 30), (x + 30, y + 30)],
                        color: [255, 255, 255, 255],
                        gouraud: None,
                        semi_transparent: semi,
                        abr_mode: 1,
                        ot_index: ot,
                        depth: None,
                    })
                };
                let ot = (row * 8 + col) as u32 * 2;
                prims.push(face(true, ot + 1));
                prims.push(face(false, ot));
            }
        }
        let plain = build_geometry_ordered(&prims, 320, 240);
        let merged = build_geometry(&prims, 320, 240);
        assert_eq!(plain.runs.len(), 96);
        assert_eq!(merged.runs.len(), 2);
        assert_eq!(
            pixel_events(&plain, 160, 120),
            pixel_events(&merged, 160, 120)
        );
    }

    /// The battle-entry shatter's own frames, every sub-style: the merged
    /// runs draw every pixel as the unmerged ones do, in a fraction of the
    /// draws.
    #[test]
    fn the_shatter_merges_and_draws_every_pixel_as_unmerged() {
        use crate::battle_intro::{BattleIntro, IntroQuadTable};
        use crate::battle_intro_particles::IntroEnv;
        use crate::battle_intro_styles::IntroStyle;
        for sub in 0..3 {
            let (mut env, mut trig) = (IntroEnv::new(1), IntroEnv::new(1));
            let mut it = BattleIntro::new(
                IntroStyle::TileShatter,
                sub,
                132,
                IntroQuadTable::neutral(),
                &mut env,
                &mut trig,
                [0, 1, 0x11, 0x12],
            );
            for e in 0..50i16 {
                let prims = it.tick(e, 1).prims;
                if e % 16 != 8 {
                    continue;
                }
                let plain = build_geometry_ordered(&prims, 320, 240);
                let merged = build_geometry(&prims, 320, 240);
                assert!(
                    merged.runs.len() * 3 < plain.runs.len(),
                    "sub {sub} clock {e}: {} runs merge to {}",
                    plain.runs.len(),
                    merged.runs.len()
                );
                assert_eq!(
                    pixel_events(&plain, 160, 120),
                    pixel_events(&merged, 160, 120),
                    "sub {sub} clock {e}"
                );
            }
        }
    }

    /// A list whose classes never repeat is left exactly as built.
    #[test]
    fn a_list_with_no_repeated_class_is_left_as_built() {
        let wash = display_rect_flat_quad([0, 0, 0, 128], true, 0, 0);
        let opaque = display_rect_flat_quad([9, 9, 9, 255], false, 0, 1);
        let prims = [wash, opaque];
        assert_eq!(
            build_geometry(&prims, 320, 240),
            build_geometry_ordered(&prims, 320, 240)
        );
    }
}
