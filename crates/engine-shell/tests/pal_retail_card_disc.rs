//! Cards the four European games wrote themselves, against the port.
//!
//! Each card (`cards/european/SCES-0194x.mcr` in the save library) was made by
//! that disc in an emulator, on pad input alone: its Continue screen loaded
//! save number 3, a USA save refiled under the disc's name, and the save point
//! the party stands at wrote save number 4. So the card holds one state twice:
//! as it went in, and as the game composed it again.
//!
//! The port plays the same steps from number 3 and its block is compared with
//! the game's number 4: directory frame, title, icon, summary, live window and
//! checksum. Then it continues the game's own save.
//!
//! `LEGAIA_PAL_DISC_BIN` names the image, `LEGAIA_SAVES_LIBRARY` another
//! library. Skips and passes without the image or its card. Nothing here
//! prints card bytes.

use std::path::{Path, PathBuf};

use legaia_engine_menus::save_select::SelectPhase;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_save::card;
use legaia_save::emu::MountedCard;

use crate::native_new_game_save_continue::{mask, scratch_dir, select_pad, title_pad};
use crate::pal_saves_disc::Carried;

/// The grid cells of the save that was put on the card and of the game's own.
const START: u8 = 2;
const GAMES: u8 = 3;
/// The play clock's two words in the block.
const CLOCKS: [usize; 2] = [0x224, 0x430];

fn library_card(serial: &str) -> Option<PathBuf> {
    let lib = std::env::var_os("LEGAIA_SAVES_LIBRARY")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../saves/library"));
    let card = lib.join(format!("cards/european/{serial}.mcr"));
    card.is_file().then_some(card)
}

/// The pad that walks an open card screen onto `cell` and through its Yes.
fn pad_onto(phase: &SelectPhase, cursor: u8, cell: u8, frame: u32) -> u16 {
    match phase {
        SelectPhase::SlotPreview { .. } if frame % 8 < 2 && cursor != cell => {
            mask(PadButton::Right)
        }
        p => select_pad(p, frame),
    }
}

/// A window on `dir`'s card. Boxed, and opened out of line, because one is
/// large and a test that holds several overflows its stack.
#[inline(never)]
fn window(disc: &Path, dir: &Path) -> Box<HeadlessPlayWindow> {
    Box::new(HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, dir).expect("window"))
}

fn continue_from(disc: &Path, dir: &Path, cell: u8) -> Box<HeadlessPlayWindow> {
    let mut w = window(disc, dir);
    let mut f = 0;
    while w.boot_ui_active() {
        assert!(f < 8000, "the Continue never landed");
        let pad = match w.continue_screen() {
            Some(c) => pad_onto(&c.session().phase(), c.flow().grid_cursor(), cell, f),
            None => title_pad(&w, f, 1),
        };
        w.display_frame(pad, 1);
        f += 1;
    }
    w
}

/// Save through the pause menu into `cell`. Returns the cell the grid's
/// cursor opened on.
fn save_into(w: &mut HeadlessPlayWindow, dir: &Path, cell: u8) -> u8 {
    const SAVE_ROW: u8 = 6;
    w.session_mut().host.world.toggles.save_anywhere = true;
    let file = dir.join("memcard1.mcr");
    let before = std::fs::read(&file).unwrap();
    let mut opened_on = None;
    for f in 0..8000u32 {
        let saved = std::fs::read(&file).unwrap() != before;
        let open = w.session().field_menu_is_open();
        let pad = match w.save_select_phase() {
            Some(p) => {
                let at = w.save_grid_cursor();
                if matches!(p, SelectPhase::SlotPreview { .. }) {
                    opened_on.get_or_insert(at);
                }
                pad_onto(&p, at, cell, f)
            }
            None if saved && !open => return opened_on.expect("the grid was up"),
            None if f % 8 >= 2 => 0,
            None if saved => mask(PadButton::Circle),
            None if !open => mask(PadButton::Start),
            None => match w.session().field_menu.as_ref().map(|m| m.cursor()) {
                Some(c) if c < SAVE_ROW => mask(PadButton::Down),
                _ => mask(PadButton::Cross),
            },
        };
        w.display_frame(pad, 1);
    }
    panic!("the save screen never wrote and closed");
}

fn block(card: &MountedCard, cell: u8) -> (Vec<u8>, Vec<u8>) {
    let b = card.block_of_save_number(cell.into()).expect("the save");
    (
        card.dir_frame(b).unwrap().to_vec(),
        card.sc_block(b).unwrap().to_vec(),
    )
}

#[test]
fn the_port_writes_the_block_the_european_game_writes() {
    let Some(disc) = std::env::var_os("LEGAIA_PAL_DISC_BIN").map(PathBuf::from) else {
        eprintln!("[skip] LEGAIA_PAL_DISC_BIN unset");
        return;
    };
    let dir = scratch_dir("european-card");
    let file = dir.join("memcard1.mcr");
    // The release, off a window with no card.
    let w = window(&disc, &dir);
    let version = w.session().host.index.disc_version().expect("a release");
    drop(w);
    let Some(theirs) = library_card(&version.serial()) else {
        eprintln!("[skip] no card of {version:?} in the save library");
        return;
    };
    let game = MountedCard::open(&theirs).expect("the game's card");
    let (frame, sc) = block(&game, GAMES);
    let (_, start) = block(&game, START);
    assert!(card::sc_block_checksum_valid(&sc));

    // The game's own save, continued.
    std::fs::copy(&theirs, &file).unwrap();
    let mut w = continue_from(&disc, &dir, GAMES);
    let (save, resume) = game.save_numbered(GAMES.into()).expect("a save");
    let on_card = Carried::of(&save, &resume.scene);
    Carried::live(&mut w).assert_same(&on_card, "the game's save");
    assert_eq!(
        std::fs::read(&file).unwrap(),
        game.bytes,
        "a Continue leaves the card alone"
    );

    // The same steps in the port, on the card as the game found it.
    let mut ours = MountedCard::open(&theirs).unwrap();
    let b = ours.block_of_save_number(GAMES.into()).unwrap();
    ours.erase_save_block(b).unwrap();
    std::fs::write(&file, &ours.bytes).unwrap();
    let mut w = continue_from(&disc, &dir, START);
    let opened_on = save_into(&mut w, &dir, GAMES);
    assert_eq!(opened_on, START, "the grid opens on the save last used");
    drop(w);
    let ours = MountedCard::open(&file).unwrap();
    let (our_frame, our_sc) = block(&ours, GAMES);
    assert!(frame == our_frame, "{version:?}: directory frame");
    assert!(card::sc_block_checksum_valid(&our_sc));
    // The place's name is a fixed-width field: the game's copy drags along
    // whatever followed the name's NUL in the scene file, the port pads.
    let name = card::RETAIL_LOCATION_NAME_OFFSET;
    let name_end = name + sc[name..].iter().position(|&b| b == 0).unwrap();
    let other: Vec<usize> = (0..card::RETAIL_LIVE_STATE_SIZE)
        .filter(|&i| sc[i] != our_sc[i])
        .filter(|&i| !(name_end..name + card::RETAIL_LOCATION_NAME_LEN).contains(&i))
        .filter(|&i| !CLOCKS.iter().any(|&c| (c..c + 4).contains(&i)))
        .collect();
    assert_eq!(
        other, [0usize; 0],
        "{version:?}: the block's title, icon and state"
    );
    // The two were played for a different number of frames, both a minute or so.
    let clock = |b: &[u8], at: usize| u32::from_le_bytes(b[at..at + 4].try_into().unwrap());
    for at in CLOCKS {
        for b in [&sc, &our_sc] {
            let played = clock(b, at) - clock(&start, at);
            assert!((1..120 * 50).contains(&played), "{version:?}: {played}");
        }
    }
}
