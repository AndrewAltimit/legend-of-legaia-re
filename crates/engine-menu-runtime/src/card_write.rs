//! Writing a live session into a mounted memory-card image - the one kernel
//! both play hosts' **card Save** commit.
//!
//! The browser rack wrote cards from the start; the native window refused a
//! Save into its `--card` port because the write lived in the page crate.
//! Everything that decides the bytes lives here now, so a block written by
//! either host is the same block:
//!
//! * [`card_save_index`] - which save number the block is filed under (its
//!   own filename's number on an overwrite, else the lowest number the
//!   card's directory does not already file - retail's own classification
//!   `classify_card_directory` answers "taken").
//! * [`retail_block_icon`] - the slot's portrait, off the disc's save-icon
//!   sheet.
//! * [`write_save_into_card`] - the SC payload, the engine ext tail, the
//!   resume point, the block identity, and the directory claim for a block
//!   that was free.
//!
//! What stays with each host is only where the card's bytes go afterwards:
//! the page marks the card dirty for the player to export, the native window
//! writes the image back to the file it mounted.

use legaia_save::card::{self, RetailBlockIcon};
use legaia_save::emu::MountedCard;
use legaia_save::{SaveFile, SaveResume};

use legaia_engine_menus::save_select::{
    CARD_SLOT_CLASSES, SlotContent, card_dir_entries, card_dir_slot_of, card_directory_scan,
    card_free_blocks, classify_card_directory,
};

/// The save number a rack *prefers* for a block it claims.
///
/// Retail's number comes from the save-select list position
/// (`_DAT_801F0210`), which is independent of the block the BIOS happens to
/// place the file in - a real card can hold `-01` in block 1 and `-00` in
/// block 2. A rack addressing blocks has no such list, so it starts from the
/// block; [`card_save_index`] reconciles that against the card.
pub fn preferred_slot_for_block(block: u8) -> u32 {
    u32::from(block.saturating_sub(1))
}

/// The save number to stamp into `block` of `card`.
///
/// * **The block already carries a Legaia save.** Its number is the one in
///   its own filename, because an overwrite does not re-claim the directory
///   frame - a different number would leave the block's title digits and its
///   filename disagreeing about which save it is.
/// * **The block is free.** Take [`preferred_slot_for_block`] unless the card
///   already files a save under it, in which case take the lowest number it
///   does not. Filenames on a card must be unique - the BIOS directory is
///   keyed by them.
///
/// Which numbers are taken is answered by retail's own walk:
/// `classify_card_directory` (`FUN_801E1208`) stamps
/// [`SlotContent::LegaiaSave`] on every save number a directory names, over
/// the free-block budget the preview grid prices.
pub fn card_save_index(card: &MountedCard, block: u8) -> u32 {
    let existing = card
        .block_is_save_start(block)
        .then(|| card.dir_frame(block))
        .flatten()
        .and_then(|f| card_dir_slot_of(f.get(0x0A..)?));
    if let Some(index) = existing {
        return index as u32;
    }
    let entries = card_dir_entries(card);
    let (dir_table, dir_count) = card_directory_scan(&entries);
    let free = card_free_blocks(&dir_table, dir_count).max(0) as u32;
    let names: Vec<&[u8]> = entries.iter().map(|e| e.name.as_slice()).collect();
    let classes = classify_card_directory(&names, free);
    let taken = |n: u32| {
        classes
            .get(n as usize)
            .is_some_and(|c| *c == SlotContent::LegaiaSave)
    };
    let preferred = preferred_slot_for_block(block);
    if !taken(preferred) {
        return preferred;
    }
    (0..CARD_SLOT_CLASSES as u32)
        .find(|n| !taken(*n))
        // A full class array means every number is spoken for; keeping the
        // preference leaves the collision visible rather than silently
        // renumbering to a wrong block.
        .unwrap_or(preferred)
}

/// Have `card` use the file names of the disc `index` reads: a European disc
/// files its saves under its own product code. Every host calls it when it
/// mounts a card, so the save screens list the disc's own saves first.
pub fn name_card_for_disc(card: &mut MountedCard, index: &legaia_engine_scene::scene::ProtIndex) {
    if let Some(version) = index.disc_version() {
        card.name_for(&version.serial());
    }
}

/// The memory-card portrait for save number `slot`, read off the disc's
/// portrait sheet (`legaia_ui_formats::save_icon`, PROT 899).
///
/// `None` when the sheet cannot be read or the slot is one the sheet does not
/// cover - the block-identity write then leaves the icon region as found
/// rather than stamping a wrong one.
pub fn retail_block_icon(
    index: &legaia_engine_scene::scene::ProtIndex,
    slot: u32,
) -> Option<RetailBlockIcon> {
    let entry = index
        .entry_bytes(legaia_ui_formats::save_icon::PROT_ENTRY as u32)
        .ok()?;
    let sheet = legaia_ui_formats::save_icon::parse_entry(&entry).ok()?;
    // The slot -> tile mapping is retail's own (`0x3C0 + slot * 4`
    // halfwords), so it goes through the port rather than being open-coded
    // even though the map is the identity.
    let tile = legaia_ui_formats::save_icon::tile_for_slot(slot as usize);
    if tile >= legaia_ui_formats::save_icon::USABLE_TILE_COUNT {
        return None;
    }
    Some(RetailBlockIcon {
        clut: sheet.tile_clut_bytes(tile).ok()?,
        pixels: sheet.tile_block_pixels(tile).ok()?,
    })
}

/// The save-title template off the disc's menu overlay
/// (`legaia_ui_formats::save_icon::title_template`, PROT 899), or `None`
/// when it cannot be read - a free block's title then stays empty.
pub fn retail_block_title_template(
    index: &legaia_engine_scene::scene::ProtIndex,
) -> Option<[u8; card::RETAIL_TITLE_TEMPLATE_LEN]> {
    let entry = index
        .entry_bytes(legaia_ui_formats::save_icon::PROT_ENTRY as u32)
        .ok()?;
    legaia_ui_formats::save_icon::title_template(&entry)
}

/// What [`write_save_into_card`] did.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CardWrite {
    /// The save number the block was filed under.
    pub save_slot: u32,
    /// `false` when the engine-only ext blob was too large for the block's
    /// unread tail and was withheld (the retail payload is written either
    /// way).
    pub ext_written: bool,
    /// `true` when the block was free and its directory frame was claimed.
    pub claimed: bool,
}

/// Write `sf` + `resume` into `block` of `card`, in place.
///
/// Every byte outside the block (other saves, the container header) is
/// preserved, so the result is still the player's own card. In order:
///
/// 1. the SC payload, rebuilt from the save ([`SaveFile::write_into_retail_sc_block`]);
/// 2. the engine-only half - play clock, party composition, per-character
///    ext, chain library - into the block's unread tail (`0x1A18..0x1FFC`,
///    zero on every retail card and never copied back by retail's loader),
///    withheld rather than failing when it does not fit;
/// 3. the resume point into retail's own fields (scene label `+0x408`,
///    banner name `+0x200`);
/// 4. the block identity - the save number in the title and the slot's
///    portrait - which the payload writer cannot derive;
/// 5. the directory claim, for a block that was free.
///
/// `icon` is the caller's [`retail_block_icon`] for the save number this
/// resolves; pass `index` to have it looked up here.
pub fn write_save_into_card(
    card: &mut MountedCard,
    block: u8,
    sf: &SaveFile,
    resume: &SaveResume,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> Result<CardWrite, String> {
    let save_slot = card_save_index(card, block);
    write_save_into_block(card, block, save_slot, sf, resume, index)
}

/// The card block a Save into grid `cell` writes: the block whose file
/// already carries save number `cell`, else the lowest free block - where
/// the BIOS creates the file retail opens by name (`bu..:BASCUS-94254PRO-NN`
/// for the list position it stands on). `None` on a card with neither.
pub fn card_block_for_cell(card: &MountedCard, cell: u8) -> Option<u8> {
    card.block_of_save_number(usize::from(cell))
        .or_else(|| card.first_free_block())
}

/// Write `sf` + `resume` as save number `cell` - the grid cell the player
/// picked - into the block [`card_block_for_cell`] resolves, filing a new
/// file under that number. The cell, not the block, is the save number: it
/// is what the title digits, the icon and the filename carry, and where the
/// grid shows the save on the next read.
pub fn write_save_into_cell(
    card: &mut MountedCard,
    cell: u8,
    sf: &SaveFile,
    resume: &SaveResume,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> Result<CardWrite, String> {
    let block = card_block_for_cell(card, cell)
        .ok_or_else(|| format!("card has no block for save {} (full)", u32::from(cell) + 1))?;
    write_save_into_block(card, block, u32::from(cell), sf, resume, index)
}

fn write_save_into_block(
    card: &mut MountedCard,
    block: u8,
    save_slot: u32,
    sf: &SaveFile,
    resume: &SaveResume,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> Result<CardWrite, String> {
    let icon = index.and_then(|i| retail_block_icon(i, save_slot));
    if let Some(index) = index {
        name_card_for_disc(card, index);
    }
    // The file carries the playing disc's own name: a new file is created
    // under it, and a file of another release is renamed, as retail erases
    // an old-prefix file and creates its own.
    let name = card.naming.filename(save_slot);
    if card.block_is_save_start(block)
        && !card
            .file_name(block)
            .starts_with(card.naming.own.as_bytes())
    {
        card.rename_save(block, &name);
    }
    let hz = card::save_clock_hz(if card.block_is_save_start(block) {
        card.file_name(block)
    } else {
        name.as_bytes()
    });
    let view = card.view;
    let was_active = view.block_is_save_start(&card.bytes, block);
    let sc = view
        .sc_block_mut(&mut card.bytes, block)
        .ok_or_else(|| format!("card has no block {block}"))?;
    sf.write_into_retail_sc_block_at(sc, hz)
        .map_err(|e| format!("save: {e}"))?;
    let ext_written = sf
        .write_engine_ext_into_retail_sc_block(sc)
        .map_err(|e| format!("save: {e}"))?;
    resume
        .write_into_retail_sc_block(sc)
        .map_err(|e| format!("save: {e}"))?;
    // The resume scene's CDNAME define, the index word beside its label.
    if let Some(define) = index
        .filter(|_| !resume.scene.is_empty())
        .and_then(|i| i.block_range(&resume.scene))
        .map(|(raw, _)| raw)
    {
        card::write_retail_scene_index(sc, define).map_err(|e| format!("save: {e}"))?;
    }
    // A free block has no title; stamp retail's template so the BIOS card
    // browser names the save (the identity below patches its digits).
    if let Some(template) = index.and_then(retail_block_title_template) {
        card::write_retail_block_title(sc, &template).map_err(|e| format!("save: {e}"))?;
    }
    card::write_retail_block_identity(sc, save_slot, hz, icon.as_ref())
        .map_err(|e| format!("save: {e}"))?;
    if !was_active {
        view.claim_block(&mut card.bytes, block, &name)
            .map_err(|e| format!("{e}"))?;
    }
    card.dirty = true;
    // An ironman run keeps one save: every other save of the run goes.
    let run_id = ironman_run_id(sf);
    if run_id != 0 {
        ironman_erase_run(card, run_id, Some(block));
    }
    Ok(CardWrite {
        save_slot,
        ext_written,
        claimed: !was_active,
    })
}

/// The ironman run id `sf` carries (`0` for a save of no ironman run).
pub fn ironman_run_id(sf: &SaveFile) -> u64 {
    sf.ext_v2
        .run_rules
        .as_deref()
        .and_then(legaia_engine_run_rules::save::RunSave::decode)
        .map_or(0, |r| r.run_id)
}

/// The save numbers on `card` that belong to ironman run `run_id`.
pub fn ironman_saves(card: &MountedCard, run_id: u64) -> Vec<usize> {
    if run_id == 0 {
        return Vec::new();
    }
    (0..crate::card_write::SAVE_NUMBERS)
        .filter(|&n| {
            card.save_numbered(n)
                .is_some_and(|(sf, _)| ironman_run_id(&sf) == run_id)
        })
        .collect()
}

/// The save numbers a card can file.
pub const SAVE_NUMBERS: usize = legaia_save::card::DIR_FRAMES;

/// Erase every save of ironman run `run_id` from `card` but the one in
/// block `keep`. Returns how many went; the card is dirty when any did.
pub fn ironman_erase_run(card: &mut MountedCard, run_id: u64, keep: Option<u8>) -> usize {
    let mut erased = 0;
    for n in ironman_saves(card, run_id) {
        let Some(block) = card.block_of_save_number(n) else {
            continue;
        };
        if Some(block) != keep && card.erase_save_block(block).is_ok() {
            erased += 1;
        }
    }
    erased
}

/// An ironman run's autosave: `sf` written over the run's own save, or into
/// the lowest save number the card has free. `Ok(None)` when `sf` is no
/// ironman run's.
pub fn ironman_autosave(
    card: &mut MountedCard,
    sf: &SaveFile,
    resume: &SaveResume,
    index: Option<&legaia_engine_scene::scene::ProtIndex>,
) -> Result<Option<CardWrite>, String> {
    let run_id = ironman_run_id(sf);
    if run_id == 0 {
        return Ok(None);
    }
    let cell = ironman_saves(card, run_id)
        .first()
        .copied()
        .or_else(|| (0..SAVE_NUMBERS).find(|&n| card.block_of_save_number(n).is_none()))
        .ok_or_else(|| "card is full".to_string())?;
    write_save_into_cell(card, cell as u8, sf, resume, index).map(Some)
}

#[cfg(test)]
mod tests {
    use super::*;
    use legaia_engine_save_state::WorldSaveState;
    use legaia_save::card::{BLOCK_SIZE, CARD_MAGIC, CARD_SIZE, DIR_FRAME_SIZE, DIR_FRAMES, state};

    fn blank_card() -> MountedCard {
        let mut buf = vec![0u8; CARD_SIZE];
        buf[..2].copy_from_slice(&CARD_MAGIC);
        for i in 1..=DIR_FRAMES {
            let off = DIR_FRAME_SIZE * i;
            buf[off..off + 4].copy_from_slice(&state::FREE.to_le_bytes());
        }
        MountedCard::from_bytes(buf, "blank").unwrap()
    }

    /// A save a player can make: one with a party. Retail's New Game seeds
    /// the records before the first save point, and `MountedCard::save_at`
    /// refuses a block whose first record is zero (no host resumes a
    /// party-less world), so a bare `World::new()` is not a save the Load
    /// path ever reads back.
    fn a_save() -> SaveFile {
        let mut w = legaia_engine_core::world::World::new();
        w.party.money = 1234;
        let mut vahn = legaia_save::CharacterRecord::zeroed();
        let mut hms = vahn.hp_mp_sp();
        hms.hp_max = 180;
        hms.hp_cur = 180;
        hms.mp_max = 20;
        hms.mp_cur = 20;
        vahn.set_hp_mp_sp(hms);
        vahn.set_level(1);
        w.party.roster.members = vec![vahn];
        w.party.party_count = 1;
        w.save_full()
    }

    /// A Save into a free block of a blank card claims the block, files it
    /// under the block's preferred number, and reads back through the same
    /// `save_at` both hosts' Load uses - resume point included.
    /// An ironman run keeps one save: a second save of the run erases the
    /// first, an autosave lands on the run's own save, and the wipe's erase
    /// leaves the card with no save of the run. A save of no run is never
    /// touched.
    #[test]
    fn ironman_keeps_one_save_and_a_wipe_erases_it() {
        let resume = SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        };
        let mut card = blank_card();
        let plain = a_save();
        write_save_into_cell(&mut card, 4, &plain, &resume, None).unwrap();
        let mut run = plain.clone();
        let body = legaia_engine_run_rules::save::RunSave {
            rules: legaia_engine_run_rules::rules::RunRules {
                ironman: Some(Default::default()),
                ..Default::default()
            },
            run_id: 77,
            ..Default::default()
        };
        run.ext_v2.run_rules = body.encode();
        assert_eq!(ironman_run_id(&run), 77);
        assert_eq!(ironman_run_id(&plain), 0);
        write_save_into_cell(&mut card, 0, &run, &resume, None).unwrap();
        write_save_into_cell(&mut card, 1, &run, &resume, None).unwrap();
        assert_eq!(
            ironman_saves(&card, 77),
            vec![1],
            "the run keeps its newest save"
        );
        assert!(card.save_numbered(4).is_some(), "another save is untouched");
        let w = ironman_autosave(&mut card, &run, &resume, None)
            .unwrap()
            .unwrap();
        assert_eq!(w.save_slot, 1, "the autosave lands on the run's save");
        assert_eq!(
            ironman_autosave(&mut card, &plain, &resume, None).unwrap(),
            None
        );
        assert_eq!(ironman_erase_run(&mut card, 77, None), 1);
        assert!(ironman_saves(&card, 77).is_empty());
        assert!(card.save_numbered(4).is_some());
    }

    #[test]
    fn a_free_block_write_round_trips_through_the_load_path() {
        let mut card = blank_card();
        let resume = SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        };
        let before = card.bytes.clone();
        let w = write_save_into_card(&mut card, 2, &a_save(), &resume, None).unwrap();
        assert_eq!(w.save_slot, 1, "block 2 prefers save number 1");
        assert!(w.claimed, "a free block's directory frame is claimed");
        assert!(card.dirty);
        let (sf, back) = card.save_at(1).expect("cell 1 = block 2 holds the save");
        assert_eq!(sf.ext.money, 1234);
        assert_eq!(back.scene, "town01");
        // Nothing outside block 2 and its directory frame moved.
        let blk = BLOCK_SIZE * 2;
        let frame = DIR_FRAME_SIZE * 2;
        for (i, (a, b)) in before.iter().zip(card.bytes.iter()).enumerate() {
            let inside = (blk..blk + BLOCK_SIZE).contains(&i)
                || (frame..frame + DIR_FRAME_SIZE).contains(&i);
            if !inside {
                assert_eq!(a, b, "byte {i:#x} outside the written block changed");
            }
        }
    }

    /// The slot portrait and title digits land inside the summed range, so a
    /// written block must still pass the load's checksum verify with an icon
    /// in hand - the path both hosts take whenever they hold the disc.
    /// Writing the identity after the last restamp left every such save
    /// "Damaged data." on the next load.
    #[test]
    fn a_written_block_passes_the_load_checksum_with_its_portrait() {
        let mut card = blank_card();
        let resume = SaveResume {
            scene: "town01".into(),
            location: "Rim Elm".into(),
        };
        let icon = card::RetailBlockIcon {
            clut: [0x5A; card::RETAIL_ICON_CLUT_BYTES],
            pixels: [0xC3; card::RETAIL_ICON_FRAME_BYTES],
        };
        let view = card.view;
        for _ in 0..2 {
            let w = write_save_into_card(&mut card, 2, &a_save(), &resume, None).unwrap();
            let sc = view.sc_block_mut(&mut card.bytes, 2).unwrap();
            card::write_retail_block_identity(sc, w.save_slot, 60, Some(&icon)).unwrap();
            assert!(
                card::sc_block_checksum_valid(view.sc_block(&card.bytes, 2).unwrap()),
                "a block written with its identity must verify on load"
            );
        }
    }

    /// An overwrite keeps the block's own number and claims nothing.
    #[test]
    fn an_overwrite_keeps_the_number_and_claims_nothing() {
        let mut card = blank_card();
        let resume = SaveResume::default();
        write_save_into_card(&mut card, 3, &a_save(), &resume, None).unwrap();
        let w = write_save_into_card(&mut card, 3, &a_save(), &resume, None).unwrap();
        assert_eq!(w.save_slot, 2);
        assert!(!w.claimed);
    }

    /// The play-clock word of `block`, the way retail's save screen reads it.
    fn clock_ticks(card: &MountedCard, block: u8) -> u32 {
        let at = card::RETAIL_PLAY_COUNTER_OFFSET;
        let sc = card.view.sc_block(&card.bytes, block).unwrap();
        u32::from_le_bytes(sc[at..at + 4].try_into().unwrap())
    }

    /// The engine once filed a European disc's saves under the USA name, at
    /// 60 ticks a second. Loaded and saved again on that disc, such a save
    /// keeps its play time to the second, its file takes the disc's name and
    /// its clock counts 50.
    #[test]
    fn a_save_filed_under_the_usa_name_keeps_its_time_on_a_european_disc() {
        let resume = SaveResume::default();
        let mut sf = a_save();
        sf.ext_v2.play_time_seconds = 36_061;
        let mut card = blank_card();
        write_save_into_cell(&mut card, 2, &sf, &resume, None).unwrap();
        let block = card.block_of_save_number(2).unwrap();
        assert_eq!(clock_ticks(&card, block) / 60, 36_061);

        card.name_for("SCES-01945");
        let (loaded, _) = card.save_numbered(2).expect("still listed");
        assert_eq!(loaded.ext_v2.play_time_seconds, 36_061);
        let wrote = write_save_into_cell(&mut card, 2, &loaded, &resume, None).unwrap();
        assert!(!wrote.claimed, "the same block, not a second copy");
        assert_eq!(card.block_of_save_number(2), Some(block));
        assert!(card.file_name(block).starts_with(b"BESCES-01945PRO-02\0"));
        assert_eq!(clock_ticks(&card, block) / 50, 36_061);
        let (again, _) = card.save_numbered(2).unwrap();
        assert_eq!(again.ext_v2.play_time_seconds, 36_061);
    }

    /// Two regions' files of one number: the disc's own is the one read and
    /// written, and the other stays byte for byte.
    #[test]
    fn a_save_never_touches_another_regions_file_of_its_number() {
        let resume = SaveResume::default();
        let mut card = blank_card();
        write_save_into_cell(&mut card, 0, &a_save(), &resume, None).unwrap();
        let usa = card.block_of_save_number(0).unwrap();
        card.name_for("SCES-01944");
        let own = card.first_free_block().unwrap();
        card.view
            .claim_block(&mut card.bytes, own, "BESCES-01944PRO-00")
            .unwrap();
        let before = card.sc_block(usa).unwrap().to_vec();
        write_save_into_cell(&mut card, 0, &a_save(), &resume, None).unwrap();
        assert_eq!(card.block_of_save_number(0), Some(own));
        assert_eq!(card.sc_block(usa).unwrap(), before);
        assert!(card.file_name(usa).starts_with(b"BASCUS-94254PRO-00\0"));
    }

    /// A full card refuses a new number and changes nothing; the numbers it
    /// holds can still be saved over.
    #[test]
    fn a_full_card_refuses_a_new_save_and_keeps_every_byte() {
        let resume = SaveResume::default();
        let mut card = blank_card();
        card.name_for("SCES-01947");
        for block in 1..=DIR_FRAMES as u8 {
            let name = format!("BESCES-01947PRO-{:02}", block + 20);
            card.view
                .claim_block(&mut card.bytes, block, &name)
                .unwrap();
        }
        let before = card.bytes.clone();
        assert!(write_save_into_cell(&mut card, 0, &a_save(), &resume, None).is_err());
        assert!(card.bytes == before, "a refused save wrote to the card");
        assert!(write_save_into_cell(&mut card, 21, &a_save(), &resume, None).is_ok());
    }
}
