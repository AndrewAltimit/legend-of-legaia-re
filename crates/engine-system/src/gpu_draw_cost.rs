//! What one frame's ordering table costs the PSX GPU to draw, in hblanks.
//!
//! The engine half of the GPU draw-time model `scripts/mednafen/gpu_cost.py`
//! (and the probe library's `gpu_cost.lua`) runs over a retail table: each
//! polygon is priced on the v2 GPU's measured costs as DuckStation's
//! `src/core/gpu.cpp` records them (the polygon setup table by kind,
//! `AddDrawTriangleTicks`' pixel and row terms), and each linked-list node on
//! the DMA2 costs `src/core/dma.cpp` records (a header read of `8`, a block
//! setup of `5`, a cycle a word). Every figure is in CPU cycles; one NTSC
//! scanline is `3413` video cycles, `3413 * 7 / 11` CPU cycles. Nothing is
//! fitted to a capture.
//!
//! Retail's frame-cost entry is `max(cpu, dma + draw of the previous pass's
//! table)` from one vsync (`docs/subsystems/battle-stage-camera/frame-cost-console.md`, "What a
//! real console's frame costs"). The engine's CPU term is a table read off
//! PCSX-Redux, whose GPU is free; this module prices the GPU half off the
//! frame the host drew, for the opt-in frame-step source
//! `WorldToggles::battle_gpu_cost_step`.
//!
//! The host hands it triangles, not packets: a mesh's quads arrive as the
//! libgs split `(v0, v1, v2)` + `(v1, v3, v2)`, which [`add_mesh_draw`]
//! pairs back into one quad, so a quad takes the quad setup once. Of the rectangles, lines and fills the
//! Python model also prices, the engine has a source for one: the black tile a
//! battle table opens on ([`TableCost::add_battle_clear`]).
//!
//! A second price rides along: the same table on mednafen's own rules
//! ([`mednafen`], `GpuTiming::Mednafen`), the rules the mednafen captures
//! measure. It is what [`TableCost::total_hblanks_for`] hands over when the
//! opt-in `WorldToggles::gpu_cost_timing` asks for it; the DuckStation figure
//! stays the default.
//!
//! REF: DrawOTag (the table walk this prices)

pub mod mednafen;

/// Whose GPU timing rules price a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum GpuTiming {
    /// DuckStation's measured v2 GPU costs, a table's draw plus its DMA
    /// (`scripts/mednafen/gpu_cost.py`'s `ot_cost`).
    #[default]
    DuckStation,
    /// Mednafen's own rules ([`mednafen`]): the drawing and the DMA in
    /// series, texture and CLUT cache misses, mednafen's line length.
    Mednafen,
}

/// One NTSC scanline in CPU cycles (the video clock is the CPU's `* 11 / 7`).
pub const HBLANK_CPU_CYCLES: f64 = 3413.0 * 7.0 / 11.0;

/// The battle ordering table's length (`0x1F8003A6`, `4096` in every
/// battle state): every bucket is a list node the DMA walks, empty or not.
pub const BATTLE_OT_LEN: u32 = 4096;

/// The field ordering table's length (`0x1F8003A6`, `2048` in every field
/// state).
pub const FIELD_OT_LEN: u32 = 2048;

/// The flat tile every battle table opens on (`0x60000000`, in the farthest
/// bucket): the stage's `320 x 228` in black, which the host clears to instead.
pub const BATTLE_CLEAR: [u64; 2] = [320, 228];

/// DMA2 linked-list costs: a node's header read, a non-empty block's setup.
const LL_HEADER: u64 = 8;
const LL_BLOCK: u64 = 5;

/// What kind of polygon packet a primitive is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct PolyKind {
    /// A four-corner packet (`*4`).
    pub quad: bool,
    /// Gouraud (`G*`): one colour a corner.
    pub shaded: bool,
    /// Textured (`*T*`).
    pub textured: bool,
    /// Semi-transparent (command bit 1).
    pub semi: bool,
}

impl PolyKind {
    /// The setup cost DuckStation records for the packet kind
    /// (`gpu.cpp`, the polygon setup table).
    pub const fn setup_cycles(self) -> u64 {
        match (self.quad, self.shaded, self.textured) {
            (false, false, false) => 50,
            (false, false, true) => 130,
            (false, true, false) => 200,
            (false, true, true) => 295,
            (true, false, false) => 50,
            (true, false, true) => 215,
            (true, true, false) => 335,
            (true, true, true) => 495,
        }
    }

    /// The packet's GP0 words: the command and colour, then per corner its
    /// position, a UV word if textured and a colour word if shaded (the
    /// first corner's colour rides the command word).
    pub const fn words(self) -> u64 {
        let corners = if self.quad { 4 } else { 3 };
        let per = 1 + self.textured as u64 + self.shaded as u64;
        1 + corners * per - self.shaded as u64
    }
}

/// The drawing area the battle pass draws in: `[x0, y0, x1, y1]`, inclusive.
pub const DISPLAY_AREA: [i32; 4] = [0, 0, 319, 239];

/// One triangle's draw cycles (`AddDrawTriangleTicks`): its pixels after
/// the corners are clamped to the drawing area, a cycle a shaded or
/// textured pixel and half one for a flat one (`3/4` semi-transparent), plus
/// a per-row term.
pub fn tri_cycles(v: [[i32; 2]; 3], kind: PolyKind) -> u64 {
    let [x0, y0, x1, y1] = DISPLAY_AREA;
    let c = v.map(|[x, y]| [x.clamp(x0, x1 + 1), y.clamp(y0, y1 + 1)]);
    let twice = i64::from(c[0][0]) * i64::from(c[1][1])
        + i64::from(c[1][0]) * i64::from(c[2][1])
        + i64::from(c[2][0]) * i64::from(c[0][1])
        - i64::from(c[0][0]) * i64::from(c[2][1])
        - i64::from(c[1][0]) * i64::from(c[0][1])
        - i64::from(c[2][0]) * i64::from(c[1][1]);
    let pix = (twice.unsigned_abs()) / 2;
    let ys = [c[0][1], c[1][1], c[2][1]];
    let rows = (ys.iter().max().unwrap_or(&0) - ys.iter().min().unwrap_or(&0)).unsigned_abs();
    let flat = !kind.shaded && !kind.textured;
    let q: u64 = if flat {
        if kind.semi { 3 } else { 2 }
    } else {
        4
    };
    let rt: u64 = 2 + if kind.semi {
        if flat { 3 } else { 1 }
    } else {
        0
    };
    (pix * q).div_ceil(4) + u64::from(rows) * rt
}

/// Whether the GPU drops the polygon unrasterised: a span of `1024` or more
/// across or `512` or more down (DuckStation's `MAX_PRIMITIVE_WIDTH` /
/// `MAX_PRIMITIVE_HEIGHT`), which a corner projected from behind the eye
/// gives.
fn oversized(v: &[[i32; 2]]) -> bool {
    let (mut lo, mut hi) = ([i32::MAX; 2], [i32::MIN; 2]);
    for p in v {
        for k in 0..2 {
            lo[k] = lo[k].min(p[k]);
            hi[k] = hi[k].max(p[k]);
        }
    }
    hi[0] - lo[0] >= 1024 || hi[1] - lo[1] >= 512
}

/// A table's running cost: draw and DMA cycles and the polygons priced.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TableCost {
    pub draw: u64,
    pub dma: u64,
    pub polys: u32,
    /// The same table on mednafen's rules. On an [`Self::ordered`] table it
    /// holds the polygons only once [`Self::settle`] has walked them.
    pub med: mednafen::MedTable,
    /// The packets an ordered table still has to walk, in link order.
    pending: Option<Vec<MedPacket>>,
    /// The bucket the next packet links in ([`Self::link_at`]).
    bucket: u32,
}

/// A polygon an [`TableCost::ordered`] table holds until it is walked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct MedPacket {
    bucket: u32,
    first: [mednafen::Corner; 3],
    second: Option<[mednafen::Corner; 3]>,
    kind: PolyKind,
    tex: Option<TexWords>,
}

/// The battle bucket a primitive links in, off its corners' `SZ`: `OTZ` under
/// `ZSF4 = 0x100` or `ZSF3 = 0x155`, four `OTZ` a word of the table.
pub fn link_bucket(sz_sum: i64, quad: bool) -> u32 {
    let zsf = if quad { 0x100 } else { 0x155 };
    (((zsf * sz_sum) >> 12) >> 2).clamp(0, i64::from(FAR_BUCKET)) as u32
}

/// The table's last word, which the GPU walks first: the ground grid's.
pub const FAR_BUCKET: u32 = BATTLE_OT_LEN - 1;

/// The buckets an arts ghost links behind its own corners (`0x50` bytes,
/// `FUN_80048A08`).
pub const GHOST_BUCKETS: u32 = 20;

/// One packet a leaf linked, at the corners the GTE gave it: what the
/// census hands the table in place of a host mesh's triangles
/// ([`TableCost::add_linked`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct LinkedPacket {
    /// The screen corners in the packet's order (`v3` unused on a
    /// triangle).
    pub xy: [[i32; 2]; 4],
    /// The corners' UVs.
    pub uv: [[u8; 2]; 4],
    pub kind: PolyKind,
    /// The page and palette words of a textured packet.
    pub tex: Option<TexWords>,
    /// The bucket it links in ([`link_bucket`]).
    pub bucket: u32,
}

/// A textured packet's page and palette words: its TSB (texture page and
/// colour mode as the GPU's `E1` word lays them out) and CBA (CLUT).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct TexWords {
    pub tsb: u16,
    pub cba: u16,
}

impl TableCost {
    /// An empty table of `ot_len` buckets: each is a node the DMA reads.
    pub fn new(ot_len: u32) -> Self {
        Self {
            draw: 0,
            dma: u64::from(ot_len) * LL_HEADER,
            polys: 0,
            med: mednafen::MedTable::new(ot_len),
            pending: None,
            bucket: 0,
        }
    }

    /// An empty battle table whose mednafen price walks the packets as the
    /// GPU does: the farthest bucket first, and the last linked first inside
    /// one. The order decides how often the palette and texture caches
    /// reload. Over ten frames of a Mednafen film of
    /// `party_battle_vahn_string_pre` the table in its own order costs `2.3`
    /// to `3.8` hblanks more than the same packets in the order they were
    /// linked, with about three times the palette loads.
    pub fn ordered() -> Self {
        Self {
            pending: Some(Vec::new()),
            ..Self::new(BATTLE_OT_LEN)
        }
    }

    /// Link the packets that follow in `bucket`. Only an ordered table reads
    /// it.
    pub fn link_at(&mut self, bucket: u32) {
        self.bucket = bucket;
    }

    /// Walk an ordered table's packets into [`Self::med`].
    pub fn settle(&mut self) {
        let Some(mut packets) = self.pending.take() else {
            return;
        };
        packets.reverse();
        packets.sort_by_key(|p| std::cmp::Reverse(p.bucket));
        for p in packets {
            self.med_first(p.first, p.kind, p.tex);
            if let Some(c) = p.second {
                self.med_second(c, p.kind, p.tex);
            }
        }
    }

    /// Mednafen's price of a packet's first triangle: its node, setup,
    /// palette load and raster.
    fn med_first(&mut self, c: [mednafen::Corner; 3], kind: PolyKind, tex: Option<TexWords>) {
        if let Some(pending) = self.pending.as_mut() {
            pending.push(MedPacket {
                bucket: self.bucket,
                first: c,
                second: None,
                kind,
                tex,
            });
            return;
        }
        let mut units = mednafen::setup_units(kind, false);
        let cache = match tex {
            Some(t) if kind.textured => {
                self.med.cache.set_page(t.tsb);
                units += self.med.cache.load_clut(t.cba);
                Some(&mut self.med.cache)
            }
            _ => None,
        };
        units += mednafen::triangle_units(c, kind, DISPLAY_AREA, cache);
        self.med.open_packet(kind.words(), units);
    }

    /// Mednafen's price of a quad's second triangle.
    fn med_second(&mut self, c: [mednafen::Corner; 3], kind: PolyKind, tex: Option<TexWords>) {
        if let Some(pending) = self.pending.as_mut() {
            if let Some(p) = pending.last_mut() {
                p.second = Some(c);
            }
            return;
        }
        let cache = (kind.textured && tex.is_some()).then_some(&mut self.med.cache);
        let units = mednafen::setup_units(kind, true)
            + mednafen::triangle_units(c, kind, DISPLAY_AREA, cache);
        self.med.add_to_packet(units);
    }

    /// The figure `timing` gives for the GPU's whole wait, in hblanks,
    /// rounded, as the frame-cost ring stores a duration.
    pub fn total_hblanks_for(&self, timing: GpuTiming) -> u16 {
        let h = match timing {
            GpuTiming::DuckStation => {
                let (d, m) = self.hblanks();
                d + m
            }
            GpuTiming::Mednafen => self.med.hblanks().0,
        };
        h.round().clamp(0.0, f64::from(u16::MAX)) as u16
    }

    /// The battle table's clear ([`BATTLE_CLEAR`]), a flat opaque rectangle
    /// of three words: half a cycle a pixel and two a row past `50` of setup on
    /// DuckStation's costs (`AddDrawRectangleTicks`), a unit a pixel past
    /// `16` on Mednafen's (`Command_DrawSprite`).
    pub fn add_battle_clear(&mut self) {
        let [w, h] = BATTLE_CLEAR;
        self.dma += LL_HEADER + LL_BLOCK + 3;
        self.draw += 50 + ((16 + w * 4) * h).div_ceil(8);
        self.med.open_packet(3, 16 + w * h);
    }

    /// One packet's node: its header, block setup and words.
    fn add_node(&mut self, kind: PolyKind) {
        self.dma += LL_HEADER + LL_BLOCK + kind.words();
        self.polys += 1;
    }

    /// One three-corner packet.
    pub fn add_tri(&mut self, v: [[i32; 2]; 3], kind: PolyKind) {
        let kind = PolyKind {
            quad: false,
            ..kind
        };
        self.add_tri_tex(v.map(|p| (p, [0, 0])), kind, None);
    }

    /// One three-corner packet with its corners' UVs and, when textured,
    /// its page words (the mednafen price walks the texture cache with
    /// them; the DuckStation price reads positions only).
    pub fn add_tri_tex(&mut self, c: [mednafen::Corner; 3], kind: PolyKind, tex: Option<TexWords>) {
        let kind = PolyKind {
            quad: false,
            ..kind
        };
        // Mednafen sets an oversized triangle up and drops its raster
        // (`DrawTriangle`); DuckStation drops the packet.
        self.med_first(c, kind, tex);
        let v = c.map(|(p, _)| p);
        if oversized(&v) {
            return;
        }
        self.add_node(kind);
        self.draw += kind.setup_cycles() + tri_cycles(v, kind);
    }

    /// One Gouraud line packet: four words, and two units a pixel of its
    /// longer axis on Mednafen's walk, one on DuckStation's.
    pub fn add_line(&mut self, a: [i32; 2], b: [i32; 2]) {
        let k = a[0].abs_diff(b[0]).max(a[1].abs_diff(b[1])) as u64 + 1;
        self.dma += LL_HEADER + LL_BLOCK + 4;
        self.polys += 1;
        self.draw += (16 + k).div_ceil(2);
        self.med.open_packet(4, 16 + 2 * k);
    }

    /// One four-corner packet, `v` in the GPU's corner order: drawn as
    /// `(v0, v1, v2)` and `(v1, v2, v3)` under one setup.
    pub fn add_quad(&mut self, v: [[i32; 2]; 4], kind: PolyKind) {
        let kind = PolyKind { quad: true, ..kind };
        let c = v.map(|p| (p, [0, 0]));
        self.med_first([c[0], c[1], c[2]], kind, None);
        self.med_second([c[1], c[2], c[3]], kind, None);
        if oversized(&v) {
            return;
        }
        self.add_node(kind);
        self.draw += kind.setup_cycles()
            + tri_cycles([v[0], v[1], v[2]], kind)
            + tri_cycles([v[1], v[2], v[3]], kind);
    }

    /// The second triangle of a quad already added by its first
    /// ([`Self::add_quad_first`]): its pixels only.
    pub fn add_quad_second(&mut self, v: [[i32; 2]; 3], kind: PolyKind) {
        self.add_quad_second_tex(v.map(|p| (p, [0, 0])), kind, None);
    }

    /// [`Self::add_quad_second`] with UVs and page words.
    pub fn add_quad_second_tex(
        &mut self,
        c: [mednafen::Corner; 3],
        kind: PolyKind,
        tex: Option<TexWords>,
    ) {
        let kind = PolyKind { quad: true, ..kind };
        self.med_second(c, kind, tex);
        let v = c.map(|(p, _)| p);
        if oversized(&v) {
            return;
        }
        self.draw += tri_cycles(v, kind);
    }

    /// The first triangle of a quad whose second arrives on its own
    /// ([`Self::add_quad_second`]): the quad's node and setup and this
    /// triangle's pixels.
    pub fn add_quad_first(&mut self, v: [[i32; 2]; 3], kind: PolyKind) {
        self.add_quad_first_tex(v.map(|p| (p, [0, 0])), kind, None);
    }

    /// [`Self::add_quad_first`] with UVs and page words.
    pub fn add_quad_first_tex(
        &mut self,
        c: [mednafen::Corner; 3],
        kind: PolyKind,
        tex: Option<TexWords>,
    ) {
        let kind = PolyKind { quad: true, ..kind };
        self.med_first(c, kind, tex);
        let v = c.map(|(p, _)| p);
        if oversized(&v) {
            return;
        }
        self.add_node(kind);
        self.draw += kind.setup_cycles() + tri_cycles(v, kind);
    }

    /// One packet a leaf linked: a quad drawn as `(v0, v1, v2)` and
    /// `(v1, v2, v3)` under one setup, as the GPU does, or a triangle.
    pub fn add_linked(&mut self, p: &LinkedPacket) {
        let c = |i: usize| (p.xy[i], p.uv[i]);
        self.link_at(p.bucket);
        if p.kind.quad {
            self.add_quad_first_tex([c(0), c(1), c(2)], p.kind, p.tex);
            self.add_quad_second_tex([c(1), c(2), c(3)], p.kind, p.tex);
        } else {
            self.add_tri_tex([c(0), c(1), c(2)], p.kind, p.tex);
        }
    }

    /// `(draw, dma)` in hblanks.
    pub fn hblanks(&self) -> (f64, f64) {
        (
            self.draw as f64 / HBLANK_CPU_CYCLES,
            self.dma as f64 / HBLANK_CPU_CYCLES,
        )
    }

    /// The GPU's whole wait in hblanks, `draw + dma`, rounded, as the
    /// frame-cost ring stores a duration.
    pub fn total_hblanks(&self) -> u16 {
        let (d, m) = self.hblanks();
        (d + m).round().clamp(0.0, f64::from(u16::MAX)) as u16
    }
}

/// Which faces of a draw reach the table: the renderer's per-draw NCLIP
/// word (`Renderer::set_backface_cull`'s encoding, its low two bits).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Faces {
    /// Both windings (`0`).
    Both,
    /// Counter-clockwise in NDC, the pipelines' front face (`1`).
    Ccw,
    /// Clockwise in NDC (`2`).
    Cw,
}

impl Faces {
    /// The faces a renderer NCLIP word keeps.
    pub const fn of_word(word: u32) -> Self {
        match word & 3 {
            1 => Self::Ccw,
            2 => Self::Cw,
            _ => Self::Both,
        }
    }
}

/// One mesh draw's streams, as the renderer uploaded them: corner positions,
/// per-corner words (`[cba, tsb]` on a textured mesh, `[0, blend]` on an
/// untextured one; the semi-transparency enable is bit 15 of the second
/// either way, the Gouraud tag bit 14 of a TSB), corner colours and the
/// triangle list.
#[derive(Debug, Clone, Copy)]
pub struct MeshStreams<'a> {
    pub positions: &'a [[f32; 3]],
    pub words: &'a [[u16; 2]],
    pub colors: &'a [[u8; 3]],
    pub indices: &'a [u32],
    pub textured: bool,
    /// Corner UVs, for the mednafen price's texture cache; empty when the
    /// host kept none (that price then leaves the cache misses out).
    pub uvs: &'a [[u8; 2]],
}

/// The Gouraud tag of a TSB word (`legaia_tmd::mesh::TSB_GOURAUD_BIT`).
const TSB_GOURAUD: u16 = 0x4000;
/// The flat tag, which outranks it (`legaia_tmd::mesh::TSB_FLAT_QUAD_BIT`).
const TSB_FLAT: u16 = 0x0400;
/// The semi-transparency enable of a TSB / blend word.
const WORD_SEMI: u16 = 0x8000;

/// The quad two neighbouring triangles of a mesh split, if they are one
/// packet's: the same page word and one shared edge. The builders cut a quad
/// along its `v1 - v2` diagonal over four corners the halves share by index,
/// the renderer's own rule (`prim_near_reject::prim_corner_plan`). Where a
/// posed mesh gave each triangle corners of its own, the halves are matched
/// by position, and then only in that cut: each half's own corner is `v0` or
/// `v3`, the diagonal's two corners stand in the packet's order or its
/// mirror's, and they carry one UV and one colour. Two triangles fanned from
/// `v0` (`legaia_tmd::mesh::fan_quads_from_first_corner`), which retail links
/// as two packets, share `v0` and stay two.
/// `[lone, shared, shared, lone]`, the packet's corner order.
pub(crate) fn split_quad(mesh: &MeshStreams<'_>, a: [u32; 3], b: [u32; 3]) -> Option<[u32; 4]> {
    let word = |i: u32| mesh.words.get(i as usize).copied().unwrap_or([0, 0]);
    if word(a[0]) != word(b[0]) {
        return None;
    }
    let mut lone = b.into_iter().filter(|v| !a.contains(v));
    match (lone.next(), lone.next()) {
        (Some(d), None) => {
            let mut shared = a.into_iter().filter(|v| b.contains(v));
            let lone_a = a.into_iter().find(|v| !b.contains(v))?;
            return Some([lone_a, shared.next()?, shared.next()?, d]);
        }
        (Some(_), Some(_)) => {}
        (None, _) => return None,
    }
    let same = |i: u32, j: u32| {
        let (i, j) = (i as usize, j as usize);
        i == j
            || (mesh.positions.get(i) == mesh.positions.get(j)
                && mesh.uvs.get(i) == mesh.uvs.get(j)
                && mesh.colors.get(i) == mesh.colors.get(j))
    };
    let [v0, v1, v2] = a;
    // `(v0, v1, v2)` + `(v1, v3, v2)`, or the mirrored copy's
    // `(v0, v2, v1)` + `(v1, v2, v3)`.
    let v3 = if same(b[0], v1) && same(b[2], v2) {
        b[1]
    } else if same(b[0], v2) && same(b[1], v1) {
        b[2]
    } else {
        return None;
    };
    (mesh.positions.get(v0 as usize) != mesh.positions.get(v3 as usize)).then_some([v0, v1, v2, v3])
}

/// Whether the fragment stage drops a double-sided pair's copy (CBA bit 15,
/// `legaia_tmd::mesh::mark_double_sided_pairs`): it draws only while it does
/// not face NDC-counter-clockwise. `ccw` is the triangle's facing.
pub(crate) fn drops_paired_copy(textured: bool, cba: u16, ccw: bool) -> bool {
    textured && cba & 0x8000 != 0 && ccw
}

/// Add every triangle of one draw - its streams, its column-major
/// view-projection onto the `320 x 240` display and the faces it keeps - to
/// `cost`. A mesh's quads arrive split in two triangles
/// (`legaia_tmd::mesh`); such a pair links as one quad
/// packet (`split_quad`). A triangle with a corner on or behind the eye (`w <= 0`) is not
/// linked, as retail's near reject drops it before the table; one whose
/// winding the draw culls is not linked either (GTE `NCLIP`).
pub fn add_mesh_draw(cost: &mut TableCost, mesh: MeshStreams<'_>, m: &[f32; 16], faces: Faces) {
    add_tested_mesh_draw(cost, mesh, m, faces, false);
}

/// Whether every corner stands past one edge of the display: what the leaves'
/// off-screen test drops before the table.
///
/// REF: FUN_80044798 (`0x800447C0..0x80044894`)
fn past_an_edge(v: &[mednafen::Corner]) -> bool {
    v.iter().all(|(p, _)| p[1] < 0)
        || v.iter().all(|(p, _)| p[1] >= 240)
        || v.iter().all(|(p, _)| p[0] <= 0)
        || v.iter().all(|(p, _)| p[0] >= 320)
}

/// [`add_mesh_draw`] with the leaves' off-screen test on every packet
/// (`tested`), as the battle stage's bank runs it. The host's stage mesh
/// holds every face round the arena, and a face off the display still costs
/// the GPU its setup: some seventy of them stood the wait `16` hblanks over
/// retail's on `party_battle_noa_string_pre`.
pub fn add_tested_mesh_draw(
    cost: &mut TableCost,
    mesh: MeshStreams<'_>,
    m: &[f32; 16],
    faces: Faces,
    tested: bool,
) {
    let tris = mesh.indices.as_chunks::<3>().0;
    // A draw seated on one depth (the ground grid) links in the far bucket.
    let d = m[14] / m[15];
    let far = (0..4).all(|i| (m[4 * i + 2] - d * m[4 * i + 3]).abs() <= 1e-5 * m[4 * i + 3].abs());
    let bucket = |corners: &[u32]| -> u32 {
        if far {
            return FAR_BUCKET;
        }
        let sz = |&i: &u32| {
            mesh.positions.get(i as usize).map_or(0, |p| {
                (m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15]).clamp(0.0, 65535.0) as i64
            })
        };
        link_bucket(corners.iter().map(sz).sum(), corners.len() == 4)
    };
    let project = |i: u32| -> Option<([i32; 2], [f32; 2])> {
        let p = *mesh.positions.get(i as usize)?;
        let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
        let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
        let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
        if w <= 1e-6 {
            return None;
        }
        let n = [x / w, y / w];
        let sx = (n[0] * 0.5 + 0.5) * 320.0;
        let sy = (0.5 - n[1] * 0.5) * 240.0;
        Some((
            [
                sx.round().clamp(-4096.0, 4096.0) as i32,
                sy.round().clamp(-4096.0, 4096.0) as i32,
            ],
            n,
        ))
    };
    let mut k = 0;
    while k < tris.len() {
        let t = tris[k];
        let word = mesh.words.get(t[0] as usize).copied().unwrap_or([0, 0]);
        let next = tris.get(k + 1).copied();
        cost.link_at(bucket(&t));
        let paired = next.is_some_and(|b| split_quad(&mesh, t, b).is_some());
        let corners = |t: [u32; 3]| -> Option<[([i32; 2], [f32; 2]); 3]> {
            Some([project(t[0])?, project(t[1])?, project(t[2])?])
        };
        let kept = |c: &[([i32; 2], [f32; 2]); 3]| {
            let (a, b, d) = (c[0].1, c[1].1, c[2].1);
            let cross = (b[0] - a[0]) * (d[1] - a[1]) - (d[0] - a[0]) * (b[1] - a[1]);
            if drops_paired_copy(mesh.textured, word[0], cross > 0.0) {
                return false;
            }
            match faces {
                Faces::Both => true,
                Faces::Ccw => cross > 0.0,
                Faces::Cw => cross < 0.0,
            }
        };
        let colour = |i: u32| mesh.colors.get(i as usize).copied();
        let kind = PolyKind {
            quad: false,
            shaded: (mesh.textured && word[1] & (TSB_GOURAUD | TSB_FLAT) == TSB_GOURAUD)
                || colour(t[0]) != colour(t[1])
                || colour(t[0]) != colour(t[2]),
            textured: mesh.textured,
            semi: word[1] & WORD_SEMI != 0,
        };
        let uv = |i: u32| mesh.uvs.get(i as usize).copied().unwrap_or([0, 0]);
        let screen = |c: [([i32; 2], [f32; 2]); 3], t: [u32; 3]| {
            [(c[0].0, uv(t[0])), (c[1].0, uv(t[1])), (c[2].0, uv(t[2]))]
        };
        let tex = (mesh.textured && !mesh.uvs.is_empty()).then_some(TexWords {
            tsb: word[1] & !(TSB_GOURAUD | WORD_SEMI),
            cba: word[0] & 0x7FFF,
        });
        let lone = |cost: &mut TableCost, c: [mednafen::Corner; 3], kind, tex| {
            if !tested || !past_an_edge(&c) {
                cost.add_tri_tex(c, kind, tex);
            }
        };
        let first = corners(t).filter(kept);
        if paired && let Some(b) = next {
            let second = corners(b).filter(kept);
            match (first, second) {
                (Some(f), Some(s)) => {
                    let (f, s) = (screen(f, t), screen(s, b));
                    if !tested || !past_an_edge(&[f, s].concat()) {
                        cost.add_quad_first_tex(f, kind, tex);
                        cost.add_quad_second_tex(s, kind, tex);
                    }
                }
                (Some(c), None) => lone(cost, screen(c, t), kind, tex),
                (None, Some(c)) => lone(cost, screen(c, b), kind, tex),
                (None, None) => {}
            }
            k += 2;
        } else {
            if let Some(f) = first {
                lone(cost, screen(f, t), kind, tex);
            }
            k += 1;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A line is one packet of its longer axis' pixels, however steep.
    #[test]
    fn a_line_costs_its_longer_axis() {
        let cost = |b| {
            let mut c = TableCost::new(0);
            c.add_line([10, 10], b);
            assert_eq!(c.polys, 1);
            c.draw
        };
        assert_eq!(cost([13, 49]), (16 + 40) / 2);
        assert_eq!(cost([13, 49]), cost([49, 13]));
    }

    const GT: PolyKind = PolyKind {
        quad: false,
        shaded: true,
        textured: true,
        semi: false,
    };

    /// An ordered table walks the farthest bucket first, the last linked
    /// first inside one, and reloads its palette by that order; `draw` and
    /// `dma` do not read it.
    #[test]
    fn an_ordered_table_reloads_by_depth() {
        let price = |mut t: TableCost, buckets: [u32; 4]| {
            for (b, cba) in buckets.into_iter().zip([1, 1, 2, 2]) {
                t.link_at(b);
                let c = [([0, 0], [0, 0]), ([8, 0], [8, 0]), ([0, 8], [0, 8])];
                t.add_tri_tex(c, GT, Some(TexWords { tsb: 0, cba }));
            }
            t.settle();
            (t.med.cycles(), t.draw, t.dma)
        };
        let linked = price(TableCost::new(BATTLE_OT_LEN), [9, 5, 7, 3]);
        let grouped = price(TableCost::ordered(), [9, 8, 7, 6]);
        let mixed = price(TableCost::ordered(), [9, 5, 7, 3]);
        assert_eq!(grouped, linked, "the same runs of one palette");
        assert!(mixed.0 > grouped.0, "{mixed:?} {grouped:?}");
        assert_eq!((mixed.1, mixed.2), (linked.1, linked.2));
    }

    /// A tested draw leaves out the packet past one edge and keeps the one
    /// that crosses it.
    #[test]
    fn a_tested_draw_drops_what_the_leaves_drop() {
        let ident = [
            1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0, 0.0, 0.0, 0.0, 1.0,
        ];
        let polys = |x: f32, tested| {
            let positions = [[x, 0.0, 0.0], [x + 0.5, 0.0, 0.0], [x, 0.5, 0.0]];
            let mesh = MeshStreams {
                positions: &positions,
                words: &[[0, 0]; 3],
                colors: &[],
                indices: &[0, 1, 2],
                textured: false,
                uvs: &[],
            };
            let mut t = TableCost::new(1);
            add_tested_mesh_draw(&mut t, mesh, &ident, Faces::Both, tested);
            t.polys
        };
        assert_eq!((polys(1.25, false), polys(1.25, true)), (1, 0));
        assert_eq!((polys(0.75, false), polys(0.75, true)), (1, 1));
    }

    /// Figures `scripts/mednafen/gpu_cost.py`'s `tri_ticks` and `SETUP`
    /// give for the same corners.
    #[test]
    fn triangle_matches_the_python_model() {
        // tri_ticks(Area(), (10,10),(110,10),(10,60), True, True, False) = 2600
        assert_eq!(tri_cycles([[10, 10], [110, 10], [10, 60]], GT), 2600);
        // Flat semi: pix 2500, q 3 -> 1875, rows 50 * 5 = 250.
        let f = PolyKind {
            semi: true,
            ..Default::default()
        };
        assert_eq!(tri_cycles([[10, 10], [110, 10], [10, 60]], f), 2125);
        // Clamped to the area: a corner far off the right edge.
        assert_eq!(
            tri_cycles([[300, 0], [900, 0], [300, 10]], GT),
            tri_cycles([[300, 0], [320, 0], [300, 10]], GT)
        );
        assert_eq!(GT.setup_cycles(), 295);
        assert_eq!(PolyKind { quad: true, ..GT }.setup_cycles(), 495);
    }

    #[test]
    fn packet_words_by_kind() {
        assert_eq!(GT.words(), 9);
        assert_eq!(PolyKind { quad: true, ..GT }.words(), 12);
        assert_eq!(PolyKind::default().words(), 4);
        let ft4 = PolyKind {
            quad: true,
            textured: true,
            ..Default::default()
        };
        assert_eq!(ft4.words(), 9);
    }

    /// A quad split in two halves costs what the whole quad does.
    #[test]
    fn a_split_quad_costs_the_quad() {
        let v = [[0, 0], [40, 0], [0, 30], [40, 30]];
        let mut whole = TableCost::new(0);
        whole.add_quad(v, GT);
        let mut split = TableCost::new(0);
        split.add_quad_first([v[0], v[1], v[2]], GT);
        split.add_quad_second([v[1], v[3], v[2]], GT);
        assert_eq!(whole, split);
        assert_eq!(whole.polys, 1);
    }

    /// A linked packet costs what the same packet added by hand does, and a
    /// face whose corners collapse onto one line still costs its node and
    /// setup, as retail's leaves link it.
    #[test]
    fn a_linked_packet_costs_its_packet() {
        let v = [[0, 0], [40, 0], [0, 30], [40, 30]];
        let mut hand = TableCost::new(0);
        hand.add_quad(v, GT);
        let mut linked = TableCost::new(0);
        linked.add_linked(&LinkedPacket {
            xy: v,
            kind: PolyKind { quad: true, ..GT },
            ..Default::default()
        });
        assert_eq!(hand, linked);
        let mut line = TableCost::new(0);
        line.add_linked(&LinkedPacket {
            xy: [[5, 5], [10, 5], [20, 5], [0, 0]],
            kind: GT,
            ..Default::default()
        });
        assert_eq!(line.polys, 1);
        assert!(line.draw >= GT.setup_cycles());
    }

    /// A mesh quad, split as the TMD mesh builder splits it, links as one
    /// quad packet; the winding the draw culls links nothing.
    #[test]
    fn a_mesh_quad_links_once() {
        let mut ident = [0.0f32; 16];
        ident[0] = 1.0;
        ident[5] = 1.0;
        ident[10] = 1.0;
        ident[15] = 1.0;
        // NDC corners: v0 top-left, v1 top-right, v2 bottom-left, v3 bottom-right.
        let positions = [
            [-0.5, 0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
        ];
        let words = [[0x7EC1, 0x4000]; 4];
        let colors = [[0x80; 3]; 4];
        let mesh = MeshStreams {
            positions: &positions,
            words: &words,
            colors: &colors,
            indices: &[0, 1, 2, 1, 3, 2],
            textured: true,
            uvs: &[],
        };
        let mut both = TableCost::new(0);
        add_mesh_draw(&mut both, mesh, &ident, Faces::Both);
        let mut whole = TableCost::new(0);
        whole.add_quad([[80, 60], [240, 60], [80, 180], [240, 180]], GT);
        assert_eq!(both, whole);
        // (v0, v1, v2) runs clockwise in NDC.
        let mut ccw = TableCost::new(0);
        add_mesh_draw(&mut ccw, mesh, &ident, Faces::Ccw);
        assert_eq!(ccw, TableCost::new(0));
        let mut cw = TableCost::new(0);
        add_mesh_draw(&mut cw, mesh, &ident, Faces::Cw);
        assert_eq!(cw, whole);
    }

    /// A posed mesh gives each triangle corners of its own: the pair is still
    /// one packet. A double-sided pair's copy that faces the eye links nothing.
    #[test]
    fn a_split_quad_pairs_by_position_and_a_paired_copy_drops() {
        let mut ident = [0.0f32; 16];
        for i in [0, 5, 10, 15] {
            ident[i] = 1.0;
        }
        let (a, b) = ([-0.5, 0.5, 0.5], [0.5, 0.5, 0.5]);
        let (c, d) = ([-0.5, -0.5, 0.5], [0.5, -0.5, 0.5]);
        let price = |positions: [[f32; 3]; 6], cba: u16| {
            let mesh = MeshStreams {
                positions: &positions,
                words: &[[cba, 0x4000]; 6],
                colors: &[[0x80; 3]; 6],
                indices: &[0, 1, 2, 3, 4, 5],
                textured: true,
                uvs: &[],
            };
            let mut t = TableCost::new(0);
            add_mesh_draw(&mut t, mesh, &ident, Faces::Both);
            t
        };
        let mut whole = TableCost::new(0);
        whole.add_quad([[80, 60], [240, 60], [80, 180], [240, 180]], GT);
        // Clockwise in NDC: the copy that stays.
        assert_eq!(price([a, b, c, b, d, c], 0x7EC1), whole);
        assert_eq!(price([a, b, c, b, d, c], 0xFEC1), whole);
        // The other winding: the copy the fragment stage drops.
        assert_eq!(price([a, c, b, b, c, d], 0xFEC1), TableCost::new(0));
    }

    /// The table renderer's fan links two triangles, and so do two that share
    /// an edge under different UVs: neither folds into one quad packet.
    #[test]
    fn two_triangles_on_one_edge_stay_two_packets() {
        let mut ident = [0.0f32; 16];
        for i in [0, 5, 10, 15] {
            ident[i] = 1.0;
        }
        let quad = [
            [-0.5, 0.5, 0.5],
            [0.5, 0.5, 0.5],
            [-0.5, -0.5, 0.5],
            [0.5, -0.5, 0.5],
        ];
        let polys = |positions: &[[f32; 3]], uvs: &[[u8; 2]], indices: &[u32]| {
            let n = positions.len();
            let mesh = MeshStreams {
                positions,
                words: &vec![[0x7EC1, 0x4000]; n],
                colors: &vec![[0x80; 3]; n],
                indices,
                textured: true,
                uvs,
            };
            let mut t = TableCost::new(0);
            add_mesh_draw(&mut t, mesh, &ident, Faces::Both);
            t.polys
        };
        let uv4 = [[0, 0], [31, 0], [0, 31], [31, 31]];
        assert_eq!(polys(&quad, &uv4, &[0, 1, 2, 1, 3, 2]), 1);
        // `legaia_tmd::mesh::fan_quads_from_first_corner`'s cut: the second
        // half on copies of `v0` and `v3`.
        let fan = [0usize, 1, 2, 3, 0, 3];
        assert_eq!(
            polys(
                &fan.map(|i| quad[i]),
                &fan.map(|i| uv4[i]),
                &[0, 1, 3, 4, 5, 2]
            ),
            2
        );
        let own = [0usize, 1, 2, 1, 3, 2].map(|i| quad[i]);
        let mut own_uv = [0usize, 1, 2, 1, 3, 2].map(|i| uv4[i]);
        assert_eq!(polys(&own, &own_uv, &[0, 1, 2, 3, 4, 5]), 1);
        own_uv[3] = [63, 0];
        assert_eq!(polys(&own, &own_uv, &[0, 1, 2, 3, 4, 5]), 2);
    }

    /// The battle table's clear is seventeen hblanks on either GPU's rules, as
    /// `gpu_cost.py` prices the packet.
    #[test]
    fn the_battle_clear_costs_its_pixels() {
        let mut t = TableCost::new(0);
        t.add_battle_clear();
        assert_eq!(t.draw, 36_986);
        assert_eq!(t.med.cycles(), (2.0 + 16.0 + 320.0 * 228.0) / 2.0);
        assert_eq!(t.med.hblanks().0.round(), 17.0);
    }

    /// The DuckStation figure is the default and what `total_hblanks`
    /// gives; the mednafen one rides along and differs.
    #[test]
    fn timing_picks_the_figure() {
        let mut t = TableCost::new(BATTLE_OT_LEN);
        t.add_quad([[80, 60], [240, 60], [80, 180], [240, 180]], GT);
        assert_eq!(GpuTiming::default(), GpuTiming::DuckStation);
        assert_eq!(
            t.total_hblanks_for(GpuTiming::DuckStation),
            t.total_hblanks()
        );
        // Mednafen: 4096 buckets at 10 cycles, the quad's packet at
        // (2 + 532 + 496 + 2 * 160 * 120) / 2 cycles, over a 2152.6-cycle line.
        let med = t.total_hblanks_for(GpuTiming::Mednafen);
        let want =
            (4096.0 * 10.0 + (2.0 + 532.0 + 496.0 + 38_400.0) / 2.0) / mednafen::HBLANK_CPU_CYCLES;
        assert!((f64::from(med) - want).abs() <= 1.0, "{med} vs {want}");
        assert_eq!(t.med.packets(), 1);
    }

    /// With UVs the mednafen price walks the texture cache: a 64 x 48-pixel
    /// quad over a 64 x 64 4-bit texture samples 48 texel rows of four
    /// sixteen-texel blocks each, a miss apiece.
    #[test]
    fn uvs_add_texture_misses() {
        let mut ident = [0.0f32; 16];
        ident[0] = 1.0;
        ident[5] = 1.0;
        ident[10] = 1.0;
        ident[15] = 1.0;
        let positions = [
            [-0.2, 0.2, 0.5],
            [0.2, 0.2, 0.5],
            [-0.2, -0.2, 0.5],
            [0.2, -0.2, 0.5],
        ];
        let words = [[0x7EC1, 0x4005]; 4];
        let colors = [[0x80; 3]; 4];
        let uvs = [[0, 0], [63, 0], [0, 63], [63, 63]];
        let mesh = |uvs| MeshStreams {
            positions: &positions,
            words: &words,
            colors: &colors,
            indices: &[0, 1, 2, 1, 3, 2],
            textured: true,
            uvs,
        };
        let mut bare = TableCost::new(0);
        add_mesh_draw(&mut bare, mesh(&[]), &ident, Faces::Both);
        let mut with = TableCost::new(0);
        add_mesh_draw(&mut with, mesh(&uvs), &ident, Faces::Both);
        assert_eq!(bare.draw, with.draw, "the DuckStation price reads no UVs");
        let extra = with.med.cycles() - bare.med.cycles();
        // 48 * 4 misses at 2 cycles, plus the 8-cycle palette load.
        assert_eq!(extra, 48.0 * 4.0 * 2.0 + 8.0);
    }

    /// The empty battle table alone is the DMA walk of its buckets, about
    /// fifteen hblanks.
    #[test]
    fn the_empty_table_is_its_bucket_walk() {
        let t = TableCost::new(BATTLE_OT_LEN);
        assert_eq!(t.total_hblanks(), 15);
        let mut t = t;
        t.add_tri([[0, 0], [2000, 0], [0, 10]], GT);
        assert_eq!(t.polys, 0, "an oversized polygon is dropped");
    }
}
