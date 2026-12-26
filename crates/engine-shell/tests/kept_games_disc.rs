//! Disc-gated: what a launcher-started game keeps of itself, through the
//! native play window's own frame path: a New Game saved, quit, resumed,
//! left for the title, and another game quit after it.
//!
//! The copies go to the working directory, so the game runs in a copy of this
//! test program with a folder of its own.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use std::path::{Path, PathBuf};

use legaia_engine_shell::launcher::{
    INTERRUPTED_SAVE, LEFT_OFF_SAVE, PORT_ONE_CARD_FILE, SAVES_DIR, set_aside_games,
    set_aside_interrupted, stopped_game,
};
use legaia_engine_shell::window::HeadlessPlayWindow;

use crate::native_new_game_save_continue::{
    PadLog, free_roam, mask, new_game_to_free_roam, save_into_block_one,
};
use legaia_engine_system::input::PadButton;

const CHILD: &str = "LEGAIA_KEPT_GAMES_DISC_CHILD";
const SAVE_ROW: u8 = 6;

fn money_in(file: &str) -> i32 {
    let bytes = std::fs::read(file).unwrap_or_else(|e| panic!("{file}: {e}"));
    let (sf, _) = legaia_save::SaveFile::parse_with_resume(&bytes).unwrap();
    sf.ext.money
}

/// Start as the launcher does: its folder tidied, then the window.
fn start(disc: &Path, resume: Option<&Path>) -> HeadlessPlayWindow {
    let resume = set_aside_interrupted(resume).unwrap();
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", Path::new(SAVES_DIR)).unwrap();
    w.start_from_launcher(resume.as_deref());
    for _ in 0..10 {
        w.display_frame(0, 1);
    }
    w
}

fn money(w: &mut HeadlessPlayWindow) -> &mut i32 {
    &mut w.session_mut().host.world.party.money
}

/// The pause menu's Save row, block 1.
fn save_on_the_card(w: &mut HeadlessPlayWindow) {
    let card = Path::new(SAVES_DIR).join(PORT_ONE_CARD_FILE);
    w.session_mut().host.world.toggles.save_anywhere = true;
    let mut log = PadLog::default();
    for f in 0..2000u32 {
        if w.save_select_phase().is_some() {
            save_into_block_one(w, &mut log, &card);
            return;
        }
        let cursor = w.session().field_menu.as_ref().map(|m| m.cursor());
        let pad = match cursor {
            _ if f % 8 >= 2 => 0,
            None => mask(PadButton::Start),
            Some(c) if c < SAVE_ROW => mask(PadButton::Down),
            Some(_) => mask(PadButton::Cross),
        };
        log.frame(w, pad);
    }
    panic!("the Save row never opened");
}

#[test]
fn kept_games_child() {
    if std::env::var_os(CHILD).is_none() {
        return;
    }
    let disc = PathBuf::from(std::env::var_os("LEGAIA_DISC_BIN").unwrap());
    let left_off = Path::new(LEFT_OFF_SAVE);
    std::fs::create_dir(SAVES_DIR).unwrap();

    // Game A: New Game, saved on the card, walked on a little, quit.
    let mut w =
        HeadlessPlayWindow::open_boot_ui_in(&disc, "town01", None, Path::new(SAVES_DIR)).unwrap();
    w.start_from_launcher(None);
    assert_eq!(w.quit_note(), None, "no game to lose on the title");
    new_game_to_free_roam(&mut w, &mut PadLog::default());
    save_on_the_card(&mut w);
    for _ in 0..90 {
        w.display_frame(mask(PadButton::Down), 1);
    }
    for _ in 0..30 {
        w.display_frame(0, 1);
    }
    assert!(free_roam(&w));
    w.keep_crash_copy();
    assert_eq!(stopped_game(), None, "the game still runs");
    assert_eq!(
        w.quit_note(),
        Some("The launcher's Resume game goes on from here")
    );
    w.quit_game();
    assert!(left_off.is_file() && !Path::new(INTERRUPTED_SAVE).exists());
    let a = money_in(LEFT_OFF_SAVE);
    drop(w);

    // Game B, not on from A. A is on the card, so it takes no row.
    let mut w = start(&disc, None);
    *money(&mut w) = 111;
    w.quit_game();
    assert_eq!(money_in(LEFT_OFF_SAVE), 111);
    assert_eq!(set_aside_games(), [], "A ({a} gold) is on the card");

    // B resumed, saved with the quick key, left for the title (kept), and
    // resumed from there on: one copy throughout.
    let mut w = start(&disc, Some(left_off));
    assert_eq!(*money(&mut w), 111);
    *money(&mut w) = 222;
    w.quick_save().unwrap();
    *money(&mut w) = 223;
    assert!(w.press_key("PageDown"));
    assert_eq!(*money(&mut w), 222, "the quick save is back");
    w.tools_press("Back to title").unwrap();
    let note = w.tools_press("Back to title").unwrap();
    assert_eq!(note, None, "left for the title");
    assert!(w.boot_ui_active());
    assert_eq!(money_in(LEFT_OFF_SAVE), 222);
    w.display_frame(0, 1);
    // Quitting on the title leaves the copy.
    w.quit_game();
    assert_eq!(money_in(LEFT_OFF_SAVE), 222);
    assert_eq!(set_aside_games(), []);

    // Resumed and killed on the way in: nothing of it is gone.
    drop(start(&disc, Some(left_off)));
    assert_eq!(money_in(LEFT_OFF_SAVE), 222);

    // Game C with B unsaved: B is kept beside it.
    let mut w = start(&disc, None);
    *money(&mut w) = 333;
    w.quit_game();
    assert_eq!(money_in(LEFT_OFF_SAVE), 333);
    let kept = set_aside_games();
    assert_eq!(kept.len(), 1);
    assert_eq!(money_in(kept[0].0.to_str().unwrap()), 222);
    std::fs::write("done", "").unwrap();
}

#[test]
fn a_quit_game_is_kept_through_every_way_out_or_skip() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").filter(|d| Path::new(d).is_file()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "--exact",
            "kept_games_disc::kept_games_child",
            "--nocapture",
        ])
        .env(CHILD, "1")
        .env("LEGAIA_DISC_BIN", std::path::absolute(disc).unwrap())
        .current_dir(dir.path())
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{err}");
    assert!(dir.path().join("done").exists(), "the child ran nothing");
}
