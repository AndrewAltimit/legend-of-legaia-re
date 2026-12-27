//! Spell-name + stat table parser (`DAT_800754C8` / `DAT_800754D0` in
//! `SCUS_942.54`).
//!
//! The battle-action state machine resolves a cast's on-screen name, MP cost
//! and target shape from a static 12-byte-stride table inside `SCUS_942.54`,
//! viewed through two interleaved base pointers (see
//! `docs/formats/spell-table.md`):
//!
//! - `DAT_800754C8` - stats base. `+0` class byte, `+2` target shape, `+3` MP
//!   cost.
//! - `DAT_800754D0` - the same record `+8`: the display-name pointer.
//!
//! This is the table the **enemy** name lookup uses too. An enemy's cast is
//! resolved to a *global* spell id (the monster record's magic-attack id at
//! `legaia_actor_formats::monster_archive` record `+0x21..=+0x23`), written into the live
//! actor at `+0x1DF`, and named through `&DAT_800754D0 + id*0xC` - exactly the
//! party path. So this parser turns a monster's magic-attack id into the same
//! name the game prints (`0x27` -> `Tail Fire`).
//!
//! ids `0x00..=0x24` are internal enemy-attack tiers with empty name strings;
//! `0x25..` carry the named monster attacks (`Fire Breath`, `Tail Fire`, ...)
//! and the player Seru-magic block at `0x81..=0x8b`.

/// RAM address of the stats base (`DAT_800754C8`).
pub const STATS_VA: u32 = 0x8007_54C8;
/// RAM address of the spell-**description** pointer table (`0x80075DB0`):
/// a flat `u32 string_ptr[]` array the pause menu's spell info window
/// indexes with the stats record's `+4` byte (`FUN_801D2E74`; index `0` =
/// no description). Descriptions are multi-line via the MES `0x7C`
/// line-break token, drawn from `(WX, WY+0xE)` at the `0xE` line pitch.
pub const DESC_PTR_TABLE_VA: u32 = 0x8007_5DB0;
/// Per-id stride in bytes.
pub const RECORD_STRIDE: usize = 0x0C;
/// Number of spell ids the table covers: ids `0x00..=0xBD`.
///
/// The count is pinned by the table's own end, not by the id type:
/// [`STATS_VA`]` + 190 * `[`RECORD_STRIDE`]` == `[`DESC_PTR_TABLE_VA`], so
/// record 190 would begin on the first word of the description-pointer
/// table.
///
/// **Trap:** a `u8` id space invites `256` here, and reading 256 records
/// decodes the description-pointer table as spell records - the `+8` name
/// pointer lands on a description pointer, so ids `0xCA`, `0xCB`, ... come
/// back "named" with description text and an MP cost of `128` (the `0x80`
/// high byte of a `0x800xxxxx` pointer). The over-read reads as data, never
/// as an error, and a writer using the same span writes MP-cost bytes into
/// live description pointers.
pub const SPELL_COUNT: usize = 190;

/// PSX-EXE `t_addr` -> file-offset resolver (see [`crate::item_names`]).
struct ExeMap {
    t_addr: u32,
    t_size: u32,
}

impl ExeMap {
    fn parse(scus: &[u8]) -> Option<Self> {
        if scus.len() < 0x800 || &scus[0..8] != b"PS-X EXE" {
            return None;
        }
        let t_addr = u32::from_le_bytes(scus[0x18..0x1C].try_into().ok()?);
        let t_size = u32::from_le_bytes(scus[0x1C..0x20].try_into().ok()?);
        Some(Self { t_addr, t_size })
    }

    fn off(&self, va: u32) -> Option<usize> {
        if va < self.t_addr || va >= self.t_addr.checked_add(self.t_size)? {
            return None;
        }
        Some((va - self.t_addr) as usize + 0x800)
    }
}

/// File offset of the spell-stats table (entry 0 of [`STATS_VA`]) within
/// `SCUS_942.54`. Spell `id`'s record begins at the returned offset
/// `+ id * `[`RECORD_STRIDE`], so its MP-cost byte is `+ 3` further. `None` when
/// `SCUS_942.54` isn't a parseable PSX-EXE. Mirrors
/// [`crate::steal_table::table_file_offset`]; the MP-cost randomizer uses it to
/// turn a spell id into a same-size SCUS patch offset.
/// The writable extent of one spell's display-name string in SCUS.
///
/// Sibling of `legaia_art::arts_table::NameField`, and for the same
/// reason: the enemy-cast name and the party art name are two different
/// tables that a swap has to keep consistent, and both are NUL-padded
/// strings a rename must fit rather than grow into.
pub struct SpellNameField {
    /// File offset of the first name byte.
    pub file_offset: usize,
    /// Bytes of the current string, terminator excluded.
    pub len: usize,
    /// Writable bytes before the next object: the string plus the NUL
    /// padding run after it. A replacement needs one of them for its own
    /// terminator, so it may be at most `budget - 1` long.
    pub budget: usize,
}

/// Locate spell `id`'s display-name field, with its padding measured
/// rather than assumed - the next pointed-at object starts at the first
/// non-zero byte after the padding, so that run is exactly the slack.
pub fn name_field(scus: &[u8], id: u8) -> Option<SpellNameField> {
    let map = ExeMap::parse(scus)?;
    let stat = map.off(STATS_VA + (id as usize * RECORD_STRIDE) as u32)?;
    let name_ptr = u32::from_le_bytes(scus.get(stat + 8..stat + 12)?.try_into().ok()?);
    let file_offset = map.off(name_ptr)?;
    let len = scus
        .get(file_offset..)?
        .iter()
        .position(|&b| b == 0)
        .unwrap_or(0);
    let pad = scus
        .get(file_offset + len..)?
        .iter()
        .position(|&b| b != 0)
        .unwrap_or(0);
    Some(SpellNameField {
        file_offset,
        len,
        budget: len + pad,
    })
}

pub fn stats_file_offset(scus: &[u8]) -> Option<usize> {
    ExeMap::parse(scus)?.off(STATS_VA)
}

fn read_name(scus: &[u8], map: &ExeMap, va: u32) -> Option<String> {
    let start = map.off(va)?;
    let mut out = String::new();
    let mut i = start;
    while i < scus.len() {
        let b = scus[i];
        if b == 0 {
            break;
        }
        if b == 0xCE {
            // 0xCE + element-colour byte (+ an optional trailing space).
            i += 2;
            if scus.get(i) == Some(&0x20) {
                i += 1;
            }
            continue;
        }
        if crate::menu_pool::is_glyph(b) {
            out.push(b as char);
        }
        i += 1;
    }
    let trimmed = out.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Read a spell **description** string at `va`: like [`read_name`] but the
/// MES `0x7C` line-break token maps to `'\n'` (the info window draws the
/// description over multiple `0xE`-pitch rows). REF: FUN_801d2e74.
fn read_desc(scus: &[u8], map: &ExeMap, va: u32) -> Option<String> {
    let start = map.off(va)?;
    let mut out = String::new();
    let mut i = start;
    while i < scus.len() {
        let b = scus[i];
        if b == 0 {
            break;
        }
        if b == 0x7C {
            out.push('\n');
            i += 1;
            continue;
        }
        if b == 0xCE {
            i += 2;
            if scus.get(i) == Some(&0x20) {
                i += 1;
            }
            continue;
        }
        if crate::menu_pool::is_glyph(b) {
            out.push(b as char);
        }
        i += 1;
    }
    let trimmed = out.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Decoded shape of a spell's `+2` target byte.
///
/// Both runtime readers of the byte test the same two bits: the monster
/// picker `FUN_801E9FD4` forks on `andi 0x60` (`0x801EA5A4`: `0x40` one
/// opponent, `0x60` the party `8`, `0x20` the monster row `9`, `0x00` an ally
/// or the caster), and the player picker `FUN_801D0748` on `andi 0x40` then
/// `0x20` (`0x801D1C50` / `0x801D1C58`, PROT 0898):
///
/// - bit `0x40` = the caster's **opponents** (clear = its own side)
/// - bit `0x20` = **all targets** on that side (clear = single target)
///
/// So `0x44` = single enemy, `0x64` = all enemies, `0x06` = single ally,
/// `0x26` = all allies, and the boss specials' `0x66` / `0x46` read all /
/// one of the party. Bit `0x02` is the field menu's **field-castable** gate
/// (`0x800311D0`), not the side: read as the side, it misread exactly the
/// bytes where it disagrees with `0x40` - the boss specials as ally-side, and
/// the revive Ra-Seru Horn's `0x24` and the buff tier's `0x04` as enemy-side.
/// See [`docs/formats/spell-table.md`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize)]
pub enum SpellTargetShape {
    /// Single opponent (bit `0x40` set, `0x20` clear).
    OneEnemy,
    /// All opponents (bit `0x40` set, `0x20` set).
    AllEnemies,
    /// Single ally or the caster (bit `0x40` clear, `0x20` clear).
    OneAlly,
    /// All allies (bit `0x40` clear, `0x20` set).
    AllAllies,
}

/// Target-byte bit: the spell targets the caster's **opponents** (clear =
/// its own side) - the bit both pickers test.
pub const TARGET_OPPONENT_BIT: u8 = 0x40;
/// Target-byte bit: the spell is **field-castable** - the field Magic
/// list's gate (`0x800311D0`). The player block's heals (`0x06` / `0x26`)
/// carry it; it is not the side ([`TARGET_OPPONENT_BIT`] is).
pub const TARGET_ALLY_BIT: u8 = 0x02;
/// Target-byte bit: the spell hits **all** targets on its side (clear = one).
pub const TARGET_ALL_BIT: u8 = 0x20;

/// One decoded spell-table entry.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize)]
pub struct SpellEntry {
    /// **Cast class** (`stats +0`). [`CAPTURE_CLASS`] (`'c'`) marks the boss
    /// cinematic casts, whose damage runs in their own streamed module rather
    /// than through the shared move-power kernel - see
    /// [`capture_class_records`] and
    /// `docs/subsystems/battle-formulas.md`. Any other value is a plain cast.
    pub class: u8,
    /// **Cast sub-class / tier** (`stats +1`) - the second half of the pair the
    /// battle-action commit copies into `actor[+0x1E8]` / `[+0x1E9]` for every
    /// non-Item category (`0x801E3B70..0x801E3CB0`). It selects which cue group
    /// an executing cast expands to; the Item leg reads the same pair off the
    /// item-effect table instead. See
    /// `engine-battle-vm::battle_cue_group` and `docs/subsystems/battle-action.md`.
    pub sub_class: u8,
    /// Display name, or `None` for an empty / internal-tier slot.
    pub name: Option<String>,
    /// MP cost (`stats +3`).
    pub mp: u8,
    /// Target-shape byte (`stats +2`).
    pub target: u8,
    /// Info-window description (`stats +4` index into the
    /// [`DESC_PTR_TABLE_VA`] pointer table; index `0` = none). Line
    /// breaks are `'\n'`. `None` for entries built without a SCUS image.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub desc: Option<String>,
    /// The operand of the `0xCE` icon escape the name **opens** with, or
    /// `None` for a bare name. A Seru spell's name carries its element plate
    /// in front of the text (`0xCE 0x14 0x20 'G' ...` - `^A Gimard` before the
    /// preprocessor `FUN_80036514` expanded it), and every surface that
    /// prints the raw name - the magic-level banner, the absorb line - draws
    /// that plate. [`Self::name`] drops the escape.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub icon: Option<u8>,
}

impl SpellEntry {
    /// `true` when this record's class byte is [`CAPTURE_CLASS`].
    pub fn is_capture_class(&self) -> bool {
        self.class == CAPTURE_CLASS
    }

    /// Decode the `+2` byte into a [`SpellTargetShape`] (side + scope bits).
    pub fn target_shape(&self) -> SpellTargetShape {
        let ally = self.target & TARGET_OPPONENT_BIT == 0;
        let all = self.target & TARGET_ALL_BIT != 0;
        match (ally, all) {
            (false, false) => SpellTargetShape::OneEnemy,
            (false, true) => SpellTargetShape::AllEnemies,
            (true, false) => SpellTargetShape::OneAlly,
            (true, true) => SpellTargetShape::AllAllies,
        }
    }
}

/// The decoded spell table: one entry per spell id (`0x00..=0xBD`, see
/// [`SPELL_COUNT`]). Every accessor takes a `u8`, so an id past the table's
/// end returns `None` rather than a record read out of the neighbouring
/// description-pointer table.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SpellNameTable {
    entries: Vec<SpellEntry>,
}

impl SpellNameTable {
    /// Apply `f` to every name and description.
    pub fn map_text(&mut self, f: impl Fn(&str) -> String) {
        for e in &mut self.entries {
            for s in [&mut e.name, &mut e.desc].into_iter().flatten() {
                *s = f(s);
            }
        }
    }

    /// Parse the spell table out of a `SCUS_942.54` image. `None` if the image
    /// isn't a PSX-EXE or the table is out of range.
    pub fn from_scus(scus: &[u8]) -> Option<Self> {
        let map = ExeMap::parse(scus)?;
        let mut entries = Vec::with_capacity(SPELL_COUNT);
        for id in 0..SPELL_COUNT {
            let stat = map.off(STATS_VA + (id * RECORD_STRIDE) as u32)?;
            let class = *scus.get(stat)?;
            let sub_class = *scus.get(stat + 1)?;
            let target = *scus.get(stat + 2)?;
            let mp = *scus.get(stat + 3)?;
            let name_ptr = u32::from_le_bytes(scus.get(stat + 8..stat + 12)?.try_into().ok()?);
            let name = read_name(scus, &map, name_ptr);
            let icon = map.off(name_ptr).and_then(|o| match scus.get(o..o + 2)? {
                [0xCE, op] => Some(*op),
                _ => None,
            });
            // Description: the `+4` byte indexes the 0x80075DB0 pointer
            // table (index 0 = no description). REF: FUN_801d2e74.
            let desc_index = *scus.get(stat + 4)?;
            let desc = if desc_index != 0 {
                map.off(DESC_PTR_TABLE_VA + desc_index as u32 * 4)
                    .and_then(|o| {
                        let ptr = u32::from_le_bytes(scus.get(o..o + 4)?.try_into().ok()?);
                        read_desc(scus, &map, ptr)
                    })
            } else {
                None
            };
            entries.push(SpellEntry {
                class,
                sub_class,
                name,
                mp,
                target,
                desc,
                icon,
            });
        }
        Some(Self { entries })
    }

    /// Build directly from an entry list (tests / non-SCUS callers).
    pub fn from_entries(entries: Vec<SpellEntry>) -> Self {
        Self { entries }
    }

    /// Display name for spell `id`, or `None` for an empty / internal slot.
    pub fn name(&self, id: u8) -> Option<&str> {
        self.entries.get(id as usize)?.name.as_deref()
    }

    /// MP cost for spell `id`.
    pub fn mp(&self, id: u8) -> Option<u8> {
        self.entries.get(id as usize).map(|e| e.mp)
    }

    /// Set spell `id`'s MP cost (a run rule's redealt cost); `false` past
    /// the table.
    pub fn set_mp(&mut self, id: u8, mp: u8) -> bool {
        match self.entries.get_mut(id as usize) {
            Some(e) => {
                e.mp = mp;
                true
            }
            None => false,
        }
    }

    /// The spells whose MP cost a randomizer moves, as `(id, cost)` in id
    /// order: the named ones with a cost. An unnamed internal tier and a free
    /// spell stay out, so neither ever gains a cost. The disc patcher's
    /// population and the engine's run rules' both.
    pub fn costed_named(&self) -> Vec<(u8, u8)> {
        (0..self.entries.len().min(SPELL_COUNT))
            .filter_map(|id| {
                let e = &self.entries[id];
                let named = e.name.as_deref().is_some_and(|n| !n.is_empty());
                (named && e.mp > 0).then_some((id as u8, e.mp))
            })
            .collect()
    }

    /// Info-window description for spell `id` (line breaks are `'\n'`), or
    /// `None` when the entry carries no description.
    pub fn desc(&self, id: u8) -> Option<&str> {
        self.entries.get(id as usize)?.desc.as_deref()
    }

    /// The leading `0xCE` icon escape operand of spell `id`'s name
    /// ([`SpellEntry::icon`]).
    pub fn icon(&self, id: u8) -> Option<u8> {
        self.entries.get(id as usize)?.icon
    }

    /// The full entry for spell `id`.
    pub fn entry(&self, id: u8) -> Option<&SpellEntry> {
        self.entries.get(id as usize)
    }

    /// Number of id slots the table covers.
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// `true` when the table holds no slots.
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }
}

/// Class byte (`stats +0`) marking a **capture-class** spell: ASCII `'c'`.
/// The battle-action SM's `0x63` arm pages the cast's own overlay module
/// through the slot-B loader (`FUN_8003EC70(record[+1] + 0x28)`) instead of
/// running the plain-cast path. REF: FUN_801E295C.
pub const CAPTURE_CLASS: u8 = 0x63;

/// Extraction PROT entry of capture-class module sub-id 0: the loader call is
/// `FUN_8003EC70(k + 0x28)` and the loader resolves extraction `param + 0x37F`,
/// so sub-id `k`'s module is extraction entry `935 + k`
/// (`0x28 + 0x37F = 0x3A7 = 935`). See `docs/formats/spell-table.md`.
pub const CAPTURE_MODULE_PROT_BASE: u32 =
    legaia_overlay_images::cast_effect_pool::CAPTURE_MODULE_PROT_FIRST;

/// Extraction PROT entry hosting capture-class sub-id `k`'s cast module.
pub fn capture_module_prot(k: u8) -> u32 {
    CAPTURE_MODULE_PROT_BASE + k as u32
}

/// Enumerate every capture-class spell record in a `SCUS_942.54` image:
/// `(spell_id, module_sub_id)` for each record whose class byte (`stats +0`)
/// is [`CAPTURE_CLASS`]. The sub-id (`stats +1`) names the module the cast
/// pages - extraction PROT entry [`capture_module_prot`]`(sub_id)` - so this
/// is the static per-entry identity map of the enemy/capture module band.
/// `None` when the image isn't a parseable PSX-EXE.
pub fn capture_class_records(scus: &[u8]) -> Option<Vec<(u8, u8)>> {
    let map = ExeMap::parse(scus)?;
    let mut out = Vec::new();
    for id in 0..SPELL_COUNT {
        let stat = map.off(STATS_VA + (id * RECORD_STRIDE) as u32)?;
        if *scus.get(stat)? == CAPTURE_CLASS {
            out.push((id as u8, *scus.get(stat + 1)?));
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Minimal PSX-EXE whose spell table holds the given `(name, mp)` rows.
    fn synth_scus(rows: &[(&str, u8)]) -> Vec<u8> {
        const T_ADDR: u32 = 0x8001_0000;
        let table_off = (STATS_VA - T_ADDR) as usize + 0x800;
        let table_bytes = SPELL_COUNT * RECORD_STRIDE;
        let pool_va = STATS_VA + table_bytes as u32;
        let pool_off = (pool_va - T_ADDR) as usize + 0x800;

        let mut pool = Vec::new();
        let mut str_va = Vec::new();
        for (s, _) in rows {
            str_va.push(pool_va + pool.len() as u32);
            pool.extend_from_slice(s.as_bytes());
            pool.push(0);
        }

        let total = pool_off + pool.len() + 0x10;
        let mut buf = vec![0u8; total];
        buf[0..8].copy_from_slice(b"PS-X EXE");
        buf[0x18..0x1C].copy_from_slice(&T_ADDR.to_le_bytes());
        buf[0x1C..0x20].copy_from_slice(&((total - 0x800) as u32).to_le_bytes());

        for (id, ((_, mp), va)) in rows.iter().zip(&str_va).enumerate() {
            let rec = table_off + id * RECORD_STRIDE;
            buf[rec + 3] = *mp; // stats +3 = MP
            buf[rec + 8..rec + 12].copy_from_slice(&va.to_le_bytes()); // +8 = name ptr
        }
        buf[pool_off..pool_off + pool.len()].copy_from_slice(&pool);
        buf
    }

    #[test]
    fn parses_names_and_mp() {
        let scus = synth_scus(&[("", 0), ("Tail Fire", 16), ("Fire Breath", 70)]);
        let t = SpellNameTable::from_scus(&scus).unwrap();
        assert_eq!(t.len(), SPELL_COUNT);
        assert_eq!(t.name(0), None);
        assert_eq!(t.name(1), Some("Tail Fire"));
        assert_eq!(t.mp(1), Some(16));
        assert_eq!(t.name(2), Some("Fire Breath"));
        assert_eq!(t.mp(2), Some(70));
        assert_eq!(t.name(3), None);
    }

    #[test]
    fn non_psx_exe_returns_none() {
        assert!(SpellNameTable::from_scus(b"nope").is_none());
    }

    #[test]
    fn target_shape_decodes_side_and_scope_bits() {
        let shape = |b: u8| {
            SpellEntry {
                target: b,
                ..Default::default()
            }
            .target_shape()
        };
        // The four player Seru-block byte values.
        assert_eq!(shape(0x44), SpellTargetShape::OneEnemy);
        assert_eq!(shape(0x64), SpellTargetShape::AllEnemies);
        assert_eq!(shape(0x06), SpellTargetShape::OneAlly);
        assert_eq!(shape(0x26), SpellTargetShape::AllAllies);
        // The monster picker's `andi 0x60` ladder (`0x801EA5A4`): the boss
        // specials' `0x66` / `0x46` are the party, `0x04` (the buff tier) and
        // `0x24` (Horn) the caster's own side.
        assert_eq!(shape(0x66), SpellTargetShape::AllEnemies);
        assert_eq!(shape(0x46), SpellTargetShape::OneEnemy);
        assert_eq!(shape(0x04), SpellTargetShape::OneAlly);
        assert_eq!(shape(0x24), SpellTargetShape::AllAllies);
        assert_eq!(shape(0x00), SpellTargetShape::OneAlly);
    }
}
