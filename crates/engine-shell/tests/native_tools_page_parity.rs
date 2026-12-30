//! Disc-gated: what the browser play page offers beside its canvas while a
//! game runs, the window offers from its `F12` panel.
//!
//! The page's *Export session* button writes the running game as an `.lgsf`
//! at any moment (`export_save`), its *Copy report* button builds a bug
//! report from the running session, and its *Reset keys and buttons* button
//! puts the default bindings back. The window's twins are two Tools rows and
//! the Keys page's reset row; this drives each through the headless window.
//!
//! Skips + passes when `LEGAIA_DISC_BIN` is unset.

use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::Mapping;
use legaia_web_play::runtime::LegaiaRuntime;

fn disc() -> Option<String> {
    let d = std::env::var("LEGAIA_DISC_BIN")
        .ok()
        .filter(|d| std::path::Path::new(d).is_file());
    if d.is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
    }
    d
}

/// The window's export is the page's: the same resume point and the same
/// party, in a file the page imports.
#[test]
fn the_window_exports_the_session_the_page_exports() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let saves = dir.path().join("saves");
    let mut w =
        HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", &saves).expect("open");
    w.display_frame(0, 30);
    w.session_mut().host.world.party.money = 4321;

    let path = w.export_session().expect("export");
    assert_eq!(path.parent(), Some(saves.as_path()));
    assert_eq!(path.file_name().unwrap(), "session_town01_001.lgsf");
    let bytes = std::fs::read(&path).expect("read");
    let (sf, resume) = legaia_save::SaveFile::parse_with_resume(&bytes).expect("parse");
    assert_eq!(resume.scene, "town01");
    assert_eq!(sf.ext.money, 4321);
    // A second export is a second file.
    let again = w.export_session().expect("export");
    assert_eq!(again.file_name().unwrap(), "session_town01_002.lgsf");

    // The page, in the same scene after the same ticks, writes the same
    // resume point; and it imports the window's file.
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load_disc");
    rt.enter_field("town01").expect("enter_field");
    rt.frame_ticks(30, 0, 0).expect("ticks");
    let page = rt.export_save_core().expect("page export");
    let (_, page_resume) = legaia_save::SaveFile::parse_with_resume(&page).expect("parse");
    assert_eq!(page_resume, resume, "one resume derivation on both hosts");
    let summary = rt.import_save(bytes).expect("the page imports the file");
    assert!(summary.contains("\"scene\":\"town01\""), "{summary}");
}

/// A fight that is committed and has not begun refuses the export on both
/// hosts (`World::host_save_allowed`).
#[test]
fn the_export_is_refused_where_the_page_refuses_it() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 4);
    assert!(w.session().host.world.host_save_allowed());
    assert!(w.export_session().is_ok());
    let made = std::fs::read_dir(dir.path()).unwrap().count();
    w.session_mut().host.world.carriers.pending_battle = Some(21);
    assert!(!w.session().host.world.host_save_allowed());
    assert!(w.export_session().is_err());
    assert_eq!(std::fs::read_dir(dir.path()).unwrap().count(), made);
}

/// The report names the session and carries none of the player's paths.
#[test]
fn the_report_names_the_running_session() {
    let Some(disc) = disc() else { return };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    w.display_frame(0, 12);
    let report = w.session_report();
    let frame = w.session().host.world.frame;
    assert!(report.starts_with("legaia-engine play-window "), "{report}");
    assert!(
        report.contains(&format!("scene town01, mode Field, frame {frame}")),
        "{report}"
    );
    assert!(report.contains("options: "), "{report}");
    assert!(!report.contains(&disc), "the report names no disc path");
    if let Some(home) = std::env::var("HOME").ok().filter(|h| h.len() > 1) {
        assert!(!report.contains(&home), "the report names no home folder");
    }
}

/// Two presses of the reset row put a rebound table back to the defaults;
/// one press changes nothing.
#[test]
fn the_keys_page_resets_bindings_on_the_second_press() {
    let Some(disc) = disc() else { return };
    let mut w = HeadlessPlayWindow::open(std::path::Path::new(&disc), "town01").expect("open");
    let defaults = Mapping::default();
    w.mapping_mut()
        .bindings
        .insert("Q".to_string(), "Cross".to_string());
    assert_ne!(w.mapping_mut().bindings, defaults.bindings);

    assert!(w.keys_footer().ends_with("Reset: Delete"));
    w.keys_reset_press();
    assert!(w.keys_footer().starts_with("Press again"));
    assert_ne!(
        w.mapping_mut().bindings,
        defaults.bindings,
        "one press only arms the reset"
    );
    w.keys_reset_press();
    assert_eq!(w.mapping_mut().bindings, defaults.bindings);
    assert!(w.mapping_mut().gamepad == defaults.gamepad);
    assert!(w.keys_footer().contains("back to the defaults"));
}

/// A save file dropped on the window loads, as the page's *Import save*
/// does: from the title it lands the save's own scene and closes the front
/// end; a file that is neither a save nor a card is named and refused.
#[test]
fn a_dropped_save_file_loads_from_the_title() {
    let Some(disc) = disc() else { return };
    let disc = std::path::Path::new(&disc);
    let dir = tempfile::tempdir().expect("tempdir");
    let saves = dir.path().join("saves");
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", &saves).expect("open");
    w.display_frame(0, 30);
    w.session_mut().host.world.party.money = 2468;
    let save = w.export_session().expect("export");
    drop(w);

    let mut t = HeadlessPlayWindow::open_boot_ui_in(disc, "town01", None, &dir.path().join("t"))
        .expect("open title");
    t.display_frame(0, 30);
    assert!(t.boot_ui_active(), "the front end owns the frames");
    let junk = dir.path().join("notes.txt");
    std::fs::write(&junk, b"not a save").expect("write");
    t.drop_file(&junk);
    assert_eq!(t.notice(), Some("Not a memory card or save: notes.txt"));
    assert!(t.boot_ui_active(), "a refused file changes nothing");

    t.drop_file(&save);
    assert!(!t.boot_ui_active(), "the load closes the front end");
    assert_eq!(t.session().host.world.party.money, 2468);
    assert_eq!(
        t.session().host.scene.as_ref().map(|s| s.name.as_str()),
        Some("town01")
    );
    let notice = t.notice().expect("a notice").to_string();
    assert!(notice.starts_with("Save loaded: "), "{notice}");
    t.display_frame(0, 10);
}

/// `Page Up` writes the one quick-save slot into the saves folder and
/// `Page Down` lands it, as the page's twin keys do; an empty slot, a movie
/// and an ironman run each refuse with a notice naming why.
#[test]
fn quick_save_and_quick_load_round_trip_through_the_saves_folder() {
    let Some(disc) = disc() else { return };
    let disc = std::path::Path::new(&disc);
    let dir = tempfile::tempdir().expect("tempdir");
    let saves = dir.path().join("saves");
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", &saves).expect("open");
    w.display_frame(0, 30);

    assert!(w.press_key("PageDown"));
    assert_eq!(w.notice(), Some("Quick load: no quick save yet"));

    w.session_mut().host.world.party.money = 1357;
    assert!(w.press_key("PageUp"));
    let notice = w.notice().expect("a notice").to_string();
    assert!(notice.starts_with("Quick save: "), "{notice}");
    let slot = saves.join(legaia_engine_session::quick_save::QUICK_SAVE_FILE);
    assert_eq!(&std::fs::read(&slot).expect("the slot")[..4], b"LGSF");

    w.session_mut().host.world.party.money = 1;
    assert!(w.press_key("PageDown"));
    assert_eq!(w.session().host.world.party.money, 1357);
    let notice = w.notice().expect("a notice").to_string();
    assert!(notice.starts_with("Quick load: "), "{notice}");
    assert!(notice.ends_with("(saved just now)"), "{notice}");
    w.display_frame(0, 10);

    w.session_mut().host.world.run_rules.rules.ironman = Some(Default::default());
    assert!(w.press_key("PageUp"));
    assert_eq!(w.notice(), Some("Quick save: off in an ironman run"));
    w.session_mut().host.world.run_rules.rules.ironman = None;

    w.stage_movie(600);
    assert!(w.press_key("PageDown"));
    assert_eq!(w.notice(), Some("Quick load: not during a movie"));
    assert_eq!(w.session().host.world.party.money, 1357);

    // The page lands the window's slot file: one format, both hosts.
    let mut rt = LegaiaRuntime::new();
    let bytes = std::fs::read(&slot).expect("the slot");
    let page_notice = rt.play_quick_load(bytes, 0.0).expect("the page loads it");
    assert!(page_notice.starts_with("Quick load: "), "{page_notice}");
}

/// The page's *Back to title* is the window's Tools row of the same name:
/// refused in a fight (the rule a dropped or imported save follows on both
/// hosts), asked twice in the field, then the title card owns the frame,
/// where a save file lands. The page's side of the rule is
/// `play_quick_save::tests::an_imported_save_follows_the_dropped_save_rule`.
#[test]
fn back_to_title_asks_twice_and_follows_the_dropped_save_rule() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 30);
    let exported = std::fs::read(w.export_session().expect("export")).expect("read");

    let mode = w.session().host.world.mode;
    w.session_mut().host.world.mode = legaia_engine_mode::mode::SceneMode::Battle;
    let refused = w.tools_press("Back to title").expect("the row");
    assert_eq!(refused.as_deref(), Some("Not during a fight."));
    assert!(!w.boot_ui_active());
    w.session_mut().host.world.mode = mode;

    let armed = w.tools_press("Back to title").expect("the row");
    assert!(
        armed.as_deref().is_some_and(|n| n.contains("again")),
        "{armed:?}"
    );
    assert!(!w.boot_ui_active(), "one press only asks");
    w.tools_press("Back to title").expect("the row");
    assert!(
        w.front_end().is_some(),
        "the second press puts the title up"
    );
    // The title takes a save, as it does on the page.
    let path = dir.path().join("again.lgsf");
    std::fs::write(&path, &exported).expect("write");
    w.drop_file(&path);
    assert!(
        w.notice().is_some_and(|n| n.starts_with("Save loaded")),
        "{:?}",
        w.notice()
    );
}

/// The dance tutorial opens from the window's Tools row (the `Ctrl+U` chord's
/// entry) and from the page's picker, through `SceneHost::start_dance_mode`.
#[test]
fn the_how_to_dance_opens_on_both_hosts() {
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 30);
    w.tools_press("Dance how-to").expect("the row");
    assert_eq!(
        w.session().host.world.mode,
        legaia_engine_mode::mode::SceneMode::Dance
    );

    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load_disc");
    rt.enter_field("town01").expect("enter_field");
    rt.frame_ticks(30, 0, 0).expect("ticks");
    assert!(rt.play_mg_dance_how_to(), "the page's picker entry");
    assert!(!rt.play_mg_dance_how_to(), "not again inside the dance");
}

/// No minigame, mode or card screen starts over an open text box or a shop:
/// the box would stay on top of it with the pad. Both hosts read the world's
/// one rule (`World::host_launch_refusal`), the window from its Tools row and
/// its key, the page before its pickers.
#[test]
fn a_conversation_refuses_a_minigame_on_both_hosts() {
    use legaia_engine_mode::mode::SceneMode;
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 30);
    let talk = || vec![0x1F, b'a', 0x00];
    w.session_mut().host.world.start_inline_dialogue(talk());
    let refused = w.tools_press("Dance how-to").expect("the row");
    assert_eq!(refused.as_deref(), Some("Finish the conversation first."));
    assert_ne!(w.session().host.world.mode, SceneMode::Dance);

    let world = &mut w.session_mut().host.world;
    world.dialog.inline = None;
    world.shops.shop_open = true;
    let refused = w.tools_press("Dance how-to").expect("the row");
    assert_eq!(refused.as_deref(), Some("Leave the shop first."));
    w.session_mut().host.world.shops.shop_open = false;
    w.tools_press("Dance how-to").expect("the row");
    assert_eq!(w.session().host.world.mode, SceneMode::Dance);

    let mut rt = LegaiaRuntime::new();
    rt.load_disc(std::fs::read(&disc).expect("read disc"), String::new())
        .expect("load_disc");
    rt.enter_field("town01").expect("enter_field");
    assert_eq!(rt.play_launch_refusal(), "");
    let page = include_str!("../../../site/_content/play.html");
    assert_eq!(page.matches("if (launchRefused(rt)) return;").count(), 3);
}

/// The window loads an expansion pack while the game runs, as the page's
/// pack library does: a pack folder dropped on it goes in through the reload
/// path, its maps head the Scenes page, and a pick there enters one. A fight
/// refuses the drop (the dropped-save rule), and so does a pack that would
/// take away the map the player stands on.
#[test]
fn a_dropped_pack_loads_mid_session_and_its_maps_are_on_the_scenes_page() {
    let Some(disc) = disc() else { return };
    let repo = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let sample = repo.join("packs/sample");
    let links = repo.join("crates/engine-modes/tests/fixtures/links");
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 30);
    assert!(
        w.scenes_page_rows().iter().all(|r| !r.2),
        "no pack, no pack maps"
    );

    let mode = w.session().host.world.mode;
    w.session_mut().host.world.mode = legaia_engine_mode::mode::SceneMode::Battle;
    w.drop_file(&sample);
    assert_eq!(w.notice(), Some("Pack not loaded: not during a fight"));
    assert!(w.session().host.world.expansion.pack.is_none());
    w.session_mut().host.world.mode = mode;

    w.drop_file(&sample);
    let notice = w.notice().unwrap_or_default().to_string();
    assert!(notice.starts_with("Pack loaded: sample"), "{notice}");
    let rows = w.scenes_page_rows();
    assert!(rows[0].2, "the pack's maps head the list: {:?}", &rows[..3]);
    assert!(rows.iter().any(|r| r.0 == "genesis_1f" && r.2));
    assert!(
        rows.iter().any(|r| r.0 == "town01" && !r.2),
        "the retail scenes follow"
    );

    assert!(w.scenes_go_to("genesis_1f"));
    assert_eq!(
        w.session()
            .host
            .world
            .expansion
            .map
            .as_ref()
            .map(|m| m.map_id.as_str()),
        Some("genesis_1f")
    );
    // A pack cannot go in under a scene that is not settled (a pack
    // cutscene plays on the tower's first floor on arrival).
    w.display_frame(0, 30);
    if w.session().host.world.expansion_cutscene_active() {
        w.drop_file(&links);
        assert_eq!(w.notice(), Some("Pack not loaded: try again in a moment"));
    }
    // A map the player stands on with nothing playing: the first of the
    // pack's maps that arrives quiet.
    let quiet = rows
        .iter()
        .filter(|r| r.2)
        .map(|r| r.0.clone())
        .find(|id| {
            w.scenes_go_to(id);
            w.display_frame(0, 300);
            !w.session().host.world.expansion_cutscene_active()
                && w.session().host.world.mode == legaia_engine_mode::mode::SceneMode::Field
        })
        .expect("a pack map with a quiet arrival");
    let _ = quiet;
    // A pack without this map would leave the player nowhere.
    w.drop_file(&links);
    assert_eq!(
        w.notice(),
        Some("Pack not loaded: leave this pack's map first")
    );
    assert_eq!(
        w.session()
            .host
            .world
            .expansion
            .pack
            .as_ref()
            .map(|p| p.manifest.id.as_str()),
        Some("sample")
    );
    // Back on a retail scene it switches.
    assert!(w.scenes_go_to("town01"));
    w.display_frame(0, 300);
    w.drop_file(&links);
    assert_eq!(
        w.session()
            .host
            .world
            .expansion
            .pack
            .as_ref()
            .map(|p| p.manifest.id.as_str()),
        Some("links-test"),
        "{:?}",
        w.notice()
    );
}

/// The Tools page's *Memory card 1* row swaps a card into port 1, as the
/// page's port-1 insert does, and puts the window's own card back.
#[test]
fn a_card_file_takes_port_one_and_the_own_card_comes_back() {
    let Some(disc) = disc() else { return };
    let disc = std::path::Path::new(&disc);
    let dir = tempfile::tempdir().expect("tempdir");
    let saves = dir.path().join("saves");
    let mut w = HeadlessPlayWindow::open_in(disc, "town01", &saves).expect("open");
    w.display_frame(0, 30);
    let own = w.port_one_card_path().expect("the window's own card");
    // A freshly formatted raw card beside it in the saves folder. The row
    // lists the launcher's remembered cards ahead of the folder's, so it is
    // stepped until it reaches this one.
    std::fs::create_dir_all(&saves).expect("saves folder");
    let other = saves.join("emulator.mcr");
    let mut bytes = vec![0u8; 128 * 1024];
    bytes[..2].copy_from_slice(b"MC");
    std::fs::write(&other, &bytes).expect("write card");
    let mut steps = 0;
    while w.port_one_card_path().as_deref() != Some(other.as_path()) {
        assert!(steps < 12, "the row never reached emulator.mcr");
        w.tools_step("Memory card 1", 1).expect("the row");
        let note = w
            .tools_press("Memory card 1")
            .expect("the row")
            .expect("a note");
        if w.port_one_card_path().as_deref() == Some(other.as_path()) {
            assert!(note.starts_with("Memory card 1: emulator.mcr"), "{note}");
        }
        steps += 1;
    }
    // Back round to the own card: the pick before the first is it.
    for _ in 0..steps {
        w.tools_step("Memory card 1", -1).expect("the row");
    }
    let note = w
        .tools_press("Memory card 1")
        .expect("the row")
        .expect("a note");
    assert_eq!(note, "Memory card 1: the window's own card.");
    assert_eq!(w.port_one_card_path(), Some(own));
}

/// Fishing opened from the Tools page plays over the scene the player stands
/// in and moves its camera to the pond. Left, the field is seen from where it
/// was, not from the pond's camera until the player takes a step.
#[test]
fn the_pond_gives_the_field_its_camera_back() {
    use legaia_engine_mode::mode::SceneMode;
    let Some(disc) = disc() else { return };
    let dir = tempfile::tempdir().expect("tempdir");
    let mut w = HeadlessPlayWindow::open_in(std::path::Path::new(&disc), "town01", dir.path())
        .expect("open");
    w.display_frame(0, 60);
    let before = w.scene_camera();
    w.tools_press("Fishing").expect("the row");
    w.display_frame(0, 120);
    assert_eq!(w.session().host.world.mode, SceneMode::Fishing);
    // Start, on the shore, leaves.
    for _ in 0..60 {
        if w.session().host.world.mode == SceneMode::Field {
            break;
        }
        w.display_frame(0x8, 2);
        w.display_frame(0, 10);
    }
    assert_eq!(w.session().host.world.mode, SceneMode::Field);
    w.display_frame(0, 30);
    assert_eq!(w.scene_camera(), before);
}
