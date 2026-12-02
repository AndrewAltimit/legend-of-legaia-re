//! Map each field scene (a PROT entry) to the macro world-area - the in-game
//! **kingdom** - it belongs to: Drake Kingdom, Sebucus Islands, or Karisto
//! Kingdom. This is the grouping the scoped encounter randomizer uses to keep a
//! "within a region" shuffle from leaking later monsters into an earlier
//! kingdom (and, inversely, to let a "across regions" shuffle do exactly that).
//!
//! **The CDNAME block order is not kingdom order.** The disc's `CDNAME.TXT`
//! lists the Drake towns, then `map01`, but the blocks after `map01` are not all
//! Sebucus: `garmel` (Zeto's Dungeon), `vozz` (East Voz Forest), `keikoku`
//! (Ravine), `rikuroa` / `rikuroa2` (Mt. Rikuroa) and `jiji` (Ancient Wind
//! Cave) are Drake scenes that `map01`'s own doors lead to, `retock` (Ratayu)
//! is a Sebucus one, `conc` (Conkram in the past) is a Karisto-leg scene filed
//! among the Sebucus towns, and `tower` / `teien` / the Fire Path / Mt. Letona
//! are Sebucus scenes filed after `map02`. Partitioning on the `map01` /
//! `map02` positions therefore put Mt. Rikuroa - the second dungeon of the game
//! - in the Sebucus pool.
//!
//! So the partition is a curated table keyed by **CDNAME label**
//! ([`kingdom_for_label`]): the label survives every regional disc, the index
//! is read from the user's disc at runtime, and no game bytes are embedded.
//! A scene's kingdom is the kingdom whose leg of the story it is played in:
//! the kingdom of the nearest overworld its doors are reached from. The
//! late-story returns to Drake ground filed under their own labels (`jou`, Rim
//! Elm under the Juggernaut, whose table seats the Lv3 Seru; `edteien`, the
//! first ending beat) count with the Karisto leg although `map01`'s doors lead
//! to them, and so does what is reached through them (the Bio Castle, the
//! ending chain) or from Karisto ground (`town0d`, the Rim Elm revisit `concend`
//! leads to). `crates/patcher/tests/encounter_scope_real.rs` holds the table to
//! the disc's door graph: a walk of every scene's `0x3F` doors from the three
//! overworlds and the named returns must give every encounter scene the kingdom
//! the table does.
//!
//! A scene the table does not name resolves to `None`; the scoped randomizer
//! keeps such a scene's encounters to its own monsters rather than guess a
//! kingdom for it.

use legaia_prot::cdname::{self, IndexMap};

/// The three macro world-areas a field scene can belong to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Kingdom {
    /// Drake Kingdom - the opening region (Rim Elm through Mt. Rikuroa, Zeto's
    /// Dungeon and the Ancient Wind Cave; overworld `map01`).
    Drake,
    /// Sebucus Islands - the middle region (Jeremi through Dohati's Castle, the
    /// Fire Path and Mt. Letona; overworld `map02`).
    Sebucus,
    /// Karisto Kingdom - the final region (overworld `map03`), plus the
    /// late-story returns to Drake ground and the endings.
    Karisto,
}

impl Kingdom {
    /// Stable lowercase identifier, for manifests / CLI reporting.
    pub fn as_str(self) -> &'static str {
        match self {
            Kingdom::Drake => "drake",
            Kingdom::Sebucus => "sebucus",
            Kingdom::Karisto => "karisto",
        }
    }

    /// A small distinct tag used to perturb a per-kingdom RNG seed so each
    /// kingdom's scoped shuffle is independent yet reproducible.
    pub(crate) fn seed_tag(self) -> u64 {
        match self {
            Kingdom::Drake => 1,
            Kingdom::Sebucus => 2,
            Kingdom::Karisto => 3,
        }
    }

    /// All three kingdoms, in world order.
    pub fn all() -> [Kingdom; 3] {
        [Kingdom::Drake, Kingdom::Sebucus, Kingdom::Karisto]
    }

    /// The kingdom whose overworld scene is `label` (`map01` / `map02` /
    /// `map03`).
    pub fn for_overworld(label: &str) -> Option<Kingdom> {
        match label {
            "map01" => Some(Kingdom::Drake),
            "map02" => Some(Kingdom::Sebucus),
            "map03" => Some(Kingdom::Karisto),
            _ => None,
        }
    }
}

/// Every field-scene CDNAME label, by kingdom (see the module doc for the
/// rule). Labels the table omits (the battle / audio / system blocks, the
/// minigame data blocks) carry no encounter table.
const SCENE_KINGDOMS: &[(Kingdom, &[&str])] = &[
    (
        Kingdom::Drake,
        &[
            "town01", "town0b", "town0c", "izumi", "cave01", "vell", "bylon", "dolk", "dolk2",
            "suimon", "map01", "garmel", "vozz", "keikoku", "rikuroa2", "dream", "jiji", "rikuroa",
        ],
    ),
    (
        Kingdom::Sebucus,
        &[
            "retock", "geremi", "stone", "balden", "rayman", "ropeway", "dohaty", "station",
            "tunnela", "map02", "tower", "teien", "tunnelb", "retockin", "retona", "jagaroom",
            "tunnelc", "balden2", "rayman2", "ropeway2",
        ],
    ),
    (
        Kingdom::Karisto,
        &[
            "conc", "town0d", "son", "concnow", "taiku", "deene", "map03", "doman", "bubu1",
            "bubu2", "taiku2", "uru", "uru2", "urudre1", "urudre2", "urudre3", "kor", "kor3",
            "kor4", "kor5", "korb2", "korb3", "korout", "koin1", "koin2", "koin3", "koin4",
            "koin6", "juui1", "juui2", "deroa", "station3", "conc2", "jou", "nilboa", "nilboa2",
            "jouina", "jouinb", "jouinc", "jouind", "jouine", "rugi", "chitei2", "noaru",
            "concend", "conc3", "town0e", "opdeene", "opstati", "opkorout", "opurud", "opmap01",
            "koin1b", "edteien", "edbylon", "edbalden", "edlast", "edretoin", "edkorout", "edbubu",
            "eddoman", "edson", "edstati3",
        ],
    ),
];

/// Scenes whose kingdom is deliberately **not** the overworld that leads to
/// them: late-story returns to Drake ground that `map01` reaches (see the
/// module doc). The door-graph check in `encounter_scope_real.rs` seeds its
/// walk with these as Karisto.
pub const LATE_STORY_RETURNS: &[&str] = &["jou", "edteien"];

/// The kingdom of the field scene with CDNAME label `label`, or `None` for a
/// label the table does not name.
pub fn kingdom_for_label(label: &str) -> Option<Kingdom> {
    SCENE_KINGDOMS
        .iter()
        .find(|(_, labels)| labels.contains(&label))
        .map(|(k, _)| *k)
}

/// Resolves PROT extraction entries to their kingdom through the disc's own
/// `CDNAME.TXT` (entry index -> CDNAME block label -> [`kingdom_for_label`]).
#[derive(Debug, Clone)]
pub struct KingdomMap {
    map: IndexMap,
}

impl KingdomMap {
    /// Build the resolver from a parsed CDNAME map. Returns `None` when the map
    /// names none of the three overworlds - not a Legaia scene namespace, so
    /// the caller should fall back to world scope.
    pub fn from_cdname(map: &IndexMap) -> Option<Self> {
        let has_overworld = map.values().any(|v| Kingdom::for_overworld(v).is_some());
        has_overworld.then(|| Self { map: map.clone() })
    }

    /// The CDNAME label of the block covering PROT **extraction** entry
    /// `entry_idx`. The `#define` numbers are raw-TOC indices, so the lookup
    /// goes through [`cdname::block_for_extraction_index`] (`+2`).
    pub fn label_for_extraction_index(&self, entry_idx: usize) -> Option<&str> {
        cdname::block_for_extraction_index(&self.map, entry_idx as u32)
    }

    /// Which kingdom the PROT **extraction** entry `entry_idx` falls in, or
    /// `None` when its block is not a scene the table names.
    pub fn kingdom_for_extraction_index(&self, entry_idx: usize) -> Option<Kingdom> {
        self.label_for_extraction_index(entry_idx)
            .and_then(kingdom_for_label)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_prot::cdname::{RAW_TOC_INDEX_OFFSET, parse_str};

    /// A trimmed CDNAME in the real disc's block order, including the blocks
    /// whose position misleads about their kingdom.
    fn sample_map() -> IndexMap {
        parse_str(
            "#define town01 3\n\
             #define vell 45\n\
             #define suimon 77\n\
             #define map01 85\n\
             #define garmel 94\n\
             #define vozz 103\n\
             #define jiji 137\n\
             #define retock 145\n\
             #define rikuroa 155\n\
             #define geremi 165\n\
             #define conc 191\n\
             #define tunnela 235\n\
             #define map02 244\n\
             #define tower 254\n\
             #define retona 290\n\
             #define town0d 347\n\
             #define map03 391\n\
             #define doman 399\n\
             #define jou 630\n\
             #define battle_data 865\n",
        )
        .unwrap()
    }

    /// Convert a scene NAME to its extraction-entry index (raw − offset) so the
    /// tests can assert kingdom membership by the names a human recognises.
    fn ext_index_of(map: &IndexMap, name: &str) -> usize {
        let (raw, _) = cdname::block_range_for_name(map, name).unwrap();
        (raw - RAW_TOC_INDEX_OFFSET) as usize
    }

    #[test]
    fn scenes_resolve_to_the_kingdom_they_are_played_in() {
        let map = sample_map();
        let km = KingdomMap::from_cdname(&map).unwrap();
        let kingdom = |name: &str| km.kingdom_for_extraction_index(ext_index_of(&map, name));

        for drake in ["town01", "vell", "suimon", "map01"] {
            assert_eq!(kingdom(drake), Some(Kingdom::Drake), "{drake}");
        }
        // Filed after map01, but Drake: map01's doors lead to them.
        for drake in ["garmel", "vozz", "jiji", "rikuroa"] {
            assert_eq!(kingdom(drake), Some(Kingdom::Drake), "{drake}");
        }
        for sebucus in ["retock", "geremi", "tunnela", "map02", "tower", "retona"] {
            assert_eq!(kingdom(sebucus), Some(Kingdom::Sebucus), "{sebucus}");
        }
        for karisto in ["conc", "town0d", "map03", "doman", "jou"] {
            assert_eq!(kingdom(karisto), Some(Kingdom::Karisto), "{karisto}");
        }
        // A non-scene block resolves to no kingdom.
        assert_eq!(kingdom("battle_data"), None);
    }

    #[test]
    fn every_entry_of_a_block_shares_its_kingdom() {
        let map = sample_map();
        let km = KingdomMap::from_cdname(&map).unwrap();
        // rikuroa spans raw 155..165 -> extraction 153..163.
        let start = ext_index_of(&map, "rikuroa");
        for idx in start..start + 10 {
            assert_eq!(km.kingdom_for_extraction_index(idx), Some(Kingdom::Drake));
        }
        assert_eq!(
            km.kingdom_for_extraction_index(start + 10),
            Some(Kingdom::Sebucus),
            "geremi follows rikuroa"
        );
    }

    #[test]
    fn a_map_without_overworlds_yields_no_resolver() {
        let map = parse_str("#define town01 3\n#define cave01 38\n").unwrap();
        assert!(KingdomMap::from_cdname(&map).is_none());
    }

    #[test]
    fn no_label_is_tagged_twice() {
        let mut seen = std::collections::BTreeSet::new();
        for (_, labels) in SCENE_KINGDOMS {
            for l in *labels {
                assert!(seen.insert(*l), "{l} tagged twice");
            }
        }
        for l in LATE_STORY_RETURNS {
            assert_eq!(kingdom_for_label(l), Some(Kingdom::Karisto), "{l}");
        }
    }
}
