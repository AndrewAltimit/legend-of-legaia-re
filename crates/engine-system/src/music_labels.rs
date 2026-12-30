//! Human-readable labels for BGM ids - the `music_01` bank / sound-test join.
//!
//! Retail resolves a field-VM op-`0x35` BGM id PROT-relatively
//! (`FUN_800243F0`, see `docs/subsystems/script-vm.md` § BGM lookup table):
//! ids `< 2000` are scene-local slots at `scene_base + 6 + id`, ids
//! `>= 2000` index the **global BGM pool** at `_DAT_8007BC64 + (id - 2000)`.
//! There is no track-name table anywhere on the disc, so labels come from
//! the curated [`legaia_gamedata`] music table (sound-test id + context +
//! OST title; see `docs/reference/music-tracks.md`).
//!
//! The join is one linear run, for ids and for sound-test rows alike:
//!
//! - a global id `2000 + k` loads raw TOC index `_DAT_8007BC64 + k`
//!   (`0x80024448..0x80024458`), the bank base being the `music_01` define,
//!   `990` on every running image, so extraction `988 + k`. The retail kernel
//!   differential runs the poller and holds the port to it.
//! - the debug music test in PROT 0974 loads row `i` from raw `i + 0x3DE`
//!   (`addiu a0,a0,0x3de` at `0x801CEB28` and `0x801CEC5C`), which is the
//!   same `990 + i`, for all 81 rows.
//!
//! So id `2000 + i`, row `i` and extraction `988 + i` name one track. The
//! ending (row `68`, `M50`) is split over two entries: its instruments are at
//! `1056` and its score is in row `74`'s entry `1062`, which the test loads
//! from raw `i + 0x3E4` (`0x801CEBA0`) when the row's kind word is `3`.
//!
//! The run starts at extraction **988**, not 990: the first two tracks
//! (`M01`/`M02`) live in the entries whose `prot-extract` filename label reads
//! `monster_test`, because the `music_01` CDNAME `#define` number is a *raw*
//! TOC index and the named content sits two entries earlier (the +2 filename
//! skew, see `docs/formats/cdname.md`). The bytes agree: rows `78..=80` (two
//! dev leftovers and an untitled row) are the bank's placeholder fills, the
//! ten `sound_data2` battle-bank SEQ copies resolve to the battle and boss
//! themes, the per-scene op-`0x35` census matches each id to its scene's known
//! music, and the dance's three songs (extraction `1048`/`1054`/`1065`) land
//! on three disco rows (#60, #66, #77).
//!
//! Every SEQ stream on the disc lives in this bank + the `sound_data2`
//! boot/battle banks (+ the dev `monster_test` / `teien` copies) - scenes
//! carry **no local SEQ data**, so the scene-local id space (`< 2000`) is
//! the rare exception, not the rule.

use std::sync::OnceLock;

use legaia_gamedata::MusicTrack;

/// Extraction-space PROT base of the bank: sound-test row `i` and global id
/// `2000 + i` are entry `988 + i`.
pub const MUSIC_BANK_BASE: u32 = 988;
/// Number of curated sound-test rows - indices `0..=80`.
pub const MUSIC_TRACK_COUNT: u32 = 81;

/// Global-pool BGM id of the title-screen theme: sound-test index `65`
/// (`M65`, extraction entry `1053`), reached as `2000 + 65`. What the title
/// screen scores itself with - hosts start it on every entry to the title
/// (cold boot and the post-wipe return).
pub const TITLE_THEME_BGM_ID: u16 = 2065;

/// Global-pool BGM id of the standard random-encounter battle theme:
/// sound-test index `26` (`M26B1`, OST "Battle theme 1"), reached as
/// `2000 + 26`.
///
/// Retail selects the battle track through the battle-scene bundle index the
/// intro loads: `FUN_801CF5BC` phase 2 loads bundle `0x36F + battle_id`
/// (raw CDNAME index, = extraction `877 + battle_id`, the `sound_data2`
/// battle-bank SEQ copies), and a random encounter holds `battle_id == 0` -
/// extraction 877 = sound-test #26 = this id. (`DAT_8007b64b` flips the
/// default to `0x370` = [`BATTLE_THEME_2_BGM_ID`].)
pub const BATTLE_THEME_1_BGM_ID: u16 = 2026;

/// Global-pool BGM id of the alternate random-encounter battle theme:
/// sound-test index `27` (`M26B2`, OST "Battle theme 2"), retail bundle
/// `0x370` = extraction 878. See [`BATTLE_THEME_1_BGM_ID`].
pub const BATTLE_THEME_2_BGM_ID: u16 = 2027;

/// Extraction index of battle bundle `0` (raw `0x36F`, the `sound_data2`
/// battle-bank run the intro's phase 2 loads from, `0x36F + id`).
pub const BATTLE_BANK_BASE_ENTRY: u32 = 877;

/// The global-pool track each battle bundle `0x36F + N` plays, `N` being the
/// battle sound set (`_DAT_8007B880`). Every entry of the battle bank carries a
/// byte-identical copy of one `music_01` track's SEQ, which is what pins this
/// join (`crates/engine-scene-host/tests/battle_bank_bgm_disc.rs`): the two random-
/// encounter themes, the boss themes, and the four story fights' own scores.
pub const BATTLE_BANK_BGM_IDS: [u16; 10] =
    [2026, 2027, 2028, 2030, 2032, 2031, 2051, 2067, 2061, 2075];

/// The track battle sound set `set` loads: `Some` for `0..=9`, `None` for the
/// "no battle track" set `-1` (and anything past the bank).
pub fn battle_bank_bgm_id(set: i32) -> Option<u16> {
    usize::try_from(set)
        .ok()
        .and_then(|i| BATTLE_BANK_BGM_IDS.get(i).copied())
}

/// The track a fight plays, from its battle sound set `set`
/// (`_DAT_8007B880`) and `DAT_8007B64B` (`alt`): `None` for a negative set
/// (no battle bundle loads; the field track plays on), the bank's track for
/// `set > 0`, and for set `0` the configured theme - moved to bundle `0x370`
/// ([`BATTLE_THEME_2_BGM_ID`]) when `alt` is up and the configured theme is
/// the bank's own first track. The battle intro `FUN_801CF5BC` phase 2 is
/// the retail reader.
pub fn battle_track_for_sound_set(set: i32, alt: bool, configured: u16) -> Option<u16> {
    match set {
        s if s < 0 => None,
        0 if alt && configured == BATTLE_THEME_1_BGM_ID => Some(BATTLE_THEME_2_BGM_ID),
        0 => Some(configured),
        s => Some(battle_bank_bgm_id(s).unwrap_or(configured)),
    }
}

/// The extraction-space PROT entry the debug music test loads for row `index`
/// (raw `index + 0x3DE`, `0x801CEB28` in PROT 0974). `None` past the last row.
/// The inverse of [`sound_test_index_for_prot_entry`].
///
/// Row `68` is the ending's bank with no score; its score is entry
/// [`ENDING_SCORE_ENTRY`].
pub fn prot_entry_for_sound_test_index(index: u32) -> Option<u32> {
    (index < MUSIC_TRACK_COUNT).then_some(MUSIC_BANK_BASE + index)
}

/// Extraction entry of the ending theme's instruments (row `68`).
pub const ENDING_BANK_ENTRY: u32 = 1056;

/// Extraction entry of the ending theme's score: a SEQ chunk with no bank,
/// which the music test loads beside row `68` (raw `68 + 0x3E4`) and the field
/// initialiser loads for id `0x814`.
pub const ENDING_SCORE_ENTRY: u32 = 1062;

/// Global-pool BGM ids the `music_01` bank holds: `2000..2000 + MUSIC_BANK_SLOTS`
/// (extraction `988..=1069`; `1070` on is the `vab_01` block).
pub const MUSIC_BANK_SLOTS: u32 = 82;

/// The extraction-space PROT entry that plays a **global-pool** BGM id
/// (`>= 2000`): retail's linear `_DAT_8007BC64 + (id - 2000)`, the base the
/// raw `music_01` define (`990`, extraction `988`). `None` for scene-local
/// ids or ids past the bank.
///
/// `2068` loads the VAB-only `1056` (the ending theme's instruments,
/// [`crate::mode_entry_init::FIELD_BGM_TWO_PART_ID`]) and `2071` loads `1059`,
/// which a retail state shows loaded in `jouine`.
///
/// PORT: FUN_800243F0 (the global id -> raw TOC index, `0x80024448..0x80024458`)
pub fn prot_entry_for_bgm_id(bgm_id: u16) -> Option<u32> {
    let k = (bgm_id as u32).checked_sub(2000)?;
    (k < MUSIC_BANK_SLOTS).then_some(MUSIC_BANK_BASE + k)
}

fn tracks() -> &'static [MusicTrack] {
    static DB: OnceLock<Vec<MusicTrack>> = OnceLock::new();
    DB.get_or_init(|| legaia_gamedata::Database::load().music_tracks().to_vec())
}

/// Map a field-VM op-`0x35` BGM id to its debug sound-test index.
///
/// Global-pool ids (`>= 2000`) name sound-test row `id - 2000`, the pairing
/// the field overlay's debug sound test itself carries (an id beside each
/// row's `M` code). Scene-local ids (`< 2000`) resolve through the *scene's*
/// PROT base, which this scene-independent map cannot see - use
/// [`sound_test_index_for_prot_entry`] with the resolved entry instead.
pub fn sound_test_index_for_bgm_id(bgm_id: u16) -> Option<u32> {
    let idx = (bgm_id as u32).checked_sub(2000)?;
    (idx < MUSIC_TRACK_COUNT).then_some(idx)
}

/// Map an extraction-space PROT entry index to its sound-test index, when the
/// entry is one of the 81 rows' `music_01` slots.
pub fn sound_test_index_for_prot_entry(entry: u32) -> Option<u32> {
    let index = entry.checked_sub(MUSIC_BANK_BASE)?;
    (index < MUSIC_TRACK_COUNT).then_some(index)
}

/// The curated music-table row for a sound-test index.
pub fn track_for_sound_test_index(index: u32) -> Option<&'static MusicTrack> {
    tracks().iter().find(|t| t.index == index)
}

/// The curated music-table row for a global-pool BGM id (`>= 2000`).
pub fn track_for_bgm_id(bgm_id: u16) -> Option<&'static MusicTrack> {
    track_for_sound_test_index(sound_test_index_for_bgm_id(bgm_id)?)
}

/// One-line display label for a track row: the debug sound-test id plus the
/// most informative human name available (in-game context, else the debug
/// title's English gloss, else the OST gloss). ASCII-composed so it renders
/// through the engine's ASCII text layout.
pub fn track_label(t: &MusicTrack) -> String {
    let name = t
        .context
        .as_deref()
        .or(t.debug_gloss.as_deref())
        .or(t.ost_gloss.as_deref())
        .unwrap_or("(unnamed)");
    match t.id.as_deref() {
        Some(id) => format!("{id} - {name}"),
        None => name.to_string(),
    }
}

/// One-line display label for a global-pool BGM id, `None` when the id is
/// scene-local or out of the table.
pub fn label_for_bgm_id(bgm_id: u16) -> Option<String> {
    track_for_bgm_id(bgm_id).map(track_label)
}

/// One-line display label for an extraction-space PROT entry inside the
/// `music_01` bank (the asset-viewer / SEQ-inspector side of the join).
pub fn label_for_prot_entry(entry: u32) -> Option<String> {
    track_for_sound_test_index(sound_test_index_for_prot_entry(entry)?).map(track_label)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Structural coverage: the curated table covers sound-test indices
    /// 0..=80 exactly once, and there is no row 81.
    #[test]
    fn table_covers_every_sound_test_row() {
        for i in 0..MUSIC_TRACK_COUNT {
            assert!(
                track_for_sound_test_index(i).is_some(),
                "sound-test index {i} missing from the music table"
            );
        }
        assert!(
            track_for_sound_test_index(MUSIC_TRACK_COUNT).is_none(),
            "there is no sound-test row past #80"
        );
    }

    #[test]
    fn bgm_id_join_is_the_global_pool_offset() {
        // #16 M14B is the Rim Elm theme.
        let t = track_for_bgm_id(2016).expect("global id 2016");
        assert_eq!(t.id.as_deref(), Some("M14B"));
        assert_eq!(sound_test_index_for_bgm_id(2016), Some(16));
        // Scene-local ids don't resolve here.
        assert_eq!(sound_test_index_for_bgm_id(5), None);
        assert_eq!(sound_test_index_for_bgm_id(1999), None);
        // Past the bank: no label.
        assert_eq!(label_for_bgm_id(2081), None);
        // The poller's entry is linear through the bank; the id's row is
        // `id - 2000` throughout.
        assert_eq!(prot_entry_for_bgm_id(2067), Some(1055));
        assert_eq!(prot_entry_for_bgm_id(2068), Some(1056));
        assert_eq!(prot_entry_for_bgm_id(2071), Some(1059));
        assert_eq!(sound_test_index_for_bgm_id(2068), Some(68));
        assert_eq!(sound_test_index_for_bgm_id(2071), Some(71));
        assert_eq!(prot_entry_for_bgm_id(2081), Some(1069));
        assert_eq!(prot_entry_for_bgm_id(2082), None);
    }

    /// Every row is `988 + i`, the entry PROT 0974's music test loads, and the
    /// inverse agrees with the poller's id arithmetic.
    #[test]
    fn prot_entry_join_is_one_linear_run() {
        assert_eq!(prot_entry_for_sound_test_index(0), Some(988));
        assert_eq!(sound_test_index_for_prot_entry(988), Some(0));
        assert_eq!(prot_entry_for_sound_test_index(65), Some(1053)); // title
        assert_eq!(prot_entry_for_sound_test_index(68), Some(ENDING_BANK_ENTRY));
        assert_eq!(prot_entry_for_sound_test_index(80), Some(1068));
        // Out of range.
        assert_eq!(prot_entry_for_sound_test_index(81), None);
        assert_eq!(sound_test_index_for_prot_entry(987), None);
        assert_eq!(sound_test_index_for_prot_entry(1069), None);
        for i in 0..MUSIC_TRACK_COUNT {
            assert_eq!(
                prot_entry_for_sound_test_index(i),
                prot_entry_for_bgm_id(2000 + i as u16),
                "row {i}"
            );
        }
        // The dance's third song is the "Disco" row.
        let l = label_for_prot_entry(1065).expect("free play's third song");
        assert!(l.starts_with("M117"), "got {l}");
        // Round-trip every row.
        for i in 0..MUSIC_TRACK_COUNT {
            let p = prot_entry_for_sound_test_index(i).unwrap();
            assert_eq!(sound_test_index_for_prot_entry(p), Some(i), "row {i}");
        }
        // The title label resolves at its true entry now.
        let l = label_for_prot_entry(1053).expect("title theme label");
        assert!(l.starts_with("M65"), "got {l}");
    }
}
