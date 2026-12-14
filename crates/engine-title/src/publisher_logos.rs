//! Publisher-logos boot phase.
//!
//! Runs before the title screen off the four TIMs in PROT 0895
//! (`init.pak`). Retail plays them from the overlay's own sequencer - an
//! actor tick on a 13-arm state machine - and the order it plays is
//! **SCEA → Contrail → PROKION**, not the order the TIMs sit in the
//! file. The fourth TIM (WARNING) is uploaded to VRAM and owns a sprite
//! descriptor, but no site in PROT 0895 emits its quad.
//!
//! The session is renderer-free: it owns timing/state only. Engines
//! query `current_logo()` + `alpha()` each frame and draw the quads
//! [`LOGO_QUADS`] names for that logo. When
//! [`PublisherLogosSession::is_done`] returns true, the caller
//! transitions to the title screen.
//!
//! Retail sources, all in `boot_init_pak` (PROT 0895) at the slot-A base
//! `0x801CE818`: sequencer `FUN_801CEFD4`, quad emitter `FUN_801CFBB8`,
//! the SCEA and PROKION pair drawers `FUN_801D0868` / `FUN_801D08F0`,
//! and the six-record sprite-descriptor table at `0x801F369C` (file
//! `+0x24E84`, immediately after the fourth TIM). Written up in
//! `docs/subsystems/boot.md`.

/// Total number of publisher-logo TIMs in `init.pak`.
pub const LOGO_COUNT: usize = 4;

/// Atlas / TIM index, in **file** order - the order
/// [`build_atlas_from_init_pak`] stacks them.
pub const LOGO_PROKION: usize = 0;
/// See [`LOGO_PROKION`].
pub const LOGO_CONTRAIL: usize = 1;
/// See [`LOGO_PROKION`].
pub const LOGO_SCEA: usize = 2;
/// See [`LOGO_PROKION`].
pub const LOGO_WARNING: usize = 3;

/// The screen retail runs the boot pass in.
///
/// `FUN_801CE9C0` calls `FUN_8001DAF8(0x400)`, the 640×480 wide mode,
/// and only the sequencer's last-but-one state switches back to 320
/// (`FUN_8001DAF8(0x140)`). Every `dst` rect in [`LOGO_QUADS`] is in
/// this space.
pub const STAGE: (u32, u32) = (640, 480);

/// How far below its packet coordinates the boot pass's picture lands on
/// the display. `FUN_8001DAF8(0x400)` shows VRAM from row `0`
/// (`SetDefDispEnv(env, 0, 0, 640, 480)`, `jal 0x8005731C` at `0x8001DC3C`
/// and `0x8001DC54`) but draws from row `4` (`SetDefDrawEnv(env, 0, 4, 640,
/// 476)`, `jal 0x8005724C` at `0x8001DC70` and `0x8001DC88`), so every
/// packet of the 640x480 pass lands four rows lower on the screen than its
/// coordinates, and the top four rows stay as the clear left them. The
/// `publisher_logos` capture holds the SCEA pair in VRAM rows `202..=255`
/// where its packets name `192..256`.
pub const DRAW_OFFSET_Y: i32 = 4;

/// A rect in the [`STAGE`]'s packet coordinates where the display shows it
/// ([`DRAW_OFFSET_Y`]). The quads and the wash are authored in packet
/// coordinates; a host draws them through this.
pub const fn on_display(rect: (i32, i32, u32, u32)) -> (i32, i32, u32, u32) {
    (rect.0, rect.1 + DRAW_OFFSET_Y, rect.2, rect.3)
}

/// One on-screen quad of one logo.
///
/// `src` is a rect in the logo's own decoded-TIM pixel space (the `u/v`
/// and `w/h` bytes of its descriptor record); `dst` is where retail puts
/// it in the [`STAGE`] framebuffer. `dst` follows the emitter's own
/// arithmetic: a descriptor carries a centre plus half-extents `w >> 1`
/// / `h >> 1`, so an odd source dimension loses its last row or column -
/// which is why the destination sizes below are not always the source
/// sizes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoQuad {
    /// `(x, y, w, h)` in the decoded TIM.
    pub src: (u32, u32, u32, u32),
    /// `(x, y, w, h)` in the 640×480 stage.
    pub dst: (i32, i32, u32, u32),
}

/// Retail per-logo quad layout, indexed by atlas index
/// (`LOGO_PROKION` … `LOGO_WARNING`).
///
/// PROKION and SCEA are **vertically packed** in their TIMs: retail
/// draws the top half and the bottom half as two quads side by side,
/// centred on the stage's `x = 320`. Contrail draws whole. Reading each
/// descriptor's `tpage`/`clut` back through the VRAM rects
/// `FUN_801CE9C0` writes is what assigns a record to a logo -
/// descriptors 0/5 carry PROKION's `tpage 0x9A` + `clut 0x7ED4`, 2/3
/// SCEA's `0x0A` / `0x7F14`, 4 Contrail's `0x9C` / `0x7F54` and 1
/// WARNING's `0x0B` / `0x7E80`.
///
/// WARNING's entry is **empty on purpose**: descriptor 1 exists and its
/// TIM is uploaded, but none of the five `FUN_801CFBB8` call sites in
/// PROT 0895 passes descriptor id 1, so the overlay never draws it.
// PORT: FUN_801cfbb8 (the POLY_GT4 logo-quad emitter)
// PORT: FUN_801d0868 (the SCEA pair draw)
// PORT: FUN_801d08f0 (the PROKION pair draw)
pub const LOGO_QUADS: [&[LogoQuad]; LOGO_COUNT] = [
    // PROKION - descriptors 0 and 5, drawn by FUN_801D08F0 at centres
    // (232, 228) and (408, 228) with half-extents (88, 63).
    &[
        LogoQuad {
            src: (0, 0, 176, 127),
            dst: (144, 165, 176, 126),
        },
        LogoQuad {
            src: (0, 128, 176, 127),
            dst: (320, 165, 176, 126),
        },
    ],
    // Contrail - descriptor 4, drawn straight from the sequencer at
    // centre (320, 232) with half-extents (92, 127).
    &[LogoQuad {
        src: (0, 0, 184, 254),
        dst: (228, 105, 184, 254),
    }],
    // SCEA - descriptors 2 and 3, drawn by FUN_801D0868 at centres
    // (320 - w/2, 224) and (320 + w/2, 224) with half-extents (126, 32).
    &[
        LogoQuad {
            src: (0, 0, 253, 64),
            dst: (68, 192, 252, 64),
        },
        LogoQuad {
            src: (0, 64, 252, 64),
            dst: (320, 192, 252, 64),
        },
    ],
    // WARNING - uploaded, descriptor 1, never drawn by PROT 0895.
    &[],
];

/// The publisher pair's two quads from its descriptors (records 2 and 3 of
/// the table behind the fourth TIM), by the pair drawer's own arithmetic:
/// `FUN_801D0868` centres the left record on `320 - w/2` and the right on
/// `320 + w/2`, both at `y = 224`, and the emitter spans half-extents
/// `w >> 1` / `h >> 1` either side. On the NA build this is the SCEA row of
/// [`LOGO_QUADS`]; the PAL builds' SCEE logo is narrower (`0xF2` and `0xF0`
/// texels against `0xFD` and `0xFC`), and drawn at the NA widths its two
/// halves run past their text and leave a seam.
// PORT: FUN_801d0868 (the pair's centres from each record's own width)
pub fn publisher_pair_quads(left: &[u8; 20], right: &[u8; 20]) -> [LogoQuad; 2] {
    const CENTRE: (i32, i32) = (320, 224);
    let quad = |rec: &[u8; 20], side: i32| {
        let (u, v, w, h) = (
            u32::from(rec[8]),
            u32::from(rec[9]),
            u32::from(rec[10]),
            u32::from(rec[11]),
        );
        let (hw, hh) = ((w >> 1) as i32, (h >> 1) as i32);
        let cx = CENTRE.0 + side * (w / 2) as i32;
        LogoQuad {
            src: (u, v, w, h),
            dst: (cx - hw, CENTRE.1 - hh, 2 * hw as u32, 2 * hh as u32),
        }
    };
    [quad(left, -1), quad(right, 1)]
}

/// Neutral brightness in the retail emitter.
///
/// The logo quads are **opaque** `POLY_GT4`s (GP0 code `0x3C`); the fade
/// is the PSX texture blend `texel * colour / 128` applied to a vertex
/// colour of `(0xFF, 0xFF, 0xFF) * level >> 8`. So `level` runs `0`
/// (black) to `0x80` (unmodified texel), and no alpha channel is
/// involved at all.
pub const LEVEL_FULL: u16 = 0x80;

/// One logo's slot in the retail play order, in frames at 60 Hz.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoStep {
    /// Atlas index (`LOGO_PROKION` … `LOGO_WARNING`).
    pub logo: usize,
    /// Black frames ahead of the fade-in: the sequencer's settles, which
    /// draw nothing.
    pub before: u16,
    /// Frames ramping the brightness level `0` → [`LEVEL_FULL`].
    pub fade_in: u16,
    /// Frames at [`LEVEL_FULL`].
    pub hold: u16,
    /// Frames of the step's exit.
    pub fade_out: u16,
    /// How the step leaves the screen over its `fade_out` frames.
    pub exit: LogoExit,
}

/// How a logo step leaves the screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoExit {
    /// The logo's level ramps from [`LEVEL_FULL`] down to `0`.
    Dim,
    /// The logo stays at [`LEVEL_FULL`] under an additive flat quad
    /// ([`PublisherLogosSession::screen_wash`]).
    Wash,
}

/// The screen wash of PROKION's exit (state 10): a semi-transparent flat
/// quad (GP0 `0x2B`, `FUN_801D0460`) with `abr = 1`, `B + F`, linked at
/// ordering-table slot `0` - over the logo pair's slot `0xA`
/// (`FUN_801D08F0`'s `a0`), so the screen adds the quad's grey to the logo.
///
/// Its grey is the shared counter `0x801F3EA8`, which state 10 advances by
/// `frame_delta << 2` per pass (`0x801CF2C0..0x801CF2DC`; `4` at the boot
/// pass's one-vsync step, [`WASH_STEP`]) and clamps at `0xFF` for the draw
/// (`0x801CF318..0x801CF324`); the state ends once it reaches `0x101`.
pub const WASH_STEP: u16 = 4;

/// The wash's ceiling: `slti s0,0x100` / `li s0,0xff`.
pub const WASH_MAX: u16 = 0xFF;

/// The wash's ABR equation: `FUN_801D0460(0, 1, rgb)` hands `a1 = 1` to the
/// tpage word (`(abr << 5) | 0xE`, `0x801D0534..0x801D0540`).
pub const WASH_ABR: u8 = 1;

/// The wash quad's `(x, y, w, h)` in the [`STAGE`] space.
///
/// `FUN_801D0460` spans `x = 0 .. width` and `y = 0x18 .. height - 0x14`
/// of the draw extents `0x1F80038C` / `0x1F80038E` (`0x801D04D4..0x801D051C`),
/// which the boot pass's `FUN_8001DAF8(0x400)` sets to `640 x 480`
/// (`0x8001DC24` / `0x8001DC28`): the top 24 and bottom 20 rows stay out of it.
pub const WASH_RECT: (i32, i32, u32, u32) = (0, 0x18, STAGE.0, STAGE.1 - 0x18 - 0x14);

/// A flat grey the boot pass adds over the frame ([`WASH_ABR`]): `rect` in
/// the [`STAGE`] space, `level` the grey.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ScreenWash {
    /// `(x, y, w, h)` in the [`STAGE`] space.
    pub rect: (i32, i32, u32, u32),
    /// The grey, `r = g = b`.
    pub level: u8,
}

impl LogoStep {
    /// Total frames this step occupies.
    pub const fn frames(&self) -> u16 {
        self.before + self.fade_in + self.hold + self.fade_out
    }
}

/// Retail play order and per-logo pacing, read off the sequencer's own
/// step sizes (`FUN_801CEFD4`, jump table `0x801CE8E8`).
///
/// - SCEA: state 3 adds `8` per frame to `0x80` (16 frames), state 4
///   counts `0x83` frames, state 5 adds `8` to `0x100` while the level
///   tracks `0x80 - t/2` (32 frames).
/// - Contrail: state 7 runs one counter `0` → `0x441` at `8` per frame
///   with the level clamped at `0x80`, so 16 frames of ramp and 121 of
///   hold; state 8 walks the same counter back down from `0x80`, and draws
///   its last frame at `0`, so PROKION opens on two black frames.
/// - PROKION: state 9 runs `0` → `0x351` at `8` per frame, again clamped
///   (16 frames of ramp, 92 at full). Its exit, state 10, is **not** a fade
///   to black - it holds PROKION at full while an additive flat quad
///   (`FUN_801D0460`) ramps the screen to white over `0x101` at
///   `4 × frame_delta` per tick, 65 frames ([`LogoExit::Wash`],
///   [`WASH_RECT`]).
/// - The settles draw no logo: states 0..2 ahead of SCEA (two `0x11`-tick
///   counts either side of one frame, 35 frames) and state 6 between SCEA
///   and Contrail (17) are black; states 11 and 12 after PROKION
///   ([`TAIL_FRAMES`]) are white.
///   Each step's `before` counts its black frames as the session shows them,
///   ticked then drawn: the frame that rolls into a step is its first.
pub const RETAIL_SEQUENCE: [LogoStep; 3] = [
    LogoStep {
        logo: LOGO_SCEA,
        before: 35,
        fade_in: 16,
        hold: 131,
        fade_out: 32,
        exit: LogoExit::Dim,
    },
    LogoStep {
        logo: LOGO_CONTRAIL,
        before: 17,
        fade_in: 16,
        hold: 121,
        fade_out: 16,
        exit: LogoExit::Dim,
    },
    LogoStep {
        logo: LOGO_PROKION,
        before: 1,
        fade_in: 16,
        hold: 92,
        fade_out: 65,
        exit: LogoExit::Wash,
    },
];

/// Ticks after the one that ends PROKION's step, to the one the sequencer
/// raises its done bit on (`_DAT_801F3EB0 |= 2`): state 11's one frame and
/// state 12's `0x11`-tick settle.
///
/// They are **white**, not black: both states write `0xFF` into the
/// `r0 / g0 / b0` background bytes of both `DRAWENV`s (`0x8007BF5D..5F`
/// and `+0x74`, `0x801CF360..0x801CF398` and `0x801CF3B0..0x801CF3E4`), so
/// every clear fills the frame white; state 11 also adds one more `0xFFFFFF`
/// wash. [`PublisherLogosSession::screen_wash`] carries it as a whole-stage
/// wash at `0xFF`, which lands white over the black clear the hosts draw.
pub const TAIL_FRAMES: u16 = 17;

/// One logo's atlas placement: source rect `(x, y, w, h)` in atlas
/// pixels.
pub type LogoRect = (u32, u32, u32, u32);

/// Pre-decoded publisher-logo atlas - vertically stacked RGBA pixels +
/// per-logo source rects. Build once from PROT 0895 bytes via
/// [`build_atlas_from_init_pak`], hand to engine-render's
/// `upload_sprite_atlas`, then sample the rect for the current logo
/// each frame.
#[derive(Debug, Clone)]
pub struct LogosAtlas {
    /// Stacked RGBA bytes - `4 * width * height`.
    pub rgba: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// Source rects in **file** order (`PROKION, Contrail, SCEA,
    /// WARNING`), indexed by the `LOGO_*` constants - not the order
    /// [`RETAIL_SEQUENCE`] plays them in.
    pub rects: [LogoRect; LOGO_COUNT],
    /// A block of opaque white texels under the logos: the texture a host
    /// samples to draw the untextured [`WASH_RECT`] quad through its sprite
    /// overlay.
    pub white: LogoRect,
    /// The publisher pair's quads when this disc's descriptors place them
    /// off the NA row of [`LOGO_QUADS`] ([`publisher_pair_quads`]): a PAL
    /// disc's SCEE logo. `None` draws the table's row.
    pub pair_quads: Option<[LogoQuad; 2]>,
}

/// Side of the [`LogosAtlas::white`] block.
const WHITE_BLOCK: u32 = 4;

/// Build a [`LogosAtlas`] by parsing PROT 0895 (`init.pak`) bytes and
/// decoding each of the four TIMs.
///
/// Atlas layout: vertically stacked, widest logo's width. Each logo is
/// flush-left within its row.
///
/// This is the port's stand-in for the **upload** half of the mode-16
/// `READ INIT` body ([`read_init`]): retail rewrites each TIM's CLUT and
/// pixel destination rects ([`LOGO_VRAM`]) and hands the TIM to
/// `FUN_800198E0`; sampling an atlas rect replaces the VRAM page.
pub fn build_atlas_from_init_pak(prot_0895_bytes: &[u8]) -> anyhow::Result<LogosAtlas> {
    let pak = legaia_ui_formats::init_pak::parse(prot_0895_bytes)?;
    let mut tims = Vec::with_capacity(LOGO_COUNT);
    for logo in &pak.logos {
        let tim = psx_tim::parse(logo.bytes)?;
        let rgba = psx_tim::decode_rgba8(&tim, 0)?;
        let w = tim.pixel_width() as u32;
        let h = tim.image.h as u32;
        if rgba.len() != (w * h * 4) as usize {
            anyhow::bail!(
                "publisher-logo TIM decode size mismatch: rgba={} w*h*4={}",
                rgba.len(),
                w * h * 4
            );
        }
        tims.push((rgba, w, h));
    }

    let atlas_w = tims.iter().map(|(_, w, _)| *w).max().unwrap_or(0);
    let atlas_w = atlas_w.max(WHITE_BLOCK);
    let atlas_h: u32 = tims.iter().map(|(_, _, h)| *h).sum::<u32>() + WHITE_BLOCK;
    let mut atlas = vec![0u8; (atlas_w * atlas_h * 4) as usize];

    let mut rects: [LogoRect; LOGO_COUNT] = [(0, 0, 0, 0); LOGO_COUNT];
    let mut y_cursor: u32 = 0;
    for (i, (rgba, w, h)) in tims.iter().enumerate() {
        // Copy row-by-row into the atlas at (0, y_cursor).
        for row in 0..*h {
            let src_off = (row * w * 4) as usize;
            let dst_off = (((y_cursor + row) * atlas_w) * 4) as usize;
            let bytes_per_row = (*w * 4) as usize;
            atlas[dst_off..dst_off + bytes_per_row]
                .copy_from_slice(&rgba[src_off..src_off + bytes_per_row]);
        }
        rects[i] = (0, y_cursor, *w, *h);
        y_cursor += h;
    }
    for row in y_cursor..y_cursor + WHITE_BLOCK {
        let off = (row * atlas_w * 4) as usize;
        atlas[off..off + (WHITE_BLOCK * 4) as usize].fill(0xFF);
    }

    let pair_quads = pak
        .descriptors
        .as_ref()
        .map(|d| publisher_pair_quads(&d[2], &d[3]))
        .filter(|q| q[..] != *LOGO_QUADS[LOGO_SCEA]);
    Ok(LogosAtlas {
        rgba: atlas,
        width: atlas_w,
        height: atlas_h,
        rects,
        white: (0, y_cursor, WHITE_BLOCK, WHITE_BLOCK),
        pair_quads,
    })
}

/// The VRAM the boot pass draws its logos from: the four `init.pak` TIMs'
/// CLUT and pixel blocks at the rects the mode-16 body writes ([`LOGO_VRAM`]),
/// over the black [`READ_INIT_CLEAR`]. The
/// PSX-mode boot stage samples it ([`LogoPacket`]); the clean stage keeps
/// the decoded atlas ([`build_atlas_from_init_pak`]).
pub fn build_vram_from_init_pak(prot_0895_bytes: &[u8]) -> anyhow::Result<psx_tim::Vram> {
    let pak = legaia_ui_formats::init_pak::parse(prot_0895_bytes)?;
    let mut vram = psx_tim::Vram::new();
    for (i, logo) in pak.logos.iter().enumerate().take(LOGO_COUNT) {
        let mut tim = psx_tim::parse(logo.bytes)?;
        let at = LOGO_VRAM[i];
        if let Some(c) = tim.clut.as_mut() {
            (c.fb_x, c.fb_y) = at.clut;
        }
        (tim.image.fb_x, tim.image.fb_y) = at.pixels;
        vram.upload_tim(&tim);
    }
    Ok(vram)
}

/// The `tpage` adder every drawn descriptor carries (`+0x13` = `1`, shifted
/// `<< 5` at `0x801CFF1C`): blend-mode bits on an opaque packet.
pub const LOGO_TPAGE_ADDER: u16 = 1 << 5;

/// The vertex colour byte `FUN_801CFBB8` stores for a fade level: the
/// descriptor's colour byte (`0xFF` in every record) times the level, over
/// `0x100` (`0x801CFC4C..0x801CFDF8`). A full logo is `0x7F`, so the GPU's
/// `texel * 0x7F >> 7` falls just under each texel.
pub const fn vertex_level(level: u16) -> u8 {
    ((0xFF * level as u32) >> 8) as u8
}

/// One logo quad as the `POLY_GT4` packet `FUN_801CFBB8` builds (GP0
/// `0x3C`, opaque): corners in display coordinates ([`on_display`]), texel
/// corners `(u, v)`, `(u + w, v)`, `(u, v + h)`, `(u + w, v + h)` off the
/// descriptor's whole `w` / `h` (so the left SCEA quad maps 253 texels onto
/// its 252 columns), the logo's `tpage` / `clut`, and one vertex colour on
/// all four corners.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoPacket {
    pub xy: [(i16, i16); 4],
    pub uv: [(u8, u8); 4],
    pub tpage: u16,
    pub clut: u16,
    pub rgb: u8,
}

impl LogoPacket {
    /// The packet for one [`LogoQuad`] of logo `logo` at fade level `level`.
    pub fn of(logo: usize, q: &LogoQuad, level: u16) -> Self {
        let (x, y, w, h) = on_display(q.dst);
        let (x0, y0) = (x as i16, y as i16);
        let (x1, y1) = ((x + w as i32) as i16, (y + h as i32) as i16);
        let (u, v, sw, sh) = q.src;
        let (u0, v0) = (u as u8, v as u8);
        let (u1, v1) = ((u + sw) as u8, (v + sh) as u8);
        let at = LOGO_VRAM[logo];
        Self {
            xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
            uv: [(u0, v0), (u1, v0), (u0, v1), (u1, v1)],
            tpage: at.tpage() + LOGO_TPAGE_ADDER,
            clut: at.clut_word(),
            rgb: vertex_level(level),
        }
    }
}

/// Where the mode-16 `READ INIT` body places one logo TIM in VRAM: it
/// rewrites the TIM's CLUT block and pixel block destinations (the `+4` /
/// `+6` halfwords of each) before the upload.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LogoVram {
    /// The CLUT's VRAM `(x, y)`.
    pub clut: (u16, u16),
    /// The pixel block's VRAM `(x, y)`, in 16-bit VRAM words.
    pub pixels: (u16, u16),
    /// 8bpp (a 256-colour CLUT) rather than 4bpp.
    pub bpp8: bool,
}

impl LogoVram {
    /// The `tpage` word a sprite sampling this logo names.
    pub const fn tpage(&self) -> u16 {
        (self.pixels.0 / 64) | ((self.pixels.1 / 256) << 4) | if self.bpp8 { 0x80 } else { 0 }
    }

    /// The `clut` word a sprite sampling this logo names.
    pub const fn clut_word(&self) -> u16 {
        (self.clut.0 / 16) | (self.clut.1 << 6)
    }
}

/// [`LogoVram`] per logo, indexed by atlas index. Reading a sprite
/// descriptor's `tpage` / `clut` back through these is what binds the
/// descriptor to a logo ([`LOGO_QUADS`]).
pub const LOGO_VRAM: [LogoVram; LOGO_COUNT] = [
    // PROKION
    LogoVram {
        clut: (320, 507),
        pixels: (640, 256),
        bpp8: true,
    },
    // Contrail
    LogoVram {
        clut: (320, 509),
        pixels: (768, 256),
        bpp8: true,
    },
    // SCEA
    LogoVram {
        clut: (320, 508),
        pixels: (640, 0),
        bpp8: false,
    },
    // WARNING
    LogoVram {
        clut: (0, 506),
        pixels: (704, 0),
        bpp8: false,
    },
];

/// The order the body uploads the logos: SCEA and WARNING as their rects are
/// written, PROKION and Contrail once the display env is up.
pub const LOGO_UPLOAD_ORDER: [usize; LOGO_COUNT] =
    [LOGO_SCEA, LOGO_WARNING, LOGO_PROKION, LOGO_CONTRAIL];

/// The VRAM rect the body clears to black before the uploads (the `RECT` at
/// file `+0x08`).
pub const READ_INIT_CLEAR: (i16, i16, i16, i16) = (0, 0, 640, 500);

/// The 16-entry CLUT row the body loads after the uploads (the `RECT` at file
/// `+0x00`). Only its first two entries are set, `0x0000` and `0x5294`: the
/// rest of the 32-byte source is the routine's uninitialised stack.
pub const READ_INIT_CLUT_ROW: (i16, i16, i16, i16) = (0, 500, 16, 1);
/// See [`READ_INIT_CLUT_ROW`].
pub const READ_INIT_CLUT_HEAD: [u16; 2] = [0x0000, 0x5294];

/// The display mode the body selects (`FUN_8001DAF8`): the 640-wide one.
pub const READ_INIT_DISPLAY: u16 = 0x400;

/// The game mode the body stores at its end, `READ` (`0x11`).
pub const READ_INIT_NEXT_MODE: u16 = 0x11;

/// The sequencer's done word (`0x801F3EB0`) bit that ends the logos.
pub const LOGOS_DONE_BIT: u32 = 2;

/// The words the body's skip arms read.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ReadInitFlags {
    /// `_DAT_8007B98C` - the build's debug-mode word.
    pub debug_word: u32,
    /// `_DAT_8007B8C2` - the loader-path selector (non-zero is retail).
    pub build_mode: i16,
    /// `_DAT_8007B850` - the held pad word.
    pub pad: u32,
    /// `_DAT_8007B868` - the dev / dual-mode word.
    pub dev_word: u32,
}

impl ReadInitFlags {
    /// What a retail boot reads: no debug word, the retail loader path, no
    /// pad held, no dev word.
    pub const RETAIL: Self = Self {
        debug_word: 0,
        build_mode: 1,
        pad: 0,
        dev_word: 0,
    };
}

/// What the body leaves for the frames after it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ReadInit {
    /// `_DAT_8007BB00`, the front-end entry word the title overlay reads.
    pub entry_word: u32,
    /// `0x801F3EB0`, the sequencer's done word: [`LOGOS_DONE_BIT`] set means
    /// the logos are skipped.
    pub done: u32,
    /// Whether the body raised the sequencer's load permit `0x801F3EA4`
    /// (bit 0), which it does exactly when the logos are skipped.
    pub permit: bool,
}

/// The mode-16 `READ INIT` body's decisions.
///
/// It raises the entry word and clears the done word, then: with the debug
/// word set on a dev build (`_DAT_8007B8C2 == 0`) it drops the entry word and
/// skips the logos - unless pad bit 0 is held, which puts both back; with the
/// dev word set it drops the entry word and skips the logos. A skip raises
/// the load permit so the loader runs at once.
///
/// The rest of the body is setup the host owns, with the values above: the
/// [`READ_INIT_DISPLAY`] mode, the [`READ_INIT_CLEAR`] clear, the
/// [`LOGO_VRAM`] uploads in [`LOGO_UPLOAD_ORDER`], the
/// [`READ_INIT_CLUT_ROW`] load, the pad init, the two boot actors and the
/// [`READ_INIT_NEXT_MODE`] store.
// PORT: FUN_801ce9c0 (mode-16 READ INIT body - the publisher-logo upload)
pub fn read_init(f: ReadInitFlags) -> ReadInit {
    let mut entry_word = 1;
    let mut done = 0;
    if f.debug_word != 0 && f.build_mode == 0 {
        entry_word = 0;
        done |= LOGOS_DONE_BIT;
        if f.pad & 1 != 0 {
            done = 0;
            entry_word = 1;
        }
    }
    if f.dev_word != 0 {
        entry_word = 0;
        done |= LOGOS_DONE_BIT;
    }
    ReadInit {
        entry_word,
        done,
        permit: done & LOGOS_DONE_BIT != 0,
    }
}

/// Phase within a single logo, sized by that logo's [`LogoStep`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogoPhase {
    /// A settle ahead of the logo: nothing drawn, over `LogoStep::before`
    /// frames.
    Black,
    /// Black → [`LEVEL_FULL`], over `LogoStep::fade_in` frames.
    FadeIn,
    /// Held at [`LEVEL_FULL`], over `LogoStep::hold` frames.
    Hold,
    /// The step's exit, over `LogoStep::fade_out` frames: [`LEVEL_FULL`] →
    /// black, or the [`LogoExit::Wash`] over a logo held at full.
    FadeOut,
}

/// Boot-time publisher logos state machine.
///
/// Walks [`RETAIL_SEQUENCE`], so `step_idx` indexes the play order and
/// [`PublisherLogosSession::current_logo`] returns the **atlas** index
/// of whichever logo that step shows.
// PORT: FUN_801cefd4 (PROT 0895 publisher-logo sequencer)
#[derive(Debug, Clone)]
pub struct PublisherLogosSession {
    step_idx: u8,
    frames_in_logo: u16,
    /// Black ticks left after the last step, once it has ended.
    tail: u16,
    done: bool,
    /// When true, caller has signalled "skip the rest" (Start pressed).
    /// On the next tick we advance straight to `done`.
    skip_requested: bool,
}

impl Default for PublisherLogosSession {
    fn default() -> Self {
        Self::new()
    }
}

impl PublisherLogosSession {
    pub fn new() -> Self {
        Self {
            step_idx: 0,
            frames_in_logo: 0,
            tail: TAIL_FRAMES,
            done: false,
            skip_requested: false,
        }
    }

    /// The session the `READ INIT` body leaves: [`Self::new`], or already
    /// done when the body skipped the logos.
    pub fn after_read_init(init: &ReadInit) -> Self {
        let mut s = Self::new();
        s.done = init.done & LOGOS_DONE_BIT != 0;
        s
    }

    /// The [`RETAIL_SEQUENCE`] step now playing, or `None` when done.
    pub fn current_step(&self) -> Option<&'static LogoStep> {
        if self.done {
            None
        } else {
            RETAIL_SEQUENCE.get(self.step_idx as usize)
        }
    }

    /// Advance one frame. Returns the [`LogoPhase`] that just ticked
    /// (or `None` if the session has finished).
    pub fn tick(&mut self) -> Option<LogoPhase> {
        if self.done {
            return None;
        }
        if self.skip_requested {
            self.done = true;
            return None;
        }
        let Some(step) = self.current_step() else {
            // The settles after the last logo: black until the done bit.
            self.tail = self.tail.saturating_sub(1);
            if self.tail == 0 {
                self.done = true;
            }
            return None;
        };
        let phase = self.phase();
        self.frames_in_logo += 1;
        if self.frames_in_logo >= step.frames() {
            self.frames_in_logo = 0;
            self.step_idx += 1;
        }
        Some(phase)
    }

    /// Request that the session end on the next tick. Caller hooks this
    /// to Start being pressed during the boot sequence.
    pub fn request_skip(&mut self) {
        self.skip_requested = true;
    }

    pub fn is_done(&self) -> bool {
        self.done
    }

    /// **Atlas** index of the logo currently displayed. Returns
    /// [`LOGO_COUNT`] when the session is done.
    pub fn current_logo(&self) -> usize {
        self.current_step().map_or(LOGO_COUNT, |s| s.logo)
    }

    /// The current logo's quads as retail's packets ([`LogoPacket`]) at
    /// this frame's level, for the PSX-mode boot stage.
    pub fn current_packets(&self) -> Vec<LogoPacket> {
        let logo = self.current_logo();
        let level = self.retail_level();
        self.current_quads()
            .iter()
            .map(|q| LogoPacket::of(logo, q, level))
            .collect()
    }

    /// [`Self::current_quads`] on a disc whose publisher pair has its own
    /// quads ([`LogosAtlas::pair_quads`]).
    pub fn current_quads_on(&self, pair: Option<&[LogoQuad; 2]>) -> Vec<LogoQuad> {
        match (self.current_step(), pair) {
            (Some(s), Some(pair)) if s.logo == LOGO_SCEA => pair.to_vec(),
            _ => self.current_quads().to_vec(),
        }
    }

    /// [`Self::current_packets`] on such a disc.
    pub fn current_packets_on(&self, pair: Option<&[LogoQuad; 2]>) -> Vec<LogoPacket> {
        let logo = self.current_logo();
        let level = self.retail_level();
        self.current_quads_on(pair)
            .iter()
            .map(|q| LogoPacket::of(logo, q, level))
            .collect()
    }

    /// The quads to draw for the current logo, in the [`STAGE`] space.
    pub fn current_quads(&self) -> &'static [LogoQuad] {
        match self.current_step() {
            Some(s) => LOGO_QUADS[s.logo],
            None => &[],
        }
    }

    pub fn phase(&self) -> LogoPhase {
        let Some(step) = self.current_step() else {
            return LogoPhase::FadeOut;
        };
        let Some(f) = self.frames_in_logo.checked_sub(step.before) else {
            return LogoPhase::Black;
        };
        if f < step.fade_in {
            LogoPhase::FadeIn
        } else if f < step.fade_in + step.hold {
            LogoPhase::Hold
        } else {
            LogoPhase::FadeOut
        }
    }

    /// Retail brightness level for this frame, `0 ..= `[`LEVEL_FULL`].
    ///
    /// This is the value the emitter multiplies the descriptor's vertex
    /// colour by; `LEVEL_FULL` leaves the texel unmodified.
    pub fn retail_level(&self) -> u16 {
        let Some(step) = self.current_step() else {
            return 0;
        };
        // `checked_div` covers the zero-length ramps: a zero `fade_in`
        // is never entered (the phase test is `frames < 0`) and a zero
        // `fade_out` cuts straight to black.
        let f = self.frames_in_logo.saturating_sub(step.before);
        match self.phase() {
            LogoPhase::Black => 0,
            LogoPhase::FadeIn => (LEVEL_FULL * f)
                .checked_div(step.fade_in)
                .unwrap_or(LEVEL_FULL),
            LogoPhase::Hold => LEVEL_FULL,
            LogoPhase::FadeOut if step.exit == LogoExit::Wash => LEVEL_FULL,
            LogoPhase::FadeOut => {
                let into_fadeout = f.saturating_sub(step.fade_in + step.hold);
                let drop = (LEVEL_FULL * into_fadeout)
                    .checked_div(step.fade_out)
                    .unwrap_or(LEVEL_FULL);
                LEVEL_FULL - drop.min(LEVEL_FULL)
            }
        }
    }

    /// The grey of the additive screen wash drawn over the logo this frame
    /// ([`WASH_RECT`], [`WASH_ABR`]), or `None` when none is up: `4, 8, ..`
    /// from the first frame of a [`LogoExit::Wash`] exit, clamped at
    /// [`WASH_MAX`].
    ///
    /// The settles after the last logo ([`TAIL_FRAMES`]) answer a whole-stage
    /// wash at [`WASH_MAX`]: their white background.
    pub fn screen_wash(&self) -> Option<ScreenWash> {
        if self.done {
            return None;
        }
        let Some(step) = self.current_step() else {
            return Some(ScreenWash {
                rect: (0, 0, STAGE.0, STAGE.1),
                level: WASH_MAX as u8,
            });
        };
        if step.exit != LogoExit::Wash || self.phase() != LogoPhase::FadeOut {
            return None;
        }
        let into = self
            .frames_in_logo
            .saturating_sub(step.before + step.fade_in + step.hold);
        Some(ScreenWash {
            rect: WASH_RECT,
            level: ((into + 1) * WASH_STEP).min(WASH_MAX) as u8,
        })
    }

    /// Opacity in `[0.0, 1.0]` for the current logo this frame -
    /// [`retail_level`](Self::retail_level) normalised by
    /// [`LEVEL_FULL`]. `0.0` = fully black, `1.0` = fully visible.
    pub fn alpha(&self) -> f32 {
        if self.done {
            return 0.0;
        }
        self.retail_level() as f32 / LEVEL_FULL as f32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The left SCEA quad maps the descriptor's 253 texels onto 252
    /// columns, at the full level's `0x7F`, four rows down.
    #[test]
    fn the_scea_packets_are_retails() {
        let p = LogoPacket::of(LOGO_SCEA, &LOGO_QUADS[LOGO_SCEA][0], LEVEL_FULL);
        assert_eq!(p.xy, [(68, 196), (320, 196), (68, 260), (320, 260)]);
        assert_eq!(p.uv, [(0, 0), (253, 0), (0, 64), (253, 64)]);
        assert_eq!((p.tpage, p.clut, p.rgb), (0x2A, 0x7F14, 0x7F));
        assert_eq!(vertex_level(0), 0);
        assert_eq!(vertex_level(0x40), 0x3F);
    }

    /// The 640x480 environment draws four rows under the display's top.
    #[test]
    fn the_display_shows_a_packet_four_rows_down() {
        assert_eq!(on_display((68, 192, 252, 64)), (68, 196, 252, 64));
        assert_eq!(on_display(WASH_RECT).1, 0x18 + 4);
    }

    #[test]
    fn plays_the_retail_order_scea_contrail_prokion() {
        let mut s = PublisherLogosSession::new();
        let mut seen = Vec::new();
        // Long enough to outrun the whole sequence.
        for _ in 0..2000 {
            if s.is_done() {
                break;
            }
            let logo = s.current_logo();
            // The tail's settle shows no logo.
            if logo != LOGO_COUNT && seen.last() != Some(&logo) {
                seen.push(logo);
            }
            s.tick();
        }
        assert!(s.is_done());
        assert_eq!(seen, vec![LOGO_SCEA, LOGO_CONTRAIL, LOGO_PROKION]);
        assert_eq!(s.current_logo(), LOGO_COUNT);
    }

    #[test]
    fn each_step_lasts_its_retail_frame_count() {
        for (i, step) in RETAIL_SEQUENCE.iter().enumerate() {
            let mut s = PublisherLogosSession::new();
            // Run out every step before this one.
            for prev in &RETAIL_SEQUENCE[..i] {
                for _ in 0..prev.frames() {
                    s.tick();
                }
            }
            assert_eq!(s.current_logo(), step.logo);
            for _ in 0..(step.frames() - 1) {
                s.tick();
                assert_eq!(s.current_logo(), step.logo);
            }
            s.tick();
            assert_ne!(s.current_logo(), step.logo);
        }
    }

    #[test]
    fn level_ramps_between_zero_and_neutral() {
        let mut s = PublisherLogosSession::new();
        let step = RETAIL_SEQUENCE[0];
        assert_eq!(s.retail_level(), 0);
        assert_eq!(s.phase(), LogoPhase::Black);
        for _ in 0..step.before {
            s.tick();
            assert_eq!(s.alpha(), 0.0);
        }
        assert_eq!(s.phase(), LogoPhase::FadeIn);
        for _ in 0..step.fade_in {
            s.tick();
        }
        assert_eq!(s.phase(), LogoPhase::Hold);
        assert_eq!(s.retail_level(), LEVEL_FULL);
        assert_eq!(s.alpha(), 1.0);
        for _ in 0..step.hold {
            s.tick();
        }
        assert_eq!(s.phase(), LogoPhase::FadeOut);
        // The first fade-out frame is still at full.
        assert_eq!(s.retail_level(), LEVEL_FULL);
        for _ in 0..(step.fade_out - 1) {
            s.tick();
        }
        assert!(s.retail_level() < LEVEL_FULL);
    }

    /// PROKION's exit keeps the logo at full under a wash rising four levels
    /// a frame from `4` to its `0xFF` ceiling, over the step's 65 frames.
    #[test]
    fn prokion_exits_under_a_rising_wash() {
        let mut s = PublisherLogosSession::new();
        for step in &RETAIL_SEQUENCE[..2] {
            for _ in 0..step.frames() {
                assert_eq!(s.screen_wash(), None);
                s.tick();
            }
        }
        let step = RETAIL_SEQUENCE[2];
        assert_eq!(step.logo, LOGO_PROKION);
        for _ in 0..(step.before + step.fade_in + step.hold) {
            assert_eq!(s.screen_wash(), None);
            s.tick();
        }
        let mut washes = Vec::new();
        for _ in 0..step.fade_out {
            assert_eq!(s.current_logo(), LOGO_PROKION);
            assert_eq!(s.retail_level(), LEVEL_FULL);
            let w = s.screen_wash().expect("the wash is up");
            assert_eq!(w.rect, WASH_RECT);
            washes.push(w.level);
            s.tick();
        }
        // The tail settles: a white stage until the done bit.
        for _ in 0..TAIL_FRAMES {
            assert!(!s.is_done());
            assert_eq!(
                s.screen_wash(),
                Some(ScreenWash {
                    rect: (0, 0, 640, 480),
                    level: 0xFF
                })
            );
            s.tick();
        }
        assert!(s.is_done());
        assert_eq!(s.screen_wash(), None);
        let want: Vec<u8> = (1..=65u16).map(|k| (4 * k).min(0xFF) as u8).collect();
        assert_eq!(washes, want);
        assert_eq!(WASH_RECT, (0, 24, 640, 436));
    }

    #[test]
    fn quads_are_inside_the_retail_stage() {
        for (idx, quads) in LOGO_QUADS.iter().enumerate() {
            // WARNING has no draw site in PROT 0895.
            if idx == LOGO_WARNING {
                assert!(quads.is_empty());
                continue;
            }
            assert!(!quads.is_empty());
            for q in quads.iter() {
                let (x, y, w, h) = q.dst;
                assert!(x >= 0 && y >= 0, "quad {q:?} starts off-stage");
                assert!(
                    x as u32 + w <= STAGE.0 && y as u32 + h <= STAGE.1,
                    "quad {q:?} runs past the {STAGE:?} stage"
                );
                // The emitter's half-extent truncation: dst dimensions
                // are the source dimensions with the odd bit dropped.
                assert_eq!(w, q.src.2 & !1);
                assert_eq!(h, q.src.3 & !1);
            }
        }
    }

    #[test]
    fn packed_logos_split_their_tim_in_half_across_the_stage_centre() {
        for idx in [LOGO_PROKION, LOGO_SCEA] {
            let quads = LOGO_QUADS[idx];
            assert_eq!(quads.len(), 2, "logo {idx} should draw two quads");
            // The second strip starts one strip-height down in the TIM.
            assert_eq!(quads[0].src.1, 0);
            assert!(quads[1].src.1 >= quads[0].src.3);
            // Left quad ends where the right one starts, on x = 320.
            let (x0, _, w0, _) = quads[0].dst;
            assert_eq!(x0 + w0 as i32, STAGE.0 as i32 / 2);
            assert_eq!(quads[1].dst.0, STAGE.0 as i32 / 2);
        }
    }

    #[test]
    fn request_skip_ends_on_next_tick() {
        let mut s = PublisherLogosSession::new();
        for _ in 0..(RETAIL_SEQUENCE[0].frames() + 30) {
            s.tick();
        }
        assert_eq!(s.current_logo(), RETAIL_SEQUENCE[1].logo);
        s.request_skip();
        assert!(!s.is_done()); // not done yet
        s.tick();
        assert!(s.is_done());
        assert_eq!(s.current_logo(), LOGO_COUNT);
        assert!(s.current_quads().is_empty());
    }

    /// The pair's quads from its descriptors: the NA records give the NA
    /// row, the PAL records a narrower pair that still meets at `x = 320`.
    #[test]
    fn the_publisher_pair_follows_its_descriptors() {
        let rec = |v: u8, w: u8| {
            let mut r = [0u8; 20];
            r[1] = 0x10;
            (r[9], r[10], r[11]) = (v, w, 0x40);
            r
        };
        let na = publisher_pair_quads(&rec(0, 0xFD), &rec(0x40, 0xFC));
        assert_eq!(na[..], *LOGO_QUADS[LOGO_SCEA]);
        let pal = publisher_pair_quads(&rec(0, 0xF2), &rec(0x40, 0xF0));
        assert_eq!(pal[0].src, (0, 0, 242, 64));
        assert_eq!(pal[0].dst, (78, 192, 242, 64));
        assert_eq!(pal[1].src, (0, 64, 240, 64));
        assert_eq!(pal[1].dst, (320, 192, 240, 64));
    }
}
