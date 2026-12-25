//! The native play window's `--boot-ui` front end, through the window's own
//! frame path (`HeadlessPlayWindow::open_boot_ui`): the publisher logos hand
//! off to the title through the mode seat, the title's New Game enters the
//! opening scene, and the title's Continue - over a library card mounted in
//! port 2, as `--card` mounts one - loads the card's block 1 into its scene.
//!
//! The front end and the Continue screen are the session's
//! (`legaia_engine_session::FrontEnd`, `ContinueScreen`); the soak harness's
//! `front_end` module drives them on a bare session. These runs check the
//! window's arms act on what they report - the boot UI clears and the
//! session lands where the pick says.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset; the Continue run also
//! needs the save library (`LEGAIA_SAVES_LIBRARY`, else `saves/library` up
//! the tree).

use std::path::{Path, PathBuf};

use legaia_engine_menus::save_select::SelectPhase;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_engine_title::title::TitlePhase;

#[test]
fn boot_ui_logos_title_new_game_enters_the_opening() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open_boot_ui(Path::new(&disc), "town01", None)
        .expect("open the boot-UI window");
    let fe = w.front_end().expect("--boot-ui opens on the front end");
    assert!(
        fe.logos_session().is_some(),
        "a disc with init.pak cold-boots on the publisher logos"
    );
    let (start, cross) = (PadButton::Start.mask(), PadButton::Cross.mask());
    let mut saw_title = false;
    let mut frames = 0;
    while w.boot_ui_active() && frames < 4000 {
        // One tap every eight frames: Start through the logos and the
        // prompt, Cross on the menu (the cursor opens on NEW GAME, no save
        // being mounted).
        let pad = match w.front_end().and_then(|fe| fe.title_session()) {
            _ if frames % 8 >= 2 => 0,
            Some(t) if matches!(t.phase(), TitlePhase::MainMenu { .. }) => cross,
            _ => start,
        };
        saw_title |= w.front_end().is_some_and(|fe| fe.title_session().is_some());
        w.display_frame(pad, 1);
        frames += 1;
    }
    let scene = w
        .session()
        .host
        .scene
        .as_ref()
        .map(|s| s.name.clone())
        .unwrap_or_default();
    eprintln!("[native-front-end] boot UI cleared after {frames} frames; scene '{scene}'");
    assert!(saw_title, "the logos handed the screen to the title card");
    assert!(!w.boot_ui_active(), "New Game clears the boot UI");
    assert_eq!(
        scene,
        legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE,
        "New Game enters the prologue scene"
    );
    // The window pre-boots its launch scene through the scene picker, which
    // seats the Vahn / Noa / Gala composition; the New Game drops it. A
    // stale composition is what wrote a Vahn-alone save as a three-member
    // party (card count 3, members 0 1 2) that reloaded with Noa and Gala.
    // The launch's black: the title theme plays on under it, swelling to
    // `254` and fading to `0`, and the launch frame ends the hold.
    let mut applied = Vec::new();
    for _ in 0..400 {
        if w.session().host.world.launch_fade.is_none() {
            break;
        }
        w.display_frame(0, 1);
        if let Some(d) = w.session().bgm.as_ref() {
            applied.push(d.duck_applied());
        }
    }
    eprintln!(
        "[native-front-end] the New Game black applied 254 on {} frames",
        applied.iter().filter(|&&l| l == 254).count()
    );
    if let Some(d) = w.session().bgm.as_ref() {
        assert!(
            applied.contains(&254) && applied.contains(&0),
            "the black swells the title theme and fades it out"
        );
        assert!(!d.launch_holding(), "the launch frame ends the hold");
    }
    let party = &w.session().host.world.party;
    assert_eq!(party.party_count, 1, "a New Game party is Vahn alone");
    assert!(
        party.active_party.is_empty(),
        "a New Game keeps no picker composition: {:?}",
        party.active_party
    );
    assert_eq!(party.party_leader_slot, None);
    use legaia_engine_save_state::WorldSaveState;
    let save = w.session_mut().host.world.save_full();
    assert_eq!(
        save.ext_v2.active_party,
        vec![0],
        "the New Game's first save names Vahn alone"
    );
}

/// The library card the Continue run mounts: `LEGAIA_SOAK_CARD` (the soak
/// harness's knob), else the playthrough card, under
/// `$LEGAIA_SAVES_LIBRARY/cards` or `saves/library/cards` up the tree.
fn library_card() -> Option<PathBuf> {
    let lib = match std::env::var_os("LEGAIA_SAVES_LIBRARY") {
        Some(p) => PathBuf::from(p),
        None => Path::new(env!("CARGO_MANIFEST_DIR"))
            .ancestors()
            .map(|root| root.join("saves/library"))
            .find(|p| p.is_dir())?,
    };
    let name = std::env::var("LEGAIA_SOAK_CARD")
        .unwrap_or_else(|_| "playthrough-endgame-7saves.mcr".to_string());
    Some(lib.join("cards").join(name)).filter(|p| p.is_file())
}

/// Cold boot -> logos -> title (Continue live off the port-2 card) ->
/// Continue -> port 2's pill -> block 1 -> resumed into the save's own scene
/// with its money, all through the window's own frame path.
#[test]
fn boot_ui_continue_loads_the_port_two_card() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let Some(card_path) = library_card() else {
        eprintln!("[skip] no library card (set LEGAIA_SAVES_LIBRARY)");
        return;
    };
    let card = legaia_save::emu::MountedCard::open(&card_path).expect("the library card mounts");
    let (want_save, want_resume) = card
        .save_at(0)
        .expect("block 1 of the library card opens a save");
    let mut w = HeadlessPlayWindow::open_boot_ui(Path::new(&disc), "town01", Some(&card_path))
        .expect("open the boot-UI window");
    let (start, cross, down) = (
        PadButton::Start.mask(),
        PadButton::Cross.mask(),
        PadButton::Down.mask(),
    );
    let mut saw_continue = false;
    // The live audio level the Load's `LaunchFade` applies (`254` through
    // its hold, `0` at the end of its ramp).
    let mut applied_levels: Vec<u8> = Vec::new();
    let mut frames = 0u32;
    while w.boot_ui_active() && frames < 6000 {
        let tap = frames % 8 < 2;
        if let Some(d) = w.session().bgm.as_ref() {
            applied_levels.push(d.duck_applied());
        }
        let pad = if let Some(c) = w.continue_screen() {
            saw_continue = true;
            match c.session().phase() {
                _ if !tap => 0,
                // Port 2's pill, then into its block grid; block 1 is the
                // grid's first cell, where the cursor opens.
                SelectPhase::Browsing { cursor } if cursor < 1 => down,
                SelectPhase::ConfirmOverwrite { cursor, .. }
                | SelectPhase::ConfirmDelete { cursor, .. }
                    if cursor != 0 =>
                {
                    PadButton::Up.mask()
                }
                _ => cross,
            }
        } else {
            match w.front_end().and_then(|fe| fe.title_session()) {
                _ if !tap => 0,
                Some(t) => match t.phase() {
                    TitlePhase::MainMenu { cursor } if cursor < 1 => down,
                    TitlePhase::MainMenu { .. } => cross,
                    _ => start,
                },
                None => start,
            }
        };
        w.display_frame(pad, 1);
        frames += 1;
    }
    let scene = w
        .session()
        .host
        .scene
        .as_ref()
        .map(|s| s.name.clone())
        .unwrap_or_default();
    eprintln!(
        "[native-front-end] Continue cleared the boot UI after {frames} frames; scene '{scene}' \
         (block 1 names '{}')",
        want_resume.scene
    );
    assert!(saw_continue, "the title's Continue opened the save-select");
    assert!(!w.boot_ui_active(), "the Load clears the boot UI");
    eprintln!(
        "[native-front-end] the Load applied 254 on {} frames",
        applied_levels.iter().filter(|&&l| l == 254).count()
    );
    if let Some(d) = w.session().bgm.as_ref() {
        assert!(
            applied_levels.contains(&254) && applied_levels.contains(&0),
            "the Load swells the title theme and fades it out"
        );
        assert!(
            d.duck_target() > 0 && d.duck_level() == d.duck_target(),
            "the landing rests the level on the configured one, not on the fade's 0"
        );
    }
    if !want_resume.scene.is_empty() {
        assert_eq!(
            scene, want_resume.scene,
            "the save resumes in its own scene"
        );
    }
    assert_eq!(
        w.session().host.world.party.money,
        want_save.ext.money,
        "the save's money landed"
    );
}

/// The frame the pause wipe spawns the menu draws the menu. The session hands
/// the tick over on the next claim (`TickOwner::PauseMenuSpawned`), and once
/// the menu exists the wipe draws nothing (`PauseWipe::curtain_level` is `None`),
/// so a window that waited for that claim to raise its menu state drew one
/// frame of the lit field between the black wipe and the menu - on the world
/// map, whose one-tick frames put the spawn on a frame's last tick. The page
/// draws the menu off `menu_spawned`.
#[test]
fn the_wipe_spawn_frame_draws_the_menu() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open(Path::new(&disc), "map01").expect("open map01");
    for _ in 0..120 {
        w.display_frame(0, 1);
    }
    assert!(!w.boot_ui_active());
    // A Start edge every other frame until the press opens the menu.
    let mut spawned_at = None;
    for frame in 0..200 {
        let opened = w.session().field_menu_is_open();
        let pad = if !opened && frame % 2 == 0 {
            PadButton::Start.mask()
        } else {
            0
        };
        w.display_frame(pad, 1);
        let s = w.session();
        if s.field_menu_is_open() && s.pause_wipe().menu_spawned() {
            spawned_at.get_or_insert(frame);
            if frame > spawned_at.unwrap_or(frame) + 30 {
                break;
            }
            assert!(
                w.boot_ui_active(),
                "frame {frame}: the menu exists but the window draws the field"
            );
        } else {
            assert!(
                !w.boot_ui_active(),
                "frame {frame}: menu up before the spawn"
            );
        }
    }
    let at = spawned_at.expect("Start opened the pause menu on the world map");
    eprintln!("[ok] the wipe spawned the menu on loop frame {at}");
}

/// With no save on any card, the title's CONTINUE stays live on the
/// keyboard: the Down arrow - through the window's own key handler - moves
/// the cursor onto it, Cross opens the Continue screen over the empty rack,
/// and Circle backs out to the title. A title that greyed CONTINUE on an
/// empty rack wrapped every Up / Down straight back onto NEW GAME, which
/// read as dead arrow keys, and kept a player who had a card to insert from
/// ever reaching the screen that inserts it.
#[test]
fn boot_ui_continue_is_reachable_on_the_arrows_with_no_save() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let save_dir = std::env::temp_dir().join(format!(
        "legaia-native-front-end-no-save-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&save_dir);
    std::fs::create_dir_all(&save_dir).expect("scratch save dir");
    let mut w = HeadlessPlayWindow::open_boot_ui_in(Path::new(&disc), "town01", None, &save_dir)
        .expect("open the boot-UI window");
    let start = PadButton::Start.mask();
    let phase = |w: &HeadlessPlayWindow| {
        w.front_end()
            .and_then(|fe| fe.title_session())
            .map(|t| t.phase())
    };
    let mut frames = 0;
    while !matches!(phase(&w), Some(TitlePhase::MainMenu { .. })) {
        w.display_frame(if frames % 8 < 2 { start } else { 0 }, 1);
        frames += 1;
        assert!(frames < 4000, "the title menu never opened");
    }
    // Retail reads no input until the menu's white wash is spent, 32 frames in.
    for _ in 0..40 {
        w.display_frame(0, 1);
    }
    assert_eq!(phase(&w), Some(TitlePhase::MainMenu { cursor: 0 }));
    assert!(w.press_key("Down"), "the window has a Down arrow key");
    for _ in 0..4 {
        w.display_frame(0, 1);
    }
    assert_eq!(
        phase(&w),
        Some(TitlePhase::MainMenu { cursor: 1 }),
        "the Down arrow reaches CONTINUE with no save on the rack"
    );
    let cross = PadButton::Cross.mask();
    let mut opened = false;
    for f in 0..600 {
        w.display_frame(if f % 8 < 2 { cross } else { 0 }, 1);
        if w.continue_screen().is_some() {
            opened = true;
            break;
        }
    }
    assert!(
        opened,
        "CONTINUE opens the Continue screen over an empty rack"
    );
    let circle = PadButton::Circle.mask();
    let mut back = false;
    for f in 0..600 {
        w.display_frame(if f % 8 < 2 { circle } else { 0 }, 1);
        if w.continue_screen().is_none()
            && w.front_end().is_some_and(|fe| fe.title_session().is_some())
        {
            back = true;
            break;
        }
    }
    assert!(
        back,
        "Circle backs out of the empty Continue screen to the title"
    );
    let _ = std::fs::remove_dir_all(&save_dir);
}

/// The title's Continue screen is placed by the UI layout as the pause menu's
/// Load screen is: an eighth larger about the centre under Wide Large on a
/// surface with the rows for it, the stage under Original, at 4:3 and where
/// it does not fit. The preset is read each frame, so a change shows on the
/// next one.
#[test]
fn the_continue_screen_takes_the_ui_layout() {
    use legaia_engine_camera::widescreen::{UiLayoutPreset, ViewAspect};
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mut w = HeadlessPlayWindow::open_boot_ui(Path::new(&disc), "town01", None)
        .expect("open the boot-UI window");
    let (start, cross, down) = (
        PadButton::Start.mask(),
        PadButton::Cross.mask(),
        PadButton::Down.mask(),
    );
    for frame in 0..4000 {
        if w.continue_screen().is_some() {
            break;
        }
        let pad = match w.front_end().and_then(|fe| fe.title_session()) {
            _ if frame % 8 >= 2 => 0,
            Some(t) => match t.phase() {
                TitlePhase::MainMenu { cursor: 0, .. } => down,
                TitlePhase::MainMenu { .. } => cross,
                _ => start,
            },
            None => start,
        };
        w.display_frame(pad, 1);
    }
    assert!(w.continue_screen().is_some(), "Continue opens");
    for _ in 0..30 {
        w.display_frame(0, 1);
    }
    let mut span = |aspect, preset, (sw, sh): (u32, u32)| {
        w.set_widescreen(aspect, preset);
        let q: Vec<_> = w
            .overlay_chrome_quads(sw, sh)
            .into_iter()
            .filter(|(d, _)| d[2] > 0 && (d[2] as u32) < sw / 2)
            .collect();
        assert!(!q.is_empty(), "the Continue screen draws its chrome");
        let x0 = q.iter().map(|(d, _)| d[0]).min().unwrap();
        let x1 = q.iter().map(|(d, _)| d[0] + d[2]).max().unwrap();
        (x0, x1 - x0)
    };
    let hd = (1920, 1080);
    let (x, stage) = span(ViewAspect::Wide16x9, UiLayoutPreset::Original, hd);
    let (_, large) = span(ViewAspect::Wide16x9, UiLayoutPreset::WideLarge, hd);
    let k = f64::from(large) / f64::from(stage);
    assert!((k - 1.125).abs() < 0.02, "an eighth larger: {k}");
    assert_eq!(
        span(ViewAspect::Original, UiLayoutPreset::WideLarge, hd),
        (x, stage),
        "4:3 keeps the stage"
    );
    let low = (1280, 720);
    assert_eq!(
        span(ViewAspect::Wide16x9, UiLayoutPreset::WideLarge, low),
        span(ViewAspect::Wide16x9, UiLayoutPreset::Original, low),
        "no room at 720 lines"
    );
}
