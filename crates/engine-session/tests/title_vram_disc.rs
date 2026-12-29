//! Disc-gated: a game's first scene loads over the title's VRAM, and the
//! opening's palette rows hold as many lit texels as retail's.
//!
//! A scene load keeps the words it does not upload, so the title page's CLUT
//! (row 491) stands through the opening, where the palette cyclers of
//! `opdeene`, `opstati` and `opurud` capture rows 476..509 and pay for every
//! lit texel. The retail counts are read off PCSX-Redux save states of one New
//! Game, `opstati` and `opurud` after their loads' uploads.
//!
//! Skips (and passes) without `LEGAIA_DISC_BIN` and `extracted/`.

use std::path::PathBuf;

use legaia_engine_scene::scene::title_vram;
use legaia_engine_session::native::NativeSession;
use legaia_engine_session::session::{BootConfig, FieldLiveOpts};

fn session(scene: &str) -> Option<NativeSession> {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    }
    let extracted = ["extracted", "../extracted", "../../extracted"]
        .iter()
        .map(PathBuf::from)
        .find(|d| d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists());
    let Some(extracted) = extracted else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return None;
    };
    let cfg = BootConfig {
        scene: scene.into(),
        enable_audio: false,
    };
    Some(NativeSession::open(&extracted, &cfg).expect("open boot session"))
}

fn vram(s: &NativeSession) -> &psx_tim::Vram {
    &s.host.resources.as_ref().expect("scene resources").vram
}

fn row(v: &psx_tim::Vram, y: usize) -> Vec<u16> {
    (0..320).map(|x| v.pixel(x, y)).collect()
}

fn lit(v: &psx_tim::Vram, y: usize) -> usize {
    row(v, y).iter().filter(|&&w| w != 0).count()
}

/// Lit texels of the wide strip `(0, 476, 320, 34)`, row 500 left out: retail
/// holds six words of its boot stack there until a scene covers the row.
fn wide_strip(v: &psx_tim::Vram) -> usize {
    (476..510).filter(|&y| y != 500).map(|y| lit(v, y)).sum()
}

#[test]
fn the_openings_rows_are_as_lit_as_retails() {
    let Some(mut s) = session("opdeene") else {
        return;
    };
    let opts = FieldLiveOpts::default();
    let title = title_vram(&s.host.index).expect("the title's pages");
    // Retail: opdeene 2605, opstati 4066, opurud 4374 with row 500, which
    // holds 6, 6 and 256.
    for (scene, retail) in [("opdeene", 2599), ("opstati", 4060), ("opurud", 4118)] {
        s.enter_field_live(scene, &opts).expect("enter the scene");
        let v = vram(&s);
        assert_eq!(row(v, 491), row(&title, 491), "{scene}: the title's row");
        // `opdeene` uploads nothing on 484 and 485; the two after it do.
        assert_eq!(
            (lit(v, 484), lit(v, 485)),
            if scene == "opdeene" { (0, 0) } else { (62, 32) },
            "{scene}: rows 484 and 485"
        );
        assert_eq!(wide_strip(v), retail, "{scene}: the wide strip");
    }
}

#[test]
fn a_new_game_opens_over_the_title_cold_and_after_a_game() {
    let Some(mut s) = session("town01") else {
        return;
    };
    let opts = FieldLiveOpts::default();
    let title = title_vram(&s.host.index).expect("the title's pages");
    s.enter_field_live("town01", &opts)
        .expect("a scene behind the title");
    // A mark in a word neither the title nor the opening uploads.
    let mark = |s: &mut NativeSession| {
        let res = s.host.resources.as_mut().unwrap();
        res.vram.write_clut_row(300, 491, &[0x34, 0x12]);
        res.vram.write_clut_row(0, 491, &[0x78, 0x56]);
    };

    assert!(s.host.world.title_is_cold());
    mark(&mut s);
    s.start_new_game(&opts).expect("the New Game entered");
    assert_eq!(row(vram(&s), 491), row(&title, 491), "cold");

    // A game ran: its words stay, under the title's own page.
    mark(&mut s);
    s.host.world.hold_title_rand();
    assert!(!s.host.world.title_is_cold());
    s.start_new_game(&opts).expect("the New Game entered");
    let mut want = row(&title, 491);
    want[300] = 0x1234;
    assert_eq!(row(vram(&s), 491), want, "after a game");
}

/// A load from the title lands over the title's VRAM too.
#[test]
fn a_continue_lands_over_the_title() {
    let Some(mut s) = session("town01") else {
        return;
    };
    let title = title_vram(&s.host.index).expect("the title's pages");
    s.enter_field_live("town01", &FieldLiveOpts::default())
        .expect("a scene behind the title");
    let res = s.host.resources.as_mut().unwrap();
    res.vram.write_clut_row(300, 491, &[0x34, 0x12]);
    let landing = s.resume_save(
        legaia_save::SaveFile::default(),
        "opdeene",
        &FieldLiveOpts::default(),
    );
    assert!(landing.entered_scene());
    assert_eq!(row(vram(&s), 491), row(&title, 491));
}

/// Leaving the title touches nothing the running scene draws, so a load that
/// enters no scene leaves the player's own standing. The staged image is the
/// next entry's alone.
#[test]
fn the_running_scenes_image_stands_until_an_entry() {
    let Some(mut s) = session("town01") else {
        return;
    };
    let opts = FieldLiveOpts::default();
    s.enter_field_live("town01", &opts)
        .expect("a scene behind the title");
    let before = vram(&s).as_bytes().to_vec();
    s.host.leave_title_vram(true);
    assert!(vram(&s).as_bytes() == before, "the running scene's image");
    assert!(s.host.enter_field_scene("no_such_scene", 0).is_err());
    let res = s.host.resources.as_mut().unwrap();
    res.vram.write_clut_row(300, 491, &[0x34, 0x12]);
    s.enter_field_live("opdeene", &opts)
        .expect("a door's entry");
    assert_eq!(vram(&s).pixel(300, 491), 0x1234, "the scene before's word");
}
