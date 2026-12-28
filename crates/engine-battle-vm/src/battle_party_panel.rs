//! The battle party panels' anchors, the cross-out mark, the arts-list
//! text actor, and the battle-result messages.
//!
//! REF: FUN_801DBB8C (label-actor open) -> [`LabelState::opened`]
//! REF: FUN_801DBC30 (cross-out mark blit) -> [`cross_out_mark`]
//! REF: FUN_801D84C0 (result messages + panel publish + teardown) -> [`result_subject`]
//!
//! Each `PORT` tag sits on the routine it names rather than here. At module
//! scope the reach report's anchor fallback resolves all three to *the next
//! function in the file* - [`name_field_ptr`], a pointer-arithmetic
//! one-liner - so one call to that helper would have read as all three
//! battle-overlay leaves having run.
//!
//! Three battle-overlay leaves that share one piece of state - the eight-byte
//! block at `0x801F4E08` - and turn out to be a matched set: `FUN_801DBB8C`
//! **opens** the label actor and stashes its handle at `0x801F4E0C`, and
//! `FUN_801D84C0` **clears** exactly that block (`+0x01`, `+0x02` and the handle
//! word) as its last act. That pairing is what fixes them as one subsystem
//! rather than three unrelated bodies.
//!
//! Every byte here comes from a disassembly of the mapped `0898` image at the
//! base [`crates/asset/data/static-overlays.toml`](../../crates/asset/data/static-overlays.toml)
//! records, **not** from the corpus dumps - two of the three have dumps at the
//! same VA that cannot both be right:
//!
//! | VA | `overlay_0897` dump | battle-action image |
//! |---|---|---|
//! | `801DBB8C` | a 4-instruction label-call slice leaving via `j 0x801EA7AC` | 41 instructions, own frame, `jr ra` |
//! | `801DBC30` | mis-based | 53 instructions, own frame, `jr ra` |
//! | `801D84C0` | 212 instructions | 259 instructions |
//!
//! ```bash
//! scripts/ghidra-analysis/disasm-overlay-fn.py \
//!     extracted/overlays/overlay_battle_action_0898.bin \
//!     --base 0x801CE818 --addr 0x801d84c0
//! ```
//!
//! ## The name pointer confirms the save record
//!
//! Both `FUN_801D84C0` arms resolve a party member's name as
//! `0x8008459B + id * 0x414`. That is exactly
//! `0x80084708 + (id - 1) * 0x414 + 0x2A7` - the live character record's
//! **display name** field, at the offset
//! [`save-record.md`](../../docs/formats/save-record.md) documents. An
//! independent arrival at `+0x2A7` from battle code, and the reason
//! [`name_field_ptr`] is expressed against the record base rather than against
//! the magic constant.
//!
//! ## Panel anchors are centre-weighted
//!
//! The per-party-size X anchors below put a solo member in the middle and split
//! a pair to the outsides - the same centring rule
//! [`field_party_cursor`](legaia_engine_field::field_subsystem_enter) found in the field VM's
//! member picker. Two independent subsystems agreeing on the layout convention.
//!
//! # Wiring status
//!
//! Split by what each piece needs, because the three leaves do not share a
//! blocker after all.
//!
//! **Wired.** The per-party-size X anchors ([`panel_anchors`]) are on the
//! production path: `engine-ui`'s `party_panel_stage_x` reads them directly
//! for the roster panels' name pens, and both battle-HUD hosts (the native
//! `play-window` and the browser play page) build their draw lists through
//! that one builder (`battle_hud_draws_for`). No mirrored literals remain;
//! an `engine-shell` test asserts the production function returns this
//! kernel's values. A packet walk of retail's own display list confirms
//! the anchors and says what they anchor - they are the panel's
//! **name pen**, five pixels inside a 102x48 panel plate, not the plate's
//! own edge (`legaia_engine_ui::battle_chrome::panel_seats`).
//!
//! **Wired, and re-read.** [`result_subject`] is the port of
//! `FUN_801D84C0`'s two build arms, and the four buffers they fill are the
//! **battle-result messages** - victory with its spoils sentence, defeat,
//! escaped, escape failed - not panel labels, which is what this module
//! called them until the six pool strings the arms copy were resolved. The
//! engine's post-battle report words its victory line from it on both play
//! hosts (`engine-ui::battle_spoils_windows`).
//!
//! **Mis-attributed, now corrected.** [`cross_out_mark`] was read as the
//! panels' name-plate blit and `engine-ui` drew a filled rect at its
//! geometry. Resolving its two texture constants shows it samples the `etim`
//! effect page's red cross-out X instead, so the plate under a battle name
//! has no retail source at that rect at all - the real name plates are the
//! system-UI sheet's 3-slice runs in `legaia_engine_ui::battle_chrome`.
//!
//! **No engine analogue: the text-actor handle.** `FUN_801DBB8C` opens a SCUS
//! *text actor* (`FUN_8003541C` register-and-draw) and stashes its handle at
//! `0x801F4E0C`, and `FUN_801D84C0` closes the handle as its last act. (The
//! string helpers `FUN_801D84C0` also calls - `FUN_8003CA78` copy,
//! `FUN_8003CAC4` append, `FUN_8003CBF8` escape locator - write its own
//! result buffers in the battle context, not that actor.)
//! That is a retained-mode registry: the caller hands a string to a
//! persistent object which redraws itself every frame until torn down.
//! `engine-ui` is immediate-mode - `battle_hud_draws_for` rebuilds every
//! `TextDraw` from the live model each frame - so there is no object to open,
//! no handle to store, and nothing for the teardown to clear. [`LabelState`]
//! and [`OPEN_LAYOUT_ARGS`] therefore stay a documented record of the retail
//! lifecycle, not a port waiting on a caller: wiring them would mean adding a
//! retained text-actor layer the port has deliberately not got.
//!
//! **Still open.** The victory sentence is built from typed state rather than
//! from the pool, so a translation that lifts the `0898` pool does not reach
//! it. The defeat message does come off the pool ([`DefeatText`]): both hosts
//! draw it in the loss window through
//! `legaia_engine_battle_hud::battle_defeat_banner`. So do the two escape
//! messages ([`EscapeText`]), which the run band raises on record `0x43`.
//! The layout arguments `FUN_801DBB8C` passes the register call encode the panel band's
//! *vertical* placement, which is why `engine-ui`'s panel Y is still an
//! approximation.

/// Battle-context byte offsets of the four label buffers `FUN_801D84C0` fills.
pub const LABEL_BUFFERS: [usize; 4] = [0xA9, 0x129, 0x159, 0x189];

/// Battle-context offsets `FUN_801D84C0` publishes into the screen-element
/// placement table.
///
/// Each is a placement record's `+0x14` string word (records `0x41`, `0x42`,
/// `0x43`, `0x59` and `0x65`); the last two share the context's `+0x1F9`
/// buffer (`sw v1,0x86c(a0)` / `sw v1,0x98c(a0)` at `0x801D850C` /
/// `0x801D8514`).
pub const PUBLISHED_BUFFERS: [(usize, usize); 5] = [
    (0x62C, 0xA9),
    (0x644, 0x129),
    (0x65C, 0x159),
    (0x86C, 0x1F9),
    (0x98C, 0x1F9),
];

/// Placement-table words `FUN_801D84C0` points at a party slot's display
/// name ([`name_field_ptr`] of `DAT_8007BD10[slot]`), as `(offset, slot)`:
/// records `6`, `7` and `0x34` take the lead's, `0x4E` the second slot's and
/// `0x4F` the third's (`0x801D8784..0x801D87BC`).
pub const NAME_POINTER_FIELDS: [(usize, usize); 5] =
    [(0xA4, 0), (0xBC, 0), (0x4F4, 0), (0x764, 1), (0x77C, 2)];

/// The two portrait-cell byte pairs per slot ([`portrait_cell`]), as
/// `(offset, slot)`: records `6`, `0x4E` and `0x4F` at `+0x0E` / `+0x0F`
/// (`0x801D87F4..0x801D882C`).
pub const PORTRAIT_CELL_FIELDS: [(usize, usize); 6] = [
    (0x9E, 0),
    (0x9F, 0),
    (0x75E, 1),
    (0x75F, 1),
    (0x776, 2),
    (0x777, 2),
];

/// The halfwords [`panel_anchors`] is written to: the primary into record
/// `6` at `+0x02` / `+0x0A`, the secondary into record `0x4E` at the same
/// two (`0x801D886C..0x801D8898`). The party size is the context's `+0`.
pub const ANCHOR_FIELDS: ([usize; 2], [usize; 2]) = ([0x92, 0x9A], [0x752, 0x75A]);

/// The screen-element placement table the panels are published into
/// (`0x80076C10`). Named "pose-slot table" here once, one of three readings
/// of the same base; `docs/reference/memory-map.md` settles it - a record is a
/// placement, and only the pose reading is contradicted by the layout.
pub const ELEMENT_PLACEMENT_TABLE: u32 = 0x8007_6C10;

/// The label-actor state block `FUN_801DBB8C` opens and `FUN_801D84C0` clears.
pub const LABEL_STATE_BLOCK: u32 = 0x801F_4E08;

/// Live character-record base (`0x80084708 + (id - 1) * 0x414`).
pub const CHAR_RECORD_BASE: u32 = 0x8008_4708;

/// Character-record stride.
pub const CHAR_RECORD_STRIDE: u32 = 0x414;

/// Display-name offset inside a character record.
pub const NAME_OFFSET: u32 = 0x2A7;

/// The name pointer both `FUN_801D84C0` arms hand to the string helpers.
///
/// Retail writes it as `0x8008459B + id * 0x414`; this is the same address
/// expressed against the documented record base, which is what shows the
/// constant to be the display-name field rather than an opaque table.
pub const fn name_field_ptr(participant_id: u8) -> u32 {
    CHAR_RECORD_BASE
        + (participant_id as u32)
            .wrapping_sub(1)
            .wrapping_mul(CHAR_RECORD_STRIDE)
        + NAME_OFFSET
}

/// Layout arguments `FUN_801DBB8C` passes to the SCUS text-actor register
/// `FUN_8003541C`, in call order: four in registers then four on the stack.
pub const OPEN_LAYOUT_ARGS: [i32; 8] = [0, 0xC, 0, -0x92, 0x24, 0x8A, 0x90, 3];

/// The state `FUN_801DBB8C` writes before the register call.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct LabelState {
    /// `0x801F4E08`.
    pub kind: u8,
    /// `0x801F4E09` - `0x80` while open, `0` once torn down.
    pub flags: u8,
    /// `0x801F4E0A`.
    pub phase: u8,
    /// `0x801F4E0C` - the handle `FUN_8003541C` returned.
    pub handle: u32,
}

impl LabelState {
    /// The block as `FUN_801DBB8C` leaves it, given the register call's result.
    ///
    /// REPLACED-BY: `legaia_engine_ui::battle_hud_draws_for`'s immediate-mode
    /// rebuild. `FUN_801DBB8C` registers a **retained-mode** SCUS text actor
    /// and stashes its handle at `0x801F4E0C`; the port's battle HUD builds
    /// every `TextDraw` afresh from the live model on each frame, on both
    /// hosts, so there is no handle to hold and nothing to tear down. There
    /// is no object to open, and no host is owed one - the retained widget
    /// list is a representation the port replaced, not a call it has not
    /// made. This block stays as the record of the retail lifecycle.
    ///
    /// What that actor **is** was mis-read once: it is not the party readout.
    /// The routine's one caller is the menu SM's `0x28 -> 0x50` arm
    /// (`0x801D1660`, right after `FUN_801D388C(9)` builds the arts-entry
    /// screen), and the actor it registers is `FUN_8003541C(0, 0xC, 0, -146,
    /// 36, 138, 144, 3)` - a 138x144 box parked one screen to the left, the
    /// arts-list window the Triangle page slides in. The party bar and the
    /// roster panels are placement records 7 and 6 / 78 / 79, opened by the
    /// sub-draw script through `FUN_801D8DE8` (`engine-battle-hud`).
    ///
    /// PORT: FUN_801DBB8C
    pub const fn opened(handle: u32) -> Self {
        Self {
            kind: 0,
            flags: 0x80,
            phase: 0,
            handle,
        }
    }

    /// The block as `FUN_801D84C0` leaves it. Note `kind` is **not** written by
    /// the teardown - only `+0x01`, `+0x02` and the handle word are cleared.
    pub const fn torn_down(self) -> Self {
        Self {
            kind: self.kind,
            flags: 0,
            phase: 0,
            handle: 0,
        }
    }

    /// Is a label actor currently registered?
    pub const fn is_open(self) -> bool {
        self.handle != 0
    }
}

/// The selector `FUN_801DBB8C` publishes at `0x8007BB8C` before registering:
/// the active slot's participant id, minus one.
///
/// Zero-based because the layout builder indexes character records with it.
pub const fn open_selector(active_participant_id: u8) -> i32 {
    active_participant_id as i32 - 1
}

// ---------------------------------------------------------------------------
// FUN_801DBC30 - the label-strip blit
// ---------------------------------------------------------------------------

/// Ordering-table tag the strip carries (`0x09000000`).
pub const STRIP_OT_TAG: u32 = 0x0900_0000;

/// Command + colour word (`0x2C808080`).
pub const STRIP_CODE_COLOUR: u32 = 0x2C80_8080;

/// CLUT the strip samples (`0x7704`).
pub const STRIP_CLUT: u16 = 0x7704;

/// Texture page the strip samples (`7`).
pub const STRIP_TPAGE: u16 = 7;

/// Prim size in bytes (`0x28` - a ten-word textured quad).
pub const STRIP_PRIM_BYTES: usize = 0x28;

/// One textured quad, in the vertex order the prim words impose.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct StripQuad {
    /// `+0x00`.
    pub tag: u32,
    /// `+0x04`.
    pub code_colour: u32,
    /// `+0x08`, `+0x10`, `+0x18`, `+0x20`.
    pub xy: [(i16, i16); 4],
    /// `+0x0C`, `+0x14`, `+0x1C`, `+0x24`.
    pub uv: [(u8, u8); 4],
    /// `+0x0E`.
    pub clut: u16,
    /// `+0x16`.
    pub tpage: u16,
}

/// Does the strip draw this frame?
///
/// Retail's only gate is `ctx[+0x6CE] != 0` -> return without touching the
/// primitive cursor, so a non-zero value suppresses the whole draw.
pub const fn strip_draws(ctx_6ce: i16) -> bool {
    ctx_6ce == 0
}

/// The cross-out mark at `(x, y)` (`FUN_801DBC30`).
///
/// A `0x40 x 0x10` blit: screen span `x-8 ..= x+0x37` by `y-4 ..= y+0xB`
/// against texel span `0 ..= 0x3F` by `0x60 ..= 0x6F` - both `0x3F` wide and
/// `0x0F` tall, so the mark is drawn 1:1 with no scaling.
///
/// It is **not** a name plate. Resolving the two constants the quad carries
/// settles what it samples: `tpage 7` is page `(448, 0)` and CLUT `0x7704` is
/// `(64, 476)`, which is the `etim` effect page's red **cross-out X** at
/// texels `(0, 96)`-`(63, 111)` - the same rect
/// [`minigame-muscle-dome.md`](../../../docs/subsystems/minigame-muscle-dome.md)
/// names for the mark retail lays over a forbidden command chip, confirmed by
/// decoding those texels out of a battle VRAM dump. The battle name plates
/// come off a different sheet entirely; see `legaia_engine_ui::battle_chrome`.
///
/// The one surface that wants this mark is the Muscle Dome's command ring,
/// whose phase-`0x28` arm calls it on a forbidden chip's anchor
/// (`0x801D12D4` / `0x801D12F0`). The standalone minigames page draws that
/// ring and places the X from this quad (`muscle_web`'s chip rows carry
/// it as `mark_quad`, sampling the `etim` page through the CLUT's
/// sub-palette); the two play hosts draw the dome's ring as text rows and
/// carry no chip sprites to mark.
///
/// PORT: FUN_801DBC30
pub fn cross_out_mark(x: i16, y: i16) -> StripQuad {
    let x0 = x.wrapping_sub(8);
    let x1 = x.wrapping_add(0x37);
    let y0 = y.wrapping_sub(4);
    let y1 = y.wrapping_add(0x0B);
    StripQuad {
        tag: STRIP_OT_TAG,
        code_colour: STRIP_CODE_COLOUR,
        xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
        uv: [(0x00, 0x60), (0x3F, 0x60), (0x00, 0x6F), (0x3F, 0x6F)],
        clut: STRIP_CLUT,
        tpage: STRIP_TPAGE,
    }
}

// ---------------------------------------------------------------------------
// FUN_801DBD04 / FUN_801DBEC4 / FUN_801DBDDC - the status stamps
// ---------------------------------------------------------------------------

/// CLUT the **Rot** stamp samples (`0x770B` = VRAM `(176, 476)`).
pub const ROT_STAMP_CLUT: u16 = 0x770B;

/// CLUT the **Curse** plate samples (`0x7700` = VRAM `(0, 476)`).
pub const CURSE_PLATE_CLUT: u16 = 0x7700;

/// The **Rot** stamp over the command ring's Attack chip at `(x, y)`
/// (`FUN_801DBD04`).
///
/// Same `POLY_FT4` shape as [`cross_out_mark`] - the `ctx+0x6CE` early-out,
/// tag `0x09000000`, code `0x2C808080`, `tpage 7` - and the same
/// `x-8 ..= x+0x37`, `y-4 ..= y+0xB` screen span, but it samples the
/// `0x20 x 0x18` texel block `(0x50, 0x60)..(0x6F, 0x77)` of the `etim`
/// effect page through CLUT `0x770B`: a blue hand-lettered "Rot" stamp,
/// squeezed from 24 texel rows into the chip's 16 screen rows and stretched
/// to its 64 columns. The round driver's command-ring arm draws it at
/// `(0xA0, 0x42)` - the Attack chip's anchor - when the acting member's
/// `+0x16E & 0x38 == 0x38`, all three Rot limbs set (`0x801D1314..0x801D132C`).
///
/// PORT: FUN_801DBD04
pub fn rot_stamp_on_chip(x: i16, y: i16) -> StripQuad {
    let x0 = x.wrapping_sub(8);
    let x1 = x.wrapping_add(0x37);
    let y0 = y.wrapping_sub(4);
    let y1 = y.wrapping_add(0x0B);
    StripQuad {
        tag: STRIP_OT_TAG,
        code_colour: STRIP_CODE_COLOUR,
        xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
        uv: [(0x50, 0x60), (0x6F, 0x60), (0x50, 0x77), (0x6F, 0x77)],
        clut: ROT_STAMP_CLUT,
        tpage: STRIP_TPAGE,
    }
}

/// The Rot stamp over one **arts-entry direction chip**, anchored at `(x, y)`
/// and sized to the chip's AP cost `w` (`FUN_801DBDDC`).
///
/// The texels and CLUT are [`rot_stamp_on_chip`]'s, drawn 1:1 in `y`
/// (`y-8 ..= y+0xF`, 24 rows) and widened symmetrically in `x` by
/// `h = (w - 0x1E) >> 1`: `x+8-h ..= x+0x27+h`, so at the favoured 30-AP cost
/// the stamp is exactly its 32 texels. `0x1E` is the same cost zero point the
/// chip builder subtracts. The shift is `srl` on a 32-bit difference and the
/// result is stored as a halfword, so the low 16 bits are the arithmetic
/// half - a sub-30 cost narrows the stamp rather than wrapping it.
///
/// The arts-entry arm (phase `0x50`, `0x801D1D84`) calls it after the D-pad
/// glyph, one test per Rot limb on the acting member's `+0x16E`
/// (`0x801D1DA8..0x801D1E54`), with `w` the chip's cost out of
/// `ctx[+0x14 + seat]` (seat order Left, High, Low, Right, written by
/// `FUN_801D388C` case `9` at `0x801D3B3C`):
///
/// | bit | chip | anchor |
/// |---|---|---|
/// | `0x08` | Left | `(0xB3 - w/2, 0x42)` |
/// | `0x10` | Right | `(0xE5 + w/2, 0x42)` |
/// | `0x20` | High and Low | `(0xCC, 0x22)` and `(0xCC, 0x62)`, `w = 0x1E` |
///
/// PORT: FUN_801DBDDC
pub fn rot_stamp_on_arts_chip(x: i16, y: i16, w: u8) -> StripQuad {
    let h = ((i32::from(w) - 0x1E) >> 1) as i16;
    let x0 = x.wrapping_add(8).wrapping_sub(h);
    let x1 = x.wrapping_add(0x27).wrapping_add(h);
    let y0 = y.wrapping_sub(8);
    let y1 = y.wrapping_add(0x0F);
    StripQuad {
        tag: STRIP_OT_TAG,
        code_colour: STRIP_CODE_COLOUR,
        xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
        uv: [(0x50, 0x60), (0x6F, 0x60), (0x50, 0x77), (0x6F, 0x77)],
        clut: ROT_STAMP_CLUT,
        tpage: STRIP_TPAGE,
    }
}

/// The **Curse** plate over the command ring's Magic chip at `(x, y)`
/// (`FUN_801DBEC4`).
///
/// [`cross_out_mark`]'s shape and 1:1 `0x40 x 0x10` span, sampling texels
/// `(0x78, 0x60)..(0xB7, 0x6F)` of the `etim` page through CLUT `0x7700`: a
/// blue rounded plate lettered "Curse". The ring arm draws it at
/// `(0xF8, 0x42)` - the Magic chip's anchor - when the acting member's
/// `+0x16E & 0x1000` is set (`0x801D1330..0x801D1360`).
///
/// PORT: FUN_801DBEC4, overlay_battle_action_0898_801dbec4
pub fn curse_plate_on_chip(x: i16, y: i16) -> StripQuad {
    let x0 = x.wrapping_sub(8);
    let x1 = x.wrapping_add(0x37);
    let y0 = y.wrapping_sub(4);
    let y1 = y.wrapping_add(0x0B);
    StripQuad {
        tag: STRIP_OT_TAG,
        code_colour: STRIP_CODE_COLOUR,
        xy: [(x0, y0), (x1, y0), (x0, y1), (x1, y1)],
        uv: [(0x78, 0x60), (0xB7, 0x60), (0x78, 0x6F), (0xB7, 0x6F)],
        clut: CURSE_PLATE_CLUT,
        tpage: STRIP_TPAGE,
    }
}

/// CLUT the D-pad glyph samples (`0x7FC7` = VRAM `(112, 511)`).
pub const DPAD_GLYPH_CLUT: u16 = 0x7FC7;

/// Texture page the D-pad glyph samples (`0x1E`, the system-UI sheet).
pub const DPAD_GLYPH_TPAGE: u16 = 0x1E;

/// The two anchors the command flow hands [`dpad_glyph`]: the round prompt and
/// the commit confirm seat it at `(0x98, 0x58)` (`0x801D1030`, `0x801D10F8`,
/// `0x801D3028`), the command ring and both arts-entry arms at `(0xDC, 0x42)`
/// (`0x801D118C`, `0x801D16EC`, `0x801D1D84`).
pub const DPAD_ANCHOR_PROMPT: (i16, i16) = (0x98, 0x58);
/// See [`DPAD_ANCHOR_PROMPT`].
pub const DPAD_ANCHOR_RING: (i16, i16) = (0xDC, 0x42);

/// The D-pad glyph at the centre of a command cluster, anchored at `(x, y)`
/// (`FUN_801DB8F4`).
///
/// The chip marks' shape - the `ctx[+0x6CE]` early-out ([`strip_draws`]), tag
/// `0x09000000`, code `0x2C808080` - on the system-UI sheet instead of the
/// effect page: tpage `0x1E`, CLUT `0x7FC7`. The screen span is
/// `x ..= x+0xF` by `y-4 ..= y+0xB` against texels `0 ..= 0x10` by
/// `0x70 ..= 0x80`, so the sixteen-texel glyph is squeezed onto fifteen
/// pixels each way; the far corners carry `0x10` and `0x80`, one texel past
/// the inclusive span the cross-out mark uses.
///
/// PORT: FUN_801DB8F4
pub fn dpad_glyph(x: i16, y: i16) -> StripQuad {
    let x1 = x.wrapping_add(0x0F);
    let y0 = y.wrapping_sub(4);
    let y1 = y.wrapping_add(0x0B);
    StripQuad {
        tag: STRIP_OT_TAG,
        code_colour: STRIP_CODE_COLOUR,
        xy: [(x, y0), (x1, y0), (x, y1), (x1, y1)],
        uv: [(0x00, 0x70), (0x10, 0x70), (0x00, 0x80), (0x10, 0x80)],
        clut: DPAD_GLYPH_CLUT,
        tpage: DPAD_GLYPH_TPAGE,
    }
}

/// Which marks the command ring wears this frame. Retail's phase-`0x28` arm
/// runs four independent tests, every frame of the phase, before it reads
/// the pad (`0x801D12C0..0x801D1360`):
///
/// | field | test | emitter |
/// |---|---|---|
/// | `item_forbidden` | special word `& 0x100` | `FUN_801DBC30(0xCC, 0x22)` |
/// | `raseru_forbidden` | special word `& 0x200` | `FUN_801DBC30(0xF8, 0x42)` |
/// | `attack_rotted` | member `+0x16E & 0x38 == 0x38` | `FUN_801DBD04(0xA0, 0x42)` |
/// | `magic_cursed` | member `+0x16E & 0x1000` | `FUN_801DBEC4(0xF8, 0x42)` |
///
/// The last two are the arms the ring refuses with cue `0x23`.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RingMarks {
    /// The red X over the Item chip.
    pub item_forbidden: bool,
    /// The red X over the Ra-Seru (Magic) chip.
    pub raseru_forbidden: bool,
    /// The Rot stamp over the Attack chip.
    pub attack_rotted: bool,
    /// The Curse plate over the Magic chip.
    pub magic_cursed: bool,
}

/// Where the arts-entry arm stamps Rot this frame: one `(x, y, w)` argument
/// triple per [`rot_stamp_on_arts_chip`] call, in retail's call order, for an
/// acting member whose `+0x16E` word is `status` and whose chip costs are
/// `costs` in **seat order** (Left, High, Low, Right - `ctx[+0x14..+0x17]`).
///
/// `w/2` is `srl 1` of the unsigned cost byte (`0x801D1DC4` / `0x801D1E04`).
///
/// PORT: FUN_801D0748 (phase-`0x50` arm, the Rot stamps at `0x801D1DA8..0x801D1E54`)
pub fn arts_entry_rot_stamps(status: u16, costs: [u8; 4]) -> Vec<(i16, i16, u8)> {
    let mut out = Vec::new();
    if status & 0x08 != 0 {
        let w = costs[0];
        out.push((0xB3 - i16::from(w >> 1), 0x42, w));
    }
    if status & 0x10 != 0 {
        let w = costs[3];
        out.push((i16::from(w >> 1) + 0xE5, 0x42, w));
    }
    if status & 0x20 != 0 {
        out.push((0xCC, 0x22, 0x1E));
        out.push((0xCC, 0x62, 0x1E));
    }
    out
}

// ---------------------------------------------------------------------------
// FUN_801D84C0 - panel build + teardown
// ---------------------------------------------------------------------------

/// Per-party-size X anchors for the two positioned panels.
///
/// `(primary, secondary)`; `None` means retail writes nothing for that slot at
/// that party size, leaving whatever the previous build left behind. Party
/// sizes outside `1..=3` take no arm at all.
pub const fn panel_anchors(party_size: u8) -> Option<(i16, Option<i16>)> {
    match party_size {
        1 => Some((0x72, None)),
        2 => Some((0x3F, Some(0xA5))),
        3 => Some((0x0C, Some(0x72))),
        _ => None,
    }
}

/// Per-actor reset `FUN_801D84C0` applies to all three party slots before the
/// panels go up.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PartyActorReset {
    /// `+0x1DD` - target slot, forced to the first monster.
    pub target_slot: u8,
    /// `+0x1DE` - action category, forced to Martial Arts.
    pub category: u8,
}

/// The reset every party actor takes: target the first monster slot, category
/// back to Martial Arts. Unconditional - it is applied to all three pool slots
/// whether or not the party is that large.
pub const PARTY_RESET: PartyActorReset = PartyActorReset {
    target_slot: 3,
    category: 0,
};

/// Bias added to a participant id for the per-panel portrait cell
/// (`id + 0x32`, written to both bytes of the cell pair).
pub const PORTRAIT_BIAS: u8 = 0x32;

/// The portrait cell value for a participant id.
pub const fn portrait_cell(participant_id: u8) -> u8 {
    participant_id.wrapping_add(PORTRAIT_BIAS)
}

/// Which build arm `FUN_801D84C0` takes.
///
/// The discriminator is the **second** party slot's participant id
/// (`lbu 1(0x8007BD10)` at `0x801D8504`): zero takes the solo arm, which
/// opens every buffer with the first slot's display name; non-zero takes the
/// roster arm, which opens them with a fixed string carrying a `0xC1` name
/// escape instead.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum BuildArm {
    /// `DAT_8007BD11 == 0`.
    Solo,
    /// `DAT_8007BD11 != 0`.
    Roster,
}

/// Pick the build arm.
pub const fn build_arm(second_slot_id: u8) -> BuildArm {
    if second_slot_id == 0 {
        BuildArm::Solo
    } else {
        BuildArm::Roster
    }
}

/// The escape byte the roster arm locates in each buffer
/// (`FUN_8003CBF8(buffer, 0xC1, 1)` - `a1` is the byte searched for, not a
/// width). `0xC1` is the text engine's character-name escape; the arm writes
/// its operand, the byte after it, as `participant_id - 1`.
pub const NAME_ESCAPE: u8 = 0xC1;

/// The buffer order the roster arm patches in - not the declaration order:
/// the defeat buffer is patched last.
pub const MEASURE_ORDER: [usize; 4] = [0xA9, 0x159, 0x189, 0x129];

/// Which battle-end message a buffer holds.
///
/// The four buffers are the **battle-result messages**, not panel labels:
/// resolving the six pool strings the two arms copy and append
/// (`0x801F4C2C`, `0x801F4C38`, `0x801F4C78`, `0x801F4C94`, `0x801F4CAC`,
/// `0x801F4CC4` in the `0898` image) shows a victory line with its spoils
/// sentence, a defeat line, and an escape line in its two outcomes.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultMessage {
    /// `+0xA9` - the win and the spoils that follow it.
    Victory,
    /// `+0x129` - the party is beaten. The solo arm appends a suffix to the
    /// name (`0x801F4C94`); the roster arm copies one whole team string
    /// (`0x801F4C78`) instead.
    Defeated,
    /// `+0x159` - a successful escape.
    Escaped,
    /// `+0x189` - an escape that failed.
    EscapeFailed,
}

/// The four buffers, in [`LABEL_BUFFERS`] order, and what each holds.
pub const RESULT_BUFFERS: [(usize, ResultMessage); 4] = [
    (0xA9, ResultMessage::Victory),
    (0x129, ResultMessage::Defeated),
    (0x159, ResultMessage::Escaped),
    (0x189, ResultMessage::EscapeFailed),
];

/// Who a battle-result message names.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ResultSubject {
    /// The solo arm: the lead's display name, read straight out of its
    /// record through [`name_field_ptr`].
    Lead(u8),
    /// The roster arm: the fixed team string, whose `0xC1` escape operand is
    /// patched to the **lead's** index - every one of the four patches reads
    /// the first slot (`lbu -0x42f0(s2)` at `0x801D86B4` / `0x801D86DC` /
    /// `0x801D8704` / `0x801D8728`), so the team is named after the lead,
    /// never after the member in that seat. A win's results frame then
    /// re-points the victory buffer's operand at the pose actor
    /// (`0x8004F624..0x8004F658`, `legaia_engine_battle_hud`'s
    /// `battle_spoils_leader`).
    LeadsTeam { escape_operand: u8 },
}

impl Default for ResultSubject {
    /// A party of more than one - the roster arm, naming slot `1`'s team.
    fn default() -> Self {
        ResultSubject::LeadsTeam { escape_operand: 0 }
    }
}

/// Who the four battle-result messages name, for a party in panel order
/// (`DAT_8007BD10..`, an absent seat `0`).
///
/// This is the whole of the two build arms' decision; the text itself is the
/// pool's. The engine's post-battle report (`engine-ui::battle_spoils_windows`)
/// words its victory line from it, which is what makes a lone lead's win read
/// "<name> won the battle!" rather than naming a team of one.
///
/// PORT: FUN_801D84C0 (the two build arms, `0x801D8504..0x801D8734`)
pub const fn result_subject(slots: [u8; 3]) -> ResultSubject {
    let lead = slots[0];
    match build_arm(slots[1]) {
        BuildArm::Solo => ResultSubject::Lead(lead),
        BuildArm::Roster => ResultSubject::LeadsTeam {
            escape_operand: lead.wrapping_sub(1),
        },
    }
}

/// Screen element the results frame opens on a **win** (`FUN_801D8DE8(0x41, 0)`
/// at `0x8004F65C`). Its placement record's string word is the victory buffer
/// `ctx+0xA9` ([`PUBLISHED_BUFFERS`]).
pub const RESULT_WINDOW_ELEMENT: usize = 0x41;

/// Screen element the results frame opens on a **wipe** (`FUN_801D8DE8(0x42, 0)`
/// at `0x8004F900`). Its placement record's string word is the defeat buffer
/// `ctx+0x129`.
///
/// Records `0x41` and `0x42` are byte-identical on the disc: one framed window,
/// widget pair `(3, 3)` (the corner-framed window), content box `288 x 42` at
/// `(16, 160)` sliding in from `(16, 236)` - the spawner's default arm reads
/// both through the same post-switch tail (`0x801D91D4..0x801D93DC`). They
/// differ only in the buffer `FUN_801D84C0` publishes into each.
pub const DEFEAT_WINDOW_ELEMENT: usize = 0x42;

/// The battle-action overlay's link base (`VA - file offset`).
pub const OVERLAY_0898_LINK_BASE: u32 = 0x801C_E818;

/// The roster arm's whole defeat string (`addiu a1,a1,0x4c78` at `0x801D8644`,
/// copied into `ctx+0x129`). It opens with the [`NAME_ESCAPE`] pair.
pub const DEFEAT_TEAM_VA: u32 = 0x801F_4C78;

/// The solo arm's defeat suffix (`addiu a1,a1,0x4c94` at `0x801D8588`,
/// appended to the lead's name in `ctx+0x129`).
pub const DEFEAT_SOLO_SUFFIX_VA: u32 = 0x801F_4C94;

/// The roster arm's victory head (`0x801D8618` / `0x801D861C`, copied into
/// the victory buffer `ctx+0xA9`): the [`NAME_ESCAPE`] pair and the `'s
/// team` that follows the lead's name.
pub const VICTORY_TEAM_VA: u32 = 0x801F_4C2C;

/// The victory sentence both arms append to the buffer (`0x801D854C` on the
/// solo arm, `0x801D8630` on the roster arm): the rest of the opening line,
/// a `|` line break, and the report line the results frame draws its two
/// figures into by column.
pub const VICTORY_REPORT_VA: u32 = 0x801F_4C38;

/// The successful-escape sentence both arms append to the escaped buffer
/// `ctx+0x159` (`0x801D85C4` on the solo arm, after the lead's name;
/// `0x801D8668` on the roster arm, after the [`VICTORY_TEAM_VA`] head).
pub const ESCAPED_TAIL_VA: u32 = 0x801F_4CAC;

/// The failed-escape sentence both arms append to the could-not-escape
/// buffer `ctx+0x189` (`0x801D8600` solo, `0x801D868C` roster).
pub const ESCAPE_FAILED_TAIL_VA: u32 = 0x801F_4CC4;

/// One site in PROT 0898 that forms each result-window string's address
/// (`legaia_overlay_images::string_refs`), by retail VA: the `lui` /
/// `addiu` pair of the build arm that copies it. A string a language pack
/// moved is read where its site now points. Coordinates from the
/// translation pipeline's reference scan of the retail image.
pub const RESULT_TEXT_REFS: [(u32, legaia_overlay_images::string_refs::StrRef); 6] = {
    use legaia_overlay_images::string_refs::StrRef::Pair;
    [
        (
            VICTORY_TEAM_VA,
            Pair {
                lui: 0x801D_8618,
                lo: 0x801D_861C,
            },
        ),
        (
            VICTORY_REPORT_VA,
            Pair {
                lui: 0x801D_8544,
                lo: 0x801D_854C,
            },
        ),
        (
            DEFEAT_TEAM_VA,
            Pair {
                lui: 0x801D_863C,
                lo: 0x801D_8644,
            },
        ),
        (
            DEFEAT_SOLO_SUFFIX_VA,
            Pair {
                lui: 0x801D_8580,
                lo: 0x801D_8588,
            },
        ),
        (
            ESCAPED_TAIL_VA,
            Pair {
                lui: 0x801D_85BC,
                lo: 0x801D_85C4,
            },
        ),
        (
            ESCAPE_FAILED_TAIL_VA,
            Pair {
                lui: 0x801D_85F8,
                lo: 0x801D_8600,
            },
        ),
    ]
};

/// The roster arm's sites for the two escape sentences (`0x801D8660` /
/// `0x801D8668`, `0x801D8684` / `0x801D868C`). The PAL battle overlays
/// re-lay the solo arm, so its sites in [`RESULT_TEXT_REFS`] have no
/// counterpart in a mapped PAL image (Spanish `0x801D9464..0x801D95E0`
/// against NA `0x801D8540..0x801D8610`); the roster arm keeps the NA layout
/// and forms the same two addresses (Spanish `0x801D9630..0x801D9638`,
/// `0x801D9654..0x801D965C`).
pub const ESCAPE_ROSTER_REFS: [(u32, legaia_overlay_images::string_refs::StrRef); 2] = {
    use legaia_overlay_images::string_refs::StrRef::Pair;
    [
        (
            ESCAPED_TAIL_VA,
            Pair {
                lui: 0x801D_8660,
                lo: 0x801D_8668,
            },
        ),
        (
            ESCAPE_FAILED_TAIL_VA,
            Pair {
                lui: 0x801D_8684,
                lo: 0x801D_868C,
            },
        ),
    ]
};

/// The sentence a monster's flight appends to its own name
/// (`FUN_8003CAC4` at `0x801E78F4`, into the buffer `ctx+0x1B9` the takedown
/// `FUN_801E7824` points record `0x43` at).
pub const MONSTER_FLED_TAIL_VA: u32 = 0x801F_6860;

/// The takedown's one site for [`MONSTER_FLED_TAIL_VA`].
pub const MONSTER_FLED_REFS: [(u32, legaia_overlay_images::string_refs::StrRef); 1] = [(
    MONSTER_FLED_TAIL_VA,
    legaia_overlay_images::string_refs::StrRef::Pair {
        lui: 0x801E_78E8,
        lo: 0x801E_78F0,
    },
)];

/// One result-window string out of a PROT 0898 image: read where its site
/// points ([`RESULT_TEXT_REFS`]), up to its NUL, at most 96 bytes.
fn result_string(overlay_0898: &[u8], retail_va: u32) -> Option<&[u8]> {
    result_string_in(&RESULT_TEXT_REFS, overlay_0898, retail_va)
}

/// An escape sentence: where the solo arm's site points, else where the
/// roster arm's does ([`ESCAPE_ROSTER_REFS`]). An empty read counts as
/// none.
fn escape_string(overlay_0898: &[u8], retail_va: u32) -> Option<&[u8]> {
    result_string(overlay_0898, retail_va)
        .filter(|s| !s.is_empty())
        .or_else(|| result_string_in(&ESCAPE_ROSTER_REFS, overlay_0898, retail_va))
}

fn result_string_in<'a>(
    refs: &[(u32, legaia_overlay_images::string_refs::StrRef)],
    overlay_0898: &'a [u8],
    retail_va: u32,
) -> Option<&'a [u8]> {
    const MAX_LEN: usize = 96;
    let va = legaia_overlay_images::string_refs::resolve(
        refs,
        overlay_0898,
        OVERLAY_0898_LINK_BASE,
        retail_va,
    );
    let off = va.checked_sub(OVERLAY_0898_LINK_BASE)? as usize;
    let tail = overlay_0898.get(off..)?;
    let end = tail.iter().take(MAX_LEN).position(|&b| b == 0)?;
    Some(&tail[..end])
}

/// A byte the string primitive draws as one glyph: printable ASCII or a high
/// cell (an accent a language pack's accent font draws), never a two-byte
/// token's lead.
fn is_glyph(b: u8) -> bool {
    (0x20..0x7F).contains(&b) || (0x80..0xC0).contains(&b) || (0xD0..0xFF).contains(&b)
}

/// A roster-arm string split at its `0xC1 <id>` name escape: what comes
/// ahead of the name and what follows it. The NA strings open with the
/// escape (`<name>'s team`); a PAL one can put words first (the French
/// `L'<e>quipe de <name>`), so the name's place is wherever the escape is.
fn split_at_name(team: &[u8]) -> Option<(&[u8], &[u8])> {
    let at = team.iter().position(|&b| b == NAME_ESCAPE)?;
    Some((&team[..at], team.get(at + 2..)?))
}

/// The victory pair by content, for an image whose build routine the map
/// does not align with the NA one (the Spanish overlay's differs around
/// these strings): the roster head - a short string holding a `0xC1 <id>`
/// escape - directly ahead of a sentence with one `|` break and, past it,
/// a run of blanks a figure is drawn over.
fn scan_victory_strings(overlay: &[u8]) -> Option<(&[u8], &[u8])> {
    let mut at = 0;
    while let Some(hit) = overlay[at..].iter().position(|&b| b == NAME_ESCAPE) {
        let esc = at + hit;
        at = esc + 1;
        // The head: back to the NUL ahead of it, on to its own NUL.
        let start = overlay[..esc]
            .iter()
            .rposition(|&b| b == 0)
            .map_or(0, |p| p + 1);
        let Some(len) = overlay[esc + 2..].iter().take(24).position(|&b| b == 0) else {
            continue;
        };
        let team_end = esc + 2 + len;
        if esc - start > 24 {
            continue;
        }
        // The sentence: the next string, past the padding NULs.
        let Some(pad) = overlay[team_end..].iter().take(8).position(|&b| b != 0) else {
            continue;
        };
        let s0 = team_end + pad;
        let Some(slen) = overlay[s0..].iter().take(96).position(|&b| b == 0) else {
            continue;
        };
        let sentence = &overlay[s0..s0 + slen];
        let Some(bar) = sentence.iter().position(|&b| b == b'|') else {
            continue;
        };
        let report = &sentence[bar + 1..];
        if report.windows(5).any(|w| w == b"     ") && !report.contains(&b'|') {
            return Some((&overlay[start..team_end], sentence));
        }
    }
    None
}

/// The inverted marks (`¿` `0xA8`, `¡` `0xAD`) a roster head opens with:
/// the mark the Spanish solo arm copies ahead of the lead's name.
fn opening_mark(team_head: &str) -> String {
    team_head
        .chars()
        .take_while(|&c| matches!(u32::from(c), 0xA8 | 0xAD))
        .collect()
}

/// Bytes as the Latin-1 `String` the hosts hand back to the font byte for
/// byte.
fn latin1(b: &[u8]) -> String {
    b.iter().map(|&c| char::from(c)).collect()
}

/// The defeat message's two disc pieces, read off the caller's PROT 0898
/// image. No bytes of the text are carried here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct DefeatText {
    /// What the solo arm appends to the lead's name.
    pub solo_suffix: String,
    /// The roster arm's string after its `0xC1 <id>` name escape.
    pub team_tail: String,
    /// The roster arm's string ahead of the escape: empty on the NA disc.
    pub team_head: String,
}

impl DefeatText {
    /// Read both pieces. `None` when either leaves the image, runs past a
    /// short string, carries a byte that is not a glyph outside the name
    /// escape, or the team string does not open with the escape - the shapes
    /// of a wrong entry or a wrong base.
    pub fn parse(overlay_0898: &[u8]) -> Option<Self> {
        let glyphs = |b: &[u8]| b.iter().all(|&c| is_glyph(c));
        let solo = result_string(overlay_0898, DEFEAT_SOLO_SUFFIX_VA)?;
        let team = result_string(overlay_0898, DEFEAT_TEAM_VA)?;
        let (head, tail) = split_at_name(team)?;
        if !glyphs(solo) || !glyphs(head) || !glyphs(tail) || (head.is_empty() && tail.is_empty()) {
            return None;
        }
        Some(Self {
            solo_suffix: latin1(solo),
            team_tail: latin1(tail),
            team_head: latin1(head),
        })
    }

    /// The line the defeat window shows for `subject`, with `lead_name` the
    /// display name of the character the line names. Both arms name the lead:
    /// the solo arm copies its name, and the roster arm patches the escape
    /// operand to the lead's index (`0x801D8724..0x801D8734`). Nothing on the
    /// loss arm re-points it - `FUN_8004E568`'s `ctx+0xAA` store is on the win
    /// arm only (`0x8004F658`).
    pub fn compose(&self, subject: ResultSubject, lead_name: &str) -> String {
        match subject {
            ResultSubject::Lead(_) => format!("{lead_name}{}", self.solo_suffix),
            ResultSubject::LeadsTeam { .. } => {
                format!("{}{lead_name}{}", self.team_head, self.team_tail)
            }
        }
    }
}

/// The run band's two outcome lines' disc pieces, read off the caller's PROT
/// 0898 image. No bytes of the text are carried here.
///
/// `FUN_801D84C0` builds both buffers at battle start the way it builds the
/// defeat line: the solo arm copies the lead's name and appends the sentence,
/// the roster arm copies the [`VICTORY_TEAM_VA`] head (`0xC1 <id>` plus the
/// team suffix) and appends it, then patches the escape operand to the lead
/// (`0x801D86E8` / `0x801D8710`). The escape roll `FUN_801E791C` points
/// record `0x43`'s content word `0x8007726C` at one of the two
/// (`0x801E7B38` failed, `0x801E7B84` escaped) and the run band's `0x64` arm
/// raises the record.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct EscapeText {
    /// The roster arm's head after its `0xC1 <id>` name escape.
    pub team_tail: String,
    /// The roster arm's head ahead of the escape: empty on the NA disc.
    pub team_head: String,
    /// The successful-escape sentence (`ctx+0x159`'s tail).
    pub escaped: String,
    /// The failed-escape sentence (`ctx+0x189`'s tail).
    pub failed: String,
    /// A fleeing monster's sentence, behind its name
    /// ([`MONSTER_FLED_TAIL_VA`]); empty when the image does not resolve it.
    pub monster_fled: String,
}

impl EscapeText {
    /// Read the three pieces. `None` under the shapes [`DefeatText::parse`]
    /// refuses.
    pub fn parse(overlay_0898: &[u8]) -> Option<Self> {
        let glyphs = |b: &[u8]| b.iter().all(|&c| is_glyph(c));
        let team = result_string(overlay_0898, VICTORY_TEAM_VA)?;
        let escaped = escape_string(overlay_0898, ESCAPED_TAIL_VA)?;
        let failed = escape_string(overlay_0898, ESCAPE_FAILED_TAIL_VA)?;
        let (head, tail) = split_at_name(team)?;
        if !glyphs(head)
            || !glyphs(tail)
            || !glyphs(escaped)
            || !glyphs(failed)
            || escaped.is_empty()
            || failed.is_empty()
        {
            return None;
        }
        Some(Self {
            team_tail: latin1(tail),
            team_head: latin1(head),
            escaped: latin1(escaped),
            failed: latin1(failed),
            monster_fled: result_string_in(&MONSTER_FLED_REFS, overlay_0898, MONSTER_FLED_TAIL_VA)
                .filter(|s| glyphs(s))
                .map(latin1)
                .unwrap_or_default(),
        })
    }

    /// The line record `0x43` shows for `subject`: the lead's name (and the
    /// team suffix on the roster arm), then the escaped or the failed
    /// sentence. Nothing re-points the escape buffers' operand, so the line
    /// names the lead whoever ran.
    ///
    /// The Spanish solo arm copies a one-byte `¡` string ahead of the name
    /// for the failed line (`0x801D9590..0x801D95C4`) and not for the escaped
    /// one (`0x801D9554..0x801D9588`), the same mark its roster head opens
    /// with; the NA heads open with none.
    pub fn compose(&self, subject: ResultSubject, lead_name: &str, escaped: bool) -> String {
        let tail = if escaped { &self.escaped } else { &self.failed };
        match subject {
            ResultSubject::Lead(_) if escaped => format!("{lead_name}{tail}"),
            ResultSubject::Lead(_) => {
                format!("{}{lead_name}{tail}", opening_mark(&self.team_head))
            }
            ResultSubject::LeadsTeam { .. } => {
                format!("{}{lead_name}{}{tail}", self.team_head, self.team_tail)
            }
        }
    }
}

/// The victory report's disc pieces, read off the caller's PROT 0898 image:
/// the roster arm's `'s team` and the sentence both arms append. No bytes of
/// the text are carried here.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct VictoryText {
    /// The roster arm's head after its `0xC1 <id>` name escape.
    pub team_tail: String,
    /// The roster arm's head ahead of the escape: empty on the NA disc.
    pub team_head: String,
    /// The appended sentence up to its `|` line break: the rest of the
    /// opening line.
    pub opening_tail: String,
    /// The report line after the `|`: its words and the blank runs the two
    /// figures' number records are drawn over.
    pub report: String,
}

impl VictoryText {
    /// Read both pieces. `None` under the shapes [`DefeatText::parse`]
    /// refuses, or when the sentence has no `|` line break.
    pub fn parse(overlay_0898: &[u8]) -> Option<Self> {
        Self::parse_at_sites(overlay_0898).or_else(|| {
            let (team, sentence) = scan_victory_strings(overlay_0898)?;
            Self::from_strings(team, sentence)
        })
    }

    /// The two strings where the routine's own sites point.
    fn parse_at_sites(overlay_0898: &[u8]) -> Option<Self> {
        Self::from_strings(
            result_string(overlay_0898, VICTORY_TEAM_VA)?,
            result_string(overlay_0898, VICTORY_REPORT_VA)?,
        )
    }

    fn from_strings(team: &[u8], sentence: &[u8]) -> Option<Self> {
        let glyphs = |b: &[u8]| b.iter().all(|&c| is_glyph(c));
        let (head, tail) = split_at_name(team)?;
        let bar = sentence.iter().position(|&b| b == b'|')?;
        let (opening, report) = (&sentence[..bar], &sentence[bar + 1..]);
        if !glyphs(head)
            || !glyphs(tail)
            || !glyphs(opening)
            || !glyphs(report)
            || report.is_empty()
        {
            return None;
        }
        Some(Self {
            team_tail: latin1(tail),
            team_head: latin1(head),
            opening_tail: latin1(opening),
            report: latin1(report),
        })
    }

    /// The opening line for `subject`: the lead's name, the roster arm's
    /// `'s team` when the line names the lead's team, then the sentence's
    /// first line.
    pub fn opening(&self, subject: ResultSubject, lead_name: &str) -> String {
        match subject {
            // The Spanish solo arm copies a one-byte `¡` string (the
            // roster head's opening mark) ahead of the name
            // (`0x801D94C0..0x801D94D0`, then the name and the sentence),
            // so the lone lead's line opens with it too.
            ResultSubject::Lead(_) => {
                format!(
                    "{}{lead_name}{}",
                    opening_mark(&self.team_head),
                    self.opening_tail
                )
            }
            ResultSubject::LeadsTeam { .. } => {
                format!(
                    "{}{lead_name}{}{}",
                    self.team_head, self.team_tail, self.opening_tail
                )
            }
        }
    }

    /// The report line's words, split at the blank runs the two figures sit
    /// in (`Gained` / `Experience and` / `G.` on retail): a run of two or
    /// more spaces ends a word group, a single space stays inside it.
    pub fn report_runs(&self) -> Vec<String> {
        let mut runs = Vec::new();
        let mut cur = String::new();
        let mut spaces = 0usize;
        for c in self.report.chars() {
            if c == ' ' {
                spaces += 1;
                continue;
            }
            if spaces >= 2 && !cur.is_empty() {
                runs.push(std::mem::take(&mut cur));
            } else if !cur.is_empty() {
                cur.extend(std::iter::repeat_n(' ', spaces));
            }
            spaces = 0;
            cur.push(c);
        }
        if !cur.is_empty() {
            runs.push(cur);
        }
        runs
    }
}

#[cfg(test)]
mod tests;
