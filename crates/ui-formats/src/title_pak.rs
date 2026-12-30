//! Title-screen TIM extractor.
//!
//! The "Legend of Legaia" title screen lives as a 256x256 8bpp TIM in
//! PROT entry `0890` at file offset `0x14228` (labelled `level_up` per
//! CDNAME's block numbering, physically in the trailing pool of the
//! multi-bank sound-data cluster past the actual sound payload). The byte
//! layout below is stable across the NA retail build.
//!
//! ## Correction: one copy, not three
//!
//! This module used to list three sources - `0888 @ 0x1AA28`,
//! `0889 @ 0x19A28`, `0890 @ 0x14228` - as "the same content, multi-bank
//! duplicates". They are not duplicates. They are one set of sectors named
//! three times, because the pre-correction PROT entry size
//! (`toc[p+5] - toc[p+3] + 4`) gave 888 an 88-sector window and 889 a
//! 3008-sector one, both of which run over entry 890:
//!
//! ```text
//!   888 starts at LBA 37956, + 0x1AA28  -> LBA 38009 + 0x228
//!   889 starts at LBA 37958, + 0x19A28  -> LBA 38009 + 0x228
//!   890 starts at LBA 37969, + 0x14228  -> LBA 38009 + 0x228
//! ```
//!
//! All three arithmetics land on the same absolute PROT.DAT offset. Entry 890
//! is the one whose own 73 sectors contain it (`0x14228 + 66080 = 0x24448` of
//! `0x24800`), so it is the source. A byte scan for the TIM's 64-byte header
//! signature over the whole of `PROT.DAT` returns exactly **one** hit, at that
//! offset. Same over-read family as the eight-vs-seven atlas count in
//! [`legaia_actor_formats::battle_char_pack`].
//!
//! The TIM is 33312 bytes total (8-byte header + 12 + 512 CLUT block +
//! 12 + 65536 pixel block). Pixel-block VRAM target is `fb=(512,256)`,
//! CLUT block target is in-line with the pixel block's frame buffer.
//!
//! Pinned by `scripts/asset-investigation/scan_tims_and_match_prot.py` against a full
//! 2 MiB main-RAM dump captured at the live title screen (sstate8),
//! cross-referenced against the in-RAM copy at vaddr `0x80170DF8`.
//! Renders to the complete title screen: wordmark, orb, "PRESS START
//! BUTTON", "NEW GAME" / "CONTINUE" menu, copyright lines.
//!
//! See [`crate::init_pak`] for the parallel publisher-logo case
//! (PROT 0895, `bat_back_dat` per CDNAME, actually init.pak).
//!
//! ## Related title-overlay TIMs
//!
//! The title overlay's save/load sub-menu draws two sprite-descriptor
//! TIMs embedded inside the overlay binary itself, in PROT entry
//! 0899's extended footprint (the trailing-gap title overlay landed
//! in commit `df4f1ce`):
//!
//! ```text
//!   PROT 0899 @ file offset 0x16908    - save-menu UI atlas
//!                                         (256x256 4bpp)
//!   PROT 0899 @ file offset 0x1F908    - animated memory-card icon
//!                                         (256x16 4bpp, 14 frames)
//! ```
//!
//! These are referenced as runtime sprite-descriptor templates at
//! vaddrs `0x801E5120` / `0x801EE120` by `FUN_801DD35C` (the title
//! tick); see [`crate::title_overlay`] in `engine-vm` for the
//! dispatcher port.
//!
//! ## Provenance
//!
//! Methodology: scan a PSX main-RAM dump for TIM-magic-headed records,
//! byte-grep the extracted PROT corpus for each candidate. The
//! runtime patches only `fb_x`/`fb_y` for CLUT relocation; the rest
//! of each TIM is byte-equal to the on-disc source. Full repro in
//! `scripts/asset-investigation/scan_tims_and_match_prot.py --help`.

use anyhow::{Context, Result};

/// PROT entry index for the main title TIM (NA retail build): the entry whose
/// own sectors carry it.
///
/// Was `888` while the entry size over-read; see the module docs.
pub const PROT_INDEX_PRIMARY: u16 = 890;

/// Alternate PROT entries carrying the title TIM. **Empty** - the three
/// historical "multi-bank duplicates" were one set of sectors reached through
/// three overlapping over-read windows, and a whole-archive byte scan finds
/// exactly one copy. Kept as a named constant so the falsified reading has a
/// place to be asserted against.
pub const TITLE_TIM_ALTERNATE_SOURCES: &[(u16, usize)] = &[];

/// File offset within PROT 0890 where the main title TIM begins.
pub const TITLE_TIM_OFFSET: usize = 0x14228;

/// File offset within PROT 0890 of the title's backdrop TIM: a 4bpp page at
/// image `(512, 0)`, 160 words by 256, whose 256-entry CLUT on row `490` is
/// all zero. The entry is a chunk stream, so the TIM starts past a four-byte
/// chunk header.
pub const TITLE_BACKDROP_TIM_OFFSET: usize = 0x4;

/// Total byte length of the title TIM (header + CLUT block + pixel
/// block). The main title is 256x256 8bpp + 256-colour CLUT:
/// `8 + (12 + 256*2) + (12 + 256*256) = 66080` bytes.
pub const TITLE_TIM_SIZE: usize = 66080;

/// PROT entry index carrying the title-overlay's save-menu sprite TIMs
/// embedded in its trailing-overlay binary.
pub const PROT_INDEX_OVERLAY: u16 = 899;

/// File offset within PROT 0899 (extended footprint) of the save-menu
/// UI sprite atlas (256x256 4bpp; memory-card icons + Japanese strings).
/// Drawn via sprite-descriptor template `0x801E5120` at runtime.
pub const OVERLAY_SAVE_MENU_TIM_OFFSET: usize = 0x16908;

/// File offset within PROT 0899 (extended footprint) of the animated
/// memory-card icon strip (256x16 4bpp, 14 frames). Drawn via
/// sprite-descriptor template `0x801EE120` at runtime.
pub const OVERLAY_CARD_ICON_TIM_OFFSET: usize = 0x1F908;

/// Total byte length of [`OVERLAY_SAVE_MENU_TIM_OFFSET`]'s TIM.
pub const OVERLAY_SAVE_MENU_TIM_SIZE: usize = 33312;

/// Total byte length of [`OVERLAY_CARD_ICON_TIM_OFFSET`]'s TIM.
pub const OVERLAY_CARD_ICON_TIM_SIZE: usize = 2592;

/// Source sub-rect, in atlas pixels `(x, y, w, h)`, of a horizontal
/// **rounded-rectangle frame** sprite inside the 256x256 save-menu
/// TIM at PROT 0899. **WRONG SOURCE - kept only until the engine is
/// retargeted at [`OVERLAY_SYSTEM_UI_TIM_OFFSET`].** A VRAM dump from
/// PCSX-Redux sstate9 (gunzip the save state → extract the GPU.vram
/// protobuf field → decode 1024×512 BGR555) showed the load-screen
/// panel's CLUT lives at VRAM `(fb_x=32, fb_y=511)`, which is CLUT
/// row 2 of the system-UI sprite sheet TIM at `PROT.DAT[0x018E0]`.
/// That CLUT signature is unique to that TIM in the entire disc
/// corpus. The 9-slice tile geometry inside that sheet still needs
/// to be pinned (GPULog probe pending - sliding-window template
/// match on the captured panel peaks at 31.6% gold-pixel agreement,
/// so retail composites the panel from multiple smaller tiles, not
/// a single 81×29 sprite).
pub const OVERLAY_SAVE_MENU_BAND_PANEL: (u32, u32, u32, u32) = (1, 0, 103, 16);

/// Source sub-rect of the **SLOT 1 pill** (baked label "SLOT 1") inside
/// the save-menu TIM. Best rendered with CLUT 7 for the bright-blue
/// retail look.
pub const OVERLAY_SAVE_MENU_BAND_SLOT1: (u32, u32, u32, u32) = (33, 97, 45, 15);

/// Source sub-rect of the **SLOT 2 pill** (baked label "SLOT 2") inside
/// the save-menu TIM. Stacked directly below [`OVERLAY_SAVE_MENU_BAND_SLOT1`].
/// Best rendered with CLUT 7.
pub const OVERLAY_SAVE_MENU_BAND_SLOT2: (u32, u32, u32, u32) = (33, 113, 45, 15);

/// File offset within PROT 0899 of the save UI's 12-byte sprite-record
/// table (menu-overlay VA `0x801E5048`, base `0x801CE818`). Each record is
/// `[+0 clut][+2 u][+4 v][+6 w][+8 h]` (halfwords) on texture page `0xF` -
/// the VRAM page [`OVERLAY_SAVE_MENU_TIM_OFFSET`]'s TIM uploads to - and the
/// CLUT word is a sub-palette index into that TIM's single CLUT row.
pub const OVERLAY_SAVE_UI_RECORD_TABLE_OFFSET: usize = 0x16830;
/// Byte stride of the [`OVERLAY_SAVE_UI_RECORD_TABLE_OFFSET`] table.
pub const OVERLAY_SAVE_UI_RECORD_STRIDE: usize = 12;

/// Record 2 of the sprite-record table: the **block-number** numeral, one
/// 16x16 cell per block. `FUN_801E1C1C` modes 3 and 4 overwrite its `u`
/// with `block << 4` (`DAT_801E5062 = _DAT_801F0210 << 4`), so cell `n`
/// reads "n + 1" (`1` .. `15`). Sub-palette 8.
pub const OVERLAY_SAVE_UI_REC_BLOCK_DIGIT: (u32, u32, u32, u32) = (0, 128, 16, 16);
/// Record 3: the `No.` label drawn left of the block numeral. Sub-palette 8.
pub const OVERLAY_SAVE_UI_REC_NO_LABEL: (u32, u32, u32, u32) = (0, 144, 22, 16);
/// Record 4: the write panel's progress **tube** - a 104x16 frame whose
/// 88x8 interior (`x 8..96`, `y 4..12`) is transparent, so the fill drawn
/// under it shows through. Sub-palette 0.
pub const OVERLAY_SAVE_UI_REC_PROGRESS_TUBE: (u32, u32, u32, u32) = (0, 0, 104, 16);
/// Record 1: the grid's empty-cell frame (32x32, a 20x20 box 6 px in).
/// Sub-palette [`OVERLAY_SAVE_UI_REC_FRAME_CLUT`].
pub const OVERLAY_SAVE_UI_REC_EMPTY_FRAME: (u32, u32, u32, u32) = (0, 96, 32, 32);
/// Record 5: the same frame lettered "USED", which `FUN_801E0FD0` draws for a
/// block occupied by something the game cannot read.
pub const OVERLAY_SAVE_UI_REC_USED_FRAME: (u32, u32, u32, u32) = (80, 96, 32, 32);
/// Sub-palette of records 1 and 5.
pub const OVERLAY_SAVE_UI_REC_FRAME_CLUT: usize = 6;
/// Sub-palettes of records 2 / 3 / 4 (the records' `+0` words).
pub const OVERLAY_SAVE_UI_REC_DIGIT_CLUT: usize = 8;
/// Companion to [`OVERLAY_SAVE_UI_REC_DIGIT_CLUT`]: the tube's sub-palette.
pub const OVERLAY_SAVE_UI_REC_TUBE_CLUT: usize = 0;
/// Blocks on a memory card, so cells of [`OVERLAY_SAVE_UI_REC_BLOCK_DIGIT`].
pub const OVERLAY_SAVE_UI_BLOCK_DIGIT_COUNT: u32 = 15;

/// The texel the progress fill (`FUN_801E2DC4`) samples: texture page
/// `0x1F`, `uv (0, 240)..(2, 242)`, CLUT `0x7F84` - index `2` of the
/// row-510 palette, BGR555 `0xB9CE` = grey `112` per channel (read from the
/// `save_select_idle` VRAM; the opaque `0x3C` packet ignores its STP bit).
/// The fill's vertex colour modulates it.
pub const OVERLAY_SAVE_UI_PROGRESS_TEXEL_GREY: u8 = 112;

/// Where the engine's composed 256x256 save-menu atlas keeps the records
/// above. The atlas packs many sheets into one page, so these are not the
/// source coordinates; they are named here, beside the source rects, because
/// both the atlas builder (`legaia-engine-core`) and the draw builders
/// (`legaia-engine-ui`) read them and neither crate depends on the other.
pub const SAVE_MENU_ATLAS_PROGRESS_TUBE: (u32, u32, u32, u32) = (48, 160, 104, 16);
/// Atlas placement of [`OVERLAY_SAVE_UI_REC_NO_LABEL`].
pub const SAVE_MENU_ATLAS_NO_LABEL: (u32, u32, u32, u32) = (152, 160, 22, 16);
/// Atlas placement of the progress-fill texel (a 4x4 cell of
/// [`OVERLAY_SAVE_UI_PROGRESS_TEXEL_GREY`]; draws sample its centre).
pub const SAVE_MENU_ATLAS_PROGRESS_TEXEL: (u32, u32, u32, u32) = (0, 192, 4, 4);
/// Atlas placement of a 4x4 pure-white cell: the texel the save screen's
/// subtractive darkening quad samples, so its tint is the grey level it
/// subtracts (`FUN_80024EE4`'s packed colour) with no texel scaling.
pub const SAVE_MENU_ATLAS_WHITE_TEXEL: (u32, u32, u32, u32) = (4, 192, 4, 4);

/// Atlas placement of block numeral cell `block` (`0..15`, reading
/// "`block + 1`"), or `None` past the card's last block. The fifteen cells
/// do not fit one free run of the atlas, so they sit in three.
pub const fn save_menu_atlas_block_digit(block: u32) -> Option<(u32, u32, u32, u32)> {
    match block {
        0..=7 => Some((128 + 16 * block, 112, 16, 16)),
        8..=13 => Some((160 + 16 * (block - 8), 176, 16, 16)),
        14 => Some((176, 160, 16, 16)),
        _ => None,
    }
}

/// Source sub-rect of a **synthetic solid-blue 4×4 fill tile** the
/// engine writes into an otherwise-empty region of the decoded save-
/// menu atlas. **STOPGAP - to be deleted when the engine switches to
/// [`OVERLAY_SYSTEM_UI_TIM_OFFSET`].** A VRAM dump confirms retail
/// does NOT need a synthetic fill: it composites the panel by
/// drawing 4bpp tiles from the system-UI sprite sheet over the
/// dimmed title art, with the marbled interior emerging from
/// semi-transparent blending of CLUT-row-2 entries 1..6 (a blue
/// gradient) with the dimmed background - not from any solid fill
/// pre-baked into a sprite. Of 51 distinct panel-interior framebuffer
/// colors at parked sstate9, only 9 (the gold border) map directly
/// to CLUT entries; the rest are blend products.
///
/// Engines must NOT sample these atlas coordinates from the raw TIM -
/// the tile is filled in by [`crate::save_menu_atlas`] only.
pub const OVERLAY_SAVE_MENU_BAND_PANEL_FILL: (u32, u32, u32, u32) = (200, 200, 4, 4);

// -----------------------------------------------------------------------
// System-UI sprite sheet - byte-confirmed source of the load-screen panel.
//
// Lives in the unindexed pre-`init_data` gap of PROT.DAT (a 236 KiB region
// before entry 0; see [[project-title-tims-in-overlay]]). The TIM contains
// the entire in-game menu UI atlas decoded with CLUT row 2: stat panels,
// money/HP/MP displays, battle-menu chrome, equipment-slot frames, and the
// load-screen "Load" panel.
//
// VRAM pin (byte-confirmed via PCSX-Redux sstate9 GPU.vram protobuf field):
//   - CLUT block uploads to VRAM (fb_x=0,  fb_y=511) at 16x16 entries.
//   - Pixel block uploads to VRAM (fb_x=896, fb_y=256) at 64x192 halfwords
//     (= 256x192 4bpp source pixels).
//   - Load-screen panel uses CLUT **row 2** specifically.
// -----------------------------------------------------------------------

/// File offset within `PROT.DAT` (extended-footprint walk) of the
/// **system-UI sprite sheet** TIM. 4bpp + 16x16 CLUT block; 256x192
/// source pixels. Byte-confirmed as the source of the load-screen
/// "Load" panel via VRAM dump cross-reference (its CLUT row 2 is the
/// only CLUT in the disc corpus whose bytes match the retail panel
/// CLUT live at VRAM fb_y=511).
pub const OVERLAY_SYSTEM_UI_TIM_OFFSET: usize = 0x018E0;

/// Total byte length of [`OVERLAY_SYSTEM_UI_TIM_OFFSET`]'s TIM
/// (header + CLUT block + pixel block).
pub const OVERLAY_SYSTEM_UI_TIM_SIZE: usize = 0x07B00 - 0x018E0;

/// CLUT block row that decodes the load-screen panel chrome. Row 2
/// contains the 9-color gold-bronze gradient (entries 7..15) used by
/// the panel border, and the 6-color blue gradient (entries 1..6)
/// used by the marbled interior. Other CLUT rows in the same TIM
/// decode different menu-UI elements (HP/MP/money panels, battle
/// chrome, equipment frames).
pub const OVERLAY_SYSTEM_UI_PANEL_CLUT_ROW: u16 = 2;

// -----------------------------------------------------------------------
// Load-screen panel 9-slice source tiles
//
// Pinned via `scripts/pcsx-redux/scan_panel_prims.py` against
// `load_screen_ram.bin` captured at sstate9 - the retail engine had
// already queued 14 textured-sprite primitives (GP0 cmd 0x64) in the
// panel rect, each one carrying its source u/v + CLUT inline. All
// sample CLUT row 2 of `OVERLAY_SYSTEM_UI_TIM_OFFSET`.
//
// All rects are `(u, v, w, h)` in 256x192 source-page-pixel coords.
// Retail uses NO interior fill sprite - the "marbled blue" look on
// the load screen is the dimmed title art bleeding through the empty
// middle of the frame.
// -----------------------------------------------------------------------

/// Panel **top-left corner** tile.
pub const OVERLAY_SYSTEM_UI_PANEL_TL: (u32, u32, u32, u32) = (160, 0, 4, 4);
/// Panel **top-right corner** tile.
pub const OVERLAY_SYSTEM_UI_PANEL_TR: (u32, u32, u32, u32) = (188, 0, 4, 4);
/// Panel **bottom-left corner** tile.
pub const OVERLAY_SYSTEM_UI_PANEL_BL: (u32, u32, u32, u32) = (160, 28, 4, 4);
/// Panel **bottom-right corner** tile.
pub const OVERLAY_SYSTEM_UI_PANEL_BR: (u32, u32, u32, u32) = (188, 28, 4, 4);
/// Panel **top edge** tile - repeated horizontally between the top
/// corners. Stride = 24 in retail; the last instance is sampled at
/// a smaller `w` to cover the remainder when the panel width isn't a
/// multiple of 24 + 8 (the two corner widths).
pub const OVERLAY_SYSTEM_UI_PANEL_TOP: (u32, u32, u32, u32) = (164, 0, 24, 4);
/// Panel **bottom edge** tile - same dimensions as
/// [`OVERLAY_SYSTEM_UI_PANEL_TOP`], 24 pixels lower.
pub const OVERLAY_SYSTEM_UI_PANEL_BOT: (u32, u32, u32, u32) = (164, 28, 24, 4);
/// Panel **left edge** tile: the 24 rows between the corners
/// (`v 4..28`), stacked down the side at a 24-row stride with a shorter
/// last tile, as the top edge strides across. Retail's display lists draw
/// every window side as `SPRT 4x24` from `(160, 4)` / `(188, 4)` plus one
/// remainder sprite (`load_grid_endgame_card`'s info panel: three full
/// tiles at `y 140 / 164 / 188`; `menu_items_conc_retail`'s windows the
/// same with a 22-row remainder). The load screen's 29-tall panel has a
/// 21-row interior, which the remainder covers.
pub const OVERLAY_SYSTEM_UI_PANEL_LEFT: (u32, u32, u32, u32) = (160, 4, 4, 24);
/// Panel **right edge** tile.
pub const OVERLAY_SYSTEM_UI_PANEL_RIGHT: (u32, u32, u32, u32) = (188, 4, 4, 24);

/// Retail framebuffer placement of the load-screen panel: dst
/// origin `(6, 4)` with overall size `81 x 29` pixels. Engines that
/// need to draw the panel elsewhere can use the 9-slice constants
/// above with a different anchor.
pub const OVERLAY_SAVE_PANEL_RETAIL_DST: (u32, u32, u32, u32) = (6, 4, 81, 29);

/// **Panel interior fill** - the 32x29 marbled-blue source region
/// retail samples to fill the 9-slice frame's interior. Byte-pinned
/// via `scripts/pcsx-redux/scan_panel_prims.py` (extended to
/// `0x3C..0x3F` gouraud-shaded textured-quad cmds): retail draws this
/// region as 3 gouraud-shaded textured quads with vertical gray
/// gradient `rgb(64,64,64) → rgb(136,136,136)` and CLUT row 2 - two
/// full-width 32x29 copies + one 17-wide-remainder copy, tiling
/// horizontally to fill the panel's 81-wide interior.
pub const OVERLAY_SYSTEM_UI_PANEL_INTERIOR: (u32, u32, u32, u32) = (128, 0, 32, 29);

/// Gouraud gradient applied to the interior: top vertex RGB.
pub const OVERLAY_SYSTEM_UI_PANEL_INTERIOR_TOP_RGB: (u8, u8, u8) = (64, 64, 64);
/// Gouraud gradient applied to the interior: bottom vertex RGB.
pub const OVERLAY_SYSTEM_UI_PANEL_INTERIOR_BOT_RGB: (u8, u8, u8) = (136, 136, 136);

/// Status-panel stat **labels** (LV / HP / MP tags) - UI-icon codes
/// `0x0A` / `0x07` / `0x08` of the `0x800732a4` UV/CLUT table in
/// `SCUS_942.54` (consumed by the icon primitive `FUN_8002c488`). The
/// rects are the table records' `(U, V, W, H)` fields verbatim; all
/// three decode with CLUT row [`OVERLAY_SYSTEM_UI_LABEL_CLUT_ROW`] and
/// are pixel-exact against the golden `menu_status_town` capture at
/// window-relative `(+0x50, +2)` / `(+0x20, +0x15)` / `(+0x20, +0x22)`.
pub const OVERLAY_SYSTEM_UI_LABEL_LV: (u32, u32, u32, u32) = (192, 86, 16, 10);
pub const OVERLAY_SYSTEM_UI_LABEL_HP: (u32, u32, u32, u32) = (208, 86, 16, 10);
pub const OVERLAY_SYSTEM_UI_LABEL_MP: (u32, u32, u32, u32) = (224, 86, 16, 10);

/// CLUT block row that decodes the LV / HP / MP labels (the table
/// records' CLUT byte `0x01` - green/red ink; row 2 renders the same
/// pixels chrome-brown).
pub const OVERLAY_SYSTEM_UI_LABEL_CLUT_ROW: u16 = 1;

/// Top-level pause-menu money/play-time box icons - UI-icon codes
/// `0x62` (money pictogram) / `0x63` (play-time tag) / `0x66` (casino
/// coin tag) of the `0x800732a4` table (drawn by `FUN_801D0148` at the
/// id-49 window's content origin). Table-record `(U, V, W, H)` fields
/// verbatim; all three decode with CLUT row
/// [`OVERLAY_SYSTEM_UI_LABEL_CLUT_ROW`]. The top-level party info panel
/// (`FUN_801D030C`) reuses the status HP / MP label rects through its
/// own icon codes `0x3F` / `0x40` (identical `(U, V, W, H)` to codes
/// `0x07` / `0x08`).
pub const OVERLAY_SYSTEM_UI_ICON_MONEY: (u32, u32, u32, u32) = (28, 128, 12, 12);
pub const OVERLAY_SYSTEM_UI_LABEL_TIME: (u32, u32, u32, u32) = (40, 176, 24, 10);
pub const OVERLAY_SYSTEM_UI_LABEL_COIN: (u32, u32, u32, u32) = (0, 150, 24, 10);
/// The two "MAX" tags (UI-icon codes `0x64` / `0x65`, 20x10, same label CLUT
/// row): the first in the HP label's colours, the second in the MP label's.
/// The target panel's Life / Magic Water preview and the stat-compare
/// panels' HP / MP rows draw one ahead of the HP or MP label.
pub const OVERLAY_SYSTEM_UI_LABEL_MAX_HP: (u32, u32, u32, u32) = (0, 140, 20, 10);
pub const OVERLAY_SYSTEM_UI_LABEL_MAX_MP: (u32, u32, u32, u32) = (20, 140, 20, 10);

/// Status-page **AP gauge** pieces, decoded from CLUT row
/// [`OVERLAY_SYSTEM_UI_GAUGE_CLUT_ROW`] of the same system-UI sheet.
/// Retail composes the gauge from four 1:1 sprites (no stretching) at
/// the `FUN_801D33D8` bar anchor `(WX+0x40, WY+0x2d)` (the widget
/// dispatcher `FUN_8002c69c`, staged kind `0x31`); every rect below is
/// pixel-exact against the on-screen gauge in the golden
/// `menu_status_town` capture (zero mismatching opaque pixels):
///
/// - cap: the left arrow tip + red "AP" chip, drawn at the anchor;
/// - trough: the empty bar body (rounded left end), drawn at cap+24;
/// - box: the bordered value box (= ICO record `0x69`, whose baked
///   `dx = 0x50` places it at anchor+0x50);
/// - tip: the pointed right end (= ICO record `0x6A`, `dx = 0x60`),
///   closing the lozenge at anchor+0x60.
pub const OVERLAY_SYSTEM_UI_GAUGE_CAP: (u32, u32, u32, u32) = (128, 64, 24, 16);
pub const OVERLAY_SYSTEM_UI_GAUGE_TROUGH: (u32, u32, u32, u32) = (128, 80, 56, 16);
pub const OVERLAY_SYSTEM_UI_GAUGE_BOX: (u32, u32, u32, u32) = (176, 64, 16, 16);
pub const OVERLAY_SYSTEM_UI_GAUGE_TIP: (u32, u32, u32, u32) = (184, 80, 8, 16);

/// Small red **value digit strip** ("0".."9") the gauge's numeric
/// readout uses: the `0x800732a4` icon records for codes
/// `0x6C..=0x75`, ten 6x6 cells starting at `(64, 128)` (digit `d` at
/// `u = 64 + 6*d`), same CLUT row as the gauge. The gauge content
/// renderer `FUN_8002c0b0` draws the tens digit (`ICO 0x6C+tens`,
/// only when non-zero) at anchor+0x50 and the ones digit
/// (`ICO 0x6C+ones`) at anchor+0x56, both 5 px below the gauge top.
pub const OVERLAY_SYSTEM_UI_GAUGE_DIGITS: (u32, u32, u32, u32) = (64, 128, 60, 6);
/// Width of one value-digit cell in the strip.
pub const OVERLAY_SYSTEM_UI_GAUGE_DIGIT_W: u32 = 6;
/// Horizontal pitch between digit cells in the strip (and on screen).
pub const OVERLAY_SYSTEM_UI_GAUGE_DIGIT_PITCH: u32 = 6;

/// The dedicated **"100" glyph** the gauge shows at a full 100 AP in
/// place of digits (ICO record `0x6B`; CLUT row
/// [`OVERLAY_SYSTEM_UI_LABEL_CLUT_ROW`], drawn at anchor+0x50).
pub const OVERLAY_SYSTEM_UI_GAUGE_100: (u32, u32, u32, u32) = (64, 136, 16, 6);

/// CLUT block row that decodes the AP gauge + value digits (purple
/// frame, red "AP" chip / digits). The status page's gauge palette;
/// row 2 (the chrome gold) renders the same pixels brown.
pub const OVERLAY_SYSTEM_UI_GAUGE_CLUT_ROW: u16 = 4;

/// AP-gauge **meter fill** gradient endpoints. The fill is not a
/// texture: `FUN_8002c0b0` emits two untextured gouraud quads spanning
/// `x+0x1B .. x+0x1B + value/2` (6 rows at `y+5..y+10`), fading
/// dark-red -> gold over the top 3 rows and gold -> dark-red over the
/// bottom 3 (a vertical diamond gradient). Queued in the same OT
/// bucket as the frame sprites but prepended, so the fill renders on
/// top of the trough.
pub const OVERLAY_SYSTEM_UI_GAUGE_FILL_DARK_RGB: (u8, u8, u8) = (0x80, 0x20, 0x10);
/// Middle-row (peak) colour of the AP-gauge fill gradient.
pub const OVERLAY_SYSTEM_UI_GAUGE_FILL_GOLD_RGB: (u8, u8, u8) = (0xC0, 0xA0, 0x40);
/// Height of the AP-gauge fill band in rows (`y+5..y+10`).
pub const OVERLAY_SYSTEM_UI_GAUGE_FILL_H: u32 = 6;

// -----------------------------------------------------------------------
// Arts command-input chrome (battle / Muscle Dome input screen)
//
// Packet-pinned source rects for the pieces the retail arts input screen
// draws while a party member enters directional commands: the four
// High / Left / Right / Low direction chips, the D-pad glyph between
// them, the pennant input bar along the bottom, and the pennant caps a
// committed command stamps into it. Every rect below was byte-read out
// of captured SPRT / FT4 words from a live input screen (recomp GP0
// packet ring + full-VRAM cross-check) - see
// `docs/subsystems/minigame-muscle-dome.md` "Arts command input"
// (the dome runs the standard battle input verbatim, so the pin is the
// battle screen's too). All rects are `(u, v, w, h)` on the 256x192
// system-UI sheet at [`OVERLAY_SYSTEM_UI_TIM_OFFSET`]; the sub-palette
// column names the row of its packed CLUT bank (VRAM row 511, x/16).
// -----------------------------------------------------------------------

/// Direction-chip **body** tile (sub-palette [`OVERLAY_SYSTEM_UI_ARTS_CHIP_CLUT_ROW`]).
pub const OVERLAY_SYSTEM_UI_ARTS_CHIP_BODY: (u32, u32, u32, u32) = (215, 96, 24, 26);
/// Direction-chip **left cap** (drawn at body x-15).
pub const OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_L: (u32, u32, u32, u32) = (200, 96, 15, 26);
/// Direction-chip **right cap** (drawn at body x+24).
pub const OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_R: (u32, u32, u32, u32) = (239, 96, 15, 26);
/// CLUT sub-palette of the chip body / caps and the input bar.
pub const OVERLAY_SYSTEM_UI_ARTS_CHIP_CLUT_ROW: u16 = 6;

/// Chip **label strip** column: every label is a 24x18 rect at `u = 104`
/// with a per-word `v` (sub-palette [`OVERLAY_SYSTEM_UI_ARTS_LABEL_CLUT_ROW`]).
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_U: u32 = 104;
/// Label rect width / height on the sheet.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_W: u32 = 24;
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_H: u32 = 18;
/// Label strip `v` for the **High** chip word.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_HIGH: u32 = 104;
/// Label strip `v` for the **Left** chip word.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LEFT: u32 = 20;
/// Label strip `v` for the **Right** chip word.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RIGHT: u32 = 84;
/// Label strip `v` for the **Low** chip word.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LOW: u32 = 40;
/// Label strip `v` for the command-cluster **Arms** word (sheet-read).
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_ARMS: u32 = 0;
/// Label strip `v` for the command-cluster **Ra-Seru** word (sheet-read).
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RASERU: u32 = 64;
/// CLUT sub-palette of the label strip, diamond ends and pennant caps.
pub const OVERLAY_SYSTEM_UI_ARTS_LABEL_CLUT_ROW: u16 = 5;

/// Chip **diamond left end** (drawn at body x-9, y+4).
pub const OVERLAY_SYSTEM_UI_ARTS_DIAMOND_L: (u32, u32, u32, u32) = (192, 24, 9, 18);
/// Chip **diamond right end** (drawn at body x+24, y+4).
pub const OVERLAY_SYSTEM_UI_ARTS_DIAMOND_R: (u32, u32, u32, u32) = (204, 24, 9, 18);
/// Committed-command **pennant right cap** (the left cap reuses
/// [`OVERLAY_SYSTEM_UI_ARTS_DIAMOND_L`]'s rect).
pub const OVERLAY_SYSTEM_UI_ARTS_PENNANT_CAP_R: (u32, u32, u32, u32) = (216, 24, 9, 18);

/// **D-pad glyph** drawn in the middle of the chip diamond (sub-palette
/// [`OVERLAY_SYSTEM_UI_ARTS_DPAD_CLUT_ROW`]); FT4 seat `(220,62)-(235,77)`.
pub const OVERLAY_SYSTEM_UI_ARTS_DPAD: (u32, u32, u32, u32) = (0, 112, 16, 16);
/// CLUT sub-palette of the D-pad glyph.
pub const OVERLAY_SYSTEM_UI_ARTS_DPAD_CLUT_ROW: u16 = 7;

/// Input-bar **left end** tile (bar seats at `y = 188`).
pub const OVERLAY_SYSTEM_UI_ARTS_BAR_END_L: (u32, u32, u32, u32) = (240, 0, 16, 18);
/// Input-bar **body** tile, repeated to the bar's AP width.
pub const OVERLAY_SYSTEM_UI_ARTS_BAR_BODY: (u32, u32, u32, u32) = (224, 0, 16, 18);
/// Input-bar **arrow right end**.
pub const OVERLAY_SYSTEM_UI_ARTS_BAR_ARROW: (u32, u32, u32, u32) = (192, 44, 18, 18);

/// Row shift the shared save-menu sprite atlas bakes the **direction-chip
/// triple** at. Every other arts-input piece keeps its natural sheet
/// coordinate in that atlas (the region is free), but the chip's own rows
/// `y 96..122` are already spoken for by the character-portrait strip, so
/// the baker re-seats the three chip pieces this many rows down into the
/// free `y 130..156` band. Applies to the atlas only - the *sheet* rects
/// above are what a VRAM-space consumer (the browser dome page) samples.
pub const OVERLAY_SYSTEM_UI_ARTS_CHIP_ATLAS_DY: u32 = 34;

/// Shift a chip-triple sheet rect into its baked atlas seat.
pub const fn arts_chip_atlas_rect(sheet: (u32, u32, u32, u32)) -> (u32, u32, u32, u32) {
    (
        sheet.0,
        sheet.1 + OVERLAY_SYSTEM_UI_ARTS_CHIP_ATLAS_DY,
        sheet.2,
        sheet.3,
    )
}

/// File offset within `PROT.DAT` of the **menu-glyph atlas** TIM
/// (-> VRAM (960, 256); CLUT bank packs into row 510 as 16 side-by-side
/// sub-palettes). Carries the small 8x12 digit strip at `v = 208`
/// (`u = digit * 8`) the battle HUD and the arts input screen's AP
/// plate read through sub-palette 13 (capture: SPRT clut word `0x7F8D`).
pub const MENU_GLYPH_ATLAS_TIM_OFFSET: usize = 0x11218;
/// Sub-palette (of the menu-glyph atlas CLUT bank) of the white HUD
/// digits / battle text.
pub const MENU_GLYPH_ATLAS_TEXT_CLUT_ROW: u16 = 13;
/// Digit strip geometry in the menu-glyph atlas: `u = digit * 8`,
/// `v = 208`, 8x12 cells.
pub const MENU_GLYPH_ATLAS_DIGIT_V: u32 = 208;
pub const MENU_GLYPH_ATLAS_DIGIT_W: u32 = 8;
pub const MENU_GLYPH_ATLAS_DIGIT_H: u32 = 12;

/// **Dialog-window interior fill** gradient endpoints. The dialog /
/// menu box emitter `FUN_8002C69C` fills the window body with **two
/// stacked semi-transparent gouraud `POLY_G4` quads** (prim code
/// `0x3B`, blend mode 0 = `B/2 + F/2`), top vertices this dark navy,
/// bottom vertices [`OVERLAY_SYSTEM_UI_DIALOG_FILL_BOT_RGB`]. Drawing
/// the same quad twice composes to `0.25*back + 0.75*gradient` - the
/// translucent deep-blue panel behind every dialog box. The fill is
/// hardcoded in the function body (not skin-table data); the frame
/// sprites around it come from the skin's 9-slice tile records.
pub const OVERLAY_SYSTEM_UI_DIALOG_FILL_TOP_RGB: (u8, u8, u8) = (0x18, 0x18, 0x28);
/// Bottom-vertex colour of the dialog-window fill gradient.
pub const OVERLAY_SYSTEM_UI_DIALOG_FILL_BOT_RGB: (u8, u8, u8) = (0x40, 0x40, 0xA0);
/// Effective source-over alpha of the two-pass mode-0 fill
/// (`0.25*back + 0.75*front` -> alpha `0.75` = `191/255`).
pub const OVERLAY_SYSTEM_UI_DIALOG_FILL_ALPHA: u8 = 191;

/// Status-page **equipment pictograms** - the gold slot icons of the
/// 7-slot equipment grid. Retail resolves them through the UI-icon
/// primitive `FUN_8002c488`: the menu overlay's fixed slot array
/// `DAT_801e43f4` = icon codes `[0x24, 0x22, 0x23, 0x25, 0x46, 0x46,
/// 0x46]`, each code indexing the 12-byte-stride UV/CLUT table at
/// `0x800732a4` in `SCUS_942.54`. The rects below are those table
/// records' `(U, V, W, H)` fields verbatim; all seven placements are
/// pixel-exact against the golden `menu_status_town` capture.
pub const OVERLAY_SYSTEM_UI_ICON_WEAPON: (u32, u32, u32, u32) = (244, 36, 12, 12);
pub const OVERLAY_SYSTEM_UI_ICON_HELMET: (u32, u32, u32, u32) = (244, 24, 12, 12);
pub const OVERLAY_SYSTEM_UI_ICON_ARMOR: (u32, u32, u32, u32) = (232, 36, 12, 12);
pub const OVERLAY_SYSTEM_UI_ICON_BOOT: (u32, u32, u32, u32) = (232, 48, 12, 12);
pub const OVERLAY_SYSTEM_UI_ICON_GOODS: (u32, u32, u32, u32) = (0, 128, 12, 12);
/// ICO `0x21` (`0x800732A4 + 0x21*12`, UV `(232, 24)`): the worn row's "E" mark
/// on an equip candidate list.
pub const OVERLAY_SYSTEM_UI_ICON_WORN: (u32, u32, u32, u32) = (232, 24, 12, 12);

/// CLUT block row the equipment pictograms decode with (gold ramp) -
/// the `0x800732a4` records' CLUT byte `0x08` for all five icons.
pub const OVERLAY_SYSTEM_UI_ICON_CLUT_ROW: u16 = 8;

/// Field-menu **tab-banner plaque** pieces - the carved brown plaque every
/// pause-menu screen draws behind its title tab ("Status" / "Equip" /
/// "Options"). Pinned via `scripts/pcsx-redux/scan_panel_prims.py` over the
/// `menu_status_town` RAM capture: retail composes the plaque from a left
/// cap, a 16-wide body tile repeated across the tab window's content width
/// (partial remainder), and a right cap - six `GP0 0x64` sprites at
/// `(WX-8, WY-4)` for the window-3 content origin, all CLUT row
/// [`OVERLAY_SYSTEM_UI_TAB_CLUT_ROW`]. The class-2 tab window draws NO
/// gold 9-slice frame or filigree interior - the plaque is its entire
/// chrome (the "Status" label lands at the content origin over it,
/// staged text CLUT 7).
pub const OVERLAY_SYSTEM_UI_TAB_CAP_L: (u32, u32, u32, u32) = (208, 64, 8, 20);
/// Tab-banner plaque body tile (see [`OVERLAY_SYSTEM_UI_TAB_CAP_L`]).
pub const OVERLAY_SYSTEM_UI_TAB_BODY: (u32, u32, u32, u32) = (192, 64, 16, 20);
/// Tab-banner plaque right cap (see [`OVERLAY_SYSTEM_UI_TAB_CAP_L`]).
pub const OVERLAY_SYSTEM_UI_TAB_CAP_R: (u32, u32, u32, u32) = (216, 64, 8, 20);
/// CLUT block row that decodes the tab-banner plaque (carved brown ramp;
/// the retail prims' CLUT halfword decodes to VRAM `(192, 511)` = row 12).
pub const OVERLAY_SYSTEM_UI_TAB_CLUT_ROW: u16 = 12;

/// Status-screen "Condition" pager **arrow sprites** - the solid
/// triangles flanking the window-27 label. Retail draws them through the
/// animated-cursor primitive `FUN_8002b994` (the 4-record 0x18-stride
/// sprite table at `SCUS 0x80073d18`: 16x16 frames, CLUT byte at record
/// `+1`): kind 2 = left triangle, frame 0 UV `(168, 8)`; kind 3 = right
/// triangle, UV `(168, 40)`; both CLUT row 7 (the pointing-hand cursor's
/// white-ink row). The window-27 renderer `FUN_801D30A4` places them at
/// `(WX-0x10, WY-2)` and `(WX+0x3A, WY-2)`.
pub const OVERLAY_SYSTEM_UI_PAGER_LEFT: (u32, u32, u32, u32) = (168, 8, 16, 16);
/// Right pager triangle (see [`OVERLAY_SYSTEM_UI_PAGER_LEFT`]).
pub const OVERLAY_SYSTEM_UI_PAGER_RIGHT: (u32, u32, u32, u32) = (168, 40, 16, 16);

// -----------------------------------------------------------------------
// System-UI sheet extension strip (sheet rows V 192..224)
//
// The system-UI TIM at `OVERLAY_SYSTEM_UI_TIM_OFFSET` is 256x192; a second
// 256x32 4bpp TIM in the same pre-`init_data` gap of `PROT.DAT` extends
// the texture page below it (VRAM `(896, 448)` = sheet V rows 192..224).
// It carries the status summary window's per-character **ATR element
// icons** (winged flame / bolt / gust): the summary renderer
// `FUN_801D31EC` draws the per-character 2-byte string at menu-overlay VA
// `0x801E4720 + char*4` (`0xCE 0x1D/0x1F/0x1E`), whose `0xCE` token
// resolves through the `0x80074050` aux table (records `0x1D..0x1F` ->
// ICO codes `0x94/0x96/0x95`, x-advance 28) into `0x800732a4` records
// with UV `(2/66/34, 208)`, size 28x12 and the alternate CLUT encoding
// (bit `0x40`): CLUT row = VRAM `(896 + (b&3)*16, 500)` - byte-equal to
// palette `b&3` of the CLUT-variant TIM at
// [`OVERLAY_SYSTEM_UI_EXT_CLUT_TIM_OFFSET`].
// -----------------------------------------------------------------------

/// File offset within `PROT.DAT` of the 256x32 extension-strip TIM
/// (image org VRAM `(896, 448)`, own CLUT block at `(896, 498)`).
pub const OVERLAY_SYSTEM_UI_EXT_TIM_OFFSET: usize = 0x10178;
/// File offset within `PROT.DAT` of the sibling palette-variant TIM whose
/// CLUT block uploads to VRAM row 500 - the row the ATR-icon ICO records
/// select. (Rows 498/499/501 come from the TIMs at `0x10178` / `0x100D0`
/// / `0xFF80` respectively.)
pub const OVERLAY_SYSTEM_UI_EXT_CLUT_TIM_OFFSET: usize = 0x10028;
/// Generous upper bound on either ext TIM's byte extent (header + 16x4
/// CLUT block + 64x32 image block).
pub const OVERLAY_SYSTEM_UI_EXT_TIM_SIZE: usize = 0x1200;

/// ATR element-icon source rects **local to the extension strip** (strip
/// v = sheet V - 192), in character order Vahn / Noa / Gala (ICO codes
/// `0x94` / `0x96` / `0x95` - the menu overlay's per-character `0xCE`
/// strings map char 1 = Noa to aux record `0x1F`).
pub const OVERLAY_SYSTEM_UI_ATR_ICONS: [(u32, u32, u32, u32); 3] =
    [(2, 16, 28, 12), (66, 16, 28, 12), (34, 16, 28, 12)];
/// Palette index (into the CLUT-variant TIM at
/// [`OVERLAY_SYSTEM_UI_EXT_CLUT_TIM_OFFSET`]) per character: the ICO CLUT
/// byte's `b & 3` for codes `0x94` / `0x96` / `0x95`.
pub const OVERLAY_SYSTEM_UI_ATR_PALETTES: [usize; 3] = [0, 2, 1];

// -----------------------------------------------------------------------
// Battle-screen chrome on the same system-UI sheet
//
// The battle HUD's whole skin is four rects of this one TIM, each read out
// of retail's own display list (`SPRT` packets in a mednafen battle save
// state); the seats and sub-palettes are pinned in
// `legaia_engine_ui::battle_chrome`, and these are its source rects.
// -----------------------------------------------------------------------

/// Battle **roster-panel background** - the 102x48 marbled plate one
/// resting party member's readout is drawn on, sub-palette 0. Retail blits
/// it as a single `SPRT` at the panel seat.
pub const OVERLAY_SYSTEM_UI_BATTLE_PANEL_BG: (u32, u32, u32, u32) = (0, 0, 102, 48);
/// Sub-palette the roster-panel background decodes with.
pub const OVERLAY_SYSTEM_UI_BATTLE_PANEL_CLUT_ROW: u16 = 0;

/// Battle **blue plate** 3-slice at sheet row `v = 0`, sub-palette 4: the
/// active-actor bar and every command chip. Byte-identical in shape to the
/// carved-gold row at `v = 64` that [`OVERLAY_SYSTEM_UI_TAB_CAP_L`] pins -
/// the two rows are the same tiles in two palettes.
pub const OVERLAY_SYSTEM_UI_BATTLE_PLATE_CAP_L: (u32, u32, u32, u32) = (208, 0, 8, 20);
/// Blue-plate body tile; a run repeats it and clips the final one to fit.
pub const OVERLAY_SYSTEM_UI_BATTLE_PLATE_BODY: (u32, u32, u32, u32) = (192, 0, 16, 20);
/// Blue-plate right cap.
pub const OVERLAY_SYSTEM_UI_BATTLE_PLATE_CAP_R: (u32, u32, u32, u32) = (216, 0, 8, 20);
/// Sub-palette the blue plate row decodes with.
pub const OVERLAY_SYSTEM_UI_BATTLE_PLATE_CLUT_ROW: u16 = 4;

/// The **`/` separator** between a current and a maximum value - a sheet
/// sprite, not a font glyph, and it sits four rows above its numerals.
pub const OVERLAY_SYSTEM_UI_BATTLE_SEPARATOR: (u32, u32, u32, u32) = (96, 64, 8, 16);
/// Sub-palette the `/` separator decodes with.
pub const OVERLAY_SYSTEM_UI_BATTLE_SEPARATOR_CLUT_ROW: u16 = 5;

/// **Pointing-finger cursor** sprite - the small white hand retail
/// renders to the left of the highlighted slot pill. Lives in the
/// same system-UI TIM as the panel chrome but uses a different CLUT
/// row (white-ink, not gold-bronze). Byte-pinned via the same
/// `scripts/pcsx-redux/scan_panel_prims.py` scan as the panel tiles
/// - retail dispatches it as a single textured-sprite primitive
///   with `dst=(114, 100)`, `src=(152, 64, 16, 16)`, CLUT at
///   VRAM `(112, 511)`.
pub const OVERLAY_SYSTEM_UI_CURSOR: (u32, u32, u32, u32) = (152, 64, 16, 16);

/// CLUT block row used to render the pointing-finger cursor (white-
/// ink with grey shading). Different from the panel's CLUT row 2 -
/// row 7 of the same 16x16 CLUT block. Maps to VRAM `(112, 511)`.
pub const OVERLAY_SYSTEM_UI_CURSOR_CLUT_ROW: u16 = 7;

/// Retail framebuffer placement of the cursor: dst origin `(114, 100)`
/// - directly left of the SLOT 1 pill at `(150, 100)`. The cursor's
///   y coord stays fixed (100); engines change x or y for SLOT 2 by
///   adjusting by `SAVE_SELECT_SLOT_PITCH_Y` (typically 16 stage pixels).
pub const OVERLAY_SAVE_CURSOR_RETAIL_DST: (u32, u32) = (114, 100);

// -----------------------------------------------------------------------
// Load-screen slot-preview portrait atlas + empty-cell frame
//
// Lives in the same pre-`init_data` unindexed gap of `PROT.DAT` as the
// system-UI sheet. Used by the slot-info preview screen shown after the
// "Now checking" memory-card dialog clears: a 5x3 grid of save slots,
// each rendered as either a 16x16 character portrait (if the SC block is
// a Legaia save and the lead char is one of the 3 main party members)
// or the 32x32 hollow blue frame (empty slot or non-Legaia save).
//
// Source layout (byte-pinned by RAM-dump + disc-corpus byte-grep at
// PCSX-Redux sstate9 driven past the "Now checking" beat with `CROSS`):
//
//   PROT.DAT[0x1AC90..0x1AF90]  - 3 portrait TIMs, 192 bytes each
//   PROT.DAT[0x1AED0..0x1B110]  - 32x32 empty-frame TIM, 576 bytes
//
// All four TIMs are 4bpp + CLUT (flags 0x08). Portrait CLUTs stack at
// VRAM (976, 304..306); frame CLUT at VRAM (976, 307). Pixel pages
// upload to VRAM (976, 256..272). Engines combine portrait char_id
// (= party[0].char_id) with the 5x3 slot index to render the grid.
// -----------------------------------------------------------------------

/// File offset within `PROT.DAT` of the first **16x16 4bpp character
/// portrait TIM**. The retail save-card icon for a Legaia save is one
/// of these three portraits - one per main party character ID
/// (Vahn=0, Noa=1, Gala=2).
pub const OVERLAY_LOAD_PORTRAIT_TIM_OFFSET: usize = 0x1AC90;

/// Number of contiguous portrait TIMs starting at
/// [`OVERLAY_LOAD_PORTRAIT_TIM_OFFSET`]. Indexed by `char_id` for the
/// main party members: 0=Vahn, 1=Noa, 2=Gala.
pub const OVERLAY_LOAD_PORTRAIT_COUNT: usize = 3;

/// Stride between contiguous portrait TIMs (each is 16x16 4bpp + CLUT,
/// header + CLUT + image block = exactly 192 bytes).
pub const OVERLAY_LOAD_PORTRAIT_STRIDE: usize = 192;

/// File offset within `PROT.DAT` of the **32x32 4bpp empty-cell frame
/// TIM**. Used as the per-slot box outline; the visible blue frame
/// occupies the inner 20x20 of the 32x32 sprite (centred), the outer
/// 6 pixels on each side are transparent CLUT-entry 0.
pub const OVERLAY_LOAD_EMPTY_FRAME_TIM_OFFSET: usize = 0x1AED0;

/// Total byte length of [`OVERLAY_LOAD_EMPTY_FRAME_TIM_OFFSET`]'s TIM
/// (8 header + 44 CLUT block + 524 image block).
pub const OVERLAY_LOAD_EMPTY_FRAME_TIM_SIZE: usize = 576;

/// Retail framebuffer placement of the slot-grid: per-cell pitch and
/// origin. The grid is 5 columns × 3 rows, with cells at framebuffer
/// pixels `(SLOT_GRID_ORIGIN_X + col * SLOT_GRID_PITCH_X,
/// SLOT_GRID_ORIGIN_Y + row * SLOT_GRID_PITCH_Y)`. Measured against
/// the captured slot-info framebuffer at sstate9 → CROSS → 170 vsyncs
/// (`captures/slot_info_dump/...slot_info_fb.png`).
pub const OVERLAY_LOAD_SLOT_GRID_ORIGIN: (u32, u32) = (104, 32);
pub const OVERLAY_LOAD_SLOT_GRID_PITCH_X: u32 = 40;
pub const OVERLAY_LOAD_SLOT_GRID_PITCH_Y: u32 = 20;
pub const OVERLAY_LOAD_SLOT_GRID_COLS: u32 = 5;
pub const OVERLAY_LOAD_SLOT_GRID_ROWS: u32 = 3;

/// Source sub-rect, in atlas pixels `(x, y, w, h)`, of the orb +
/// "Legend of Legaia" wordmark band inside the 256×256 title TIM.
/// Drawn on every frame of the title.
pub const TITLE_BAND_WORDMARK: (u32, u32, u32, u32) = (0, 17, 256, 124);

/// Source sub-rect of the `<DEMO>` band. **Demo-only** - retail builds
/// never draw this region, even though it sits in the same TIM. Kept
/// here as a reference; engines should NOT emit a draw for this rect.
pub const TITLE_BAND_DEMO: (u32, u32, u32, u32) = (96, 151, 64, 10);

/// Source sub-rect of the "PRESS START BUTTON" prompt label: record 1 of
/// the menu overlay's title-strip descriptor table (`0x801E50A8`), the
/// rect retail's strip drawer samples. The glyphs (texel columns
/// `66..=189`) sit centred in its 254-texel width, so the strip centred on
/// the screen centres the text; the column-255 texel past the record's
/// right edge is a stray the record leaves out.
pub const TITLE_BAND_PRESS_START: (u32, u32, u32, u32) = (0, 176, 254, 16);

/// Source sub-rect of the "TM of Sony Computer Entertainment America
/// Inc." copyright line. Drawn in all post-fade phases.
pub const TITLE_BAND_TM_COPYRIGHT: (u32, u32, u32, u32) = (4, 195, 244, 14);

/// Source sub-rect of the "© 1998,1999 Sony Computer Entertainment
/// Inc." copyright line. Drawn in all post-fade phases.
pub const TITLE_BAND_C_COPYRIGHT: (u32, u32, u32, u32) = (8, 209, 234, 14);

/// Source sub-rect of the **"NEW GAME"** menu row. Retail's two-row
/// main-menu strings sit in a single horizontal strip at `y=227..237`
/// inside the title TIM, in the same stylised small-caps font as the
/// "PRESS START BUTTON" and copyright bands. Drawn during the
/// `MainMenu` phase. Colour-based selection: bright/white when the
/// cursor is on this row, dim/gray otherwise.
pub const TITLE_BAND_MENU_NEW_GAME: (u32, u32, u32, u32) = (0, 227, 65, 10);

/// Source sub-rect of the **"CONTINUE"** menu row. Same band as
/// [`TITLE_BAND_MENU_NEW_GAME`]; sampled at a different `x` so retail
/// can stack the two rows vertically on screen.
pub const TITLE_BAND_MENU_CONTINUE: (u32, u32, u32, u32) = (65, 227, 62, 10);

/// Distance between two title TIM pairs in PROT 0890. The USA entry holds
/// one pair (the 320x256 backdrop page and the 256x256 title page); the PAL
/// entries hold that same pair followed by a second, whose title page reads
/// "TM of Sony Computer Entertainment Europe Inc." and carries the menu rows
/// in the disc's language, one above the other.
pub const TITLE_PAIR_STRIDE: usize = 0x24448;

/// Offset of the title page a build draws: the one in the entry's **last**
/// pair. [`TITLE_TIM_OFFSET`] on the USA disc, one [`TITLE_PAIR_STRIDE`]
/// later on a PAL disc - the page the PAL menu overlay's strip records
/// ([`title_strip_records`]) address, which place NEW GAME and CONTINUE on
/// rows of their own that the first page leaves empty.
pub fn title_tim_offset(entry: &[u8]) -> usize {
    let mut at = TITLE_TIM_OFFSET;
    while extract_title_tim(entry, at + TITLE_PAIR_STRIDE).is_ok() {
        at += TITLE_PAIR_STRIDE;
    }
    at
}

/// File offset, in PROT 0899, of the menu overlay's title-strip record table
/// (`0x801E50A8`): six 20-byte records.
pub const TITLE_STRIP_TABLE_OFFSET: usize = 0x16890;

/// The six title-strip records' texel rects `(u, v, w, h)` as the menu
/// overlay at hand holds them: wordmark, PRESS START BUTTON, the TM line, NEW
/// GAME, CONTINUE, the copyright line. A record is
/// `[u32 flags][u16 tpage][u16 clut][u8 u][u8 v][u8 w][u8 h][8 colour bytes]`.
/// `None` when the bytes there are not six records on the title page
/// (tpage `0x0098`).
pub fn title_strip_records(overlay: &[u8]) -> Option<[(u32, u32, u32, u32); 6]> {
    let mut out = [(0, 0, 0, 0); 6];
    for (i, rec) in out.iter_mut().enumerate() {
        let at = TITLE_STRIP_TABLE_OFFSET + i * 20;
        let r = overlay.get(at..at + 20)?;
        if r[4..6] != [0x98, 0x00] || r[10] == 0 || r[11] == 0 {
            return None;
        }
        *rec = (r[8].into(), r[9].into(), r[10].into(), r[11].into());
    }
    Some(out)
}

/// PSX TIM magic word (`0x00000010` LE).
const TIM_MAGIC: u32 = 0x0000_0010;

/// A title-screen TIM extracted from one of the title-PROT entries.
#[derive(Debug, Clone)]
pub struct TitleTim<'a> {
    /// File offset within the source PROT entry.
    pub file_offset: usize,
    /// Total byte length (header + CLUT + pixel).
    pub byte_len: usize,
    /// Reference into the input buffer (no copy).
    pub bytes: &'a [u8],
    /// PSX VRAM target rect for the pixel block - `(fb_x, fb_y, w, h)`.
    pub pixel_rect: (u16, u16, u16, u16),
    /// PSX VRAM target rect for the CLUT block - `(fb_x, fb_y, w, h)`.
    pub clut_rect: (u16, u16, u16, u16),
    /// TIM colour mode (`0`=4bpp, `1`=8bpp, `2`=15bpp, `3`=24bpp).
    pub mode: u8,
}

/// Extract the main title TIM from PROT 0890's bytes.
///
/// Validates the TIM header at [`TITLE_TIM_OFFSET`]. Pass the bytes of
/// PROT entry [`PROT_INDEX_PRIMARY`]; `at_offset` stays a parameter so a
/// caller can point the same parser at a re-mastered layout.
pub fn extract_title_tim(bytes: &[u8], at_offset: usize) -> Result<TitleTim<'_>> {
    parse_tim_at(bytes, at_offset)
}

/// Extract the save-menu UI sprite atlas from PROT 0899's extended
/// footprint. Returns the 256x256 4bpp TIM at
/// [`OVERLAY_SAVE_MENU_TIM_OFFSET`].
pub fn extract_overlay_save_menu_tim(bytes: &[u8]) -> Result<TitleTim<'_>> {
    parse_tim_at(bytes, OVERLAY_SAVE_MENU_TIM_OFFSET)
}

/// Extract the animated PSX-memory-card icon strip from PROT 0899's
/// extended footprint. Returns the 256x16 4bpp TIM at
/// [`OVERLAY_CARD_ICON_TIM_OFFSET`].
pub fn extract_overlay_card_icon_tim(bytes: &[u8]) -> Result<TitleTim<'_>> {
    parse_tim_at(bytes, OVERLAY_CARD_ICON_TIM_OFFSET)
}

/// Extract the system-UI sprite sheet TIM from raw `PROT.DAT` bytes
/// (not a per-PROT entry - this TIM lives in the unindexed pre-
/// `init_data` gap; pass the whole disc-level PROT.DAT buffer).
/// Returns the 256x192 4bpp TIM at [`OVERLAY_SYSTEM_UI_TIM_OFFSET`].
/// Combine with [`OVERLAY_SYSTEM_UI_PANEL_CLUT_ROW`] to render the
/// load-screen panel chrome.
pub fn extract_overlay_system_ui_tim(prot_dat_bytes: &[u8]) -> Result<TitleTim<'_>> {
    parse_tim_at(prot_dat_bytes, OVERLAY_SYSTEM_UI_TIM_OFFSET)
}

/// Extract one of the 3 character portrait TIMs (16x16 4bpp + CLUT)
/// from raw `PROT.DAT` bytes. `idx` must be `< OVERLAY_LOAD_PORTRAIT_COUNT`
/// and selects which character: 0=Vahn, 1=Noa, 2=Gala.
pub fn extract_overlay_load_portrait_tim(
    prot_dat_bytes: &[u8],
    idx: usize,
) -> Result<TitleTim<'_>> {
    if idx >= OVERLAY_LOAD_PORTRAIT_COUNT {
        anyhow::bail!(
            "portrait index {} out of range (max {})",
            idx,
            OVERLAY_LOAD_PORTRAIT_COUNT
        );
    }
    let off = OVERLAY_LOAD_PORTRAIT_TIM_OFFSET + idx * OVERLAY_LOAD_PORTRAIT_STRIDE;
    parse_tim_at(prot_dat_bytes, off)
}

/// Extract the 32x32 empty-cell frame TIM (4bpp + CLUT) from raw
/// `PROT.DAT` bytes. Used to draw the per-slot box outline in the
/// load-screen slot grid.
pub fn extract_overlay_load_empty_frame_tim(prot_dat_bytes: &[u8]) -> Result<TitleTim<'_>> {
    parse_tim_at(prot_dat_bytes, OVERLAY_LOAD_EMPTY_FRAME_TIM_OFFSET)
}

/// Same as [`extract_overlay_system_ui_tim`] but accepts a slice that
/// **already starts at the TIM header** (i.e. the bytes from
/// `OVERLAY_SYSTEM_UI_TIM_OFFSET` for `OVERLAY_SYSTEM_UI_TIM_SIZE`
/// bytes). Useful when the caller has already used
/// `prot_dat_raw_bytes(OVERLAY_SYSTEM_UI_TIM_OFFSET, …)` to pull
/// just the TIM region into memory - avoids holding the full
/// ~115 MB PROT.DAT for one 25 KB parse.
pub fn extract_overlay_system_ui_tim_from_slice(tim_bytes: &[u8]) -> Result<TitleTim<'_>> {
    parse_tim_at(tim_bytes, 0)
}

fn parse_tim_at(bytes: &[u8], off: usize) -> Result<TitleTim<'_>> {
    let read_u32 = |p: usize| -> Result<u32> {
        bytes
            .get(p..p + 4)
            .map(|s| u32::from_le_bytes(s.try_into().unwrap()))
            .with_context(|| format!("out-of-range read at 0x{:x}", p))
    };
    let read_u16 = |p: usize| -> Result<u16> {
        bytes
            .get(p..p + 2)
            .map(|s| u16::from_le_bytes(s.try_into().unwrap()))
            .with_context(|| format!("out-of-range read at 0x{:x}", p))
    };

    let magic = read_u32(off)?;
    if magic != TIM_MAGIC {
        anyhow::bail!(
            "bad TIM magic 0x{:08x} at 0x{:x} (expected 0x10)",
            magic,
            off
        );
    }
    let flags = read_u32(off + 4)?;
    let mode = (flags & 0x7) as u8;
    let has_clut = (flags & 0x8) != 0;
    if mode > 3 {
        anyhow::bail!("invalid TIM mode {}", mode);
    }
    if !has_clut {
        anyhow::bail!("title TIM at 0x{:x} expected CLUT (flags bit 3)", off);
    }

    let mut p = off + 8;
    let clut_size = read_u32(p)? as usize;
    let clut_fb_x = read_u16(p + 4)?;
    let clut_fb_y = read_u16(p + 6)?;
    let clut_w = read_u16(p + 8)?;
    let clut_h = read_u16(p + 10)?;
    p += clut_size;

    let pix_size = read_u32(p)? as usize;
    let pix_fb_x = read_u16(p + 4)?;
    let pix_fb_y = read_u16(p + 6)?;
    let pix_w = read_u16(p + 8)?;
    let pix_h = read_u16(p + 10)?;
    p += pix_size;

    let byte_len = p - off;
    let slice = bytes
        .get(off..off + byte_len)
        .with_context(|| format!("TIM at 0x{:x} overruns file", off))?;

    Ok(TitleTim {
        file_offset: off,
        byte_len,
        bytes: slice,
        pixel_rect: (pix_fb_x, pix_fb_y, pix_w, pix_h),
        clut_rect: (clut_fb_x, clut_fb_y, clut_w, clut_h),
        mode,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Read one PROT entry out of `extracted/PROT.DAT` at its **own** sector
    /// span (`Archive::read_entry`). Reading the archive rather than a
    /// pre-extracted `.BIN` is what makes the offsets below a claim about the
    /// entry instead of about an extractor's window.
    fn prot_entry_bytes(index: u32) -> Option<Vec<u8>> {
        let mut archive =
            legaia_prot::archive::Archive::open(std::path::Path::new("../../extracted/PROT.DAT"))
                .ok()?;
        let entry = archive.entries.iter().find(|e| e.index == index)?.clone();
        let mut out = Vec::new();
        archive.read_entry(&entry, &mut out).ok()?;
        Some(out)
    }

    /// Disc-gated: extract the main title TIM from a real PROT 0890, read at
    /// the entry's own sector span. Skips when `extracted/PROT.DAT` is missing
    /// (CI runs without disc data).
    #[test]
    fn extracts_real_title_tim_when_disc_extracted() {
        let Some(bytes) = prot_entry_bytes(PROT_INDEX_PRIMARY as u32) else {
            eprintln!("skip: extracted/PROT.DAT missing");
            return;
        };
        // The whole TIM is inside this entry's own sectors. That is the
        // property the old `0888 @ 0x1AA28` attribution failed: entry 888 is
        // two sectors long, so the offset was not in it at all.
        assert!(
            TITLE_TIM_OFFSET + TITLE_TIM_SIZE <= bytes.len(),
            "title TIM must fit inside PROT {PROT_INDEX_PRIMARY}'s own {} bytes",
            bytes.len()
        );
        let tim =
            extract_title_tim(&bytes, TITLE_TIM_OFFSET).expect("extract main title TIM at 0x14228");

        // Canonical layout: 256x256 8bpp + 256-colour CLUT. The runtime
        // patches fb_x/fb_y for CLUT relocation; the dimensions + size
        // are stable.
        assert_eq!(tim.file_offset, TITLE_TIM_OFFSET);
        assert_eq!(tim.byte_len, TITLE_TIM_SIZE);
        assert_eq!(tim.mode, 1); // 8bpp
        assert_eq!(tim.pixel_rect.2, 128); // pw halfwords = 128 (= 256 8bpp pixels)
        assert_eq!(tim.pixel_rect.3, 256); // ph
        assert_eq!(tim.clut_rect.2, 256); // 256-colour CLUT
        assert_eq!(tim.clut_rect.3, 1); // 1 CLUT row
    }

    /// Disc-gated: extract the save-menu UI sprite atlas from PROT 0899.
    /// The atlas sits past the `toc[p+5] - toc[p+3] + 4` window's end (14
    /// sectors against the entry's 74), so the extracted file must come from
    /// `Archive::read_entry`.
    #[test]
    fn extracts_overlay_save_menu_tim_when_disc_extracted() {
        let path = "../../extracted/PROT/0899_xxx_dat.BIN";
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => {
                eprintln!("skip: extracted/PROT/0899_xxx_dat.BIN missing");
                return;
            }
        };
        let tim = extract_overlay_save_menu_tim(&bytes).expect("extract save-menu TIM at 0x16908");

        assert_eq!(tim.file_offset, OVERLAY_SAVE_MENU_TIM_OFFSET);
        assert_eq!(tim.byte_len, OVERLAY_SAVE_MENU_TIM_SIZE);
        assert_eq!(tim.mode, 0); // 4bpp
        assert_eq!(tim.pixel_rect.2, 64); // pw halfwords = 64 (= 256 4bpp pixels)
        assert_eq!(tim.pixel_rect.3, 256); // ph
    }

    /// Disc-gated: the sprite-record table's records 2 / 3 / 4 are the
    /// rects + sub-palettes the write panel and the confirm badge use.
    #[test]
    fn save_ui_record_table_matches_the_named_records_when_disc_extracted() {
        let path = "../../extracted/PROT/0899_xxx_dat.BIN";
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => {
                eprintln!("skip: extracted/PROT/0899_xxx_dat.BIN missing");
                return;
            }
        };
        let rec = |i: usize| {
            let o = OVERLAY_SAVE_UI_RECORD_TABLE_OFFSET + i * OVERLAY_SAVE_UI_RECORD_STRIDE;
            let h = |k: usize| u16::from_le_bytes([bytes[o + k], bytes[o + k + 1]]) as u32;
            (h(0) as usize, (h(2), h(4), h(6), h(8)))
        };
        assert_eq!(
            rec(2),
            (
                OVERLAY_SAVE_UI_REC_DIGIT_CLUT,
                OVERLAY_SAVE_UI_REC_BLOCK_DIGIT
            )
        );
        assert_eq!(
            rec(3),
            (OVERLAY_SAVE_UI_REC_DIGIT_CLUT, OVERLAY_SAVE_UI_REC_NO_LABEL)
        );
        assert_eq!(
            rec(4),
            (
                OVERLAY_SAVE_UI_REC_TUBE_CLUT,
                OVERLAY_SAVE_UI_REC_PROGRESS_TUBE
            )
        );
        eprintln!("[ran] save-UI record table matches");
    }

    /// The block-numeral cells tile without overlap and stay on the page.
    #[test]
    fn block_digit_cells_are_disjoint_and_on_the_atlas() {
        let cells: Vec<_> = (0..OVERLAY_SAVE_UI_BLOCK_DIGIT_COUNT)
            .map(|b| save_menu_atlas_block_digit(b).expect("cell"))
            .collect();
        assert!(save_menu_atlas_block_digit(OVERLAY_SAVE_UI_BLOCK_DIGIT_COUNT).is_none());
        let mut all = cells.clone();
        all.extend([
            SAVE_MENU_ATLAS_PROGRESS_TUBE,
            SAVE_MENU_ATLAS_NO_LABEL,
            SAVE_MENU_ATLAS_PROGRESS_TEXEL,
            SAVE_MENU_ATLAS_WHITE_TEXEL,
        ]);
        for (i, a) in all.iter().enumerate() {
            assert!(a.0 + a.2 <= 256 && a.1 + a.3 <= 256, "{a:?} off the page");
            for b in &all[i + 1..] {
                let apart =
                    a.0 + a.2 <= b.0 || b.0 + b.2 <= a.0 || a.1 + a.3 <= b.1 || b.1 + b.3 <= a.1;
                assert!(apart, "{a:?} overlaps {b:?}");
            }
        }
    }

    /// Disc-gated: extract the animated memory-card icon strip.
    #[test]
    fn extracts_overlay_card_icon_tim_when_disc_extracted() {
        let path = "../../extracted/PROT/0899_xxx_dat.BIN";
        let bytes = match std::fs::read(path) {
            Ok(b) => b,
            Err(_) => {
                eprintln!("skip: extracted/PROT/0899_xxx_dat.BIN missing");
                return;
            }
        };
        let tim = extract_overlay_card_icon_tim(&bytes).expect("extract card-icon TIM at 0x1F908");

        assert_eq!(tim.file_offset, OVERLAY_CARD_ICON_TIM_OFFSET);
        assert_eq!(tim.byte_len, OVERLAY_CARD_ICON_TIM_SIZE);
        assert_eq!(tim.mode, 0); // 4bpp
        assert_eq!(tim.pixel_rect.2, 64); // pw halfwords = 64
        assert_eq!(tim.pixel_rect.3, 16); // ph (14 frames + small gutter)
    }

    /// Disc-gated: the title TIM has exactly one source. The historical
    /// "duplicates" at `0888 @ 0x1AA28` / `0889 @ 0x19A28` were the same
    /// absolute PROT.DAT offset reached through over-read windows, so those
    /// offsets must now land **outside** their own entries - and no alternate
    /// may be listed.
    #[test]
    fn the_title_tim_has_one_source_when_disc_extracted() {
        assert!(
            TITLE_TIM_ALTERNATE_SOURCES.is_empty(),
            "the multi-bank duplicates were the over-read; see the module docs"
        );
        let Some(primary) = prot_entry_bytes(PROT_INDEX_PRIMARY as u32) else {
            eprintln!("skip: extracted/PROT.DAT missing");
            return;
        };
        let want = extract_title_tim(&primary, TITLE_TIM_OFFSET)
            .expect("title TIM in PROT 890")
            .bytes
            .to_vec();
        for &(idx, off) in &[(888u32, 0x1AA28usize), (889, 0x19A28)] {
            let Some(bytes) = prot_entry_bytes(idx) else {
                continue;
            };
            assert!(
                off + TITLE_TIM_SIZE > bytes.len(),
                "PROT {idx} is {} bytes; offset 0x{off:X} was only reachable \
                 through the over-read",
                bytes.len()
            );
            assert!(
                !bytes.windows(want.len().min(64)).any(|w| w == &want[..64]),
                "PROT {idx}'s own sectors must not carry a second copy"
            );
        }
    }

    #[test]
    fn menu_band_constants_partition_the_packed_strip() {
        // The "NEW GAME CONTINUE" footer band at title-TIM y=227..237
        // is a single 128×10 strip. NEW_GAME samples the left half;
        // CONTINUE samples the right half. The two rects must abut
        // (NEW_GAME.x + NEW_GAME.w == CONTINUE.x) so engines can stack
        // them vertically without re-extracting bytes.
        let (ngx, ngy, ngw, ngh) = TITLE_BAND_MENU_NEW_GAME;
        let (cox, coy, _cow, coh) = TITLE_BAND_MENU_CONTINUE;
        assert_eq!(ngy, 227);
        assert_eq!(coy, 227);
        assert_eq!(ngh, 10);
        assert_eq!(coh, 10);
        assert_eq!(ngx + ngw, cox);
    }

    #[test]
    fn constants_are_internally_consistent() {
        // 256x256 8bpp + 256-colour CLUT.
        assert_eq!(TITLE_TIM_SIZE, 8 + (12 + 256 * 2) + (12 + 256 * 256));
        // 256x256 4bpp + 256-colour CLUT.
        assert_eq!(
            OVERLAY_SAVE_MENU_TIM_SIZE,
            8 + (12 + 256 * 2) + (12 + 128 * 256)
        );
        // 256x16 4bpp + 256-colour CLUT.
        assert_eq!(
            OVERLAY_CARD_ICON_TIM_SIZE,
            8 + (12 + 256 * 2) + (12 + 128 * 16)
        );
        // 256x192 4bpp + 16x16 CLUT block.
        assert_eq!(
            OVERLAY_SYSTEM_UI_TIM_SIZE,
            8 + (12 + 16 * 16 * 2) + (12 + 64 * 192 * 2)
        );
        // Alternate-source list is empty - one copy on the disc.
        assert!(TITLE_TIM_ALTERNATE_SOURCES.is_empty());
    }

    #[test]
    fn panel_9slice_tiles_partition_the_retail_panel() {
        // The retail load-screen panel is 81x29 at dst (6, 4). It's
        // composed from four 4x4 corners, top + bottom edges (24x4
        // tiles repeated 3x with a 1x4 remainder), and left + right
        // edges (4x21). Verify the geometry math is internally
        // consistent: the corners + edges must exactly tile a 81x29
        // frame border.
        let (_, _, panel_w, panel_h) = OVERLAY_SAVE_PANEL_RETAIL_DST;
        assert_eq!((panel_w, panel_h), (81, 29));

        // Corner tile width / height.
        let (_, _, tl_w, tl_h) = OVERLAY_SYSTEM_UI_PANEL_TL;
        assert_eq!((tl_w, tl_h), (4, 4));
        // All four corners share width/height (sanity).
        for corner in [
            OVERLAY_SYSTEM_UI_PANEL_TL,
            OVERLAY_SYSTEM_UI_PANEL_TR,
            OVERLAY_SYSTEM_UI_PANEL_BL,
            OVERLAY_SYSTEM_UI_PANEL_BR,
        ] {
            assert_eq!((corner.2, corner.3), (tl_w, tl_h));
        }

        // Top + bottom edge tiles share dimensions: 24x4.
        for edge in [OVERLAY_SYSTEM_UI_PANEL_TOP, OVERLAY_SYSTEM_UI_PANEL_BOT] {
            assert_eq!((edge.2, edge.3), (24, 4));
        }
        // Left + right edge tiles share dimensions: 4x24.
        for edge in [OVERLAY_SYSTEM_UI_PANEL_LEFT, OVERLAY_SYSTEM_UI_PANEL_RIGHT] {
            assert_eq!((edge.2, edge.3), (4, 24));
        }

        // Top edge tiles between the two 4-wide corners must cover
        // `81 - 4 - 4 = 73` horizontal pixels. Retail does this with
        // 3x (24-wide) + 1x (1-wide remainder) = 72 + 1 = 73 ✓.
        assert_eq!(panel_w - 2 * tl_w, 73);
        assert_eq!(3 * OVERLAY_SYSTEM_UI_PANEL_TOP.2 + 1, 73);

        // Vertical content between top + bottom edges is 21 (panel_h=29,
        // minus two 4-tall edge bands), one remainder tile of the 24-row
        // side.
        assert_eq!(panel_h - 2 * OVERLAY_SYSTEM_UI_PANEL_TOP.3, 21);
        assert!(OVERLAY_SYSTEM_UI_PANEL_LEFT.3 >= 21);
    }
}
