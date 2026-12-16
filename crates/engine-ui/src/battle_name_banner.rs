//! Battle art-name banner placement (`FUN_8004C650`).
//!
//! When a battle actor commits an Art, retail centres the Art's name banner
//! by measuring the name string and writing one X coordinate into four
//! banner fields at once. This module is the placement law, split from the
//! table walk that finds the record.
//!
//! Two leading bytes of the name string are markers rather than glyphs, and
//! each shifts the centred X:
//!
//! * `0xCF` - nudge the banner three pixels right.
//! * `0xC1` - the banner is prefixed with the casting character's display
//!   name, so the X moves left by half that name's measured width. Retail
//!   reads the already-stored X back as an **unsigned** halfword before
//!   subtracting, which is what this port reproduces.
//!
//! The two markers are tested independently and in that order, so a name
//! leading with `0xCF` takes the nudge and skips the prefix shift, while a
//! name leading with `0xC1` takes the prefix shift from the un-nudged X.
//!
//! Ported from the disassembly in `ghidra/scripts/funcs/8004c650.txt`. The
//! record table it walks is the SCUS arts-name table at `DAT_80075EC4`
//! (`docs/formats/art-data.md`); the character display name it measures on
//! the `0xC1` path is the `+0x2A7` field of the `0x414`-byte character
//! record (`docs/formats/save-record.md`).
//!
//! # Wiring
//!
//! [`banner_x`] is live: `battle_hud::battle_hud_draws_for` centres the
//! move-name label with it whenever `engine-battle-hud::battle_move_name`
//! names one, on the pen row the retail placement records pin. The row is
//! not this routine's - it belongs to the two placement records the X is
//! written into: `0x80076C10 + 76 * 0x18` and `+ 77 * 0x18` (the four
//! [`BANNER_X_FIELD_OFFSETS`] are their `+0x02` / `+0x0A` seats), whose `y`
//! is `150` in the initialised table, glyph pen two rows up. The live
//! handle in every action capture (`battle_melee_hit_spark` `Somersault` at
//! `(130, 148)`, `battle_gimard_tail_fire_a` `Tail Fire` at `(135, 148)`,
//! `zora_glare_petrify_post` `Glare` at `(146, 148)`) sits on that row at
//! `0xA0 - width / 2`, which is this module's X law with no marker.
//!
//! The record's raw marked name is still not what the port measures: the
//! curated ASCII names carry neither lead byte, so the `0xCF` nudge and the
//! `0xC1` character-name prefix never fire. Both arms stay ported here for
//! the day the raw table is read; every retail label captured so far is a
//! bare name.
//!
//! **The id-space bridge is not missing**, and the clause that said so is
//! withdrawn. It read "nothing in the corpus maps one to the other" on the
//! grounds that `legaia_art::tables::learned_art_action` inverts to the
//! *Learned Art Constant* slot, a third index. There is a second route:
//! `legaia_art::tables::art_name(character, action)` takes an ActionConstant
//! straight to the art's name, and `ArtsTable::by_name` takes that name to the
//! disc record - whose `(character, index)` **is** [`find_arts_record`]'s
//! `(row, col)`, also reachable directly as `by_character_index`. It is a name
//! join over curated data rather than index arithmetic, so it inherits that
//! data's misses: `crates/gamedata/tests/arts_scus_oracle.rs` runs the same
//! shape of join from the other curated table and skips the names that do not
//! resolve. A bridge with a hole is still a bridge, and a reader sent hunting
//! for a mapping that already exists loses more than one told about the hole.

/// Stride of one arts-name table record (`DAT_80075EC4`).
pub const ARTS_RECORD_STRIDE: usize = 0x14;

/// Record byte `+0x0` value that terminates the arts-name table.
pub const ARTS_TABLE_SENTINEL: u8 = 0x63;

/// Screen X the banner is centred on.
pub const BANNER_CENTER_X: i32 = 0xA0;

/// Where the move-name label's pen sits along X.
///
/// The placement-record label and most summon module lines centre the
/// measured name on [`BANNER_CENTER_X`]; a module line takes its module's
/// own constant (`0xA6` / `0xAC` for ten spell names) or a typed-in X
/// (`engine-cast::cast_module_camera::module_caption_pen`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LabelPen {
    /// `centre - width / 2`.
    Centred(i32),
    /// A fixed pen X, whatever the width.
    At(i32),
    /// Centred on the width of another string: a finisher's label on retail's
    /// law (`legaia_art::tables::UNLISTED_ART_LABEL_MEASURE`).
    MeasuredAs(&'static str),
}

impl Default for LabelPen {
    fn default() -> Self {
        Self::Centred(BANNER_CENTER_X)
    }
}

/// Leading name byte that nudges the banner right by [`NUDGE_PIXELS`].
pub const MARKER_NUDGE: u8 = 0xCF;

/// Pixels the [`MARKER_NUDGE`] marker adds.
pub const NUDGE_PIXELS: i32 = 3;

/// Leading name byte that prefixes the character's display name.
pub const MARKER_CHAR_NAME_PREFIX: u8 = 0xC1;

/// The four halfword banner-X fields retail writes, as offsets from the
/// screen-element placement table at `0x80076C10` (the canonical name for
/// this base - see `docs/reference/memory-map.md`; this file used to call it
/// "the battle HUD block base", one of four phrasings for one table). All
/// four always receive the same value; they are separate fields of the four
/// banner sub-primitives.
pub const BANNER_X_FIELD_OFFSETS: [usize; 4] = [0x722, 0x72A, 0x73A, 0x742];

/// Stride of one live character record (`0x80084708 + slot * 0x414`).
pub const CHARACTER_RECORD_STRIDE: usize = 0x414;

/// Offset of the display-name string inside a character record.
pub const CHARACTER_NAME_OFFSET: usize = 0x2A7;

/// PORT: FUN_8004c650
///
/// Locate the arts-name record for `(char_id, art_id)`.
///
/// REPLACED-BY: `legaia_art::arts_table::parse_from_scus`, which decodes the
/// same static table `DAT_80075EC4` into the typed arts catalog, and
/// `engine-battle-hud::battle_move_name`, which is where the live
/// banner label comes from on both hosts. No host is owed a call.
///
/// This routine's whole product is a **record index into the raw table** -
/// the step a host takes only if it means to read the `0x14`-stride bytes
/// itself. The port does not: the catalog is parsed once and addressed by
/// `(char, art)` directly, and the placement law [`banner_x`] is seated from
/// the resolved name, so the banner is drawn without an index ever existing.
/// `engine-ui` does not even depend on `legaia-art`, so reaching this walk
/// would mean handing the slice in from outside to recompute what the
/// catalog already answered.
///
/// One residual, and it belongs to the catalog rather than here: the `0xCF`
/// nudge and the `0xC1` character-name prefix are **lead bytes of the stored
/// name**, and whether the typed catalog preserves them decides whether
/// [`banner_x`]'s two marker arms can ever fire. That is a question about
/// what `parse_from_scus` keeps, not a missing caller for this lookup.
///
/// `table` is the raw `0x14`-stride table starting at record 0. The walk
/// stops at the first record whose byte `+0x0` is [`ARTS_TABLE_SENTINEL`];
/// a sentinel in record 0 means the table is empty and no banner is placed.
/// Returns the record index, matching retail's `a0` counter.
pub fn find_arts_record(table: &[u8], char_id: u8, art_id: u8) -> Option<usize> {
    if table.first().copied()? == ARTS_TABLE_SENTINEL {
        return None;
    }
    let mut idx = 0usize;
    loop {
        let off = idx * ARTS_RECORD_STRIDE;
        let rec = table.get(off..off + 2)?;
        if rec[0] == ARTS_TABLE_SENTINEL {
            return None;
        }
        if rec[0] == char_id && rec[1] == art_id {
            return Some(idx);
        }
        idx += 1;
    }
}

/// PORT: FUN_8004c650
///
/// Centred banner X for an Art name.
///
/// `art_name_width` is the measured pixel width of the name string
/// (retail's `FUN_80035F04`), `art_name_lead` its first byte, and
/// `char_name_width` the measured width of the casting character's display
/// name - only consulted when the lead byte is
/// [`MARKER_CHAR_NAME_PREFIX`].
pub fn banner_x(art_name_width: i32, art_name_lead: u8, char_name_width: i32) -> i16 {
    let mut x = (BANNER_CENTER_X - (art_name_width >> 1)) as i16;
    if art_name_lead == MARKER_NUDGE {
        x = x.wrapping_add(NUDGE_PIXELS as i16);
    }
    if art_name_lead == MARKER_CHAR_NAME_PREFIX {
        // Retail re-reads the stored halfword with `lhu`, so the subtraction
        // runs on the zero-extended value.
        x = (i32::from(x as u16) - (char_name_width >> 1)) as i16;
    }
    x
}

#[cfg(test)]
mod tests {
    use super::*;

    fn table(records: &[(u8, u8)]) -> Vec<u8> {
        let mut t = vec![0u8; (records.len() + 1) * ARTS_RECORD_STRIDE];
        for (i, (a, b)) in records.iter().enumerate() {
            t[i * ARTS_RECORD_STRIDE] = *a;
            t[i * ARTS_RECORD_STRIDE + 1] = *b;
        }
        t[records.len() * ARTS_RECORD_STRIDE] = ARTS_TABLE_SENTINEL;
        t
    }

    #[test]
    fn record_walk_matches_on_both_bytes() {
        let t = table(&[(1, 5), (1, 6), (2, 5)]);
        assert_eq!(find_arts_record(&t, 1, 6), Some(1));
        assert_eq!(find_arts_record(&t, 2, 5), Some(2));
        assert_eq!(find_arts_record(&t, 2, 6), None);
    }

    #[test]
    fn sentinel_in_record_zero_places_no_banner() {
        let t = table(&[]);
        assert_eq!(find_arts_record(&t, 1, 1), None);
    }

    #[test]
    fn plain_name_is_centred_on_0xa0() {
        assert_eq!(banner_x(0x40, b'A', 0), 0xA0 - 0x20);
        // Odd widths round toward zero through the arithmetic shift.
        assert_eq!(banner_x(0x41, b'A', 0), 0xA0 - 0x20);
    }

    #[test]
    fn nudge_marker_adds_three() {
        assert_eq!(banner_x(0x40, MARKER_NUDGE, 0), 0xA0 - 0x20 + 3);
    }

    #[test]
    fn char_name_prefix_shifts_left_by_half_the_name_width() {
        assert_eq!(
            banner_x(0x40, MARKER_CHAR_NAME_PREFIX, 0x20),
            0xA0 - 0x20 - 0x10
        );
    }

    #[test]
    fn the_two_markers_are_exclusive_by_construction() {
        // A lead byte can only be one value, so the nudge never composes
        // with the prefix shift.
        assert_eq!(banner_x(0x10, MARKER_NUDGE, 0x80), 0xA0 - 8 + 3);
        assert_eq!(
            banner_x(0x10, MARKER_CHAR_NAME_PREFIX, 0x80),
            0xA0 - 8 - 0x40
        );
    }

    #[test]
    fn all_four_banner_fields_are_distinct_offsets() {
        let mut sorted = BANNER_X_FIELD_OFFSETS;
        sorted.sort_unstable();
        sorted.windows(2).for_each(|w| assert!(w[0] < w[1]));
    }
}
