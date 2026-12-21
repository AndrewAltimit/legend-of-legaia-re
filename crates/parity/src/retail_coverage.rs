//! Capture coverage: what the retail comparison corpus *shows*, read off each
//! library state's RAM with no engine run, plus the disc's own lists of what
//! there is to show.
//!
//! The corpus ([`crate::retail_compare`]) scores the engine at every captured
//! moment, so its headline is only as broad as the moments it holds. This
//! module is the denominator half: for every corpus state it records the
//! scene, the class and - on a battle state - who is acting and with what
//! ([`CensusBattle`]); from the disc it lists every monster record with the
//! attacks it can use, every spell-table record with its cast class, every
//! party art, every battle item and every scene's MAN formation rows. `scripts/ci/capture-coverage.py` joins
//! the two into the per-item worklist (`docs/tooling/capture-coverage.md`).
//!
//! Nothing here writes disc bytes into a committed file: the census JSON
//! carries names read off the disc and lives under the gitignored report
//! directory.

use std::collections::BTreeMap;
use std::path::Path;

use anyhow::{Context, Result};
use psx_ram_image::ScenarioManifest;
use serde::Serialize;

use legaia_art::super_art::SUPER_ARTS;
use legaia_art::tables::art_display_name;
use legaia_art::{ActionConstant, Character, Command, MIRACLE_ARTS};

use crate::retail_compare::{StateClass, enumerate_corpus, read_retail};

mod scene_lists;
pub use scene_lists::{CensusRecord, CensusSceneParts, scene_lists};

/// The battle-action state bands in which an action is on screen
/// (`docs/subsystems/battle-action.md`, outer dispatch): the attack chain
/// `0x14..=0x20`, the magic / item flow `0x28..=0x2E`, the summon flow
/// `0x32..=0x38`, the spirit bands `0x3C..=0x48` and the capture-class
/// module sequence `0x6E..=0x71`.
pub fn action_band(action_state: u8) -> Option<&'static str> {
    match action_state {
        0x14..=0x20 => Some("attack"),
        0x28..=0x2E => Some("magic"),
        0x32..=0x38 => Some("summon"),
        0x3C..=0x48 => Some("spirit"),
        0x50..=0x52 | 0x5A => Some("cleanup"),
        0x64..=0x6B => Some("run"),
        0x6E..=0x71 => Some("module"),
        _ => None,
    }
}

/// The system flags a script's 12-bit operand can name.
const SYSTEM_FLAGS: u16 = 0x1000;

/// What a battle state shows.
#[derive(Debug, Clone, Serialize)]
pub struct CensusBattle {
    /// Formation-cell monster ids (1-based archive ids).
    pub monster_ids: Vec<u8>,
    /// `0x8007BD10[..]`: the present party, 1-based roster ids.
    pub party: Vec<u8>,
    /// `ctx[+0x06]`.
    pub flow: u8,
    /// `ctx[+0x07]`.
    pub action_state: u8,
    /// [`action_band`] of the action state.
    pub band: Option<&'static str>,
    /// `ctx[+0x13]`: the seat the action SM runs (`0..3` party, `3..` monster).
    pub active_seat: u8,
    /// The monster id standing on the active seat, when it is a monster seat.
    pub active_monster: Option<u8>,
    /// The active seat's committed category `+0x1DE`.
    pub category: u8,
    /// The active seat's queued action `+0x1DF` (a spell id on a cast).
    pub queued_action: u8,
    /// The art a party seat's committed attack queue plays ([`queue_art`]);
    /// `None` for a raw direction chain and any other action.
    pub art: Option<String>,
    /// `0x8007B7FC`: non-zero on a fight entered by battle id.
    pub battle_id: u8,
    /// The scripted-fight bit.
    pub scripted: bool,
    /// Each drawn seat's `(slot, committed clip)`.
    pub clips: Vec<(u8, u8)>,
    /// Each party seat's first five equipment bytes (record `+0x196`), which
    /// pick its body sections and its four direction swings.
    pub equipped: Vec<[u8; 5]>,
}

/// One corpus state as the census reads it.
#[derive(Debug, Clone, Serialize)]
pub struct CensusState {
    pub label: String,
    pub emulator: String,
    pub fingerprint: String,
    pub resident_patch: Option<String>,
    pub class: Option<StateClass>,
    /// The loaded scene (the label a pending scene-change packet wrote is
    /// [`Self::pending_scene`]).
    pub scene: String,
    pub pending_scene: Option<String>,
    pub game_mode: u8,
    /// Whether the state carries a displayed frame.
    pub has_frame: bool,
    /// A menu state's sub-screen word `DAT_801E46A4`.
    pub menu_subscreen: Option<u8>,
    /// Why a battle / menu state is not one the seed drives to, when it is not.
    pub not_seedable: Option<String>,
    pub battle: Option<CensusBattle>,
    /// A field state's contexts the script runner steps (`+0x10 & 0x100`,
    /// `FUN_80039B7C`), by flat MAN index: the records on screen.
    pub running: Vec<u16>,
    /// Every system flag the state holds raised (the `0x80085758` bank): which
    /// records' gates stand open, and which variant of its scene it shows.
    pub flags: Vec<u16>,
    /// Why the state did not read.
    pub error: Option<String>,
}

/// One monster record and what it can do.
#[derive(Debug, Clone, Serialize)]
pub struct CensusMonster {
    pub id: u16,
    pub name: String,
    /// Global spell ids the AI casts by name (record `+0x21..=+0x23`).
    pub magic_attacks: Vec<u8>,
    /// Rollable castable action entries (`MonsterSpell::is_castable`).
    pub castable_entries: usize,
    /// The Seru this monster is, when it is one.
    pub seru_id: u8,
    /// The action gauge a turn's swings are paid from (record `+0x0E`).
    pub agility: u16,
    /// Every action entry of the record: the clips the monster can play.
    pub clips: Vec<CensusClip>,
}

/// One action entry of a monster record.
#[derive(Debug, Clone, Serialize)]
pub struct CensusClip {
    /// The entry index the battle engine stages (actor `+0x1D9` / `+0x1DA`).
    pub entry: u8,
    /// The action tag (entry `+0x00`): idle, walk, reaction, swing or cast.
    pub tag: u8,
    /// The gauge cost (entry `+0x74`); `0xFF` is never rolled.
    pub cost: u8,
    /// The AI's physical pick can roll it.
    pub rolled: bool,
    /// Fingerprint of the entry's head and keyframes. Two monsters' entries on
    /// one fingerprint play the same motion, effects, cues and hits.
    pub data: String,
}

/// Fingerprint of what a clip shows: its head (effects, cues, hit beats,
/// motion, tint class) and its keyframes. The power bytes, the block-relative
/// clip-morph indexes and the gauge cost are left out: they move no picture.
fn clip_fingerprint(a: &legaia_actor_formats::monster_archive::MonsterAnimation) -> String {
    let mut bytes = a.effect_script.clone();
    for (i, b) in bytes.iter_mut().enumerate() {
        if i < 0x0C || i == 0x74 {
            *b = 0;
        }
    }
    for p in a.frames.iter().flatten() {
        bytes.extend(format!("{p:?}").bytes());
    }
    format!(
        "{:016x}",
        legaia_actor_formats::monster_archive::fnv1a64(&bytes)
    )
}

/// The action entries of monster `r`, with a fingerprint of what each plays.
fn monster_clips(
    archive: &[u8],
    r: &legaia_actor_formats::monster_archive::MonsterRecord,
) -> Vec<CensusClip> {
    let anims = legaia_actor_formats::monster_archive::animations_by_entry(archive, r.id)
        .ok()
        .flatten()
        .unwrap_or_default();
    r.spells
        .iter()
        .filter_map(|s| {
            let a = anims.get(s.entry_index as usize)?.as_ref()?;
            Some(CensusClip {
                entry: s.entry_index,
                tag: s.id,
                cost: s.agl_cost,
                rolled: s.is_castable(),
                data: clip_fingerprint(a),
            })
        })
        .collect()
}

/// One spell-table record.
#[derive(Debug, Clone, Serialize)]
pub struct CensusSpell {
    pub id: u8,
    pub name: Option<String>,
    /// Record `+0`: `0x32` player summon, `0x14` plain cast, `0x63` capture class.
    pub class: u8,
    pub sub_class: u8,
    /// The slot-B module the cast pages, when it pages one: the summon band
    /// `0x81..=0xA0` pages `id - 0x79 + 0x37F` (PROT `0903..0934`), the
    /// capture class `0x28 + sub + 0x37F` (PROT `0935..0966`).
    pub module_prot: Option<u16>,
}

/// One party art: a row of the executable's arts table, or a Super Art of the
/// battle overlay's find / replace table.
#[derive(Debug, Clone, Serialize)]
pub struct CensusArt {
    /// 1-based roster id.
    pub character: u8,
    pub name: String,
    /// `regular`, `hyper`, `super` or `miracle`.
    pub kind: &'static str,
}

/// One direction swing of a character: what the arm, the leg or the weapon
/// worn in its section makes it.
#[derive(Debug, Clone, Serialize)]
pub struct CensusSwing {
    /// 1-based roster id.
    pub character: u8,
    /// The queue byte, `0x0C..=0x0F` (Left, Right, Down, Up).
    pub slot: u8,
    /// The equipment section (`2..=4`) and the item there (`0` = default).
    pub section: usize,
    pub item: u32,
    pub cost: u8,
    /// Fingerprint of the swing's head and keyframes ([`CensusClip::data`]).
    pub data: String,
}

/// Every direction swing the three player battle files hold.
fn party_swings(extracted: &Path) -> Result<Vec<CensusSwing>> {
    use legaia_actor_formats::battle_char_assembly::{SECTION_COUNT, swing_battle_animations};
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(extracted)?;
    let mut out: Vec<CensusSwing> = Vec::new();
    for character in 1..=3u8 {
        let raw = index.entry_bytes_extended(
            legaia_engine_battle::battle_party_form::PLAYER_BATTLE_FILE_BASE + character as u32 - 1,
        )?;
        let pack = legaia_actor_formats::battle_data_pack::parse(&raw)?;
        let ids: std::collections::BTreeSet<u32> = pack.records.iter().map(|r| r.id).collect();
        for id in ids {
            let equipped = [u8::try_from(id).unwrap_or(0); SECTION_COUNT];
            for s in swing_battle_animations(&raw, &pack, &equipped)? {
                if s.item_id == id {
                    out.push(CensusSwing {
                        character,
                        slot: s.slot,
                        section: s.section,
                        item: id,
                        cost: s.cost,
                        data: clip_fingerprint(&s.anim),
                    });
                }
            }
        }
    }
    Ok(out)
}

/// One item usable from the battle item window.
#[derive(Debug, Clone, Serialize)]
pub struct CensusItem {
    pub id: u8,
    pub name: String,
    /// The effect descriptor's class byte.
    pub class: u8,
    /// Aimed at the enemy side: an attack item.
    pub enemy_side: bool,
}

/// One scene's MAN formation rows.
#[derive(Debug, Clone, Serialize)]
pub struct CensusScene {
    pub label: String,
    pub define: u32,
    /// Each rollable row's monster ids.
    pub formations: Vec<Vec<u16>>,
    /// The talk and beat records of partitions 1 and 2.
    pub records: Vec<CensusRecord>,
    pub parts: CensusSceneParts,
}

/// The disc's lists.
#[derive(Debug, Clone, Serialize)]
pub struct CensusDisc {
    pub monsters: Vec<CensusMonster>,
    pub spells: Vec<CensusSpell>,
    pub arts: Vec<CensusArt>,
    pub items: Vec<CensusItem>,
    pub swings: Vec<CensusSwing>,
    pub scenes: Vec<CensusScene>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Census {
    pub states: Vec<CensusState>,
    pub disc: CensusDisc,
}

/// The slot-B module a spell record pages (see [`CensusSpell::module_prot`]).
///
/// The summon band pages by id, whatever the record's class byte: the two
/// ally-side Seru (`0x83` Vera, `0x89` Orb) carry another class and still run
/// the summon flow `0x32..=0x38` on their own module.
pub fn spell_module_prot(id: u8, class: u8, sub_class: u8) -> Option<u16> {
    match (id, class) {
        // `FUN_8003EC70(id - 0x79)`, extraction = param + 0x37F.
        (0x81..=0xA0, _) => Some(id as u16 - 0x79 + 0x37F),
        (_, 0x63) => Some(sub_class as u16 + 0x28 + 0x37F),
        _ => None,
    }
}

/// The playable character behind a 1-based roster id.
fn roster_character(id: u8) -> Option<Character> {
    match id {
        1 => Some(Character::Vahn),
        2 => Some(Character::Noa),
        3 => Some(Character::Gala),
        _ => None,
    }
}

/// The art a committed attack queue (`+0x1DF..`, zero-terminated) plays: the
/// Miracle Art whose replacement string it is, else the Super Art whose
/// `replace` string it ends with, else the last art behind a starter (`0x19`
/// regular, `0x1A` Hyper). `None` when the queue holds swings alone.
pub fn queue_art(character: Character, queue: &[u8]) -> Option<String> {
    let len = queue.iter().position(|&b| b == 0).unwrap_or(queue.len());
    let queue = &queue[..len];
    if let Some(m) = MIRACLE_ARTS.iter().find(|m| {
        m.character == character
            && m.replacement
                .iter()
                .map(|a| a.as_byte())
                .eq(queue.iter().copied())
    }) {
        return Some(m.name.to_string());
    }
    if let Some(s) = SUPER_ARTS
        .iter()
        .find(|s| s.character == character && queue.ends_with(s.replace))
    {
        return Some(s.name.to_string());
    }
    let starter = queue.iter().rposition(|b| matches!(b, 0x19 | 0x1A))?;
    let art = ActionConstant::from_byte(*queue.get(starter + 1)?)?;
    // Noa's Hurricane Kick is three chained records under one name.
    if character == Character::Noa && matches!(art.as_byte(), 0x1C..=0x1E) {
        return Some("Hurricane Kick".into());
    }
    art_display_name(character, art).map(str::to_string)
}

fn read_state(
    entry: &crate::retail_compare::CorpusEntry,
    scus: &[u8],
    cdname: &legaia_prot::cdname::IndexMap,
) -> CensusState {
    let mut st = CensusState {
        label: entry.label.clone(),
        emulator: entry.emulator.to_string(),
        fingerprint: entry.fingerprint.chars().take(16).collect(),
        resident_patch: entry.resident_patch.clone(),
        class: None,
        scene: String::new(),
        pending_scene: None,
        game_mode: 0,
        has_frame: false,
        menu_subscreen: None,
        not_seedable: None,
        battle: None,
        running: Vec::new(),
        flags: Vec::new(),
        error: None,
    };
    let mut obs = match read_retail(entry, scus) {
        Ok(o) => o,
        Err(e) => {
            st.error = Some(format!("{e:#}"));
            return st;
        }
    };
    obs.settle_on_loaded_scene(cdname);
    st.class = Some(obs.class);
    st.scene = obs.scene.clone();
    st.pending_scene = obs.pending_scene.clone();
    st.game_mode = obs.game_mode;
    st.has_frame = obs.frame.is_some();
    st.menu_subscreen = obs.menu_word;
    st.running = obs
        .actor_facings
        .iter()
        .filter(|a| a.flags & 0x100 != 0)
        .map(|a| a.flat)
        .collect();
    if let Some(save) = &obs.save {
        st.flags = (0..SYSTEM_FLAGS)
            .filter(|&f| crate::retail_compare::system_flag_held(save, f))
            .collect();
    }
    if let Some(Err(why)) = &obs.menu {
        st.not_seedable = Some(why.clone());
    }
    match &obs.battle {
        Some(Ok(b)) => {
            let active_monster = (b.active_actor >= 3)
                .then(|| b.monster_ids.get(b.active_actor as usize - 3).copied())
                .flatten();
            st.battle = Some(CensusBattle {
                monster_ids: b.monster_ids.clone(),
                party: b.seat_chars.clone(),
                flow: b.flow,
                action_state: b.action_state,
                band: action_band(b.action_state),
                active_seat: b.active_actor,
                active_monster,
                category: b.queued_category,
                queued_action: b.queued_action,
                art: (b.queued_category == 3)
                    .then(|| b.seat_chars.get(b.active_actor as usize).copied())
                    .flatten()
                    .and_then(roster_character)
                    .and_then(|c| queue_art(c, &b.committed_queue)),
                battle_id: b.battle_id,
                scripted: b.scripted,
                clips: b.clip_cursors.iter().map(|c| (c.0, c.1)).collect(),
                equipped: b
                    .seat_chars
                    .iter()
                    .map(|&c| {
                        let worn = obs
                            .save
                            .as_ref()
                            .and_then(|s| s.party.members.get((c as usize).checked_sub(1)?))
                            .map(|r| r.equipment().slots);
                        std::array::from_fn(|i| worn.map_or(0, |w| w[i]))
                    })
                    .collect(),
            });
        }
        Some(Err(why)) => st.not_seedable = Some(why.clone()),
        None => {}
    }
    st
}

fn disc_lists(
    extracted: &Path,
    scus: &[u8],
    cdname: &legaia_prot::cdname::IndexMap,
) -> Result<CensusDisc> {
    let archive_path = extracted.join("PROT").join("0867_battle_data.BIN");
    let archive =
        std::fs::read(&archive_path).with_context(|| format!("read {}", archive_path.display()))?;
    let monsters = legaia_actor_formats::monster_archive::records(&archive)?
        .into_iter()
        .map(|r| CensusMonster {
            id: r.id,
            agility: r.agility(),
            clips: monster_clips(&archive, &r),
            castable_entries: r.spells.iter().filter(|s| s.is_castable()).count(),
            name: r.name,
            magic_attacks: r.magic_attacks,
            seru_id: r.seru_id,
        })
        .collect();
    let table =
        legaia_game_tables::spell_names::SpellNameTable::from_scus(scus).context("spell table")?;
    let spells = (0..table.len())
        .filter_map(|i| {
            let id = u8::try_from(i).ok()?;
            let e = table.entry(id)?;
            Some(CensusSpell {
                id,
                name: e.name.clone(),
                class: e.class,
                sub_class: e.sub_class,
                module_prot: spell_module_prot(id, e.class, e.sub_class),
            })
        })
        .collect();
    let mut arts: Vec<CensusArt> = legaia_art::arts_table::parse_from_scus(scus)
        .context("arts table")?
        .into_iter()
        .map(|a| {
            // A Hyper Art's command opens on the Ra-Seru arm.
            let ra_seru = if a.character == Character::Noa {
                Command::Left
            } else {
                Command::Right
            };
            CensusArt {
                character: a.character as u8 + 1,
                kind: match (a.is_miracle, a.commands.first() == Some(&ra_seru)) {
                    (true, _) => "miracle",
                    (_, true) => "hyper",
                    _ => "regular",
                },
                // The Miracle rows spell the character's name with an escape.
                name: MIRACLE_ARTS
                    .iter()
                    .find(|m| a.is_miracle && m.character == a.character)
                    .map_or(a.name, |m| m.name.to_string()),
            }
        })
        .collect();
    arts.extend(SUPER_ARTS.iter().map(|s| CensusArt {
        character: s.character as u8 + 1,
        name: s.name.to_string(),
        kind: "super",
    }));
    let effects = legaia_game_tables::item_effect::ItemEffectTable::from_scus(scus)
        .context("item effect table")?;
    let names =
        legaia_game_tables::item_names::ItemNameTable::from_scus(scus).context("item names")?;
    let items = (1..=u8::MAX)
        .filter_map(|id| {
            let e = effects.effect(id).filter(|e| e.battle_usable())?;
            // Equipment shares the index byte; only a kind-2 row reads the
            // effect table.
            if effects.kind(id) != 2 {
                return None;
            }
            Some(CensusItem {
                id,
                name: names.name(id).filter(|n| !n.is_empty())?.to_string(),
                class: e.class,
                enemy_side: e.enemy_side(),
            })
        })
        .collect();
    let index = legaia_engine_scene::scene::ProtIndex::open_extracted(extracted)?;
    let mut scenes = Vec::new();
    let mut seen = std::collections::BTreeSet::new();
    for (&define, label) in cdname {
        if !seen.insert(label.clone()) {
            continue;
        }
        let Ok(scene) = legaia_engine_scene::scene::Scene::load(&index, label) else {
            continue;
        };
        let Ok(Some(man)) = scene.field_man_payload(&index) else {
            continue;
        };
        let formations = legaia_engine_battle::encounter_man::formation_defs_from_man(&man)
            .into_iter()
            .map(|f| f.slots.iter().map(|s| s.monster_id).collect())
            .collect();
        let (mut triggers, fallback) = scene.field_tile_triggers(&index).unwrap_or_default();
        triggers.extend(fallback);
        let (records, parts) = scene_lists(&man, &triggers).unwrap_or_default();
        scenes.push(CensusScene {
            label: label.clone(),
            define,
            formations,
            records,
            parts,
        });
    }
    Ok(CensusDisc {
        monsters,
        spells,
        arts,
        items,
        swings: party_swings(extracted)?,
        scenes,
    })
}

/// Read every corpus state and the disc's lists.
pub fn census(
    extracted: &Path,
    library: &Path,
    manifest: &ScenarioManifest,
    filter: Option<&str>,
    jobs: usize,
) -> Result<Census> {
    let scus = std::fs::read(extracted.join("SCUS_942.54"))
        .with_context(|| format!("read {}/SCUS_942.54", extracted.display()))?;
    let cdname = legaia_prot::cdname::parse(&extracted.join("CDNAME.TXT"))?;
    let entries: Vec<_> = enumerate_corpus(manifest, library)
        .into_iter()
        .filter(|entry| {
            filter.is_none_or(|f| {
                f.split(',')
                    .any(|alt| !alt.is_empty() && entry.label.contains(alt))
            })
        })
        .collect();
    let states = crate::parallel::parallel_map(&entries, jobs, |entry| {
        crate::retail_compare_image::set_capture_emulator(entry.emulator);
        read_state(entry, &scus, &cdname)
    });
    let disc = disc_lists(extracted, &scus, &cdname)?;
    Ok(Census { states, disc })
}

/// Per-class counts of a census, for the CLI's one-line summary.
pub fn class_counts(c: &Census) -> BTreeMap<String, usize> {
    let mut out = BTreeMap::new();
    for s in &c.states {
        let k = s
            .class
            .and_then(|c| serde_json::to_value(c).ok())
            .and_then(|v| v.as_str().map(str::to_string))
            .unwrap_or_else(|| "unreadable".into());
        *out.entry(k).or_default() += 1;
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn summon_and_capture_modules_land_on_their_bands() {
        // Gimard, the first summon-class id, pages PROT 0903; Ozma (0xA0)
        // the band's last, 0934.
        assert_eq!(spell_module_prot(0x81, 0x32, 0), Some(903));
        assert_eq!(spell_module_prot(0xA0, 0x32, 0), Some(934));
        // Capture class: sub-id 0 is 0935, sub-id 31 is 0966.
        assert_eq!(spell_module_prot(0x4A, 0x63, 0), Some(935));
        assert_eq!(spell_module_prot(0xAD, 0x63, 31), Some(966));
        // Vera's class byte is not the summon class; it still pages 0905.
        assert_eq!(spell_module_prot(0x83, 0x00, 0x03), Some(905));
        // A plain cast pages nothing.
        assert_eq!(spell_module_prot(0x27, 0x14, 0), None);
    }

    #[test]
    fn a_queue_names_the_art_it_plays() {
        let art = |c, q: &[u8]| queue_art(c, q);
        // Queues read off retail states at actor +0x1DF.
        assert_eq!(
            art(
                Character::Vahn,
                &[
                    0x0C, 0x0D, 0x0E, 0x0F, 0x1A, 0x22, 0x28, 0x23, 0x27, 0x20, 0x2A, 0
                ]
            )
            .as_deref(),
            Some("Vahn's Craze")
        );
        assert_eq!(
            art(
                Character::Noa,
                &[0x0F, 0x0F, 0x0C, 0x0E, 0x19, 0x22, 0x0E, 0x1A, 0x2F, 0]
            )
            .as_deref(),
            Some("Super Javelin")
        );
        assert_eq!(
            art(Character::Vahn, &[0x0F, 0x0E, 0x19, 0x27, 0, 0]).as_deref(),
            Some("Somersault")
        );
        assert_eq!(art(Character::Vahn, &[0x0E, 0x0D, 0x0F, 0x0C, 0]), None);
        assert_eq!(art(Character::Gala, &[0, 0x19, 0x27]), None);
    }

    #[test]
    fn action_bands_follow_the_outer_dispatch() {
        assert_eq!(action_band(0x35), Some("summon"));
        assert_eq!(action_band(0x6F), Some("module"));
        assert_eq!(action_band(0x19), Some("attack"));
        assert_eq!(action_band(0xFF), None);
        assert_eq!(action_band(0x00), None);
    }
}
