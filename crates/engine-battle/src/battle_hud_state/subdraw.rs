//! The battle HUD's retail sub-draw step table walk.

// ---------------------------------------------------------------------------
// The sub-draw script table - retail's own per-step element lists
// ---------------------------------------------------------------------------

/// VA of `PTR_DAT_801F4D34`, the per-step sub-draw script pointer table in
/// the battle overlay (PROT 0898) that `FUN_801D388C(step)` indexes.
pub const SUBDRAW_PTR_TABLE_VA: u32 = 0x801F_4D34;

/// Steps the table holds - `FUN_801D388C`'s `sltiu v0,s8,0x32` bound.
pub const SUBDRAW_STEP_COUNT: usize = 0x32;

/// The `FUN_801D388C` steps the predicates above encode, by the menu-SM
/// transition that runs them (`ghidra/scripts/funcs/overlay_0898_801d0748.txt`).
pub mod subdraw_steps {
    /// `0x14` round start -> `0x1E` round prompt (`0x801D0EE4`).
    pub const ROUND_PROMPT: usize = 0x00;
    /// `0x1E` confirm -> `0x28` ring (`0x801D109C`).
    pub const RING: usize = 0x01;
    /// `0x28` -> `0x3C` item window (`0x801D13F0`).
    pub const ITEM_WINDOW: usize = 0x05;
    /// `0x28` -> `0x46` magic window (`0x801D14C8`).
    pub const MAGIC_WINDOW: usize = 0x07;
    /// `0x28` -> `0x50` arts command entry (`0x801D1658`).
    pub const ARTS_INPUT: usize = 0x09;
    /// `0x3C` -> `0x5B` item one-enemy target step (`li a0,0x12`, `jal` at
    /// `0x801D1958`). The one-ally raise `0x64` passes `0x16`
    /// (`0x801D19C4`, the shared `jal` at `0x801D2D1C` with `a1 = 2`).
    pub const ITEM_TARGET_OPEN: usize = 0x12;
    /// `0x64` cursor move: the bar re-pointed at the pointed member
    /// (`0x801D2D1C`).
    pub const ITEM_TARGET_CURSOR: usize = 0x18;
    /// `0x46` -> `0x65` magic one-ally target step (`li a0,0x1b` at
    /// `0x801D1D38`, the shared `jal` at `0x801D2D1C` with `a1 = 1`).
    /// `0x801D2B74` passes `0x1C`: the `0x65` cancel back to the window.
    pub const MAGIC_TARGET: usize = 0x1B;
    /// `0x28` -> `0x6E` all members committed (`0x801D16D8`).
    pub const ALL_COMMITTED: usize = 0x23;
    /// `0x78` Auto -> `0x5A` target cursor (`0x801D179C`).
    pub const TARGET_CURSOR: usize = 0x2D;
    /// `0x28` Attack -> `0x78` attack-mode prompt (option `Select`): the
    /// `li v0,0x78` at `0x801D1604` jumps to the shared `jal 0x801d388c` at
    /// `0x801D31D8` with `a0 = 0x2A` in the delay slot. Its script opens the
    /// `Auto` / `Command` chips (records `0x55` / `0x54`) and snaps the bar and
    /// the plate (`7/3`, `0x52/3`).
    pub const ATTACK_MODE: usize = 0x2A;
    /// `0x28` Attack -> `0x5A` target cursor under the `Automatic` option,
    /// skipping the prompt (`li a0,0x30` at `0x801D1614`, `jal` at
    /// `0x801D161C`, `0x5A` stored in its delay slot). An earlier label here
    /// called this step the attack-mode prompt; the `0x5A` store and its
    /// target plaque (`0x29/0`) say otherwise.
    pub const AUTOMATIC_TARGET: usize = 0x30;
}

/// Screen-element placement records (`0x80076C10 + id * 0x18`) the battle
/// HUD's surfaces live in - the `elem_id` `FUN_801D8DE8` takes.
pub mod placement_record {
    /// The `Begin` chip on its way to the breadcrumb tab seat `(16, 14)`.
    pub const BEGIN_TAB: u8 = 0x01;
    /// The first member's roster panel; 78 / 79 are the second / third.
    pub const PANEL: [u8; 3] = [0x06, 0x4E, 0x4F];
    /// The full-width active-actor bar.
    pub const BAR: u8 = 0x07;
    /// The ring's element (magic) chip.
    pub const MAGIC_CHIP: u8 = 0x0A;
    /// The AP bar the arts-entry screen and the Spirit action raise.
    pub const AP_BAR: u8 = 0x0F;
    /// The plaque behind the `Begin` tab, at `(68, 14)`.
    pub const PLAQUE_BEHIND_TAB: u8 = 0x1A;
    /// The plaque on its action seat `(16, 14)`.
    pub const PLAQUE: u8 = 0x44;
    /// The move-name label (77 is its twin).
    pub const MOVE_NAME: u8 = 0x4C;
    /// The combo counter cluster's anchor.
    pub const COMBO: u8 = 0x50;
    /// The bottom-right target plaque.
    pub const TARGET_PLAQUE: u8 = 0x51;
    /// The ring's AP plate.
    pub const AP_PLATE: u8 = 0x52;
}

/// One decoded sub-draw step: `[count][anim][panel]` + `count` x
/// `(record, mode)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubdrawStep {
    /// `1` / `3` hard-reset the handle list before the pairs run
    /// (`FUN_801D99BC`), `2` tears the sprites down (`FUN_801D9AE8`), `0`
    /// leaves the list alone.
    pub anim: u8,
    /// The `ctx[+0x275]` panel id the step installs (how many leading
    /// pairs bind to the direction slots).
    pub panel: u8,
    /// `(placement record, mode)` in run order.
    pub pairs: Vec<(u8, u8)>,
}

impl SubdrawStep {
    /// The mode `record` is opened with in this step, or `None` when the
    /// step does not touch it.
    pub fn mode_of(&self, record: u8) -> Option<u8> {
        self.pairs
            .iter()
            .find(|(r, _)| *r == record)
            .map(|(_, m)| *m)
    }

    /// Does the step leave `record` on screen? Mode bit 0 clear spawns the
    /// element at its seat A and glides it to seat B - the on-screen seat
    /// for every battle-HUD record listed in [`placement_record`] - while
    /// bit 0 set does the reverse. Bit 1 only suppresses the glide.
    pub fn shows(&self, record: u8) -> bool {
        self.mode_of(record).is_some_and(|m| m & 1 == 0)
    }
}

/// Decode step `step` of the sub-draw table out of a **loaded** battle
/// overlay image (`legaia_overlay_images::static_overlay::as_loaded`, so `image[0]`
/// is `base_va`). `None` when the table or the record falls outside the
/// image.
pub fn subdraw_step(image: &[u8], base_va: u32, step: usize) -> Option<SubdrawStep> {
    if step >= SUBDRAW_STEP_COUNT {
        return None;
    }
    let at = |va: u32| -> Option<usize> { va.checked_sub(base_va).map(|o| o as usize) };
    let slot = at(SUBDRAW_PTR_TABLE_VA)? + step * 4;
    let ptr = u32::from_le_bytes(image.get(slot..slot + 4)?.try_into().ok()?);
    let rec = at(ptr)?;
    let head = image.get(rec..rec + 3)?;
    let count = usize::from(head[0]);
    let body = image.get(rec + 3..rec + 3 + count * 2)?;
    Some(SubdrawStep {
        anim: head[1],
        panel: head[2],
        pairs: body
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| (c[0], c[1]))
            .collect(),
    })
}

// ---------------------------------------------------------------------------
// The table itself, and the glide each pair runs
// ---------------------------------------------------------------------------

/// One step of [`SUBDRAW_TABLE`]: `(anim, panel, pairs)`.
pub type SubdrawRow = (u8, u8, &'static [(u8, u8)]);

/// One record of [`PLACEMENT_SEATS`]: `(record, seat A, seat B)`.
pub type SeatRow = (u8, (i16, i16), (i16, i16));

/// Every step of `PTR_DAT_801F4D34` as `(anim, panel, pairs)`, indexed by
/// step: the same bytes [`subdraw_step`] decodes off a loaded overlay,
/// pinned against the disc by `engine-scene`'s `battle_hud_subdraw_disc`
/// test. A pair is `(placement record, mode)`.
#[rustfmt::skip]
pub const SUBDRAW_TABLE: [SubdrawRow; SUBDRAW_STEP_COUNT] = [
    (1, 2, &[(0x00, 0), (0x03, 0), (0x06, 0), (0x4E, 0), (0x4F, 0)]),
    (1, 4, &[(0x09, 0), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 0), (0x05, 0), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x07, 0), (0x1A, 0), (0x52, 0)]),
    (1, 2, &[(0x01, 1), (0x05, 1), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x07, 1), (0x08, 1), (0x09, 1), (0x0A, 1), (0x0B, 1), (0x1A, 1), (0x52, 1)]),
    (1, 2, &[(0x10, 0), (0x13, 0), (0x02, 0), (0x04, 0), (0x06, 1), (0x4E, 1), (0x4F, 1)]),
    (1, 2, &[(0x02, 1), (0x04, 1), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x11, 0), (0x15, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x07, 1), (0x09, 1), (0x0A, 1), (0x0B, 1), (0x0C, 0), (0x16, 0), (0x17, 0), (0x1A, 3), (0x52, 1)]),
    (1, 4, &[(0x09, 0), (0x0A, 0), (0x0C, 1), (0x0B, 0), (0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x07, 0), (0x16, 1), (0x17, 1), (0x1A, 3), (0x52, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x07, 1), (0x08, 1), (0x09, 1), (0x0B, 1), (0x0E, 0), (0x18, 0), (0x19, 0), (0x1A, 3), (0x1F, 0), (0x64, 0), (0x52, 1)]),
    (1, 4, &[(0x09, 0), (0x0E, 1), (0x08, 0), (0x0B, 0), (0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x07, 0), (0x18, 1), (0x19, 1), (0x1A, 3), (0x1F, 1), (0x64, 1), (0x52, 0)]),
    (1, 0, &[(0x01, 3), (0x07, 1), (0x08, 1), (0x0A, 1), (0x0B, 1), (0x0D, 0), (0x0F, 0), (0x1A, 3), (0x1B, 0), (0x1C, 0), (0x1D, 0), (0x1E, 0), (0x52, 3)]),
    (1, 4, &[(0x0D, 1), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 0), (0x0F, 1), (0x1A, 3), (0x1B, 1), (0x1C, 1), (0x1D, 1), (0x1E, 1), (0x52, 3)]),
    (0, 0, &[]),
    (2, 0, &[(0x01, 3), (0x0D, 3), (0x0F, 3), (0x1A, 3), (0x1B, 1), (0x1C, 1), (0x1D, 1), (0x1E, 1), (0x29, 0), (0x52, 1)]),
    (1, 0, &[(0x01, 3), (0x0D, 3), (0x1A, 3), (0x29, 0), (0x2A, 0)]),
    (1, 4, &[(0x09, 0), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 0), (0x1A, 0), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x52, 0)]),
    (1, 0, &[(0x01, 3), (0x0D, 3), (0x0F, 3), (0x1A, 3), (0x1B, 0), (0x1C, 0), (0x1D, 0), (0x1E, 0), (0x29, 1), (0x52, 0)]),
    (0, 4, &[(0x09, 3), (0x0A, 0), (0x08, 3), (0x0B, 3), (0x01, 3), (0x07, 0), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x34, 1), (0x52, 0), (0x53, 1), (0x58, 1)]),
    (1, 4, &[(0x09, 3), (0x0A, 0), (0x08, 3), (0x0B, 0), (0x01, 3), (0x07, 0), (0x1A, 0), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x34, 1), (0x52, 0), (0x53, 1), (0x58, 1)]),
    (1, 0, &[(0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x16, 1), (0x17, 1), (0x1A, 3), (0x29, 0), (0x33, 0), (0x3B, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x16, 0), (0x17, 0), (0x1A, 3), (0x29, 1), (0x33, 1), (0x3C, 0)]),
    (1, 0, &[(0x01, 3), (0x1A, 3), (0x29, 0), (0x2A, 0), (0x3B, 3)]),
    (1, 4, &[(0x09, 0), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 0), (0x1A, 0), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x52, 0)]),
    (1, 0, &[(0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x07, 0), (0x16, 1), (0x17, 1), (0x1A, 3), (0x29, 0), (0x33, 0), (0x3B, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x07, 1), (0x16, 0), (0x17, 0), (0x1A, 3), (0x29, 1), (0x33, 1), (0x3C, 0)]),
    (1, 0, &[(0x01, 3), (0x07, 0), (0x1A, 3), (0x29, 0), (0x2A, 0), (0x34, 1), (0x3B, 3)]),
    (1, 0, &[(0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x18, 1), (0x19, 1), (0x1A, 3), (0x1F, 1), (0x64, 1), (0x29, 0), (0x32, 0), (0x3B, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x18, 0), (0x19, 0), (0x1A, 3), (0x1F, 0), (0x64, 0), (0x29, 1), (0x32, 1), (0x3C, 0)]),
    (1, 0, &[(0x01, 3), (0x06, 1), (0x4E, 1), (0x4F, 1), (0x07, 0), (0x18, 1), (0x19, 1), (0x1A, 3), (0x1F, 1), (0x64, 1), (0x29, 0), (0x32, 0), (0x3B, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x07, 1), (0x18, 0), (0x19, 0), (0x1A, 3), (0x1F, 0), (0x64, 0), (0x29, 1), (0x32, 1), (0x3C, 0)]),
    (1, 0, &[(0x01, 3), (0x06, 3), (0x4E, 3), (0x4F, 3), (0x16, 1), (0x17, 1), (0x1A, 3), (0x29, 0), (0x33, 0), (0x3B, 0)]),
    (3, 0, &[(0x01, 3), (0x06, 3), (0x4E, 3), (0x4F, 3), (0x16, 0), (0x17, 0), (0x1A, 3), (0x29, 1), (0x33, 1), (0x3C, 0)]),
    (1, 0, &[(0x01, 3), (0x06, 3), (0x4E, 3), (0x4F, 3), (0x18, 1), (0x19, 1), (0x1A, 3), (0x1F, 1), (0x64, 1), (0x29, 0), (0x32, 0), (0x3B, 0)]),
    (1, 2, &[(0x10, 0), (0x13, 0), (0x01, 3), (0x2B, 0), (0x2C, 0), (0x2D, 0)]),
    (1, 4, &[(0x09, 0), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 0), (0x11, 0), (0x15, 0), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x52, 0)]),
    (1, 2, &[(0x10, 0), (0x13, 0), (0x01, 3), (0x2B, 0), (0x2C, 0), (0x2D, 0)]),
    (1, 2, &[(0x10, 0), (0x13, 0), (0x01, 3), (0x08, 1), (0x09, 1), (0x0A, 1), (0x2B, 0), (0x2C, 0), (0x2D, 0), (0x34, 1), (0x52, 1)]),
    (1, 0, &[(0x12, 0), (0x14, 0), (0x2B, 1), (0x2C, 1), (0x2D, 1), (0x3F, 0)]),
    (1, 0, &[(0x12, 0), (0x14, 0), (0x40, 0)]),
    (1, 0, &[(0x01, 3), (0x0D, 3), (0x0F, 3), (0x1A, 3), (0x1B, 3), (0x1C, 3), (0x1D, 3), (0x1E, 3), (0x52, 3)]),
    (1, 2, &[(0x10, 0), (0x13, 0), (0x01, 0), (0x05, 0), (0x06, 1), (0x4E, 1), (0x4F, 1)]),
    (1, 2, &[(0x01, 1), (0x05, 1), (0x06, 0), (0x4E, 0), (0x4F, 0), (0x11, 0), (0x15, 0)]),
    (1, 0, &[(0x12, 0), (0x14, 0), (0x3F, 0)]),
    (1, 2, &[(0x55, 0), (0x54, 0), (0x01, 3), (0x07, 3), (0x08, 1), (0x0A, 1), (0x0B, 1), (0x0D, 0), (0x1A, 3), (0x52, 3)]),
    (1, 4, &[(0x0D, 1), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 3), (0x1A, 3), (0x52, 3), (0x54, 1), (0x55, 1)]),
    (1, 0, &[(0x01, 3), (0x07, 1), (0x0D, 3), (0x0F, 0), (0x1A, 3), (0x1B, 0), (0x1C, 0), (0x1D, 0), (0x1E, 0), (0x52, 3), (0x55, 1), (0x56, 1)]),
    (1, 0, &[(0x01, 3), (0x07, 1), (0x0D, 3), (0x1A, 3), (0x29, 0), (0x52, 1), (0x54, 1), (0x57, 1)]),
    (1, 2, &[(0x55, 0), (0x54, 0), (0x01, 3), (0x07, 0), (0x0D, 3), (0x1A, 3), (0x29, 1), (0x52, 0)]),
    (1, 2, &[(0x55, 0), (0x54, 0), (0x01, 3), (0x07, 0), (0x0D, 3), (0x0F, 1), (0x1A, 3), (0x1B, 1), (0x1C, 1), (0x1D, 1), (0x1E, 1), (0x52, 3)]),
    (1, 0, &[(0x01, 3), (0x07, 1), (0x08, 1), (0x0A, 1), (0x0B, 1), (0x0D, 0), (0x1A, 3), (0x29, 0), (0x52, 1)]),
    (1, 4, &[(0x0D, 1), (0x0A, 0), (0x08, 0), (0x0B, 0), (0x01, 3), (0x07, 0), (0x1A, 3), (0x29, 1), (0x52, 0)]),
];

/// The two seats of every placement record the table names, as the SCUS
/// image initialises them (`0x80076C10 + id * 0x18`: seat A `+0x02/+0x04`,
/// seat B `+0x0A/+0x0C`), sorted by record. A few step cases re-seat a
/// record before the shared tail spawns it (the arts chips by their cost,
/// the breadcrumb chips `0x0C` / `0x0E` after the plaque's name), so the
/// draw of those records takes its own seat and only the glide's progress
/// from here.
#[rustfmt::skip]
pub const PLACEMENT_SEATS: &[SeatRow] = &[
    (0x00, (142, 88), (104, 88)),
    (0x01, (104, 88), (16, 14)),
    (0x02, (104, 88), (-44, 88)),
    (0x03, (142, 88), (180, 88)),
    (0x04, (180, 88), (16, 14)),
    (0x05, (180, 88), (328, 88)),
    (0x06, (11, 236), (11, 170)),
    (0x07, (16, 236), (16, 194)),
    (0x08, (372, 34), (204, 34)),
    (0x09, (328, 66), (160, 66)),
    (0x0A, (416, 66), (248, 66)),
    (0x0B, (372, 98), (204, 98)),
    (0x0C, (204, 34), (0, 14)),
    (0x0D, (160, 66), (0, 14)),
    (0x0E, (248, 66), (0, 14)),
    (0x0F, (16, 236), (16, 194)),
    (0x10, (136, 88), (92, 88)),
    (0x11, (92, 88), (-56, 88)),
    (0x12, (92, 88), (-56, 88)),
    (0x13, (136, 88), (180, 88)),
    (0x14, (180, 88), (328, 88)),
    (0x15, (180, 88), (328, 88)),
    (0x16, (332, 38), (174, 38)),
    (0x17, (-152, 132), (16, 132)),
    (0x18, (332, 38), (174, 38)),
    (0x19, (-152, 132), (16, 132)),
    (0x1A, (68, -24), (68, 14)),
    (0x1B, (336, 66), (184, 66)),
    (0x1C, (368, 34), (216, 34)),
    (0x1D, (368, 98), (216, 98)),
    (0x1E, (400, 66), (248, 66)),
    (0x1F, (257, -24), (257, 14)),
    (0x29, (328, 162), (200, 162)),
    (0x2A, (200, 162), (328, 162)),
    (0x2B, (0, 0), (0, 170)),
    (0x2C, (0, 0), (0, 170)),
    (0x2D, (0, 0), (0, 170)),
    (0x32, (0, 0), (0, 0)),
    (0x33, (0, 0), (0, 0)),
    (0x34, (16, 236), (16, 194)),
    (0x3B, (188, 56), (0, 14)),
    (0x3C, (0, 14), (0, -24)),
    (0x3F, (16, 14), (16, -24)),
    (0x40, (16, 14), (16, -24)),
    (0x4E, (114, 236), (114, 170)),
    (0x4F, (216, 236), (216, 170)),
    (0x52, (328, 174), (208, 174)),
    (0x53, (328, 174), (208, 174)),
    (0x54, (416, 66), (248, 66)),
    (0x55, (328, 66), (160, 66)),
    (0x56, (416, 66), (248, 66)),
    (0x57, (328, 66), (160, 66)),
    (0x58, (416, 66), (248, 66)),
    (0x64, (196, -24), (196, 14)),
];

/// The static seats of `record` (seat A, seat B), or `None` for a record
/// the table never names.
pub fn placement_seats(record: u8) -> Option<((i32, i32), (i32, i32))> {
    PLACEMENT_SEATS
        .binary_search_by_key(&record, |r| r.0)
        .ok()
        .map(|i| {
            let (_, a, b) = PLACEMENT_SEATS[i];
            (
                (i32::from(a.0), i32::from(a.1)),
                (i32::from(b.0), i32::from(b.1)),
            )
        })
}

/// Step `step` out of [`SUBDRAW_TABLE`].
pub fn table_step(step: usize) -> Option<SubdrawStep> {
    let (anim, panel, pairs) = *SUBDRAW_TABLE.get(step)?;
    Some(SubdrawStep {
        anim,
        panel,
        pairs: pairs.to_vec(),
    })
}

/// The mode step `step` opens `record` with, off [`SUBDRAW_TABLE`].
pub fn table_mode(step: usize, record: u8) -> Option<u8> {
    SUBDRAW_TABLE
        .get(step)?
        .2
        .iter()
        .find(|(r, _)| *r == record)
        .map(|&(_, m)| m)
}

/// Where one pair of a step puts its record: the seat its text actor is
/// raised on, the seat it glides to, and whether it glides at all.
///
/// `FUN_801D8DE8(record, mode)` raises the actor on seat A when mode bit 0
/// is clear (`FUN_8003541C(.., +0x02, +0x04 - 2, ..)`) and on seat B when it
/// is set (`+0x0A`, `+0x0C - 2`), and unless bit 1 is set registers the glide
/// to the other seat with `FUN_801DB7B0(slot, ctx[+0x1C], ctx[+0x1B], x, y -
/// 2)` (`0x801D92E0..0x801D93DC`). Both seats carry the same `- 2`, so the
/// motion is the seats' own.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RecordMotion {
    /// The seat the actor is raised on.
    pub from: (i32, i32),
    /// The seat it stands on once the glide lands (`from` without a glide).
    pub to: (i32, i32),
    /// Mode bit 0: raised on seat B, gliding back to seat A - for every
    /// battle-HUD record the element leaving the screen.
    pub leaves: bool,
}

impl RecordMotion {
    /// The motion `mode` gives a record seated `a` / `b`.
    pub fn of(a: (i32, i32), b: (i32, i32), mode: u8) -> Self {
        let (from, other) = if mode & 1 == 0 { (a, b) } else { (b, a) };
        let to = if mode & 2 == 0 { other } else { from };
        Self {
            from,
            to,
            leaves: mode & 1 != 0,
        }
    }

    /// Whether the pair registers a glide at all.
    pub fn glides(&self) -> bool {
        self.from != self.to
    }

    /// Where the record stands `elapsed` frames into a `total`-frame glide:
    /// `FUN_801D9BBC`'s linear step, `start + (target - start) * elapsed /
    /// total`, the `div` truncating toward zero, snapped onto the target
    /// once `elapsed` reaches `total`.
    pub fn at(&self, elapsed: u8, total: u8) -> (i32, i32) {
        if elapsed >= total {
            return self.to;
        }
        let (e, t) = (i32::from(elapsed), i32::from(total.max(1)));
        (
            self.from.0 + (self.to.0 - self.from.0) * e / t,
            self.from.1 + (self.to.1 - self.from.1) * e / t,
        )
    }
}

/// The motion step `step` gives `record` off the static seats, or `None`
/// when the step does not name it.
///
/// PORT: FUN_801D8DE8 (the seat pick and the glide registration, `0x801D92E0..0x801D93DC`)
pub fn record_motion(step: usize, record: u8) -> Option<RecordMotion> {
    let mode = table_mode(step, record)?;
    let (a, b) = placement_seats(record)?;
    Some(RecordMotion::of(a, b, mode))
}

/// The two list keys of every placement record (`+0x00`, `+0x01` of
/// `0x80076C10 + id * 0x18`), by record id: the first for a record raised on
/// seat A, the second on seat B.
///
/// `FUN_801D8DE8` hands `FUN_8003541C` the one for the mode it raises the
/// record in (`lbu a0,0x0(s0)` at `0x801D92E8`, `lbu a0,0x1(s0)` at
/// `0x801D935C`), and the actor list is sorted on it. `FUN_80031D00` walks
/// the list from its head and links every actor into one ordering-table slot,
/// which draws its last link first: where two records cross, the **lower key
/// is on top**. So a step that brings a window in raises it over the pieces it
/// sends off, and one that sends it away puts it under the pieces coming in.
#[rustfmt::skip]
pub const PLACEMENT_KEYS: [(u8, u8); 0x65] = [
    (3, 3), (3, 3), (3, 3), (4, 4), (4, 4), (28, 4), (39, 43), (39, 43),
    (15, 21), (16, 22), (17, 23), (18, 24), (36, 36), (36, 36), (36, 36), (42, 42),
    (26, 26), (26, 26), (26, 26), (27, 27), (27, 27), (27, 27), (20, 20), (16, 42),
    (20, 20), (16, 42), (35, 35), (15, 21), (16, 22), (17, 23), (18, 24), (37, 37),
    (5, 5), (6, 6), (7, 7), (8, 8), (9, 9), (10, 10), (11, 11), (12, 12),
    (13, 13), (15, 21), (21, 15), (29, 29), (30, 30), (31, 31), (32, 32), (33, 33),
    (34, 34), (35, 35), (36, 36), (37, 37), (39, 43), (29, 29), (30, 30), (31, 31),
    (32, 32), (33, 33), (34, 34), (38, 38), (38, 38), (15, 21), (15, 21), (3, 3),
    (4, 4), (39, 43), (39, 43), (39, 43), (35, 35), (35, 35), (35, 35), (35, 35),
    (35, 35), (35, 35), (35, 35), (35, 35), (33, 46), (33, 46), (40, 44), (41, 45),
    (5, 5), (6, 6), (19, 25), (19, 25), (15, 21), (16, 22), (15, 21), (16, 22),
    (17, 23), (7, 7), (39, 43), (3, 3), (5, 5), (6, 6), (7, 7), (8, 8),
    (12, 12), (11, 11), (10, 10), (9, 9), (13, 13),
];

/// Every record's list key this frame: the step that last raised the HUD
/// names the mode, and a record it leaves out was raised on seat A.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct RecordKeys {
    /// The sub-draw step in flight, if one is.
    pub step: Option<u8>,
}

impl RecordKeys {
    /// `record`'s key on the actor list; a record past the table sorts last.
    ///
    /// PORT: FUN_801D8DE8 (the key pick, `0x801D92E0..0x801D9390`)
    pub fn key(&self, record: u8) -> u8 {
        let Some(&(a, b)) = PLACEMENT_KEYS.get(usize::from(record)) else {
            return u8::MAX;
        };
        let mode = self
            .step
            .and_then(|s| table_mode(usize::from(s), record))
            .unwrap_or(0);
        if mode & 1 == 0 { a } else { b }
    }
}
