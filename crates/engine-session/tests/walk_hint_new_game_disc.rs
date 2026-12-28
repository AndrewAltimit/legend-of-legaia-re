//! Disc-gated: the walking line over a New Game. Nothing while the opening
//! runs, one stretch from the first free step behind the elder's talk at the
//! Genesis Tree, nothing after a menu or a door, and one more behind a load.

use std::path::PathBuf;

use legaia_engine_menus::name_entry::NameEntryInput;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_session::key_hint::{KeyHint, WALK_HINT_MS, WalkHintClock, key_hint};
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

fn extracted_dir() -> Option<PathBuf> {
    ["extracted", "../extracted", "../../extracted"]
        .into_iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists())
}

/// Commit a one-letter name on the open name entry.
fn name_the_lead(w: &mut legaia_engine_core::world::World) {
    let confirm = NameEntryInput {
        confirm: true,
        ..Default::default()
    };
    w.party.name_entry.as_mut().unwrap().cursor = 0;
    w.step_name_entry(confirm);
    w.party.name_entry.as_mut().unwrap().cursor = legaia_engine_menus::name_entry::CHAR_CELLS + 16;
    w.step_name_entry(confirm);
    w.step_name_entry(NameEntryInput::default());
    w.step_name_entry(NameEntryInput {
        up: true,
        ..Default::default()
    });
    assert!(w.step_name_entry(confirm), "the name is committed");
}

#[test]
fn a_new_game_shows_the_walking_line_once_behind_the_elders_talk() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let cfg = BootConfig {
        scene: "town01".into(),
        enable_audio: false,
    };
    let opts = FieldLiveOpts::default();
    let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
    let mut clock = WalkHintClock::default();
    let mut now = 0u64;
    // A scene opened with no game begun names no keys.
    for _ in 0..120 {
        s.tick().expect("tick");
        now += 17;
        let w = &s.host.world;
        assert!(!clock.shows(now, w.games_begun, key_hint(w) == KeyHint::Walk));
    }
    assert!(s.start_new_game(&opts).is_some());
    let (mut talked, mut named, mut shown) = (false, false, 0u64);
    let mut stretches = 0;
    let mut was = false;
    for t in 0..30_000u32 {
        let w = &mut s.host.world;
        if w.name_entry_active() {
            name_the_lead(w);
            named = true;
        }
        let paged = w
            .cutscene
            .timeline
            .as_ref()
            .is_some_and(|t| t.dialog.is_some());
        talked |= named && paged;
        w.set_pad(if paged && t % 2 == 0 {
            PadButton::Cross.mask()
        } else {
            0
        });
        s.tick().expect("tick");
        now += 17;
        let w = &s.host.world;
        let shows = clock.shows(now, w.games_begun, key_hint(w) == KeyHint::Walk);
        if shows && !was {
            stretches += 1;
            eprintln!("[ran] shown at tick {t} in {}", w.active_scene_label);
            assert!(talked, "ahead of the elder's talk, tick {t}");
            assert_eq!(w.active_scene_label, "town01");
            assert!(w.cutscene.timeline.is_none());
        }
        shown += u64::from(shows) * 17;
        was = shows;
        if stretches > 0 && !shows && shown >= u64::from(WALK_HINT_MS) - 40 {
            break;
        }
    }
    assert_eq!(stretches, 1);
    assert!(shown.abs_diff(u64::from(WALK_HINT_MS)) <= 40, "{shown} ms");
    // Another place of the same game.
    s.enter_scene_live("map01", &opts).expect("map01");
    let mut free = 0;
    for _ in 0..900 {
        s.tick().expect("tick");
        now += 17;
        let w = &s.host.world;
        let walks = key_hint(w) == KeyHint::Walk;
        free += u32::from(walks);
        assert!(!clock.shows(now, w.games_begun, walks));
    }
    assert!(free > 100, "the party walks there: {free}");
    // A save of it, loaded.
    let save = s.host.world.save_full();
    let _ = s.resume_save(save, "town01", &opts);
    let shows = (0..900).any(|_| {
        s.tick().expect("tick");
        now += 17;
        let w = &s.host.world;
        clock.shows(now, w.games_begun, key_hint(w) == KeyHint::Walk)
    });
    assert!(shows, "a loaded save names the keys again");
}
