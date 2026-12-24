//! Disc-gated: the opening's field scenes open on long frames, as retail's do.
//!
//! `opstati` and `opurud` seat four CLUT-cell cyclers each at entry: two grey
//! the scene's CLUT rows `(0, 473, 320, 2)` and `(0, 476, 320, 34)`
//! (`2B 00 FC00 00`) and halt into two that capture the grey rows and tint
//! them (`2B 38 80 00`), so the scenes draw in sepia. Each upload recolours
//! every texel of its strip (`FUN_80019D50`), about `1200` hblanks for the
//! wide one, so a frame that uploads lasts seven to nine vsyncs on retail
//! while it credits a step of three or four. A per-vsync PCSX-Redux timeline
//! off `s1_newgame_field` (`autorun_audio_timeline.lua` with the frame-time
//! words `0x8007B6C0` / `0x8007B6C4`, and an exec-breakpoint stamp of
//! `FUN_80019D50`) reads those frames on `opstati`'s game frames 1, 3 and 4
//! and `opurud`'s 1, 2, 4 and 5, counted from 0 (the ring of the New Game's
//! film opens `opurud`'s first eight frames on vsyncs 6138, 6140, 6147, 6154,
//! 6158, 6165, 6172 and 6176), and `opstati`'s first `4A 5A` holds the
//! record `101` vsyncs where `90` would be its credit. The dialog pager runs
//! once a game frame too, so `opurud`'s title card, typed over those frames,
//! parks its record `61` vsyncs.
//!
//! The strips the parts capture are not only the scene's own: retail's VRAM
//! survives a load, so `opurud`'s wide capture holds `4374` lit texels
//! (`opdeene`'s and `opstati`'s rows among them) where its own TIMs light
//! `2237`, and its first upload frame measures `1937` hblanks.
//!
//! Skips (and passes) without `LEGAIA_DISC_BIN`.

use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

fn extracted_dir() -> Option<std::path::PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = std::path::PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

#[test]
fn the_openings_cyclers_lengthen_their_frames_and_tint_the_scene() {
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
    let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
    assert!(s.start_new_game(&FieldLiveOpts::default()).is_some());
    // Per scene: the vsyncs from each of its first eight game frames to the
    // next, and the vsyncs the record's first `4A 5A` held (`opstati` only).
    // Counted, not read off the wait a frame opens with: a frame whose own
    // tick seats the camera is priced on the vsync after.
    let mut waits: std::collections::BTreeMap<String, Vec<u32>> = Default::default();
    let mut opened: Option<(String, u32)> = None;
    let mut first_wait: Option<(u32, u32)> = None;
    let mut card_hold = 0u32;
    let mut opurud_lit: Option<u32> = None;
    let mut strip_before: Option<Vec<u16>> = None;
    let mut strip_after: Option<Vec<u16>> = None;
    let strip = |s: &NativeSession| -> Option<Vec<u16>> {
        let r = s.host.resources.as_ref()?;
        Some((0..320).map(|x| r.vram.pixel(x, 490)).collect())
    };
    for t in 0..12_000u32 {
        s.tick().expect("tick");
        let w = &s.host.world;
        let label = w.active_scene_label.clone();
        if label == "map01" {
            break;
        }
        if label == "opurud" && opurud_lit.is_none() {
            opurud_lit = w
                .ambient
                .fx
                .iter()
                .filter(|p| p.state.keyframe_desc[..4] == [0, 476, 320, 34])
                .find_map(|p| p.cycler.texels.as_ref().map(|_| p.cycler.lit));
        }
        if w.clock.game_tick_fired
            && matches!(label.as_str(), "opstati" | "opurud")
            && let Some((scene, at)) = opened.replace((label.clone(), t))
            && scene == label
        {
            let v = waits.entry(scene).or_default();
            if v.len() < 8 {
                v.push(t - at);
            }
        }
        if label == "opurud" && w.cutscene.timeline.as_ref().map(|tl| tl.pc) == Some(97) {
            card_hold += 1;
        }
        if label == "opstati" {
            let pc = w.cutscene.timeline.as_ref().map(|tl| tl.pc);
            match (pc, first_wait) {
                (Some(90), None) => first_wait = Some((t, t)),
                (Some(90), Some((a, _))) => first_wait = Some((a, t)),
                _ => {}
            }
            if strip_before.is_none() {
                strip_before = strip(&s);
            }
            if t % 600 == 0 {
                strip_after = strip(&s);
            }
        }
    }
    let opstati = waits.get("opstati").expect("opstati played");
    let opurud = waits.get("opurud").expect("opurud played");
    // The uploading frames outlast their step, and are the ones retail's are.
    let at = |v: &[u32]| (0..v.len()).filter(|&i| v[i] > 4).collect::<Vec<_>>();
    assert_eq!(at(opstati), [1, 3, 4], "opstati {opstati:?}");
    assert_eq!(at(opurud), [1, 2, 4, 5], "opurud {opurud:?}");
    let (a, b) = first_wait.expect("opstati's 4A 5A ran");
    let held = b - a + 1;
    assert!(
        (97..=105).contains(&held),
        "opstati's first 4A 5A holds retail's 101 vsyncs: {held}"
    );
    eprintln!(
        "[long-frames] opstati {opstati:?} opurud {opurud:?} first 4A 5A {held} card {card_hold}"
    );
    // `opurud`'s title card (`CC F8 89` at `+0x5C`, its lines at `+0x61`)
    // types over the scene's long frames: retail's pager runs once a game
    // frame and parks the record on the card for 61 vsyncs; a pager that
    // ran on the long frames' extra vsyncs typed it in 42.
    assert!(
        (50..=64).contains(&card_hold),
        "opurud's card holds its record near retail's 61 vsyncs: {card_hold}"
    );
    // The wide strip's first capture in `opurud` reads the rows `opdeene`
    // and `opstati` left in VRAM (retail: `4374` lit texels; the scene's own
    // TIMs alone light `2237`).
    let lit = opurud_lit.expect("opurud's grey part captured its strip");
    eprintln!("[long-frames] opurud wide capture {lit} lit");
    assert!(
        (4000..=4700).contains(&lit),
        "opurud's capture holds the earlier scenes' rows: {lit} lit"
    );
    let (before, after) = (strip_before.unwrap(), strip_after.unwrap());
    assert_ne!(before, after, "the cyclers recolour the scene's CLUT rows");
}

/// A New Game enters the opening where the original does: from the console's
/// power-on word, the twelve draws the opening's scene entry makes land on
/// `0xD6A3F4F5`, the word retail holds on its first field frame there
/// (`scripts/pcsx-redux/autorun_free_run.lua`'s anchor). Nothing draws again
/// for the next thousand vsyncs on either side. The scene the host ran behind
/// the title does not count.
#[test]
fn a_new_game_enters_the_opening_on_retails_rand_word() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    for scene in ["town01", "map01"] {
        let cfg = BootConfig {
            scene: scene.into(),
            enable_audio: false,
        };
        let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
        s.host.world.rng_state = 0x0BAD_CAFE;
        assert_eq!(s.start_new_game(&FieldLiveOpts::default()), Some("opdeene"));
        assert_eq!(s.host.world.rng_state, 0xD6A3_F4F5, "behind {scene}");
        for _ in 0..1000 {
            s.tick().expect("tick");
        }
        assert_eq!(s.host.world.rng_state, 0xD6A3_F4F5);
    }
}

/// The native window runs its launch scene behind the title and the browser
/// page runs none, and the opening is the same either way, tick for tick:
/// that scene leaves no frame in flight for the pacer, no VRAM for the
/// opening's palette cyclers to read and no draw on the stream.
#[test]
fn what_ran_behind_the_title_does_not_reach_the_opening() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let run = |behind: Option<(&str, u32)>| -> Vec<String> {
        let cfg = BootConfig {
            scene: "town01".into(),
            enable_audio: false,
        };
        let mut s = NativeSession::open(&extracted, &cfg).expect("open boot session");
        let opts = FieldLiveOpts::default();
        if let Some((scene, ticks)) = behind {
            s.enter_field_live(scene, &opts).expect("enter");
            // `play-window --seed-party`: the slate over the loaded scene,
            // which keeps its VRAM and leaves the title's word alone.
            let vram = s.host.resources.as_ref().unwrap().vram.clone();
            s.begin_new_game();
            let kept = &s.host.resources.as_ref().unwrap().vram;
            assert!((0..512).all(|y| (0..1024).all(|x| kept.pixel(x, y) == vram.pixel(x, y))));
            for _ in 0..ticks {
                s.tick().expect("tick");
            }
        }
        assert_eq!(s.start_new_game(&opts), Some("opdeene"));
        (0..4000)
            .map(|_| {
                s.tick().expect("tick");
                let w = &s.host.world;
                let m = &w.actors[0].move_state;
                format!(
                    "{} {:08x} step {} cost {:?} wait {:?} at {},{} {:?}",
                    w.active_scene_label,
                    w.rng_state,
                    w.clock.frame_step,
                    w.clock.frame_cost,
                    w.clock.pass_wait,
                    m.world_x,
                    m.world_z,
                    w.field_frame_priced_mode()
                        .then(|| w.field_frame_features())
                        .flatten(),
                )
            })
            .collect()
    };
    let alone = run(None);
    for behind in [("town01", 0), ("town01", 191), ("map01", 190), ("rugi", 33)] {
        let with = run(Some(behind));
        if let Some(t) = (0..alone.len()).find(|&t| alone[t] != with[t]) {
            panic!("{behind:?}: tick {t}\n{}\n{}", alone[t], with[t]);
        }
    }
}
