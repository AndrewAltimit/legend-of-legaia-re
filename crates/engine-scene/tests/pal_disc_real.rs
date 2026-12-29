//! Disc-gated oracle for the PAL builds: recognition, the committed
//! relocation maps, and the USA-coordinate views the engine reads through.
//!
//! `LEGAIA_PAL_DISC_BIN` names a French, German, Italian or Spanish image; the
//! map-measurement test also needs the USA disc in `LEGAIA_DISC_BIN`. Every
//! test skips and passes when its disc is absent. Nothing here prints or
//! pins disc text: counts, addresses and equalities only.

use std::path::PathBuf;

use legaia_game_tables::item_names::{self, ItemNameTable};
use legaia_prot::archive::Archive;
use legaia_prot::build_map::{BuildMap, EXE_HEADER, EXE_LOAD_VA, USA_EXE_BODY};
use legaia_prot::disc_version::USA_EXECUTABLE;
use legaia_prot::{DiscVersion, Support};

use crate::scene::ProtIndex;
use crate::vfs::{DiscVfs, Vfs, disc_version};

fn disc(var: &str) -> Option<PathBuf> {
    let p = PathBuf::from(std::env::var_os(var).filter(|v| !v.is_empty())?);
    p.is_file().then_some(p)
}

fn pal() -> Option<(DiscVfs, DiscVersion)> {
    let Some(path) = disc("LEGAIA_PAL_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_PAL_DISC_BIN unset");
        return None;
    };
    let vfs = DiscVfs::open(&path).expect("open the PAL image");
    let version = disc_version(&vfs).expect("a retail build in SYSTEM.CNF");
    Some((vfs, version))
}

fn entries(vfs: &DiscVfs) -> Vec<Vec<u8>> {
    let mut archive = Archive::from_bytes(vfs.read("PROT.DAT").expect("PROT.DAT")).expect("TOC");
    let list = archive.entries.clone();
    list.iter()
        .map(|e| {
            let mut out = Vec::new();
            archive.read_entry(e, &mut out).expect("entry");
            out
        })
        .collect()
}

#[test]
fn the_pal_disc_names_its_build() {
    let Some((vfs, version)) = pal() else { return };
    assert!(version.is_pal(), "{version:?}");
    assert!(vfs.exists(version.executable()));
    assert!(!vfs.exists(USA_EXECUTABLE));
    assert_eq!(version.support(), Support::Experimental);
    assert!(BuildMap::for_version(version).is_some());
}

/// The container is the USA one: same file tree, same entry count.
#[test]
fn the_pal_archive_has_the_usa_shape() {
    let Some((vfs, _)) = pal() else { return };
    let archive = Archive::from_bytes(vfs.read("PROT.DAT").expect("PROT.DAT")).expect("TOC");
    assert_eq!(archive.entries.len(), 1233);
    for name in [
        "CDNAME.TXT",
        "DMY.DAT",
        "MOV/MV1.STR",
        "XA/XA1.XA",
        "XA/XA34.XA",
    ] {
        assert!(vfs.exists(name), "{name}");
    }
    assert_eq!(vfs.file_count(), 45);
}

/// A request for the USA executable is answered in USA coordinates: the item
/// table read at its USA address names the same items the table read at the
/// build's own (independently pinned) address does.
#[test]
fn the_usa_view_reads_the_builds_own_tables() {
    let Some((vfs, version)) = pal() else { return };
    let own = vfs.read(version.executable()).expect("own executable");
    let view = vfs.read(USA_EXECUTABLE).expect("the USA view");
    assert_eq!(&view[..8], b"PS-X EXE");
    assert_eq!(
        view.len(),
        EXE_HEADER + USA_EXE_BODY + own.len() - EXE_HEADER
    );

    let viewed = ItemNameTable::from_exe(&view, USA_EXECUTABLE).expect("table through the view");
    let named = (0..=255u8).filter(|&id| viewed.name(id).is_some()).count();
    assert!(named > 150, "only {named} items named");

    // Where a pin exists for this build, the two reads name the same items
    // and the map agrees on the address. The French, German and Italian pins
    // are the translation lift's, measured independently; the Spanish one is
    // the map's own, so for that build this is a consistency check.
    let Some(pinned) = ItemNameTable::from_exe(&own, version.executable()) else {
        eprintln!("[ran] {named} items named; no independent pin for this build");
        return;
    };
    for id in 0..=255u8 {
        assert_eq!(
            pinned.name(id).is_some(),
            viewed.name(id).is_some(),
            "item {id:#04x} populated on one side only"
        );
        let (Some(p), Some(v)) = (pinned.name(id), viewed.name(id)) else {
            continue;
        };
        // The pinned read keeps accented letters; the USA-shaped read keeps
        // the ASCII ones.
        if p.is_ascii() {
            assert_eq!(p, v, "item {id:#04x}");
        }
    }
    let map = BuildMap::for_version(version).unwrap();
    let pinned_va = item_names::table_va_for_exe(version.executable()).unwrap();
    assert_eq!(
        map.exe.to_other(item_names::TABLE_VA - EXE_LOAD_VA),
        Some(pinned_va - EXE_LOAD_VA)
    );
}

/// The dialog font decodes from the PAL disc through the view: every ASCII
/// letter has a width, and so do the accented cells PAL text writes.
#[test]
fn the_dialog_font_has_accent_widths() {
    let Some((vfs, _)) = pal() else { return };
    let view = vfs.read(USA_EXECUTABLE).expect("the USA view");
    // The width table's USA address (`docs/formats/dialog-font.md`).
    let at = (0x8007_3F1C - EXE_LOAD_VA) as usize + EXE_HEADER;
    let widths = &view[at..at + 256];
    for c in (b'A'..=b'Z').chain(b'a'..=b'z') {
        assert!((2..=12).contains(&widths[c as usize]), "{c:#04x}");
    }
    // e-acute, a-grave, u-umlaut, n-tilde, inverted question and exclamation
    // marks: cells the USA table leaves at 0.
    for c in [0x82usize, 0x85, 0x81, 0xA4, 0xA8, 0xAD] {
        assert!(widths[c] > 0, "{c:#04x} has no width");
    }
    // The build's own two tables, in the trailing copy: the unpadded lines'
    // one where the map sends the NA table (the address each build's
    // measure routine indexes for a zero padding word), and `0xE0` on the
    // padded lines' one, which is the table the view shows at the NA
    // address. A capital is narrower in the first.
    let (_, version) = pal().unwrap();
    let map = BuildMap::for_version(version).unwrap();
    let own = map.own_copy_va(0x8007_3F1C).expect("the table is mapped");
    let narrow_va = match version.executable() {
        "SCES_019.44" => 0x8007_4718u32,
        "SCES_019.45" => 0x8007_4C78,
        "SCES_019.46" => 0x8007_4BFC,
        _ => 0x8007_4C2C,
    };
    assert_eq!(own - map.pointer_shift(), narrow_va);
    let o = (own - EXE_LOAD_VA) as usize + EXE_HEADER;
    assert_eq!(&view[o + 0xE0 + 0x20..o + 0xE0 + 0x80], &widths[0x20..0x80]);
    // A host with only the view finds the same table.
    assert_eq!(
        BuildMap::menu_face_widths(&view).expect("a view")[..],
        view[o..o + 256]
    );
    let narrower = (b'A'..=b'Z')
        .filter(|&c| view[o + c as usize] < widths[c as usize])
        .count();
    assert!(narrower > 13, "{narrower} capitals narrower");
}

/// The index the engine uses hands out the mapped overlays in USA
/// coordinates and everything else as it is.
#[test]
fn the_index_re_lays_overlay_entries() {
    let Some((vfs, version)) = pal() else { return };
    let map = BuildMap::for_version(version).unwrap();
    let cdname = String::from_utf8(vfs.read("CDNAME.TXT").expect("CDNAME.TXT")).unwrap();
    let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), Some(&cdname))
        .expect("index")
        .with_disc_version(Some(version));
    assert_eq!(index.disc_version(), Some(version));
    assert!(index.cdname_scene_names().len() > 80);
    assert!(!map.entries.is_empty());
    let raw = entries(&vfs);
    for (&idx, blob) in &map.entries {
        let bytes = index.entry_bytes(idx).expect("entry");
        // The USA-shaped half, then the entry as it is when an address
        // points into it.
        let own = &raw[idx as usize];
        assert!(
            bytes.len() == blob.usa_len as usize
                || bytes.len() == blob.usa_len as usize + own.len(),
            "entry {idx}: {:#x} bytes",
            bytes.len()
        );
        if bytes.len() > blob.usa_len as usize {
            assert_eq!(&bytes[blob.usa_len as usize..], &own[..], "entry {idx}");
        }
        // Every mapped overlay has a load address on both builds, and keeps
        // most of its bytes.
        assert!(blob.usa_base != 0 && blob.other_base != 0, "entry {idx}");
        assert!(
            blob.covered() * 100 >= blob.usa_len * 65,
            "entry {idx}: {:#x} of {:#x} covered",
            blob.covered(),
            blob.usa_len
        );
    }
    // An entry outside the map is the disc's own bytes.
    assert_eq!(*index.entry_bytes(1).unwrap(), raw[1]);
}

/// The committed map is what the two discs measure. Needs both images.
#[test]
fn the_committed_map_is_what_the_discs_measure() {
    let Some((pal_vfs, version)) = pal() else {
        return;
    };
    let Some(usa) = disc("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let usa_vfs = DiscVfs::open(&usa).expect("open the USA image");
    if disc_version(&usa_vfs) != Some(DiscVersion::Usa) {
        eprintln!("[skip] LEGAIA_DISC_BIN is not the USA build");
        return;
    }
    let (ue, pe) = (entries(&usa_vfs), entries(&pal_vfs));
    assert_eq!(ue.len(), pe.len());
    let identical = ue.iter().zip(&pe).filter(|(a, b)| a == b).count();
    assert!(identical > 1000, "{identical} identical entries");
    let committed = BuildMap::for_version(version).unwrap();
    let measured = BuildMap::measure(
        version.executable(),
        &usa_vfs.read(USA_EXECUTABLE).unwrap(),
        &pal_vfs.read(version.executable()).unwrap(),
        (896..=987u32)
            .filter(|&i| ue[i as usize] != pe[i as usize])
            .map(|i| (i, &ue[i as usize][..], &pe[i as usize][..])),
    )
    .expect("measure");
    assert_eq!(measured.exe.segs, committed.exe.segs);
    assert_eq!(measured.usa_data_start, committed.usa_data_start);
    assert_eq!(measured.other_data_start, committed.other_data_start);
    assert_eq!(
        (measured.usa_gp, measured.other_gp),
        (committed.usa_gp, committed.other_gp)
    );
    assert_eq!(committed.usa_gp, 0x8007_B318);
    assert_eq!(
        measured.entries.keys().collect::<Vec<_>>(),
        committed.entries.keys().collect::<Vec<_>>()
    );
    for (idx, m) in &measured.entries {
        // The `alias` lines are placed by hand; `the_menu_words_are_the_discs_own`
        // checks what they reach.
        let mut runs = committed.entries[idx].clone();
        runs.aliases.clear();
        assert_eq!(m, &runs, "entry {idx}");
    }
    // Most of the USA executable has a counterpart.
    assert!(committed.exe.covered() as usize * 100 >= USA_EXE_BODY * 94);

    // The views name USA addresses: inside the mapped runs, the laid-out
    // text of the executable and of the three big overlays is the USA text
    // word for word, bar the words that name a RAM cell or a string the
    // build re-packed.
    let same_words = |usa: &[u8], view: &[u8], blob: &legaia_prot::build_map::BlobMap, end: u32| {
        let (mut same, mut all) = (0u32, 0u32);
        for seg in &blob.segs {
            for off in (seg.usa..(seg.usa + seg.len).min(end)).step_by(4) {
                let o = off as usize;
                all += 1;
                same += u32::from(usa[o..o + 4] == view[o..o + 4]);
            }
        }
        (same, all)
    };
    let usa_exe = usa_vfs.read(USA_EXECUTABLE).unwrap();
    let view = pal_vfs.read(USA_EXECUTABLE).unwrap();
    let (same, all) = same_words(
        &usa_exe[EXE_HEADER..],
        &view[EXE_HEADER..],
        &committed.exe,
        committed.usa_data_start,
    );
    eprintln!("[ran] executable text: {same} of {all} mapped words equal USA");
    assert!(same as u64 * 1000 >= all as u64 * 930, "{same} of {all}");
    for idx in [897u32, 898, 899] {
        let blob = &committed.entries[&idx];
        let view = committed
            .usa_view_of_entry(idx, &pe[idx as usize])
            .expect("a mapped overlay");
        let (same, all) = same_words(&ue[idx as usize], &view, blob, blob.usa_len);
        eprintln!("[ran] overlay {idx}: {same} of {all} mapped words equal USA");
        assert!(
            same as u64 * 1000 >= all as u64 * 850,
            "entry {idx}: {same} of {all}"
        );
    }
}

/// The title a PAL disc draws: the second title page of PROT 0890, and the
/// menu overlay's own strip records, which put NEW GAME and CONTINUE on two
/// rows of that page where the USA records split one row.
#[test]
fn the_title_reads_the_pal_page_and_its_strip_records() {
    use legaia_ui_formats::title_pak;
    let Some((vfs, version)) = pal() else { return };
    let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), None)
        .expect("index")
        .with_disc_version(Some(version));
    let art = index
        .entry_bytes(u32::from(title_pak::PROT_INDEX_PRIMARY))
        .expect("PROT 0890");
    // Two pairs; the second title page differs from the first (the USA one).
    let at = title_pak::title_tim_offset(&art);
    assert_eq!(
        at,
        title_pak::TITLE_TIM_OFFSET + title_pak::TITLE_PAIR_STRIDE
    );
    let first = title_pak::extract_title_tim(&art, title_pak::TITLE_TIM_OFFSET).unwrap();
    let last = title_pak::extract_title_tim(&art, at).unwrap();
    assert_eq!(first.pixel_rect, last.pixel_rect);
    assert_ne!(first.bytes, last.bytes);
    // The VRAM a first scene loads over holds the page the title draws.
    let vram = legaia_engine_scene::scene::title_vram(&index).expect("the title's pages");
    let mut drawn = psx_tim::Vram::new();
    drawn.upload_tim(&psx_tim::parse(last.bytes).expect("the PAL title page"));
    for y in 256..512usize {
        for x in 512..640usize {
            assert_eq!(vram.pixel(x, y), drawn.pixel(x, y), "({x}, {y})");
        }
    }
    for x in 0..256usize {
        assert_eq!(vram.pixel(x, 491), drawn.pixel(x, 491), "({x}, 491)");
    }

    let overlay = index
        .entry_bytes(u32::from(title_pak::PROT_INDEX_OVERLAY))
        .expect("PROT 0899");
    let rec = title_pak::title_strip_records(&overlay).expect("six strip records");
    // Wordmark, prompt, TM line and copyright line: the USA rects.
    assert_eq!(rec[0], (0, 0, 254, 148));
    assert_eq!(rec[1], (0, 176, 254, 16));
    assert_eq!(rec[2], (0, 192, 254, 16));
    assert_eq!(rec[5], (0, 208, 254, 16));
    // The two menu rows: stacked, each from the page's left edge.
    assert_eq!((rec[3].0, rec[3].1, rec[3].3), (0, 224, 14));
    assert_eq!((rec[4].0, rec[4].1, rec[4].3), (0, 240, 14));
    assert_eq!(rec[3].2, rec[4].2);
}

/// The battle chips' words resolve on a PAL disc through the map: every one
/// is there, and they are the disc's own, not the USA disc's.
#[test]
fn the_battle_chip_words_are_the_discs_own() {
    use legaia_ui_formats::battle_ui_strings::BattleUiLabel as L;
    let Some((vfs, version)) = pal() else { return };
    let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), None)
        .expect("index")
        .with_disc_version(Some(version));
    let view = vfs.read(USA_EXECUTABLE).expect("the USA view");
    let words = crate::battle_overlay_readers::battle_ui_strings_for_disc(&index, Some(&view));
    let english = [
        (L::Begin, "Begin"),
        (L::Run, "Run"),
        (L::Attack, "Attack"),
        (L::Item, "Item"),
        (L::Spirit, "Spirit"),
        (L::Auto, "Auto"),
        (L::Command, "Command"),
    ];
    let mut translated = 0;
    for (label, usa) in english {
        let word = words
            .get(label)
            .unwrap_or_else(|| panic!("{label:?} unresolved"));
        assert!(
            (2..=16).contains(&word.chars().count()) && word.chars().all(|c| c as u32 >= 0x20),
            "{label:?} is not a chip word"
        );
        translated += usize::from(word != usa);
    }
    assert!(
        translated >= 5,
        "only {translated} of 7 words differ from USA"
    );
    // The sentences the battle code finishes with a name, and the whole-side
    // plates' own words.
    for label in [
        L::MagicLevelTail,
        L::CastStealNothing,
        L::CastStealTail,
        L::CastStealFailed,
        L::CastStealMonster,
        L::ArtsListHelp,
        L::ArtsListNextPage,
    ] {
        let line = words
            .get(label)
            .unwrap_or_else(|| panic!("{label:?} unresolved"));
        assert!(line.chars().count() >= 8, "{label:?} is not a sentence");
        assert!(
            !["stole", "magic level", "Button"]
                .iter()
                .any(|w| line.contains(w)),
            "{label:?} is the USA disc's"
        );
    }
    for enemies in [true, false] {
        let side = words.whole_side(enemies).expect("a whole-side record");
        assert!(!side.text.trim().is_empty() && side.width > 0);
        assert_ne!(side.text.trim(), if enemies { "All" } else { "All Allies" });
    }
    // The Ra-Seru run: an empty slot, three names, the `-` placeholder.
    assert_eq!(words.raseru_label(4), Some("-"));
}

/// The new-game bag decodes from the view's own copy of the image, as the
/// session reads it: the PAL routine stores its first slot's count from a
/// saved register, and the slot has one.
#[test]
fn the_starting_bag_has_its_counts() {
    use legaia_game_tables::new_game::{STARTING_INV_SEED_VA, StartingInventory, WARP_SEED_VA};
    let Some((vfs, version)) = pal() else { return };
    let view = vfs.read(USA_EXECUTABLE).expect("the USA view");
    let map = BuildMap::for_version(version).unwrap();
    // The routine is whole in the view's own copy of the image.
    let bag = StartingInventory::from_scus_at(
        &view,
        map.own_copy_va(STARTING_INV_SEED_VA).expect("mapped"),
        map.own_copy_va(WARP_SEED_VA).expect("mapped"),
    )
    .expect("the seed code is in the view");
    assert!(!bag.items().is_empty(), "no starting item");
    for &(id, count) in bag.items() {
        assert!(count > 0, "item {id:#x} has no count");
    }
}

/// The name-entry grid reads off the field overlay as the disc holds it:
/// six rows with the language's accented letters, a control row, the two
/// translated labels and the code's column pitch and width cap.
#[test]
fn the_name_entry_grid_is_the_discs_own() {
    use legaia_ui_formats::name_entry_grid::NameEntryGrid;
    let Some((vfs, _)) = pal() else { return };
    let raw = entries(&vfs);
    let grid = NameEntryGrid::from_field_overlay(&raw[897]).expect("the grid's control row");
    let na = NameEntryGrid::na();
    assert!(grid.cols >= na.cols, "{} columns", grid.cols);
    assert!(grid.rows.iter().all(|r| r.len() == grid.cols));
    let separators = grid.rows[0].iter().filter(|&&b| b == b'|').count();
    assert!(
        separators == 0 || separators == 2,
        "{separators} separators"
    );
    assert!(
        grid.rows.iter().flatten().any(|&b| b >= 0x80),
        "no accented letter on the grid"
    );
    assert_eq!(grid.rows[0][0], b'A');
    assert_eq!(grid.rows[5][grid.cols - 1], b'~');
    assert!(grid.labels.iter().all(|l| !l.is_empty()));
    assert_ne!(grid.labels, na.labels);
    assert_eq!(grid.label_xs[0], 0);
    assert_eq!(grid.label_y, na.label_y);
    // The grid fits the window the NA one fills.
    assert!(grid.col_pitch * grid.cols as i32 <= na.col_pitch * na.cols as i32);
    assert!(grid.width_cap <= na.width_cap);
}

/// The AP gauge's trough record reads through the view as the build's own:
/// shorter than the NA one and seated so it still ends at the value box.
#[test]
fn the_ap_gauge_trough_is_the_discs_own() {
    let Some((vfs, _)) = pal() else { return };
    let view = vfs.read(USA_EXECUTABLE).expect("the USA view");
    let table = legaia_ui_formats::ui_widgets::WidgetTable::from_scus(&view).expect("the table");
    let trough = &table.records()[0x32];
    let cap = &table.records()[0x31];
    assert!(trough.rect.2 < 56, "trough {} wide", trough.rect.2);
    assert_eq!(i32::from(trough.bias.0) + i32::from(trough.rect.2), 0x50);
    assert_eq!(
        i32::from(cap.bias.0) + i32::from(cap.rect.2),
        i32::from(trough.bias.0)
    );
}

/// The opening's two narration crawls frame whole on the disc: every page
/// the op declares decodes, whatever cells the translation spells it with.
#[test]
fn the_opening_narration_frames_every_page() {
    let Some((vfs, version)) = pal() else { return };
    let cdname = String::from_utf8(vfs.read("CDNAME.TXT").expect("CDNAME.TXT")).unwrap();
    let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), Some(&cdname))
        .expect("index")
        .with_disc_version(Some(version));
    let scene =
        crate::scene::Scene::load(&index, legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE)
            .expect("load the opening");
    let man = scene
        .field_man_payload(&index)
        .expect("MAN fetch")
        .expect("the opening has a MAN");
    let blocks = legaia_scene_formats::cutscene_text::parse_narration(&man);
    let crawls: Vec<_> = blocks
        .iter()
        .filter(|b| b.kind == legaia_scene_formats::cutscene_text::NarrationKind::Crawl)
        .collect();
    for b in &crawls {
        eprintln!(
            "crawl @{:#x}: {} of {} pages",
            b.op_offset,
            b.pages.len(),
            b.declared_pages
        );
    }
    assert_eq!(crawls.len(), 2, "two crawls");
    assert!(
        crawls.iter().all(|b| b.count_matches()),
        "every declared page frames"
    );
}

/// The menu overlay's words, read through the map as the hosts read them:
/// every pool label and every line of the save screen is on the disc, and
/// most of them are the language's own.
#[test]
fn the_menu_words_are_the_discs_own() {
    use legaia_game_tables::menu_pool::{MenuLabel, MenuPoolLabels};
    use legaia_game_tables::save_text::{SAVE_SCREEN_LINES, SaveScreenText};
    let Some((vfs, version)) = pal() else { return };
    let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), None)
        .expect("index")
        .with_disc_version(Some(version));
    let overlay = index.entry_bytes(899).expect("PROT 0899");
    let labels = MenuPoolLabels::from_menu_overlay(&overlay);
    for label in MenuLabel::ALL {
        let word = labels
            .get(label)
            .unwrap_or_else(|| panic!("{label:?} unresolved"));
        assert!(!word.trim_matches(['@', ' ']).is_empty(), "{label:?}");
    }
    for (label, usa) in [
        (MenuLabel::Atk, "ATK"),
        (MenuLabel::Udf, "UDF"),
        (MenuLabel::Spd, "SPD"),
    ] {
        assert_ne!(labels.get(label), Some(usa), "{label:?}");
    }
    let save = SaveScreenText::from_menu_overlay(&overlay);
    for &(usa, _) in SAVE_SCREEN_LINES {
        // The same word in Italian and Spanish.
        if usa == "No" {
            continue;
        }
        assert_ne!(save.get(usa), usa, "{usa:?} is not the disc's own line");
    }
}

/// Every scene that sells something on the USA disc sells the same items on
/// this one. The shop's name follows the item list, and a translated one may be
/// longer than any USA name and carry accents.
#[test]
fn every_shop_has_the_usa_stock() {
    use legaia_scene_formats::shop_stock;
    let Some((vfs, _)) = pal() else { return };
    let Some(usa) = disc("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let stock = |vfs: &DiscVfs| -> Vec<(usize, Vec<Vec<u8>>)> {
        let scus = vfs.read(USA_EXECUTABLE).expect("the executable");
        let mut sold = [false; 256];
        for (id, s) in sold.iter_mut().enumerate() {
            *s = item_names::item_price(&scus, id as u8).is_some_and(|p| p > 0);
        }
        entries(vfs)
            .iter()
            .enumerate()
            .filter_map(|(i, bytes)| {
                let shops = shop_stock::locate(bytes, Some(&sold))?;
                let lists = shops
                    .records
                    .iter()
                    .map(|r| r.id_offsets.iter().map(|&o| shops.decoded[o]).collect())
                    .collect();
                Some((i, lists))
            })
            .collect()
    };
    let (ours, theirs) = (
        stock(&vfs),
        stock(&DiscVfs::open(&usa).expect("open the USA image")),
    );
    assert!(theirs.len() > 10, "the USA disc has {} shops", theirs.len());
    for (own, usa) in ours.iter().zip(&theirs) {
        assert_eq!(own, usa);
    }
    assert_eq!(ours.len(), theirs.len());
}

/// Every scene the USA disc names has a name here, and the kingdom maps keep
/// their label tables: an accent in a name does not drop it.
#[test]
fn every_place_name_reads() {
    use legaia_scene_formats::place_names;
    let Some((pal_vfs, version)) = pal() else {
        return;
    };
    let Some(usa) = disc("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // (scenes with a name, map labels) by CDNAME scene.
    let names = |vfs: &DiscVfs| {
        let cdname = String::from_utf8(vfs.read("CDNAME.TXT").expect("CDNAME.TXT")).unwrap();
        let index = ProtIndex::from_bytes(vfs.read("PROT.DAT").unwrap(), Some(&cdname))
            .expect("index")
            .with_disc_version(disc_version(vfs));
        let mut out = Vec::new();
        for scene in index.cdname_scene_names() {
            let Ok(loaded) = crate::scene::Scene::load(&index, &scene) else {
                continue;
            };
            let Ok(Some(man)) = loaded.field_man_payload(&index) else {
                continue;
            };
            out.push((
                scene,
                place_names::scene_name(&man).is_some(),
                place_names::world_map_table(&man).map_or(0, |t| t.locations.len()),
            ));
        }
        out
    };
    let ours = names(&pal_vfs);
    let theirs = names(&DiscVfs::open(&usa).expect("open the USA image"));
    assert!(theirs.iter().filter(|n| n.1).count() > 30, "{theirs:?}");
    for (own, usa) in ours.iter().zip(&theirs) {
        assert!(
            own.1 >= usa.1 && own.2 == usa.2,
            "{version:?}: {own:?} {usa:?}"
        );
    }
    assert_eq!(ours.len(), theirs.len());
}
