//! Disc-gated: the score's note-ons the frame-cost model prices are the
//! world's, not the audio device's (`ScoreShadow`,
//! `WorldToggles::field_cost_score_notes`).
//!
//! The same field walk (Dohaty, whose score plays from the entry) runs twice, once with no audio at all and once with
//! a director over a device-less output (the director stages, routes and
//! keys its own sequencer as it does over a device). Every tick's note-on
//! count, frame step and frame price must match, and the walk must key notes
//! (a score plays), so the match is not two silences.
//!
//! Skips and passes without `LEGAIA_DISC_BIN` / `extracted/`.

use std::path::PathBuf;

use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};
use legaia_engine_system::input::PadButton;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// `(note-ons, frame step, frame price)` a tick.
fn walk(audio: bool, extracted: &std::path::Path) -> Vec<(u8, u8, Option<i32>)> {
    let cfg = BootConfig {
        scene: "dohaty".to_string(),
        enable_audio: audio,
    };
    let mut s = if audio {
        NativeSession::open_extracted_detached_audio(extracted, &cfg)
    } else {
        NativeSession::open(extracted, &cfg)
    }
    .expect("open session");
    s.host.world.toggles.field_cost_score_notes = true;
    s.enter_field_live(
        "dohaty",
        &FieldLiveOpts {
            live_loop: false,
            ..Default::default()
        },
    )
    .expect("enter dohaty");
    s.host.world.toggles.field_cost_score_notes = true;
    let mut out = Vec::new();
    for t in 0..900u32 {
        let pad = if (300..600).contains(&t) {
            PadButton::Up.mask()
        } else {
            0
        };
        s.host.world.set_pad(pad);
        s.tick().expect("tick");
        let w = &s.host.world;
        out.push((
            w.score_vsync_note_ons(),
            w.clock.frame_step,
            w.clock.frame_cost,
        ));
    }
    out
}

#[test]
fn the_note_count_is_the_worlds_with_or_without_audio() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let silent = walk(false, &extracted);
    let heard = walk(true, &extracted);
    let notes: u32 = silent.iter().map(|r| u32::from(r.0)).sum();
    eprintln!("[ran] {} ticks, {notes} note-ons", silent.len());
    assert!(notes > 0, "the walk's score keys notes");
    for (t, (a, b)) in silent.iter().zip(&heard).enumerate() {
        assert_eq!(
            a, b,
            "tick {t}: (note-ons, step, price) with and without audio"
        );
    }
}

/// The shadow's sequencer runs three vblanks ahead of the world so a battle
/// pass can read the blanks its time will span
/// (`ScoreShadow::blank_cycles`). What it hands over for a vblank ahead is
/// what it hands over for that vblank once the world reaches it, and the
/// vblank the last step counted carries that step's own note-ons.
#[test]
fn the_calcs_ahead_are_the_calcs_the_world_reaches() {
    use legaia_engine_core::world::field_frame_units::score_vblank_cycles;
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing");
        return;
    };
    let cfg = BootConfig {
        scene: "dohaty".to_string(),
        enable_audio: false,
    };
    let mut s = NativeSession::open(&extracted, &cfg).expect("open session");
    s.host.world.toggles.field_cost_score_notes = true;
    s.enter_field_live(
        "dohaty",
        &FieldLiveOpts {
            live_loop: false,
            ..Default::default()
        },
    )
    .expect("enter dohaty");
    s.host.world.toggles.field_cost_score_notes = true;
    let mut rows = Vec::new();
    let mut owned = 0;
    for _ in 0..600u32 {
        s.tick().expect("tick");
        // The records a score has keyed are its instruments' voices, and stay
        // its own: a shadow with no bank keys none.
        let voices = s.score_shadow.voices();
        assert!(voices >= owned && voices <= 24, "{owned} -> {voices}");
        owned = voices;
        rows.push((s.score_shadow.starts(), s.score_shadow.blank_cycles()));
    }
    assert!(owned > 0, "the score owns voices");
    let (mut held, mut loud) = (0, 0);
    for w in rows.windows(5) {
        // One score playing across the ticks, started before the first of
        // them: a score reads quiet on the tick it starts.
        if w.iter().any(|r| r.0 != w[0].0) {
            continue;
        }
        let w = &w[1..];
        for ahead in 1..4 {
            assert_eq!(
                w[0].1[ahead], w[ahead].1[0],
                "the calc {ahead} vblanks ahead is the one the world reaches"
            );
        }
        held += 1;
        loud += usize::from(w[0].1[0] >= score_vblank_cycles(1, 0, Default::default()));
    }
    eprintln!("[ran] {held} windows held, {loud} with a note keyed");
    assert!(held > 100 && loud > 0, "a score plays under the windows");
}
