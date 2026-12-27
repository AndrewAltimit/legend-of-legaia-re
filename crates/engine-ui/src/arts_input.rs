//! **Arts command-input chrome** - the screen a party member's Arts
//! command puts up while entering directional commands, shared by every
//! host that draws it.
//!
//! Retail runs one input screen for the battle Arts command and for the
//! Muscle Dome's Attack command (the dome is a restricted normal battle:
//! same `FUN_801D0748` state `0x50` gauge-input arm, same `FUN_801D388C`
//! case-`9`/`0xB` accounting). This module is that one screen's geometry,
//! so the dome page and the battle hosts cannot drift apart.
//!
//! **Provenance.** Every rect, sub-palette and screen seat below is
//! byte-read out of a live dome input screen's captured GP0 packet ring
//! (savestate + scripted pad over the static recomp's debug TCP server,
//! cross-checked against a full-VRAM dump of the same moment) - see
//! `docs/subsystems/minigame-muscle-dome.md` § "Arts command input
//! (packet-pinned)". The source rects themselves live in
//! [`legaia_ui_formats::title_pak`] (`OVERLAY_SYSTEM_UI_ARTS_*`); this module
//! holds the *composition*: which piece sits where on the 320x240 stage,
//! and how the entered buffer maps onto pennant seats.
//!
//! **What the screen is.** Four flat-topped hexagonal direction chips in
//! a diamond layout (High top, Left / Right flanking, Low bottom), each a
//! 24-wide body between two 15-wide pointed caps with a baked label strip
//! and a pointed diamond end at each tip, and a D-pad glyph in the middle.
//! Along the bottom runs the **input bar**: one gold-capped trough sized
//! to the AP pool, over whose left end the already-entered commands stamp
//! as **pennants** (a label strip between two 9x18 caps). The bar is a
//! single primitive - the "blue entered / red remaining" two-tone a
//! screenshot reads is the pennants covering the trough's left portion,
//! not a second bar. Bottom-right sits the **AP plate**, the same
//! cap / trough / fill / value-box pieces the status screen's AP gauge
//! draws (system-UI CLUT row 4); it reads the caster's Spirit gauge and
//! does **not** drain as commands are entered.
//!
//! REF: FUN_801D0748
//! REF: FUN_801D388C

use crate::{SpriteDraw, TextDraw};
use legaia_ui_formats::title_pak;

// ------------------------------------------------------------ screen seats

/// Stage-space body anchor of each direction chip. Order matches
/// [`ChipDirection`]. The caps sit at body `x - 15` / `x + 24`, the label
/// strip at body `+ (0, 4)`, the diamond ends at body `x - 9` / `x + 24`,
/// `y + 4`.
pub const CHIP_ANCHOR_HIGH: (i32, i32) = (216, 26);
pub const CHIP_ANCHOR_LEFT: (i32, i32) = (176, 58);
pub const CHIP_ANCHOR_RIGHT: (i32, i32) = (256, 58);
pub const CHIP_ANCHOR_LOW: (i32, i32) = (216, 90);

/// Stage seat of the 16x16 D-pad glyph in the middle of the chip diamond
/// (captured FT4 `(220,62)-(235,77)`, so a 15x15 draw).
///
/// It is the command clusters' own glyph: retail's `0x50` arm calls
/// `FUN_801DB8F4(0xDC, 0x42)` (`0x801D1D84`), the leaf and the anchor the
/// ring (`0x801D118C`) and the attack-mode prompt (`0x801D16EC`) call, so
/// the seat is [`crate::battle_command_ui::CLUSTER_COMMAND`]'s
/// `dpad_rect` and the draw is the cluster's draw, squeeze and all. A crop
/// of its top-left 15x15 texels here against the cluster's squeeze put two
/// different glyphs one frame apart as the arts entry opened (#626). Do
/// not confuse the two chip sets: this one carries High / Left / Right /
/// Low.
pub const DPAD_SEAT: (i32, i32) = (220, 62);
/// Drawn size of the D-pad glyph: the FT4 spans 15 pixels each way, and
/// the cluster draw squeezes the whole sixteen-texel cell into them.
pub const DPAD_SIZE: (u32, u32) = (15, 15);

/// Texel span of a label strip's quad: retail's FT4 puts `u0` on the left
/// edge and `u0 + 23` on the right (captured GP0 packets of every chip and
/// pennant label, `u 104..127` across a 24- or 36-pixel record), so the
/// 24-texel word spreads its first 24 texel *edges* across the record
/// width - one texel short of the strip.
pub const LABEL_U_SPAN: u32 = 23;

/// The label-strip quad as one-texel-wide columns: pixel `k` of a `w`-wide
/// record samples texel `floor(k * LABEL_U_SPAN / w)`, the GPU's affine
/// step over the quad (`v` steps one texel per row, the strip's 18 rows
/// over 18 pixels). Each `(texel, x0, x1)` is one column run - a texel
/// repeated over `x0..x1` - so a host's nearest sampler reproduces the
/// retail duplicate column (pixel 1 of a 24-wide chip) and the dropped
/// last texel exactly, where scaling the 24-texel word to `w` pixels
/// would duplicate a different column.
pub fn label_strip_columns(w: i32) -> Vec<(u32, i32, i32)> {
    let mut out: Vec<(u32, i32, i32)> = Vec::new();
    if w <= 0 {
        return out;
    }
    for k in 0..w {
        let t = (k as u32 * LABEL_U_SPAN) / w as u32;
        match out.last_mut() {
            Some(run) if run.0 == t => run.2 = k + 1,
            _ => out.push((t, k, k + 1)),
        }
    }
    out
}

/// Stage `y` of the input bar and of every settled pennant.
pub const BAR_Y: i32 = 188;
/// Stage `x` the input bar starts at.
pub const BAR_X: i32 = 0;
/// Captured bar length, in stage px, for the reference pool
/// [`BAR_REFERENCE_POOL`]: the `94`-wide record body between the two end
/// pieces ([`BAR_ENDS_W`]).
pub const BAR_W_AT_REFERENCE_POOL: i32 = 128;
/// AP pool the captured bar length was measured at.
pub const BAR_REFERENCE_POOL: u16 = 100;
/// Combined width of the bar's two end pieces - the 16-wide pointed left
/// end and the 18-wide arrow - which frame the record body on either side.
pub const BAR_ENDS_W: i32 = title_pak::OVERLAY_SYSTEM_UI_ARTS_BAR_END_L.2 as i32
    + title_pak::OVERLAY_SYSTEM_UI_ARTS_BAR_ARROW.2 as i32;
/// Shortest bar drawn: the two end pieces with no body.
pub const BAR_W_MIN: i32 = BAR_ENDS_W;

/// How far the bar's tiled body runs **under** the arrow end, in stage px.
///
/// The bar is placement record `0x0F`, style `5`: widget record `0x05`,
/// class 3 with tile-set `0`, whose cap pair is the bar's own end pieces at
/// `0x80073A60`. That arm of `FUN_8002C69C` seats the arrow at `pen + w`
/// (`lhu t3,0x28(sp)` at `0x8002E8DC`, the unbiased `x + w` of `0x8002C790`)
/// but tiles the body from `pen` over `w + 8` (`addiu a0,t2,0x8` at
/// `0x8002E934`), so the red trough reaches eight pixels into the 18-wide
/// arrow and shows through its transparent left corners up to the diamond's
/// centre. The body is queued after both caps into the same ordering-table
/// slot, so it draws beneath them. Captured: `nivora_duel_pre_megaton_press`
/// holds record `0x0F` at `w = 210`, and its frame puts the arrow's diamond
/// on columns `226..=241` with the trough's last column at `233`.
pub const BAR_BODY_UNDER_ARROW: i32 = 8;

/// Stage `x` the **pennant anchor** of slot 0 sits at - the cursor
/// `ctx[+0x6D8]`, seeded to 16 on the gauge build (`0x801D3A3C` /
/// `0x801D3A44`) and advanced by each committed command's own `+0x74` cost
/// (`0x801D3D68..0x801D3D74`), not by a fixed pitch.
pub const PENNANT_ANCHOR_X0: i32 = 16;

/// Stage `x` of pennant slot 0's drawn left edge. The pennant record is
/// anchored at [`PENNANT_ANCHOR_X0`] and its left cap is drawn one cap width
/// to the left (`16 - 9`), which is the captured `7`.
pub const PENNANT_X0: i32 = PENNANT_ANCHOR_X0 - 9;

/// The AP cost every width in this screen is measured against: retail
/// subtracts it once, in `FUN_801D388C` case `9`, at `0x801D3B6C` and
/// `0x801D3B98`. `30` is that subtraction's zero point - not a threshold and
/// not a table index.
pub const CHIP_COST_ZERO_POINT: i32 = 30;

/// A record's drawn width is its command's cost minus this bias
/// (`addiu v0,v0,-0x6` then `sh v0,0x6(a1)` at `0x801D3B44`). At the favored
/// 30-AP cost that is the captured 24-wide chip body and label strip.
pub const COST_WIDTH_BIAS: i32 = 6;

/// Per-seat widening coefficient `DAT_8007B650` (SCUS file `0x6BE50`,
/// immediately followed by the `Auto` / `Command` strings, which is what
/// fixes the file/VA pairing). Seat order is the 12-byte-stride seat array's
/// at `0x80076BBC`: Left, High, Low, Right.
///
/// A chip's seat `x` is `seat_x - (cost - 30) * K / 2`, so `K` makes the arm
/// chips grow *away* from the D-pad glyph between them: the Left chip's right
/// edge stays pinned at 200, the two centre chips stay centred on 228, and
/// the Right chip's left edge stays pinned at 256.
pub const CHIP_WIDEN_K: [i32; 4] = [2, 1, 1, 0];

/// Each chip's **seat A** `x` - the seat array's `+0` halfword (SCUS
/// `0x80076BBC`, 12-byte stride, seat order Left / High / Low / Right),
/// which case `9` stores into the chip record's `+0x02` (`0x801D3B54`) and
/// re-seats by the same cost shift as seat B. The entry screen's step script
/// (`PTR_DAT_801F4D34[9]`) opens records `0x1B..=0x1E` in mode `0`, so each
/// chip spawns here, off the right edge, and glides to seat B
/// ([`ArtsInputFrame::chip_anchor`]). Seat A `y` is seat B's.
pub const CHIP_SEAT_A_X: [i32; 4] = [352, 392, 392, 424];

/// Stage top-left of the AP plate.
pub const AP_PLATE_SEAT: (i32, i32) = (208, 172);
/// The plate's width, cap to right tip (`x 208..312`).
pub const AP_PLATE_W: i32 = 104;
/// How far right of its seat the plate waits: record `0x52`'s seats
/// (`x = 328` and `208`).
pub const AP_PLATE_OFF_DX: i32 = 120;
/// Stage span of the AP plate's gouraud fill at a full gauge
/// (`x 235..285`, `y 177..183`).
pub const AP_FILL_X: i32 = 235;
pub const AP_FILL_W: i32 = 50;
pub const AP_FILL_Y: i32 = 177;
pub const AP_FILL_H: i32 = 6;

/// The Triangle arts list's text-actor rect `(x, y, w, h)` seated, in stage
/// px. The entry screen registers it once (`FUN_801DBB8C`:
/// `FUN_8003541C(0, 0xC, 0, -146, 36, 138, 144, 3)`, key `0`, kind `0xC`,
/// style `3`) and the arts-list driver `FUN_801D3444` only rewrites its `x`
/// (node `+0x0A`); the class-0 frame around it covers `(6, 28)..(160, 188)`.
pub const LIST_RECT: (i32, i32, i32, i32) = (14, 36, 138, 144);
/// The list window at rest with its 8-pixel border, stage `[x, y, w, h]`,
/// for the widescreen UI layout.
pub const LIST_FRAME: [i32; 4] = [6, 28, 154, 160];
/// The list rect's `x` with the slide counter at `0`: one window left of
/// the screen.
pub const LIST_OFFSCREEN_X: i32 = -146;
/// First row's pen `y` and the row pitch (`addiu s6,s6,0x1e` at
/// `0x80034760`); the rows a page shows are `h / 28` (`0x92492493` at
/// `0x8003435C`), five for the `144`-tall rect.
pub const LIST_ROW_PITCH: i32 = 30;
/// The AP field's first cell, from the row pen (`addiu s3,s8,0x72` at
/// `0x800344EC`): three 8-px numeral cells, leading zeros blank.
pub const LIST_AP_X: i32 = 0x72;
/// The arrows' row: `y + 14` under the name (`addiu a2,s6,0xe`).
pub const LIST_ARROW_DY: i32 = 14;
/// Arrow pitch.
pub const LIST_ARROW_PITCH: i32 = 12;
/// Where the arrow run ends, from the row pen: `x + 0x8A - 12 * arrows`
/// (`addiu v0,v0,-0x8a` / `subu s0,s8,v0` at `0x8003460C..0x80034614`).
/// The immediate is the list rect's width, so the run ends on the rect's
/// right edge; the renderer does not read the node's width for it.
pub const LIST_ARROW_RIGHT: i32 = 0x8A;
/// The ink the arrows start in (`sw v0,0x13c(gp)` with `v0 = 1` at
/// `0x800345F4`), before any `0xFF XX` marker restages it.
pub const LIST_ARROW_INK: u8 = 1;
/// The name's ink (`li v0,0x7` / `sw v0,0x13c(gp)` at `0x80034490`).
pub const LIST_NAME_INK: u8 = 7;
/// The AP field's ink (`li v0,0x9` at `0x800344A8`).
pub const LIST_AP_INK: u8 = 9;

/// The four entry directions, in the order the chips read on screen.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ChipDirection {
    High,
    Left,
    Right,
    Low,
}

impl ChipDirection {
    /// Map a `legaia_art::queue::Command` byte (Left 1, Right 2, Down 3,
    /// Up 4) onto its chip. `None` for anything outside that space.
    pub fn from_command_byte(b: u8) -> Option<Self> {
        match b {
            1 => Some(Self::Left),
            2 => Some(Self::Right),
            3 => Some(Self::Low),
            4 => Some(Self::High),
            _ => None,
        }
    }

    /// This chip's index into the retail 12-byte-stride seat array at
    /// `0x80076BBC` and into [`CHIP_WIDEN_K`]: the case-`9` loop walks
    /// `0x0C` (Left), `0x0F` (High), `0x0E` (Low), `0x0D` (Right), whose
    /// seat `x` values `176 / 216 / 216 / 256` are exactly the four
    /// `CHIP_ANCHOR_*` abscissas below.
    pub fn seat_slot(self) -> usize {
        match self {
            Self::Left => 0,
            Self::High => 1,
            Self::Low => 2,
            Self::Right => 3,
        }
    }

    /// This chip's index in **Command-byte order** (`Left, Right, Down, Up`
    /// = action slots `0x0C..=0x0F`) - the order the disc's per-character
    /// swing-cost row is keyed by, so a host passes its cost row verbatim.
    /// Not the same as [`Self::seat_slot`], which is the screen's.
    pub fn command_index(self) -> usize {
        match self {
            Self::Left => 0,
            Self::Right => 1,
            Self::Low => 2,
            Self::High => 3,
        }
    }

    /// Stage body anchor of this chip at the favored 30-AP cost. Use
    /// [`ArtsInputFrame::chip_anchor`] for the cost-shifted seat.
    pub fn anchor(self) -> (i32, i32) {
        match self {
            Self::High => CHIP_ANCHOR_HIGH,
            Self::Left => CHIP_ANCHOR_LEFT,
            Self::Right => CHIP_ANCHOR_RIGHT,
            Self::Low => CHIP_ANCHOR_LOW,
        }
    }

    /// Sheet `v` of this chip's word in the 24x18 label strip at
    /// `u = OVERLAY_SYSTEM_UI_ARTS_LABEL_U`.
    pub fn label_v(self) -> u32 {
        match self {
            Self::High => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_HIGH,
            Self::Left => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LEFT,
            Self::Right => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RIGHT,
            Self::Low => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LOW,
        }
    }
}

// ------------------------------------------------------------ atlas rects

/// Where each arts-input piece sits in the host's sprite atlas.
///
/// Both shipped hosts upload the same baked sheet
/// (`legaia_engine_menus::save_menu_atlas`), so [`Self::BAKED`] is what
/// they pass; the struct stays explicit so a host sampling VRAM directly
/// (the browser dome page reads the widget page in texel space) can pass
/// the natural sheet rects instead via [`Self::SHEET`].
#[derive(Debug, Clone, Copy)]
pub struct ArtsInputAtlasRects {
    pub chip_body: (u32, u32, u32, u32),
    pub chip_cap_l: (u32, u32, u32, u32),
    pub chip_cap_r: (u32, u32, u32, u32),
    /// Top-left of the 24x18 label strip column; a word is the sub-rect
    /// at `(label_u, label_v0 + v)`.
    pub label_u: u32,
    pub label_w: u32,
    pub label_h: u32,
    pub diamond_l: (u32, u32, u32, u32),
    pub diamond_r: (u32, u32, u32, u32),
    pub pennant_cap_l: (u32, u32, u32, u32),
    pub pennant_cap_r: (u32, u32, u32, u32),
    pub dpad: (u32, u32, u32, u32),
    pub bar_end_l: (u32, u32, u32, u32),
    pub bar_body: (u32, u32, u32, u32),
    pub bar_arrow: (u32, u32, u32, u32),
}

impl ArtsInputAtlasRects {
    /// The pieces at their natural coordinates on the system-UI sheet.
    pub const SHEET: Self = Self {
        chip_body: title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_BODY,
        chip_cap_l: title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_L,
        chip_cap_r: title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_R,
        label_u: title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_U,
        label_w: title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_W,
        label_h: title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_H,
        diamond_l: title_pak::OVERLAY_SYSTEM_UI_ARTS_DIAMOND_L,
        diamond_r: title_pak::OVERLAY_SYSTEM_UI_ARTS_DIAMOND_R,
        // The pennant's left cap is the chip's own left diamond end.
        pennant_cap_l: title_pak::OVERLAY_SYSTEM_UI_ARTS_DIAMOND_L,
        pennant_cap_r: title_pak::OVERLAY_SYSTEM_UI_ARTS_PENNANT_CAP_R,
        dpad: title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD,
        bar_end_l: title_pak::OVERLAY_SYSTEM_UI_ARTS_BAR_END_L,
        bar_body: title_pak::OVERLAY_SYSTEM_UI_ARTS_BAR_BODY,
        bar_arrow: title_pak::OVERLAY_SYSTEM_UI_ARTS_BAR_ARROW,
    };

    /// The pieces as the shared save-menu atlas bakes them: identical to
    /// [`Self::SHEET`] except the chip triple, which is re-seated
    /// [`title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_ATLAS_DY`] rows down out
    /// of the character-portrait strip's way.
    pub const BAKED: Self = Self {
        chip_body: title_pak::arts_chip_atlas_rect(title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_BODY),
        chip_cap_l: title_pak::arts_chip_atlas_rect(title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_L),
        chip_cap_r: title_pak::arts_chip_atlas_rect(title_pak::OVERLAY_SYSTEM_UI_ARTS_CHIP_CAP_R),
        ..Self::SHEET
    };

    /// Source sub-rect of one direction word in the label strip.
    pub fn label(&self, dir: ChipDirection) -> (u32, u32, u32, u32) {
        (self.label_u, dir.label_v(), self.label_w, self.label_h)
    }

    /// Source sub-rect of the word a chip-label icon id names
    /// ([`chip_icon_label_v`]); `fallback` is used for an id outside the
    /// six chip words.
    pub fn label_for_icon(&self, icon: u8, fallback: ChipDirection) -> (u32, u32, u32, u32) {
        let v = chip_icon_label_v(icon).unwrap_or(fallback.label_v());
        (self.label_u, v, self.label_w, self.label_h)
    }
}

/// Sheet `v` of the word a chip's window record names by its `+0x0E` icon
/// id: SCUS's icon table `0x800732A4` (12-byte records, `(u, v)` at `+4`;
/// the stride is the `idx * 12 + 0x800732A4` of `0x8002C7A0..0x8002C7AC`)
/// carries the six words at ids `0x0C..=0x11` in the order RaSeru, Arms,
/// Right, Left, High, Low, and repeats them for the pennant ids
/// `0x12..=0x17` (a pennant takes its chip's id `+ 6`). `None` for any
/// other id.
pub fn chip_icon_label_v(icon: u8) -> Option<u32> {
    let word = match icon {
        0x0C..=0x11 => icon - 0x0C,
        0x12..=0x17 => icon - 0x12,
        _ => return None,
    };
    Some(match word {
        0 => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RASERU,
        1 => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_ARMS,
        2 => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RIGHT,
        3 => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LEFT,
        4 => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_HIGH,
        _ => title_pak::OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LOW,
    })
}

// ------------------------------------------------------------------ frame

/// Which surface the input session is showing. Mirrors
/// `legaia_engine_battle::arts_command_input::ArtsInputScreen`; kept local
/// so this crate stays a leaf under `engine-core`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtsInputScreen {
    Entering,
    Review,
    Targeting,
}

/// Everything the chrome draws from. Hosts project their live session
/// into this and call the builders below.
#[derive(Debug, Clone, Copy)]
pub struct ArtsInputFrame<'a> {
    /// Entered command bytes in order (Left 1, Right 2, Down 3, Up 4).
    pub buffer: &'a [u8],
    /// AP paid per entered command, parallel to `buffer` - the pennant
    /// anchor law is `PENNANT_ANCHOR_X0 + sum(spent[..n])`, and pennant `n`
    /// is `spent[n] - COST_WIDTH_BIAS` wide.
    pub spent: &'a [u16],
    /// This caster's AP cost for each of the four direction commands, in
    /// [`ChipDirection::command_index`] order (Left, Right, Down, Up = the
    /// action slots `0x0C..=0x0F`) - the per-(character, weapon)
    /// `DAT_801C9360[char][cmd] + 0x74` byte, which is exactly the row
    /// `ArtsInputView::costs` already carries. It sizes and re-seats the
    /// chips: an off-class command costs more than 30 and its chip is
    /// correspondingly wider, growing away from the D-pad.
    /// [`ArtsInputFrame::FAVORED_CHIP_COSTS`] is the all-30 case a host with
    /// no cost table can pass.
    pub chip_costs: [u16; 4],
    /// Each direction's chip-label icon id, in the same Command-byte order
    /// as [`Self::chip_costs`] - `legaia_engine_core`'s `retail_chip_icons`
    /// (the weapon arm reads `Arms`, the Ra-Seru arm `RaSeru`, an empty arm
    /// its plain direction word). A committed pennant wears its chip's word.
    /// [`ArtsInputFrame::PLAIN_CHIP_ICONS`] is the all-direction-words row.
    pub chip_icons: [u8; 4],
    /// Remaining AP (unused by the bar, which sizes off `pool_max`).
    pub pool: u16,
    /// Seeded AP pool - the bar's length.
    pub pool_max: u16,
    /// Value the AP plate shows (retail: the caster's Spirit gauge).
    pub plate_value: u8,
    /// Open Triangle arts-list page, `None` when closed.
    pub list_page: Option<u8>,
    /// Pages the Triangle list can cycle (`0` = the character has learned
    /// no art and the toggle is inert) - sizes the [`arts_list_caption`].
    pub list_pages: u8,
    pub phase: ArtsInputScreen,
    /// Committed pennants still gliding in from their chip, as
    /// `(slot, elapsed, total)` frames ([`Self::pennant_seat`]). Empty draws
    /// every pennant on its bar seat.
    pub glides: &'a [(usize, u8, u8)],
    /// Wiped pennants sliding off the bar after a restart or a review
    /// cancel ([`PennantRetreatFrame`]); `None` draws none.
    pub retreat: Option<PennantRetreatFrame<'a>>,
    /// How far below its seat the input bar and its pennants stand this
    /// frame: record `0x0F` rising with the step that opens the entry (`0F/0`
    /// in steps 9 / `0x2C`), sinking with an abort's (`0F/1` in `0xA` /
    /// `0x2F`), or a Spirit turn's raise. The chips are other records and
    /// slide along their own row only.
    pub bar_dy: i32,
    /// The direction chips' slide-in, `(elapsed, total)` frames, while it
    /// runs ([`Self::chip_anchor`]); `None` draws them on seat B.
    pub chip_slide: Option<(u8, u8)>,
    /// The chips' slide-out as the entry ends into the `0x5A` surfaces,
    /// `(elapsed, total)` frames: step `0xC` re-spawns the chip records in
    /// mode `1`, from seat B back to seat A ([`Self::chip_anchor`]). `None`
    /// draws no chips outside the entry.
    pub chip_exit: Option<(u8, u8)>,
    /// Draw the D-pad glyph between the chips. Retail's `0x50` arm draws it
    /// first thing on every pass it is dispatched, and no pass is dispatched
    /// while a sub-draw step's records glide - the chips' slide-in among them
    /// (`engine-battle-hud::battle_chip_dpad_visible`).
    pub dpad: bool,
}

/// Record-space `y` a committed pennant lands on: case `0xB` stores the
/// immediate `0xC0` into the pennant record's seat B (`li v0,0xc0` /
/// `sh v0,0xc(a2)` at `0x801D3D10` / `0x801D3D14`). It draws
/// `PENNANT_RECORD_Y - BAR_Y` above that, on the bar row.
pub const PENNANT_RECORD_Y: i32 = 0xC0;

/// Record-space `y` a retreating pennant slides down to: case `0xF`'s tail
/// rewrites each pennant record's seat A to `(seat B x, 0xE8)` and re-spawns
/// it in mode `1`, gliding from seat B (`li s1,0xe8` / `sh s1,0x4(v0)` at
/// `0x801D52FC` / `0x801D5318`). It rests below the 228-line display.
pub const PENNANT_RETREAT_RECORD_Y: i32 = 0xE8;

/// The pennants a restart or a review cancel wiped, sliding straight down
/// off the bar ([`PENNANT_RETREAT_RECORD_Y`]) over `total` frames.
#[derive(Debug, Clone, Copy)]
pub struct PennantRetreatFrame<'a> {
    /// The wiped command bytes, in order.
    pub commands: &'a [u8],
    /// Their costs, which seat them along the bar as the committed
    /// pennants' do.
    pub spent: &'a [u16],
    /// Frames run.
    pub elapsed: u8,
    /// The slide's length (`ctx[+0x1C] = 0x10`).
    pub total: u8,
}

impl PennantRetreatFrame<'_> {
    /// Stage `(x, y)` of retreating pennant `slot`'s drawn left edge: the
    /// bar seat it was wiped from, moved down along `FUN_801D9BBC`'s linear
    /// step toward [`PENNANT_RETREAT_RECORD_Y`], with the landing pennant's
    /// record-to-row offset.
    pub fn seat(&self, slot: usize) -> (i32, i32) {
        let x = PENNANT_ANCHOR_X0 + self.spent.iter().take(slot).map(|&c| c as i32).sum::<i32>();
        let total = i32::from(self.total.max(1));
        let elapsed = i32::from(self.elapsed).min(total);
        let y = PENNANT_RECORD_Y + (PENNANT_RETREAT_RECORD_Y - PENNANT_RECORD_Y) * elapsed / total;
        (x - 9, y - (PENNANT_RECORD_Y - BAR_Y))
    }

    /// Drawn strip width of retreating pennant `slot` (`cost - 6`).
    pub fn width(&self, slot: usize) -> i32 {
        (self.spent.get(slot).copied().unwrap_or(0) as i32 - COST_WIDTH_BIAS).max(1)
    }
}

impl ArtsInputFrame<'_> {
    /// `true` while the direction chips + D-pad are up. Retail draws
    /// them only during entry - the review / Begin screens keep the bar
    /// and drop the chips.
    pub fn chips_visible(&self) -> bool {
        self.phase == ArtsInputScreen::Entering || self.chip_exit.is_some()
    }

    /// Length of the input bar in stage px: the end pieces plus a body as
    /// wide as the pool less [`COST_WIDTH_BIAS`].
    ///
    /// The body is placement record `0x0F`'s width, which every writer sets
    /// to the gauge value less 6 - the entry build off the actor's AGL
    /// (`0x801D3A38`), the Spirit arm off the same AGL (`0x801E2F70`), and
    /// the Spirit band's grow toward the extended gauge less 6
    /// (`0x801E547C`). One pixel per AP: retail Spirit captures read a
    /// `188`-wide body under a `194` AGL and `199` under `205`, and the
    /// 100-AP entry capture's 128 px is `94 + 34`. (An earlier form scaled
    /// the capture linearly, `128 * pool / 100`, which only agreed at 100.)
    pub fn bar_width(&self) -> i32 {
        (self.pool_max as i32 - COST_WIDTH_BIAS).max(0) + BAR_ENDS_W
    }

    /// Stage `x` of committed pennant `slot`'s **drawn left edge** - the
    /// anchor cursor less one cap width.
    pub fn pennant_x(&self, slot: usize) -> i32 {
        self.pennant_anchor_x(slot) - 9
    }

    /// Stage `x` of committed pennant `slot`'s anchor: the cursor
    /// `ctx[+0x6D8]` after the preceding commands advanced it by their own
    /// costs.
    pub fn pennant_anchor_x(&self, slot: usize) -> i32 {
        PENNANT_ANCHOR_X0 + self.spent.iter().take(slot).map(|&c| c as i32).sum::<i32>()
    }

    /// Stage `(x, y)` of committed pennant `slot`'s **drawn left edge** this
    /// frame. A settled pennant sits on its bar seat
    /// ([`Self::pennant_x`], [`BAR_Y`]). One still gliding moves along
    /// `FUN_801D9BBC`'s linear step, `start + (target - start) * elapsed /
    /// total` (signed division), from the pressed chip's anchor - case `0xB`
    /// copies the chip record's seat B into the pennant's seat A
    /// (`0x801D3CE8..0x801D3CFC`) - to its landing seat
    /// (`ctx[+0x6D8]`, [`PENNANT_RECORD_Y`]). Both ends draw with the
    /// landing's own offset from record to bar row.
    pub fn pennant_seat(&self, slot: usize) -> (i32, i32) {
        let target = (self.pennant_anchor_x(slot), PENNANT_RECORD_Y);
        let dy = PENNANT_RECORD_Y - BAR_Y;
        let glide = self
            .glides
            .iter()
            .find(|g| g.0 == slot && g.1 < g.2 && g.2 > 0)
            .zip(
                self.buffer
                    .get(slot)
                    .and_then(|&b| ChipDirection::from_command_byte(b)),
            );
        let (x, y) = match glide {
            Some(((_, elapsed, total), dir)) => {
                let start = self.chip_anchor(dir);
                let lerp = |s: i32, t: i32| s + (t - s) * i32::from(*elapsed) / i32::from(*total);
                (lerp(start.0, target.0), lerp(start.1, target.1))
            }
            None => target,
        };
        (x - 9, y - dy)
    }

    /// Drawn width of committed pennant `slot` - its command's own cost less
    /// [`COST_WIDTH_BIAS`], copied from the pressed chip's record
    /// (`0x801D3D00` / `0x801D3D08`). The pennant itself has no cost
    /// special-case at all.
    pub fn pennant_w(&self, slot: usize) -> i32 {
        let cost = self.spent.get(slot).copied().unwrap_or(0) as i32;
        (cost - COST_WIDTH_BIAS).max(1)
    }

    /// This caster's cost for `dir`.
    pub fn chip_cost(&self, dir: ChipDirection) -> i32 {
        self.chip_costs[dir.command_index()] as i32
    }

    /// Drawn width of `dir`'s chip body - the same `cost - 6` law.
    pub fn chip_w(&self, dir: ChipDirection) -> i32 {
        (self.chip_cost(dir) - COST_WIDTH_BIAS).max(1)
    }

    /// Stage body anchor of `dir`'s chip at this caster's costs: the seat
    /// array's `x` re-seated by `(cost - 30) * K[slot] / 2`
    /// (`0x801D3B64..0x801D3B8C`; the `srl 31` / `addu` / `sra 1` triple is
    /// the signed divide-by-two, so the halving truncates toward zero).
    ///
    /// While [`Self::chip_slide`] runs, the anchor is `FUN_801D9BBC`'s linear
    /// step from seat A ([`CHIP_SEAT_A_X`], shifted alike) to seat B:
    /// `a + (b - a) * elapsed / total`, signed division.
    pub fn chip_anchor(&self, dir: ChipDirection) -> (i32, i32) {
        let (x, y) = dir.anchor();
        let shift =
            (self.chip_cost(dir) - CHIP_COST_ZERO_POINT) * CHIP_WIDEN_K[dir.seat_slot()] / 2;
        let b = x - shift;
        let a = CHIP_SEAT_A_X[dir.seat_slot()] - shift;
        match (self.chip_exit, self.chip_slide) {
            // The exit runs the same step the other way: `b + (a - b) *
            // elapsed / total`, from where the chip rests.
            (Some((elapsed, total)), _) if total > 0 && elapsed < total => {
                (b + (a - b) * i32::from(elapsed) / i32::from(total), y)
            }
            (_, Some((elapsed, total))) if total > 0 && elapsed < total => {
                (a + (b - a) * i32::from(elapsed) / i32::from(total), y)
            }
            _ => (b, y),
        }
    }

    /// `dir`'s chip at rest, stage `[x, y, w, h]` with its caps.
    fn chip_rest_rect(&self, rects: &ArtsInputAtlasRects, dir: ChipDirection) -> [i32; 4] {
        let settled = Self {
            chip_slide: None,
            chip_exit: None,
            ..*self
        };
        let (bx, by) = settled.chip_anchor(dir);
        let (cap_l, cap_r) = (rects.chip_cap_l.2 as i32, rects.chip_cap_r.2 as i32);
        [
            bx - cap_l,
            by,
            self.chip_w(dir) + cap_l + cap_r,
            rects.chip_body.3 as i32,
        ]
    }

    /// One direction chip's draws: its plate, its word and the two diamonds.
    fn chip_draws(
        &self,
        rects: &ArtsInputAtlasRects,
        dir: ChipDirection,
        stage_origin: (i32, i32),
        stage_scale: u32,
    ) -> Vec<SpriteDraw> {
        let scale = stage_scale.max(1);
        let mut out = Vec::new();
        let mut push = |src: (u32, u32, u32, u32), x: i32, y: i32, w: u32, h: u32| {
            out.push(SpriteDraw {
                dst: (
                    stage_origin.0 + x * scale as i32,
                    stage_origin.1 + y * scale as i32,
                    w * scale,
                    h * scale,
                ),
                src,
                color: [1.0; 4],
            });
        };
        // Cost-shifted seat and cost-sized body: the one place the cost
        // geometry branches per direction.
        let (bx, by) = self.chip_anchor(dir);
        let body_w = self.chip_w(dir);
        let cap_l_w = rects.chip_cap_l.2 as i32;
        push(
            rects.chip_cap_l,
            bx - cap_l_w,
            by,
            rects.chip_cap_l.2,
            rects.chip_cap_l.3,
        );
        // The body is tiled, not stretched: retail lays the 24-wide
        // cell down from the body's left edge and clips the last one
        // (`arts_list_vahn_page2`'s 48-wide `Arms` chip is two whole
        // `uv (215, 96)` sprites, `arts_bar_offclass_gala_nail`'s 36-wide
        // one a whole cell and a 12-wide one).
        let tile = rects.chip_body.2 as i32;
        let mut x = 0;
        while x < body_w && tile > 0 {
            let w = tile.min(body_w - x);
            push(
                (
                    rects.chip_body.0,
                    rects.chip_body.1,
                    w as u32,
                    rects.chip_body.3,
                ),
                bx + x,
                by,
                w as u32,
                rects.chip_body.3,
            );
            x += w;
        }
        push(
            rects.chip_cap_r,
            bx + body_w,
            by,
            rects.chip_cap_r.2,
            rects.chip_cap_r.3,
        );
        let label = self.chip_label(rects, dir);
        for (t, x0, x1) in label_strip_columns(body_w) {
            push(
                (label.0 + t, label.1, 1, label.3),
                bx + x0,
                by + 4,
                (x1 - x0) as u32,
                label.3,
            );
        }
        push(
            rects.diamond_l,
            bx - rects.diamond_l.2 as i32,
            by + 4,
            rects.diamond_l.2,
            rects.diamond_l.3,
        );
        push(
            rects.diamond_r,
            bx + body_w,
            by + 4,
            rects.diamond_r.2,
            rects.diamond_r.3,
        );
        out
    }

    /// The direction chips on their slide from or to seat A, off the right
    /// edge, for the widescreen UI layout: each chip's own draws, not the
    /// bar's under it nor a pennant crossing it. Empty once they stand on
    /// their seats.
    pub fn chip_glides(
        &self,
        rects: &ArtsInputAtlasRects,
        stage_origin: (i32, i32),
        stage_scale: u32,
    ) -> Vec<crate::ui_layout::Glide> {
        use crate::ui_layout::{Glide, SideSlide, glide_members};
        if !self.chips_visible() {
            return Vec::new();
        }
        let chips = [
            ChipDirection::High,
            ChipDirection::Left,
            ChipDirection::Right,
            ChipDirection::Low,
        ]
        .map(|dir| (dir, self.chip_rest_rect(rects, dir)));
        chips
            .iter()
            .filter_map(|&(dir, rest)| {
                let rest_x = rest[0] + rects.chip_cap_l.2 as i32;
                let dx = self.chip_anchor(dir).0 - rest_x;
                let shift = (self.chip_cost(dir) - CHIP_COST_ZERO_POINT)
                    * CHIP_WIDEN_K[dir.seat_slot()]
                    / 2;
                let off = CHIP_SEAT_A_X[dir.seat_slot()] - shift - rest_x;
                let side = SideSlide::new([rest[0], rest[0] + rest[2]], dx, off)?;
                Some(Glide::sliding(
                    rest,
                    glide_members(&self.chip_draws(rects, dir, stage_origin, stage_scale)),
                    Some(side),
                ))
            })
            .collect()
    }

    /// The screen's `draws` (as [`arts_input_chrome_draws`] built them, the
    /// first at index `at` of its list) as runs for
    /// [`crate::hud_stack::stack`]: each direction chip on its own key
    /// (`chip_keys`, in [`ChipDirection::seat_slot`] order: records `0x1B`,
    /// `0x1C`, `0x1D`, `0x1E`), the bar and its pennants on `bar_key`.
    #[allow(clippy::too_many_arguments)]
    pub fn push_runs(
        &self,
        out: &mut crate::hud_stack::StackRuns,
        rects: &ArtsInputAtlasRects,
        draws: &[SpriteDraw],
        at: usize,
        (chip_keys, bar_key): ([u8; 4], u8),
        stage_origin: (i32, i32),
        stage_scale: u32,
    ) {
        let s = stage_scale.max(1) as i32;
        let chips = [
            ChipDirection::High,
            ChipDirection::Left,
            ChipDirection::Right,
            ChipDirection::Low,
        ]
        .map(|dir| {
            let [_, y, w, h] = self.chip_rest_rect(rects, dir);
            let x = self.chip_anchor(dir).0 - rects.chip_cap_l.2 as i32;
            (
                chip_keys[dir.seat_slot()],
                [x, y, x + w, y + h].map(|v| v * s),
            )
        });
        let shown = self.chips_visible();
        crate::hud_stack::push_runs(out, draws, at, |d| {
            let cx = d.dst.0 + (d.dst.2 / 2) as i32 - stage_origin.0;
            let cy = d.dst.1 + (d.dst.3 / 2) as i32 - stage_origin.1;
            let chip = chips.iter().find(|(_, [x0, y0, x1, y1])| {
                shown && (*x0..*x1).contains(&cx) && (*y0..*y1).contains(&cy)
            });
            (chip.map_or(bar_key, |c| c.0), true)
        });
    }

    /// The all-30 cost row - a favored-weapon caster, and the shape every
    /// captured screen was read at.
    pub const FAVORED_CHIP_COSTS: [u16; 4] = [30; 4];

    /// The plain direction words (Left, Right, Low, High) - icon ids
    /// `0x0F`, `0x0E`, `0x11`, `0x10`.
    pub const PLAIN_CHIP_ICONS: [u8; 4] = [0x0F, 0x0E, 0x11, 0x10];

    /// The atlas sub-rect of `dir`'s chip word for this caster.
    pub fn chip_label(
        &self,
        rects: &ArtsInputAtlasRects,
        dir: ChipDirection,
    ) -> (u32, u32, u32, u32) {
        rects.label_for_icon(self.chip_icons[dir.command_index()], dir)
    }
}

// --------------------------------------------------------------- builders

/// One arts-input chrome sprite list: the chips + D-pad (entry only), the
/// input bar, and every committed pennant. The AP plate is
/// [`arts_input_ap_plate_draws`] - it samples the status-gauge pieces a
/// host already carries, so it stays a separate call.
///
/// `stage_origin` / `stage_scale` follow the same convention as the rest
/// of this crate's chrome builders: stage pixels on the canonical 320x240
/// stage, multiplied out to the surface.
pub fn arts_input_chrome_draws(
    rects: &ArtsInputAtlasRects,
    frame: &ArtsInputFrame<'_>,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale.max(1);
    let white = [1.0, 1.0, 1.0, 1.0];
    let mut out: Vec<SpriteDraw> = Vec::new();
    let mut push = |src: (u32, u32, u32, u32), x: i32, y: i32, w: u32, h: u32| {
        out.push(SpriteDraw {
            dst: (
                stage_origin.0 + x * scale as i32,
                stage_origin.1 + y * scale as i32,
                w * scale,
                h * scale,
            ),
            src,
            color: white,
        });
    };

    // --- Input bar: pointed left end, tiled body, arrow right end. One
    // trough sized to the pool; the pennants below stamp over its left
    // portion, which is what reads as "entered" against "remaining".
    let bar_w = frame.bar_width();
    let end_w = rects.bar_end_l.2 as i32;
    let body_w = rects.bar_body.2 as i32;
    let arrow_w = rects.bar_arrow.2 as i32;
    push(
        rects.bar_end_l,
        BAR_X,
        BAR_Y + frame.bar_dy,
        rects.bar_end_l.2,
        rects.bar_end_l.3,
    );
    let arrow_x = (BAR_X + bar_w - arrow_w).max(BAR_X + end_w);
    // The body runs from the record's pen to `w + 8` past it: under the
    // arrow's left half ([`BAR_BODY_UNDER_ARROW`]), drawn beneath it.
    let body_end = arrow_x + BAR_BODY_UNDER_ARROW;
    let mut x = BAR_X + end_w;
    while x < body_end {
        let w = body_w.min(body_end - x);
        let (sx, sy, _, sh) = rects.bar_body;
        push(
            (sx, sy, w as u32, sh),
            x,
            BAR_Y + frame.bar_dy,
            w as u32,
            sh,
        );
        x += w;
    }
    push(
        rects.bar_arrow,
        arrow_x,
        BAR_Y + frame.bar_dy,
        rects.bar_arrow.2,
        rects.bar_arrow.3,
    );

    // --- Committed pennants: label + right cap + left cap at the
    // cost-weighted seat, the last-entered pennant first. Each pennant's
    // right cap overlaps the next one's left end (the cap is 9 wide, the
    // gap 6), and retail's ordering table puts the earlier pennant on top:
    // its right cap over the next label, the next left cap under its label
    // (the captured OT walks the pennants right to left).
    // A restart's wiped pennants slide off under the bar's new ones (the
    // queue is empty while they run, so nothing overlaps them in practice).
    let retreating = frame.retreat.iter().flat_map(|r| {
        r.commands
            .iter()
            .enumerate()
            .rev()
            .map(move |(slot, &b)| (b, r.seat(slot), r.width(slot)))
    });
    let committed = frame
        .buffer
        .iter()
        .enumerate()
        .rev()
        .map(|(slot, &b)| (b, frame.pennant_seat(slot), frame.pennant_w(slot)));
    for (b, (px, py), strip_w) in retreating.chain(committed) {
        let py = py + frame.bar_dy;
        let Some(dir) = ChipDirection::from_command_byte(b) else {
            continue;
        };
        let cap_w = rects.pennant_cap_l.2 as i32;
        // The strip between the caps is the record's own width, `cost - 6` -
        // so an off-class command stamps a wider pennant, and the next one
        // starts that much further along the bar.
        let label = frame.chip_label(rects, dir);
        for (t, x0, x1) in label_strip_columns(strip_w) {
            push(
                (label.0 + t, label.1, 1, label.3),
                px + cap_w + x0,
                py,
                (x1 - x0) as u32,
                label.3,
            );
        }
        push(
            rects.pennant_cap_r,
            px + cap_w + strip_w,
            py,
            rects.pennant_cap_r.2,
            rects.pennant_cap_r.3,
        );
        push(
            rects.pennant_cap_l,
            px,
            py,
            rects.pennant_cap_l.2,
            rects.pennant_cap_l.3,
        );
    }

    // --- Direction chips + D-pad glyph (entry phase only).
    if frame.chips_visible() {
        for dir in [
            ChipDirection::High,
            ChipDirection::Left,
            ChipDirection::Right,
            ChipDirection::Low,
        ] {
            out.extend(frame.chip_draws(rects, dir, stage_origin, stage_scale));
        }
        // The glyph comes and goes with the menu SM's dispatch: no state arm
        // runs while the chips are still sliding in
        // (`engine-battle-hud::battle_chip_dpad_visible`).
        if frame.dpad && frame.phase == ArtsInputScreen::Entering {
            // The glyph is a `POLY_FT4` run `uv 0..16` over fifteen pixels
            // (`ui_tint::ALPHA_WALKED_QUAD`).
            out.push(SpriteDraw {
                dst: (
                    stage_origin.0 + DPAD_SEAT.0 * scale as i32,
                    stage_origin.1 + DPAD_SEAT.1 * scale as i32,
                    DPAD_SIZE.0 * scale,
                    DPAD_SIZE.1 * scale,
                ),
                src: rects.dpad,
                color: [
                    1.0,
                    1.0,
                    1.0,
                    legaia_render_kernels::ui_tint::ALPHA_WALKED_QUAD,
                ],
            });
        }
    }

    out
}

/// The Rot stamps over the rotted direction chips, for an acting member whose
/// `+0x16E` word is `status`: one sprite per stamp out of the atlas cell
/// `rot_stamp` (`BattleChromeRects::rot_stamp`, the 32x24 Rot stamp), in
/// retail's call order. Empty outside the entry phase - retail's phase-`0x50`
/// arm draws them right after the D-pad glyph, which is only up while the
/// chips are (`0x801D1D84..0x801D1E54`).
///
/// Each stamp is `FUN_801DBDDC`'s quad
/// ([`legaia_engine_battle_vm::battle_party_panel::rot_stamp_on_arts_chip`]) at the
/// anchor [`legaia_engine_battle_vm::battle_party_panel::arts_entry_rot_stamps`]
/// picks from the limb bits and this caster's chip costs, so a stamp keeps
/// the edge nearest the D-pad pinned as an off-class chip widens - the same
/// law the chips follow. Bit `0x08` stamps Left, `0x10` Right, `0x20` both
/// High and Low.
pub fn arts_input_rot_stamp_draws(
    rot_stamp: (u32, u32, u32, u32),
    frame: &ArtsInputFrame<'_>,
    status: u16,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    use legaia_engine_battle_vm::battle_party_panel as bpp;
    if frame.phase != ArtsInputScreen::Entering {
        return Vec::new();
    }
    // `ctx[+0x14 + seat]` is in seat order (Left, High, Low, Right); the
    // frame carries the costs in Command-byte order (Left, Right, Down, Up).
    let byte = |dir: ChipDirection| frame.chip_costs[dir.command_index()].min(0xFF) as u8;
    let seat_costs = [
        byte(ChipDirection::Left),
        byte(ChipDirection::High),
        byte(ChipDirection::Low),
        byte(ChipDirection::Right),
    ];
    bpp::arts_entry_rot_stamps(status, seat_costs)
        .into_iter()
        .map(|(x, y, w)| {
            crate::battle_command_ui::mark_sprite(
                rot_stamp,
                bpp::rot_stamp_on_arts_chip(x, y, w),
                stage_origin,
                stage_scale,
            )
        })
        .collect()
}

/// Rects the AP plate needs out of a host's system-UI atlas. These are
/// the status screen's own AP-gauge pieces (CLUT row 4) - the input
/// screen's plate is the same widget, so a host passes what it already
/// has rather than baking a second copy.
#[derive(Debug, Clone, Copy)]
pub struct ApPlateRects {
    pub cap: (u32, u32, u32, u32),
    pub trough: (u32, u32, u32, u32),
    pub fill: (u32, u32, u32, u32),
    pub box_: (u32, u32, u32, u32),
    pub digits: (u32, u32, u32, u32),
    /// The plate's right tip (ICO `0x6A`, 8x16).
    pub tip: (u32, u32, u32, u32),
    /// The `100` glyph a full gauge shows in place of digits (16x6).
    pub full_mark: (u32, u32, u32, u32),
    /// Pixels this disc's trough is shorter than the NA one
    /// (`SaveMenuAtlasRects::gauge_short`): `0` on the NA disc. The status
    /// screen's gauge law ([`crate::menu::screens::status_screen::ap_gauge_sprites`]):
    /// the cap and the trough sit that much further right and the trough
    /// samples that much less, so the plate still ends at the box.
    pub short: u32,
}

/// The bottom-right AP plate: cap + trough, the gouraud fill scaled to
/// `frame.plate_value` out of 100, the value box, the right tip, and the
/// value out of the red 6x6 strip (or the `100` glyph).
pub fn arts_input_ap_plate_draws(
    rects: &ApPlateRects,
    frame: &ArtsInputFrame<'_>,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    ap_plate_draws(rects, frame.plate_value, stage_origin, stage_scale)
}

/// The AP plate's slide for the widescreen UI layout: `plate` (its draws,
/// [`ap_plate_draws`]) standing `dx` right of its seat on the way from or to
/// its off-stage one (record `0x52`, `x = 328 -> 208`). `None` at rest.
pub fn ap_plate_glide(plate: &[SpriteDraw], dx: i32) -> Option<crate::ui_layout::Glide> {
    use crate::ui_layout::{Glide, SideSlide, glide_members};
    let (x, y) = AP_PLATE_SEAT;
    let side = SideSlide::new([x, x + AP_PLATE_W], dx, AP_PLATE_OFF_DX)?;
    Some(Glide::sliding(
        [x, y, AP_PLATE_W, 16],
        glide_members(plate),
        Some(side),
    ))
}

/// The AP plate at its pinned seat, showing `value` out of 100.
///
/// It is the status screen's gauge widget (staged kind `0x31`) and both
/// battle captures of it draw the same five sprites:
/// `nivora_duel_pre_megaton_press` (a full gauge) puts cap `(208, 172)`,
/// trough `(232, 172)`, box `(288, 172)`, tip `(304, 172)` and the `100`
/// glyph at `(288, 177)`; `v0_1_battle_command_submenu` (an empty one) the
/// same four frame pieces and the digit `0` at `(294, 177)`.
///
/// One widget, two owners: the arts-entry screen keeps it (sub-draw step 9
/// snaps placement record 82 in place, `52/3`) and the command ring is
/// where it first slides in (step 1, `52/0`, from `(328, 174)` to
/// `(208, 174)`), so the battle HUD builder draws the ring's copy through
/// this same body.
pub fn ap_plate_draws(
    rects: &ApPlateRects,
    value: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    let scale = stage_scale.max(1);
    let white = [1.0, 1.0, 1.0, 1.0];
    let mut out: Vec<SpriteDraw> = Vec::new();
    let mut push = |src: (u32, u32, u32, u32), x: i32, y: i32, w: u32, h: u32| {
        out.push(SpriteDraw {
            dst: (
                stage_origin.0 + x * scale as i32,
                stage_origin.1 + y * scale as i32,
                w * scale,
                h * scale,
            ),
            src,
            color: white,
        });
    };
    let (px, py) = AP_PLATE_SEAT;
    let short = rects.short.min(rects.trough.2.saturating_sub(1));
    let (tx, ty, tw, th) = rects.trough;
    push(rects.cap, px + short as i32, py, rects.cap.2, rects.cap.3);
    push(
        (tx, ty, tw - short, th),
        px + rects.cap.2 as i32 + short as i32,
        py,
        tw - short,
        th,
    );
    // Gouraud fill: the captured span is x 235..285 at a full gauge, so a
    // value of `v` fills `v/100` of that span. A shorter (PAL) trough scales
    // it to its channel, as the status screen's gauge does.
    let fill_w = AP_FILL_W - short as i32;
    let filled = (i64::from(fill_w) * value.min(100) as i64 / 100) as i32;
    if filled > 0 {
        push(
            rects.fill,
            AP_FILL_X + short as i32,
            AP_FILL_Y,
            filled as u32,
            AP_FILL_H as u32,
        );
    }
    let box_x = px + rects.cap.2 as i32 + tw as i32;
    push(rects.box_, box_x, py, rects.box_.2, rects.box_.3);
    // The right tip closes the plate past the value box (anchor `+0x60`).
    push(
        rects.tip,
        box_x + rects.box_.2 as i32,
        py,
        rects.tip.2,
        rects.tip.3,
    );
    // The value, as the gauge widget lays it (`FUN_8002C0B0`, the status
    // screen's `ap_gauge_sprites`): a full gauge is the `100` glyph at the
    // box's left edge; below it the tens digit (when non-zero) sits there
    // and the ones digit one cell right.
    let value = value.min(100);
    if value == 100 {
        push(
            rects.full_mark,
            box_x,
            py + 5,
            rects.full_mark.2,
            rects.full_mark.3,
        );
    } else {
        let (dx, dy, _, dh) = rects.digits;
        let digit_w = title_pak::OVERLAY_SYSTEM_UI_GAUGE_DIGIT_W;
        let pitch = title_pak::OVERLAY_SYSTEM_UI_GAUGE_DIGIT_PITCH;
        let (tens, ones) = (u32::from(value) / 10, u32::from(value) % 10);
        if tens > 0 {
            push(
                (dx + tens * pitch, dy, digit_w, dh),
                box_x,
                py + 5,
                digit_w,
                dh,
            );
        }
        push(
            (dx + ones * pitch, dy, digit_w, dh),
            box_x + digit_w as i32,
            py + 5,
            digit_w,
            dh,
        );
    }
    out
}

// ------------------------------------------------------- Triangle caption

/// Which help line the Triangle arts list puts up beside the entry screen.
///
/// Both are drawn every frame by the arts-list driver `FUN_801D3444`
/// (PROT 0898) through the SCUS sprite emitter `FUN_8002C488` (the Triangle
/// button sprite, record `0x3A`) and the text kernel `FUN_80036888` (the
/// battle font, CLUT word `0x7F8D`); the strings are the battle overlay's
/// own (`legaia_ui_formats::battle_ui_strings::BattleUiLabel::ArtsListHelp`
/// / `ArtsListNextPage`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ArtsListCaption {
    /// List closed: `Button: View Hyper Arts list` (`0x801CE840`), Triangle
    /// at `(12, 170)` (`0x801D35FC..0x801D3628`).
    HyperArtsList,
    /// List open on a page another page follows: `Button: View Next page`
    /// (`0x801CE860`), Triangle at `(162, 154)` (`0x801D3704..0x801D372C`),
    /// at the window's bottom-right.
    NextPage,
}

/// Stage seat of the Triangle sprite under the closed-list caption.
pub const CAPTION_CLOSED_SEAT: (i32, i32) = (12, 170);
/// Stage seat of the Triangle sprite under the next-page caption.
pub const CAPTION_OPEN_SEAT: (i32, i32) = (162, 154);
/// Caption text pen relative to its Triangle sprite: both call sites pass
/// the text kernel `sprite_x + 16` and `sprite_y + 2` (`0x1C` / `0xAC`,
/// `0xB2` / `0x9C`).
pub const CAPTION_TEXT_OFFSET: (i32, i32) = (16, 2);
/// Rows a caption of more than one line moves up by, a line.
pub const CAPTION_ROW_LIFT: i32 = 14;
/// The `0xCE` escape operand whose sprite is the Triangle button: SCUS
/// escape table `0x80074050` entry `3` names sprite record `0x3A`, the
/// record `FUN_801D3444` passes `FUN_8002C488` directly.
pub const CAPTION_TRIANGLE_ESCAPE: u8 = 3;

impl ArtsListCaption {
    /// Stage seat of the Triangle sprite.
    pub fn glyph_seat(self) -> (i32, i32) {
        match self {
            Self::HyperArtsList => CAPTION_CLOSED_SEAT,
            Self::NextPage => CAPTION_OPEN_SEAT,
        }
    }

    /// Stage pen of the caption text.
    pub fn text_pen(self) -> (i32, i32) {
        let (x, y) = self.glyph_seat();
        (x + CAPTION_TEXT_OFFSET.0, y + CAPTION_TEXT_OFFSET.1)
    }
}

/// The caption `FUN_801D3444` draws this frame, if any.
///
/// Both arms test the flow byte for the entry state `0x50`
/// ([`ArtsInputScreen::Entering`]). Closed, the caption needs a non-zero
/// learned-arts count (`record[+0x185]`, the latch at `0x801F4E08` set at
/// `0x801D35E8`) - here `list_pages > 0`. Open, it reads the list's row
/// offset `0x8007B458` and the count: row 0 with six or more arts, or row 5
/// with eleven or more, puts up `Next page` (`0x801D3688` / `0x801D36E0`);
/// the last page and a third page draw nothing. In page terms that is
/// "another page follows, and this is page 0 or 1".
pub fn arts_list_caption(frame: &ArtsInputFrame<'_>) -> Option<ArtsListCaption> {
    if frame.phase != ArtsInputScreen::Entering || frame.list_pages == 0 {
        return None;
    }
    match frame.list_page {
        None => Some(ArtsListCaption::HyperArtsList),
        Some(p) if p < 2 && p + 1 < frame.list_pages => Some(ArtsListCaption::NextPage),
        Some(_) => None,
    }
}

/// The caption's Triangle sprite and text, in surface pixels. `text` is the
/// line the disc carries for `caption`; `ink` the battle font's label ink.
/// Without the escape sprites attached to `font` the line draws alone.
///
/// A PAL overlay counts the caption's rows and lifts sprite and text by
/// [`CAPTION_ROW_LIFT`] for each past the first, which keeps the last row on
/// the seat (German `0x801D4724..0x801D4754`, `0x801D4850..0x801D4880`). The
/// NTSC-U captions are one row.
pub fn arts_list_caption_text_draws(
    font: &legaia_font::Font,
    caption: ArtsListCaption,
    text: &str,
    ink: [f32; 4],
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<TextDraw> {
    let scale = stage_scale.max(1) as i32;
    let lift = text.matches('|').count() as i32 * CAPTION_ROW_LIFT;
    let at = |x: i32, y: i32| {
        (
            stage_origin.0 + x * scale,
            stage_origin.1 + (y - lift) * scale,
        )
    };
    let mut out = Vec::new();
    if let Some(cell) = font.escape_cell(CAPTION_TRIANGLE_ESCAPE) {
        let (gx, gy) = caption.glyph_seat();
        let (x, y) = at(gx, gy);
        out.push(TextDraw {
            dst: (x, y, cell.w * scale as u32, cell.h * scale as u32),
            src: (cell.atlas_x, cell.atlas_y, cell.w, cell.h),
            // `FUN_8002C488` emits the sprite at the neutral `0x808080`.
            color: [1.0, 1.0, 1.0, 1.0],
        });
    }
    let (tx, ty) = caption.text_pen();
    for mut d in crate::text_draws_for(&font.layout_ascii(text), (0, 0), ink) {
        let (x, y) = at(tx + d.dst.0, ty + d.dst.1);
        d.dst = (x, y, d.dst.2 * scale as u32, d.dst.3 * scale as u32);
        out.push(d);
    }
    out
}

// ----------------------------------------------------- Triangle arts list

/// The list rect's `x` for slide counter `slide`: `slide * 160 / 12 - 146`
/// (`FUN_801D3444`, `0x801D34E8..0x801D3524`, the `0x2AAAAAAB` divide by
/// twelve), so `-146` closed and `14` seated at `12`.
pub fn arts_list_window_x(slide: u8) -> i32 {
    i32::from(slide.min(LIST_SLIDE_MAX)) * 160 / 12 + LIST_OFFSCREEN_X
}

/// The slide counter seated (`0x801D34A0..0x801D34B4`).
pub const LIST_SLIDE_MAX: u8 = 12;

/// One row of the open list page: the arts-name table record's name
/// (substitutions spliced in, `0xCF XX` ink escapes kept), the AP it shows
/// and its raw command-glyph entries (`0xFF XX` ink markers kept).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ArtsListRowView<'a> {
    pub name: &'a [u8],
    pub ap: u8,
    pub glyphs: &'a [[u8; 2]],
}

/// The Triangle arts list's window frame: the class-0 frame of widget
/// record `3` (the registration's style byte) around [`LIST_RECT`] at the
/// slide's `x`. The per-frame walker `FUN_80031D00` draws a kind-`0xC` node's
/// content (`jal 0x80034358` at `0x8003238C`) and then its frame
/// (`0x800323C4..`); both go on one ordering-table entry, head-linked, so
/// the frame lands under the rows. Empty while the counter is at `0` (the
/// rect sits wholly left of the screen).
///
/// REF: FUN_80031D00, FUN_8002C69C
pub fn arts_list_frame_draws(
    rects: &crate::SaveMenuAtlasRects,
    slide: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<SpriteDraw> {
    if slide == 0 {
        return Vec::new();
    }
    let (_, y, w, h) = LIST_RECT;
    crate::battle_hud_chrome::text_actor_frame_draws_for(
        rects,
        (arts_list_window_x(slide), y, w, h),
        stage_origin,
        stage_scale,
    )
}

/// The direction an arrow glyph entry names, as `FUN_80034358` reads it: the
/// entry's second byte against the four codes at `0x80073E4C` (`+1`, `+3`,
/// `+5`, `+7`: `0xAA`, `0xAB`, `0xA8`, `0xA9`), the index it hands
/// `FUN_8003C310` (`0` up, `1` down, `2` right, `3` left). A code matching
/// none draws nothing but still takes its cell.
pub fn arts_list_arrow_dir(glyph: [u8; 2]) -> Option<u8> {
    match glyph[1] {
        0xAA => Some(0),
        0xAB => Some(1),
        0xA8 => Some(2),
        0xA9 => Some(3),
        _ => None,
    }
}

/// The text colour of list ink `staging` for the dialog-font name run:
/// tier `7` is the battle labels' ink, the rest the menu inks.
fn list_text_ink(staging: u8) -> [f32; 4] {
    if staging == LIST_NAME_INK {
        crate::battle_command_ui::LABEL_INK
    } else {
        crate::menu_ink_color(staging)
    }
}

/// One menu-glyph sprite cell (numeral or arrow) at stage `pen`, mapped to
/// the surface.
pub(crate) fn list_cell_draw(
    font: &legaia_font::Font,
    id: u16,
    pen: (i32, i32),
    stage_origin: (i32, i32),
    scale: i32,
) -> Option<TextDraw> {
    let c = font.sprite_cell(id)?;
    Some(TextDraw {
        dst: (
            stage_origin.0 + pen.0 * scale,
            stage_origin.1 + pen.1 * scale,
            c.w * scale as u32,
            c.h * scale as u32,
        ),
        src: (c.atlas_x, c.atlas_y, c.w, c.h),
        // The cell is decoded under its ink's own CLUT; retail emits it at
        // the neutral `0x808080`.
        color: [1.0, 1.0, 1.0, 1.0],
    })
}

/// One name run in `ink` on stage pen `(pen, y)`; returns the pen advance.
pub(crate) fn list_name_run(
    font: &legaia_font::Font,
    run: &[u8],
    ink: u8,
    pen: (i32, i32),
    stage_origin: (i32, i32),
    scale: i32,
    out: &mut Vec<TextDraw>,
) -> i32 {
    if run.is_empty() {
        return 0;
    }
    let layout = font.layout(run);
    for mut d in crate::text_draws_for(&layout, (0, 0), list_text_ink(ink)) {
        d.dst = (
            stage_origin.0 + (pen.0 + d.dst.0) * scale,
            stage_origin.1 + (pen.1 + d.dst.1) * scale,
            d.dst.2 * scale as u32,
            d.dst.3 * scale as u32,
        );
        out.push(d);
    }
    layout.advance_x as i32
}

/// The Triangle arts list's rows, in surface pixels: per row `n` on the pen
/// `(x, 36 + 30n)` (`x` the slide's, [`arts_list_window_x`]) the list
/// renderer `FUN_80034358` draws
///
/// - the name through the text kernel `FUN_80036888` in ink `7`, a
///   `0xCF XX` escape restaging the ink for the rest of the string (a
///   Miracle Art's name reads in ink `9`);
/// - the AP in ink `9` as three 8x12 numeral cells from `x + 0x72`, leading
///   zeros blank (`FUN_8003C11C`, `uv = (d * 8, 0xD0)`, the place-value walk
///   over `0x80073DCC`);
/// - the command arrows on `y + 14`, right-aligned to the window's right
///   edge, one 12x12 cell each (`FUN_8003C310`, `uv = (0xD0 + 12 * dir,
///   0xD0)`) in ink `1` until a `0xFF XX` marker restages ink `XX`; a marker
///   takes no cell.
///
/// Every cell draws under its ink's own font CLUT (`ink + 0x7F86`). Empty
/// rows (an id the table lacks) keep their pitch. Cells the font does not
/// carry are skipped.
///
/// The cells come from [`arts_list_cells`], the routine's port.
pub fn arts_list_text_draws(
    font: &legaia_font::Font,
    rows: &[Option<ArtsListRowView<'_>>],
    slide: u8,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> Vec<TextDraw> {
    use legaia_font::sprite_cell_ids as ids;
    let mut out = Vec::new();
    let scale = stage_scale.max(1) as i32;
    for cell in arts_list_cells(rows, slide) {
        match cell {
            ArtsListCell::Name { name, x, y } => {
                // Split at the `0xCF XX` ink escapes, each run on the pen the
                // previous one left.
                let mut ink = LIST_NAME_INK;
                let mut pen = x;
                let mut run: Vec<u8> = Vec::new();
                let mut bytes = name.iter().copied();
                while let Some(b) = bytes.next() {
                    if b == 0xCF {
                        pen +=
                            list_name_run(font, &run, ink, (pen, y), stage_origin, scale, &mut out);
                        run.clear();
                        ink = bytes.next().unwrap_or(ink);
                    } else {
                        run.push(b);
                    }
                }
                list_name_run(font, &run, ink, (pen, y), stage_origin, scale, &mut out);
            }
            ArtsListCell::ApDigit { digit, x, y } => {
                out.extend(list_cell_draw(
                    font,
                    ids::ink_numeral(LIST_AP_INK, u16::from(digit)),
                    (x, y),
                    stage_origin,
                    scale,
                ));
            }
            ArtsListCell::Arrow { dir, ink, x, y } => {
                out.extend(list_cell_draw(
                    font,
                    ids::ink_arrow(ink, u16::from(dir)),
                    (x, y),
                    stage_origin,
                    scale,
                ));
            }
        }
    }
    out
}

/// One draw of the Triangle arts list, in stage pixels and in the order
/// `FUN_80034358` makes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ArtsListCell<'a> {
    /// The name through the text kernel `FUN_80036888`, staged in ink `7`;
    /// its `0xCF XX` escapes restage the ink inside the kernel.
    Name { name: &'a [u8], x: i32, y: i32 },
    /// One AP numeral cell (`FUN_8003C11C`, ink `9`).
    ApDigit { digit: u8, x: i32, y: i32 },
    /// One command arrow (`FUN_8003C310`) in the ink the last `0xFF XX`
    /// marker staged.
    Arrow { dir: u8, ink: u8, x: i32, y: i32 },
}

/// The Triangle arts list's draws for one frame: per row `n` on the pen
/// `(x, 36 + 30n)` (`x` the slide's, [`arts_list_window_x`]) the name, the
/// AP as three cells from `x + 0x72` with leading zeros blank, and the
/// command arrows on `y + 14`, right-aligned to `x + 0x8A` at a 12-px pitch,
/// a `0xFF XX` marker taking no cell and an unknown code taking a cell but
/// drawing nothing. Empty rows (an id the table lacks) keep their pitch;
/// nothing draws while the counter is at `0`.
///
/// PORT: FUN_80034358
pub fn arts_list_cells<'a>(
    rows: &[Option<ArtsListRowView<'a>>],
    slide: u8,
) -> Vec<ArtsListCell<'a>> {
    let mut out = Vec::new();
    if slide == 0 {
        return out;
    }
    let x = arts_list_window_x(slide);
    let (_, y0, _, h) = LIST_RECT;
    let visible = (h / 28) as usize;
    for (n, row) in rows.iter().take(visible).enumerate() {
        let Some(row) = row else { continue };
        let y = y0 + n as i32 * LIST_ROW_PITCH;
        out.push(ArtsListCell::Name {
            name: row.name,
            x,
            y,
        });
        let digits = [row.ap / 100, row.ap / 10 % 10, row.ap % 10];
        let lead = digits.iter().position(|&d| d != 0).unwrap_or(2);
        for (k, &digit) in digits.iter().enumerate().skip(lead) {
            out.push(ArtsListCell::ApDigit {
                digit,
                x: x + LIST_AP_X + k as i32 * 8,
                y,
            });
        }
        let cells = row.glyphs.iter().filter(|g| g[0] != 0xFF).count() as i32;
        let mut ax = x + LIST_ARROW_RIGHT - LIST_ARROW_PITCH * cells;
        let mut ink = LIST_ARROW_INK;
        for &g in row.glyphs {
            if g[0] == 0xFF {
                ink = g[1];
                continue;
            }
            if let Some(dir) = arts_list_arrow_dir(g) {
                out.push(ArtsListCell::Arrow {
                    dir,
                    ink,
                    x: ax,
                    y: y + LIST_ARROW_DY,
                });
            }
            ax += LIST_ARROW_PITCH;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn frame<'a>(buffer: &'a [u8], spent: &'a [u16]) -> ArtsInputFrame<'a> {
        ArtsInputFrame {
            bar_dy: 0,
            buffer,
            spent,
            chip_costs: ArtsInputFrame::FAVORED_CHIP_COSTS,
            chip_icons: ArtsInputFrame::PLAIN_CHIP_ICONS,
            pool: 40,
            pool_max: 100,
            plate_value: 68,
            list_page: None,
            list_pages: 0,
            phase: ArtsInputScreen::Entering,
            glides: &[],
            retreat: None,
            chip_slide: None,
            chip_exit: None,
            dpad: true,
        }
    }

    /// A wiped pennant slides straight down from its bar seat to the
    /// retreat seat `0xE8` over the slide, linearly. Retail's handle ran
    /// `(16, 190) -> (16, 230)` in the restart capture; the draw sits two
    /// above the handle, as the landed pennant's does.
    #[test]
    fn a_wiped_pennant_slides_off_the_bottom() {
        let r = PennantRetreatFrame {
            commands: &[0x0E, 0x0F],
            spent: &[30, 42],
            elapsed: 0,
            total: 16,
        };
        assert_eq!(r.seat(0), (16 - 9, 188));
        assert_eq!(r.seat(1), (16 + 30 - 9, 188));
        let at = |e| PennantRetreatFrame { elapsed: e, ..r }.seat(0).1;
        // The capture's handle at elapsed 3 / 6 / 9 / 12 / 15: 197 205 212 220 227.
        assert_eq!([3, 6, 9, 12, 15].map(at), [195, 203, 210, 218, 225]);
        assert_eq!(at(16), 228, "landed, below the 228-line display");
        assert_eq!(r.width(1), 36);
    }

    /// The chips spawn on seat A and glide to seat B over the slide.
    #[test]
    fn the_chips_slide_in_from_seat_a() {
        let mut f = frame(&[], &[]);
        let rest = f.chip_anchor(ChipDirection::Left);
        f.chip_slide = Some((0, 16));
        assert_eq!(f.chip_anchor(ChipDirection::Left), (352, rest.1));
        f.chip_slide = Some((8, 16));
        assert_eq!(f.chip_anchor(ChipDirection::Left).0, 352 + (176 - 352) / 2);
        assert_eq!(f.chip_anchor(ChipDirection::Right).0, 424 + (256 - 424) / 2);
        f.chip_slide = Some((16, 16));
        assert_eq!(f.chip_anchor(ChipDirection::Left), rest);
    }

    /// A pennant spawns on its pressed chip's anchor and glides linearly to
    /// its bar seat over the record's total, landing on the bar row.
    #[test]
    fn a_fresh_pennant_glides_from_its_chip_to_the_bar() {
        let buffer = [1u8]; // Left
        let spent = [30u16];
        let mut f = frame(&buffer, &spent);
        let rest = f.pennant_seat(0);
        assert_eq!(rest, (f.pennant_x(0), BAR_Y));
        let glides = [(0usize, 0u8, 24u8)];
        f.glides = &glides;
        let (cx, cy) = f.chip_anchor(ChipDirection::Left);
        let dy = PENNANT_RECORD_Y - BAR_Y;
        assert_eq!(f.pennant_seat(0), (cx - 9, cy - dy), "spawned on the chip");
        let half = [(0usize, 12u8, 24u8)];
        f.glides = &half;
        let (hx, hy) = f.pennant_seat(0);
        assert_eq!(hx, cx + (PENNANT_ANCHOR_X0 - cx) * 12 / 24 - 9);
        assert_eq!(hy, cy + (PENNANT_RECORD_Y - cy) * 12 / 24 - dy);
        let done = [(0usize, 24u8, 24u8)];
        f.glides = &done;
        assert_eq!(f.pennant_seat(0), rest, "arrived");
    }

    /// The icon table's six words in id order, and the pennant ids `+ 6`
    /// naming the same words; a caster's `Arms` / `RaSeru` row reaches both
    /// the chips and the pennants.
    #[test]
    fn chip_icons_name_the_retail_words_on_chips_and_pennants() {
        use title_pak::*;
        let words = [
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RASERU,
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_ARMS,
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_RIGHT,
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LEFT,
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_HIGH,
            OVERLAY_SYSTEM_UI_ARTS_LABEL_V_LOW,
        ];
        for (i, &v) in words.iter().enumerate() {
            assert_eq!(chip_icon_label_v(0x0C + i as u8), Some(v));
            assert_eq!(chip_icon_label_v(0x12 + i as u8), Some(v));
        }
        assert_eq!(chip_icon_label_v(0x0B), None);
        // The plain row reproduces the per-direction words.
        let f = frame(&[], &[]);
        let r = ArtsInputAtlasRects::SHEET;
        for dir in [
            ChipDirection::Left,
            ChipDirection::Right,
            ChipDirection::Low,
            ChipDirection::High,
        ] {
            assert_eq!(f.chip_label(&r, dir), r.label(dir));
        }
        // Vahn's row: the Left chip and a committed Left pennant both read Arms.
        let mut f = frame(&[1], &[30]);
        f.chip_icons = [0x0D, 0x0C, 0x11, 0x10];
        let draws = arts_input_chrome_draws(&r, &f, (0, 0), 1);
        let arms = (r.label_u, OVERLAY_SYSTEM_UI_ARTS_LABEL_V_ARMS);
        let n = draws.iter().filter(|d| (d.src.0, d.src.1) == arms).count();
        assert_eq!(n, 2, "the Left chip and its pennant");
    }

    fn frame_costs<'a>(buffer: &'a [u8], spent: &'a [u16], costs: [u16; 4]) -> ArtsInputFrame<'a> {
        let mut f = frame(buffer, spent);
        f.chip_costs = costs;
        f
    }

    /// Retail's `FUN_801DBDDC` anchors are independent of the chip layout
    /// this module pins from a capture, yet every stamp lands on its chip:
    /// top edge on the chip's `y`, span covering the cost-sized body with a
    /// few pixels to spare - at the favoured cost and with off-class side
    /// chips alike.
    #[test]
    fn rot_stamps_cover_their_chip_bodies() {
        let cell = (64, 64, 32, 24);
        for costs in [ArtsInputFrame::FAVORED_CHIP_COSTS, [42, 38, 30, 30]] {
            let f = frame_costs(&[], &[], costs);
            let all = arts_input_rot_stamp_draws(cell, &f, 0x38, (0, 0), 1);
            assert_eq!(all.len(), 4);
            for (s, dir) in all.iter().zip([
                ChipDirection::Left,
                ChipDirection::Right,
                ChipDirection::High,
                ChipDirection::Low,
            ]) {
                let (bx, by) = f.chip_anchor(dir);
                let bw = f.chip_w(dir);
                let (x0, y0, w, h) = s.dst;
                assert_eq!((y0, h), (by, 24), "{dir:?} at {costs:?}");
                // High / Low are always stamped at the favoured width.
                if matches!(dir, ChipDirection::Left | ChipDirection::Right) {
                    assert!(x0 <= bx && x0 + w as i32 >= bx + bw, "{dir:?} at {costs:?}");
                }
                assert_eq!(s.src, cell);
            }
        }
        let f = frame(&[], &[]);
        assert!(arts_input_rot_stamp_draws(cell, &f, 0x1007, (0, 0), 1).is_empty());
        let mut review = frame(&[], &[]);
        review.phase = ArtsInputScreen::Review;
        assert!(
            arts_input_rot_stamp_draws(cell, &review, 0x38, (0, 0), 1).is_empty(),
            "no chips, no stamps"
        );
    }

    #[test]
    fn pennant_seats_follow_the_captured_cost_weighted_law() {
        let f = frame(&[4, 3, 4], &[30, 30, 30]);
        assert_eq!(f.pennant_x(0), 7);
        assert_eq!(f.pennant_x(1), 37, "pitch 30 at the favored cost");
        assert_eq!(f.pennant_x(2), 67);
        // An off-class arm widens the gap after it, exactly as the
        // "x = 7 + spent-before" law says.
        let g = frame(&[1, 4], &[42, 30]);
        assert_eq!(g.pennant_x(0), 7);
        assert_eq!(g.pennant_x(1), 49);
    }

    #[test]
    fn pennant_width_is_the_commands_own_cost_less_six() {
        // Favored 30 -> the captured 24-wide strip.
        let f = frame(&[4], &[30]);
        assert_eq!(f.pennant_w(0), 24);
        // Off-class costs widen the same record linearly; the pennant has no
        // cost special-case of its own.
        let g = frame(&[1, 4], &[42, 36]);
        assert_eq!(g.pennant_w(0), 36);
        assert_eq!(g.pennant_w(1), 30);
        // ... and the next anchor advances by the previous cost, not by 30.
        assert_eq!(g.pennant_anchor_x(0), PENNANT_ANCHOR_X0);
        assert_eq!(g.pennant_anchor_x(1), PENNANT_ANCHOR_X0 + 42);
    }

    #[test]
    fn chip_seats_recentre_by_the_cost_delta_times_k_over_two() {
        // At the favored cost every chip sits on its captured anchor.
        let f = frame(&[], &[]);
        for dir in [
            ChipDirection::Left,
            ChipDirection::High,
            ChipDirection::Low,
            ChipDirection::Right,
        ] {
            assert_eq!(f.chip_anchor(dir), dir.anchor(), "{dir:?} at cost 30");
            assert_eq!(f.chip_w(dir), 24);
        }

        // Slot 0 (`K = 2`): the Left arm chip's RIGHT edge stays pinned at
        // 200 whatever the cost, growing leftward.
        for cost in [30u16, 36, 42, 48] {
            let g = frame_costs(&[], &[], [cost, 30, 30, 30]);
            let (x, _) = g.chip_anchor(ChipDirection::Left);
            assert_eq!(
                x + g.chip_w(ChipDirection::Left),
                200,
                "left chip right edge, cost {cost}"
            );
        }

        // Slots 1 and 2 (`K = 1`): High and Low stay centred on 228.
        for dir in [ChipDirection::High, ChipDirection::Low] {
            for cost in [30u16, 36, 42, 48] {
                let mut costs = ArtsInputFrame::FAVORED_CHIP_COSTS;
                costs[dir.command_index()] = cost;
                let g = frame_costs(&[], &[], costs);
                let (x, _) = g.chip_anchor(dir);
                assert_eq!(
                    x * 2 + g.chip_w(dir),
                    228 * 2,
                    "{dir:?} centre, cost {cost}"
                );
            }
        }

        // Slot 3 (`K = 0`): the Right chip's LEFT edge stays pinned at 256.
        for cost in [30u16, 36, 42, 48] {
            let g = frame_costs(&[], &[], [30, cost, 30, 30]);
            assert_eq!(g.chip_anchor(ChipDirection::Right).0, 256);
        }
    }

    #[test]
    fn the_seat_slot_order_is_the_retail_seat_arrays() {
        // `0x80076BBC`'s four rows read 176 / 216 / 216 / 256 at `+2`, and
        // that is exactly the four captured chip abscissas in this order.
        let seats = [176, 216, 216, 256];
        for dir in [
            ChipDirection::Left,
            ChipDirection::High,
            ChipDirection::Low,
            ChipDirection::Right,
        ] {
            assert_eq!(dir.anchor().0, seats[dir.seat_slot()], "{dir:?}");
        }
        assert_eq!(CHIP_WIDEN_K, [2, 1, 1, 0]);
    }

    #[test]
    fn bar_is_one_pixel_per_ap_between_its_end_pieces() {
        let mut f = frame(&[], &[]);
        assert_eq!(
            f.bar_width(),
            BAR_W_AT_REFERENCE_POOL,
            "the captured 100-AP bar"
        );
        // The retail Spirit captures: record 0x0F's body is AGL - 6.
        f.pool_max = 194;
        assert_eq!(f.bar_width(), 188 + BAR_ENDS_W);
        f.pool_max = 205;
        assert_eq!(f.bar_width(), 199 + BAR_ENDS_W);
        f.pool_max = 4;
        assert_eq!(f.bar_width(), BAR_W_MIN, "no body below the bias");
    }

    /// Retail's tile-set-0 bar arm tiles the body over `w + 8` from the pen
    /// and seats the arrow at `pen + w`, so the trough ends eight pixels into
    /// the 18-wide arrow, at the diamond's centre, and draws beneath it.
    #[test]
    fn bar_body_runs_under_the_arrow_to_its_centre() {
        let r = ArtsInputAtlasRects::BAKED;
        let mut f = frame(&[], &[]);
        for pool in [100u16, 194, 216, 4] {
            f.pool_max = pool;
            let draws = arts_input_chrome_draws(&r, &f, (0, 0), 1);
            let body_src = (r.bar_body.0, r.bar_body.1);
            let body: Vec<_> = draws
                .iter()
                .enumerate()
                .filter(|(_, d)| (d.src.0, d.src.1) == body_src && d.dst.1 == BAR_Y)
                .collect();
            let (arrow_i, arrow) = draws
                .iter()
                .enumerate()
                .find(|(_, d)| d.src == r.bar_arrow)
                .expect("arrow");
            let w = (i32::from(pool) - COST_WIDTH_BIAS).max(0);
            let pen = BAR_X + r.bar_end_l.2 as i32;
            assert_eq!(arrow.dst.0, pen + w, "arrow at pen + w (pool {pool})");
            let first = body.first().expect("body").1.dst.0;
            let last = body.last().unwrap().1;
            let right = last.dst.0 + last.dst.2 as i32;
            assert_eq!(first, pen, "body starts at the pen (pool {pool})");
            assert_eq!(right, pen + w + 8, "body spans w + 8 (pool {pool})");
            assert_eq!(right, arrow.dst.0 + BAR_BODY_UNDER_ARROW);
            // Contiguous tiling, no gaps or overlaps.
            for pair in body.windows(2) {
                let (a, b) = (pair[0].1, pair[1].1);
                assert_eq!(a.dst.0 + a.dst.2 as i32, b.dst.0);
            }
            assert!(
                body.iter().all(|(i, _)| *i < arrow_i),
                "body beneath the arrow"
            );
        }
        // The capture: record 0x0F at w = 210 (pool 216) puts the arrow at
        // 226 and the trough's last column at 233.
        f.pool_max = 216;
        let draws = arts_input_chrome_draws(&r, &f, (0, 0), 1);
        let arrow = draws.iter().find(|d| d.src == r.bar_arrow).unwrap();
        assert_eq!(arrow.dst.0, 226);
        let body_right = draws
            .iter()
            .filter(|d| (d.src.0, d.src.1) == (r.bar_body.0, r.bar_body.1))
            .map(|d| d.dst.0 + d.dst.2 as i32)
            .max();
        assert_eq!(body_right, Some(234));
    }

    #[test]
    fn chips_draw_only_while_entering() {
        let mut f = frame(&[], &[]);
        let entering = arts_input_chrome_draws(&ArtsInputAtlasRects::BAKED, &f, (0, 0), 1).len();
        f.phase = ArtsInputScreen::Review;
        let review = arts_input_chrome_draws(&ArtsInputAtlasRects::BAKED, &f, (0, 0), 1).len();
        // Four chips x (5 pieces + the 23 label columns of a 24-wide
        // record) + the D-pad = 113 draws the review drops.
        assert_eq!(entering - review, 4 * (5 + 23) + 1);
    }

    #[test]
    fn each_entered_command_stamps_a_three_piece_pennant() {
        let empty =
            arts_input_chrome_draws(&ArtsInputAtlasRects::BAKED, &frame(&[], &[]), (0, 0), 1).len();
        let two = arts_input_chrome_draws(
            &ArtsInputAtlasRects::BAKED,
            &frame(&[4, 3], &[30, 30]),
            (0, 0),
            1,
        )
        .len();
        // Cap + the label's 23 column runs (a 24-wide pennant) + cap.
        assert_eq!(two - empty, 2 * (2 + 23), "cap + label + cap per command");
    }

    /// `FUN_801D3444`'s caption arms: closed with any learned art, open on
    /// a page that another follows (pages 0 and 1 only), entry phase only.
    #[test]
    fn the_triangle_caption_follows_the_list_drivers_arms() {
        let mut f = frame(&[], &[]);
        assert_eq!(arts_list_caption(&f), None, "no learned art, no caption");
        f.list_pages = 1;
        assert_eq!(arts_list_caption(&f), Some(ArtsListCaption::HyperArtsList));
        f.list_page = Some(0);
        assert_eq!(arts_list_caption(&f), None, "one page: nothing follows");
        f.list_pages = 3;
        assert_eq!(arts_list_caption(&f), Some(ArtsListCaption::NextPage));
        f.list_page = Some(1);
        assert_eq!(arts_list_caption(&f), Some(ArtsListCaption::NextPage));
        f.list_page = Some(2);
        assert_eq!(arts_list_caption(&f), None, "the last page");
        f.list_page = None;
        f.phase = ArtsInputScreen::Review;
        assert_eq!(arts_list_caption(&f), None, "entry state 0x50 only");
        assert_eq!(ArtsListCaption::HyperArtsList.text_pen(), (28, 172));
        assert_eq!(ArtsListCaption::NextPage.text_pen(), (178, 156));
    }

    /// The caption is the Triangle sprite at its seat plus the line at
    /// `+ (16, 2)`, scaled with the stage.
    #[test]
    fn the_caption_draws_the_triangle_then_the_line() {
        use legaia_font::escape_icons::{EscapeIcon, EscapeIcons};
        let mut icons = vec![None; 38];
        icons[CAPTION_TRIANGLE_ESCAPE as usize] = Some(EscapeIcon {
            index: CAPTION_TRIANGLE_ESCAPE,
            w: 16,
            h: 16,
            y_offset: -2,
            advance: 16,
            rgba: vec![255; 16 * 16 * 4],
        });
        let font = legaia_font::synthetic_for_tests().with_escape_icons(&EscapeIcons { icons });
        let ink = [0.5, 0.5, 0.5, 1.0];
        let d = arts_list_caption_text_draws(
            &font,
            ArtsListCaption::HyperArtsList,
            "Ab",
            ink,
            (10, 20),
            2,
        );
        assert_eq!(d.len(), 3, "sprite + two glyphs");
        assert_eq!((d[0].dst.0, d[0].dst.1), (10 + 12 * 2, 20 + 170 * 2));
        assert_eq!((d[0].dst.2, d[0].dst.3), (32, 32));
        assert_eq!(d[0].color, [1.0, 1.0, 1.0, 1.0]);
        assert_eq!(d[1].dst.0, 10 + 28 * 2);
        assert_eq!(d[1].color, ink);
        // No sprites attached: the line alone.
        let bare = legaia_font::synthetic_for_tests();
        let d =
            arts_list_caption_text_draws(&bare, ArtsListCaption::NextPage, "Ab", ink, (0, 0), 1);
        assert_eq!(d.len(), 2);
        assert_eq!(d[0].dst.0, 178);
        // A two-row caption keeps its last row on the seat.
        let two =
            arts_list_caption_text_draws(&bare, ArtsListCaption::NextPage, "Ab|A", ink, (0, 0), 1);
        assert_eq!(two[0].dst.1, d[0].dst.1 - CAPTION_ROW_LIFT);
        assert_eq!(two[2].dst.1, d[0].dst.1);
    }

    /// A chip wider than its body cell tiles the cell from the body's left
    /// edge and clips the last tile, as retail's sprites do: the 54-AP chip
    /// (a 48-wide body) is two whole cells, the 42-AP one (36 wide) a whole
    /// cell and a 12-wide one. Stretching the cell read its texels at half
    /// rate on the body rows the label strip does not cover.
    #[test]
    fn a_wide_chip_tiles_its_body_cell() {
        let r = ArtsInputAtlasRects::BAKED;
        let cell = r.chip_body.2 as i32;
        for (cost, want) in [
            (54u16, vec![cell, cell]),
            (42, vec![cell, 12]),
            (30, vec![cell]),
        ] {
            let f = frame_costs(&[], &[], [cost, 30, 30, 30]);
            let dir = ChipDirection::Left;
            let (bx, _) = f.chip_anchor(dir);
            let body: Vec<_> = arts_input_chrome_draws(&r, &f, (0, 0), 1)
                .into_iter()
                .filter(|d| (d.src.0, d.src.1) == (r.chip_body.0, r.chip_body.1))
                .filter(|d| d.dst.0 >= bx && d.dst.0 < bx + f.chip_w(dir))
                .collect();
            let widths: Vec<i32> = body.iter().map(|d| d.dst.2 as i32).collect();
            assert_eq!(widths, want, "cost {cost}");
            assert!(body.iter().all(|d| d.src.2 == d.dst.2), "one texel a pixel");
        }
    }

    /// An earlier pennant draws over the next one: its right cap lands
    /// after the next pennant's label, and the next pennant's left cap
    /// before its own label.
    #[test]
    fn earlier_pennants_draw_over_later_ones() {
        let r = ArtsInputAtlasRects::BAKED;
        let f = frame(&[4, 3], &[30, 30]);
        let draws = arts_input_chrome_draws(&r, &f, (0, 0), 1);
        let cap_w = r.pennant_cap_l.2 as i32;
        let (p0, p1) = (f.pennant_x(0), f.pennant_x(1));
        let find = |pred: &dyn Fn(&SpriteDraw) -> bool| draws.iter().position(pred).unwrap();
        let right0 = find(&|d| d.src == r.pennant_cap_r && d.dst.0 == p0 + cap_w + 24);
        let left1 = find(&|d| d.src == r.pennant_cap_l && d.dst.0 == p1);
        let label0 = find(&|d| d.dst.0 == p0 + cap_w && d.src.0 == r.label_u);
        let label1 = find(&|d| d.dst.0 == p1 + cap_w && d.src.0 == r.label_u);
        assert!(
            right0 > label1,
            "pennant 0's right cap over pennant 1's label"
        );
        assert!(
            left1 < label0,
            "pennant 1's left cap under pennant 0's label"
        );
    }

    /// The label quad's `u` runs `u0..u0 + 23` across the record, as the
    /// captured packets read: on a 24-wide chip pixel 1 repeats texel 0 and
    /// texel 23 never draws; a 36-wide off-class record spreads the same 23
    /// texel steps over 36 pixels. Every pixel is covered exactly once.
    #[test]
    fn label_columns_step_twenty_three_texels_across_the_record() {
        let narrow = label_strip_columns(24);
        assert_eq!(narrow.len(), 23);
        assert_eq!(narrow[0], (0, 0, 2));
        assert_eq!(narrow[1], (1, 2, 3));
        assert_eq!(*narrow.last().unwrap(), (22, 23, 24));
        for w in [24, 30, 36, 60] {
            let runs = label_strip_columns(w);
            assert_eq!(runs.first().map(|r| r.1), Some(0));
            assert_eq!(runs.last().map(|r| r.2), Some(w));
            assert!(runs.windows(2).all(|p| p[0].2 == p[1].1));
            for (t, x0, _) in runs {
                assert_eq!(t, x0 as u32 * LABEL_U_SPAN / w as u32);
            }
        }
        let wide = label_strip_columns(36);
        assert_eq!(wide.len(), 23);
        assert!(label_strip_columns(0).is_empty());
    }

    /// The D-pad draws its top-left 15x15 texels one to one, not the whole
    /// 16x16 glyph squeezed into 15 pixels.
    #[test]
    fn the_dpad_is_the_command_clusters_glyph() {
        // One leaf, one anchor: the arts entry's glyph is the ring's and the
        // attack-mode prompt's to the pixel, so it holds its size and seat as
        // the entry opens over them (#626).
        let r = ArtsInputAtlasRects::BAKED;
        let draws = arts_input_chrome_draws(&r, &frame(&[], &[]), (0, 0), 1);
        let dpad = draws
            .iter()
            .find(|d| (d.src.0, d.src.1) == (r.dpad.0, r.dpad.1))
            .expect("D-pad drawn while entering");
        let (x, y, w, h) = crate::battle_command_ui::CLUSTER_COMMAND.dpad_rect();
        assert_eq!(dpad.dst, (x, y, w, h));
        assert_eq!(dpad.src, r.dpad);
        assert_eq!(r.dpad, title_pak::OVERLAY_SYSTEM_UI_ARTS_DPAD);
        // No state arm runs while the chips slide in: no glyph.
        let held = ArtsInputFrame {
            bar_dy: 0,
            dpad: false,
            ..frame(&[], &[])
        };
        let draws = arts_input_chrome_draws(&r, &held, (0, 0), 1);
        assert!(
            !draws
                .iter()
                .any(|d| (d.src.0, d.src.1) == (r.dpad.0, r.dpad.1)),
            "no glyph under the hold"
        );
    }

    #[test]
    fn the_baked_atlas_moves_only_the_chip_triple() {
        let s = ArtsInputAtlasRects::SHEET;
        let b = ArtsInputAtlasRects::BAKED;
        assert_eq!(b.chip_body.1, s.chip_body.1 + 34);
        assert_eq!(b.chip_cap_l.1, s.chip_cap_l.1 + 34);
        assert_eq!(b.chip_cap_r.1, s.chip_cap_r.1 + 34);
        assert_eq!(b.dpad, s.dpad);
        assert_eq!(b.bar_body, s.bar_body);
        assert_eq!(b.diamond_l, s.diamond_l);
        assert_eq!(b.label_u, s.label_u);
    }

    #[test]
    fn stage_scale_multiplies_every_seat() {
        let f = frame(&[4], &[30]);
        let one = arts_input_chrome_draws(&ArtsInputAtlasRects::BAKED, &f, (0, 0), 1);
        let two = arts_input_chrome_draws(&ArtsInputAtlasRects::BAKED, &f, (10, 20), 2);
        assert_eq!(one.len(), two.len());
        for (a, b) in one.iter().zip(two.iter()) {
            assert_eq!(b.dst.0, 10 + a.dst.0 * 2);
            assert_eq!(b.dst.1, 20 + a.dst.1 * 2);
            assert_eq!(b.dst.2, a.dst.2 * 2);
            assert_eq!(b.dst.3, a.dst.3 * 2);
            assert_eq!(b.src, a.src);
        }
    }

    /// The plate is the gauge widget's five sprites on the seats two retail
    /// display lists draw them at: a full gauge
    /// (`nivora_duel_pre_megaton_press`) closes with the tip at `(304, 172)`
    /// and shows the `100` glyph at `(288, 177)`; an empty one
    /// (`v0_1_battle_command_submenu`) shows its lone digit at `(294, 177)`.
    #[test]
    fn the_ap_plate_is_the_gauge_widgets_five_sprites() {
        let rects = ApPlateRects {
            cap: (0, 0, 24, 16),
            trough: (24, 0, 56, 16),
            fill: (0, 32, 1, 6),
            box_: (80, 0, 16, 16),
            digits: (0, 16, 60, 6),
            tip: (96, 0, 8, 16),
            full_mark: (0, 24, 16, 6),
            short: 0,
        };
        let at = |draws: &[SpriteDraw], src: (u32, u32, u32, u32)| {
            draws
                .iter()
                .find(|d| d.src == src)
                .map(|d| (d.dst.0, d.dst.1))
        };
        let full = ap_plate_draws(&rects, 100, (0, 0), 1);
        assert_eq!(at(&full, rects.cap), Some((208, 172)));
        assert_eq!(at(&full, rects.trough), Some((232, 172)));
        assert_eq!(at(&full, rects.box_), Some((288, 172)));
        assert_eq!(at(&full, rects.tip), Some((304, 172)));
        assert_eq!(at(&full, rects.full_mark), Some((288, 177)));

        let empty = ap_plate_draws(&rects, 0, (0, 0), 1);
        assert_eq!(at(&empty, rects.tip), Some((304, 172)));
        assert_eq!(at(&empty, rects.full_mark), None);
        let zero = (
            rects.digits.0,
            rects.digits.1,
            title_pak::OVERLAY_SYSTEM_UI_GAUGE_DIGIT_W,
            rects.digits.3,
        );
        assert_eq!(at(&empty, zero), Some((294, 177)));

        // Two digits: tens on the box's left edge, ones one cell right.
        let mid = ap_plate_draws(&rects, 37, (0, 0), 1);
        let pitch = title_pak::OVERLAY_SYSTEM_UI_GAUGE_DIGIT_PITCH;
        let cell = |d: u32| (rects.digits.0 + d * pitch, zero.1, zero.2, zero.3);
        assert_eq!(at(&mid, cell(3)), Some((288, 177)));
        assert_eq!(at(&mid, cell(7)), Some((294, 177)));
    }

    /// `FUN_801D3444`: `x = slide * 160 / 12 - 146`, off-screen closed and on
    /// `14` seated; the counter clamps at twelve.
    #[test]
    fn the_list_window_slides_from_off_screen_to_its_seat() {
        assert_eq!(arts_list_window_x(0), -146);
        assert_eq!(arts_list_window_x(6), -66);
        assert_eq!(arts_list_window_x(12), 14);
        assert_eq!(arts_list_window_x(200), 14);
        assert_eq!(LIST_RECT.0, arts_list_window_x(LIST_SLIDE_MAX));
    }

    fn list_font() -> legaia_font::Font {
        use legaia_font::{SpriteCellSrc, sprite_cell_ids as ids};
        let cell = |id, w, h| SpriteCellSrc {
            id,
            w,
            h,
            rgba: vec![255; (w * h * 4) as usize],
        };
        let mut cells = Vec::new();
        for staging in 0..10u8 {
            for d in 0..10 {
                cells.push(cell(ids::ink_numeral(staging, d), 8, 12));
            }
            for dir in 0..4 {
                cells.push(cell(ids::ink_arrow(staging, dir), 12, 12));
            }
        }
        legaia_font::synthetic_for_tests().with_sprite_cells(&cells)
    }

    /// The cell a draw samples, by sprite id.
    fn cell_of(font: &legaia_font::Font, d: &TextDraw) -> Option<u16> {
        (0..0x500u16).find(|&id| {
            font.sprite_cell(id)
                .is_some_and(|c| (c.atlas_x, c.atlas_y, c.w, c.h) == d.src)
        })
    }

    /// One row: AP in ink 9 from `x + 0x72` with its leading zero blank, and
    /// the arrows right-aligned to the window's right edge, ink 1 until the
    /// `0xFF 06` marker restages ink 6 (Cyclone: down up up, marker, up).
    #[test]
    fn a_row_lays_its_ap_and_its_arrows_out_as_the_renderer_does() {
        use legaia_font::sprite_cell_ids as ids;
        let font = list_font();
        let glyphs = [
            [0x81, 0xAB],
            [0x81, 0xAA],
            [0x81, 0xAA],
            [0xFF, 0x06],
            [0x81, 0xAA],
        ];
        let rows = [Some(ArtsListRowView {
            name: b"",
            ap: 24,
            glyphs: &glyphs,
        })];
        let draws = arts_list_text_draws(&font, &rows, LIST_SLIDE_MAX, (0, 0), 1);
        let cells: Vec<(u16, i32, i32)> = draws
            .iter()
            .filter_map(|d| cell_of(&font, d).map(|id| (id, d.dst.0, d.dst.1)))
            .collect();
        assert_eq!(
            cells,
            vec![
                (ids::ink_numeral(9, 2), 14 + 0x72 + 8, 36),
                (ids::ink_numeral(9, 4), 14 + 0x72 + 16, 36),
                (ids::ink_arrow(1, 1), 152 - 48, 50),
                (ids::ink_arrow(1, 0), 152 - 36, 50),
                (ids::ink_arrow(1, 0), 152 - 24, 50),
                (ids::ink_arrow(6, 0), 152 - 12, 50),
            ]
        );
    }

    /// Rows step 30 apart; an empty row keeps its pitch; a closed window
    /// draws nothing; the page shows five rows.
    #[test]
    fn rows_keep_their_pitch_and_a_closed_window_draws_nothing() {
        use legaia_font::sprite_cell_ids as ids;
        let font = list_font();
        let row = Some(ArtsListRowView {
            name: b"",
            ap: 5,
            glyphs: &[],
        });
        let rows = [row, None, row, row, row, row];
        let ys: Vec<i32> = arts_list_text_draws(&font, &rows, LIST_SLIDE_MAX, (0, 0), 1)
            .iter()
            .filter(|d| cell_of(&font, d) == Some(ids::ink_numeral(9, 5)))
            .map(|d| d.dst.1)
            .collect();
        assert_eq!(ys, vec![36, 96, 126, 156]);
        assert!(arts_list_text_draws(&font, &rows, 0, (0, 0), 1).is_empty());
    }

    /// A `0xCF XX` escape restages the name's ink for the rest of it: the
    /// Miracle Art's name runs in ink 9 from its first glyph.
    #[test]
    fn a_name_escape_restages_its_ink() {
        let font = list_font();
        let plain = [Some(ArtsListRowView {
            name: b"Ab",
            ap: 0,
            glyphs: &[],
        })];
        let miracle = [Some(ArtsListRowView {
            name: b"\xCF\x09Ab",
            ap: 0,
            glyphs: &[],
        })];
        let ink = |rows: &[Option<ArtsListRowView<'_>>]| {
            arts_list_text_draws(&font, rows, LIST_SLIDE_MAX, (0, 0), 1)
                .into_iter()
                .filter(|d| cell_of(&font, d).is_none())
                .map(|d| (d.dst.0, d.color))
                .collect::<Vec<_>>()
        };
        let p = ink(&plain);
        let m = ink(&miracle);
        assert_eq!(p.len(), 2);
        assert_eq!(p[0].0, 14);
        assert_eq!(p[0].1, crate::battle_command_ui::LABEL_INK);
        assert_eq!(
            m.iter().map(|d| d.0).collect::<Vec<_>>(),
            p.iter().map(|d| d.0).collect::<Vec<_>>()
        );
        assert!(m.iter().all(|d| d.1 == crate::menu_ink_color(9)));
    }
}
