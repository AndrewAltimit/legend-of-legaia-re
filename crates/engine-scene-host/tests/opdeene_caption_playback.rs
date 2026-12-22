//! Disc-gated: the opening cutscene's "It was the Seru." caption is drawn by
//! `opdeene`'s own two move-VM parts (stager records 21 and 22: the shadow and
//! the face), and only once the first narration crawl has scrolled out. The
//! hosts draw no copy of their own.
//!
//! Skip-passes without disc data / extracted assets (CLAUDE.md convention).

use legaia_engine_scene_host::scene_host::SceneHost;
use std::path::PathBuf;

fn extracted_dir() -> Option<PathBuf> {
    for c in ["extracted", "../extracted", "../../extracted"] {
        let d = PathBuf::from(c);
        if d.join("PROT.DAT").exists() && d.join("CDNAME.TXT").exists() {
            return Some(d);
        }
    }
    None
}

/// The quads the caption's parts draw this frame.
fn caption_quads(host: &SceneHost) -> usize {
    host.world.ambient_sprite_arm_draws().len()
}

#[test]
fn the_scenes_two_parts_draw_the_caption_after_the_first_crawl() {
    if std::env::var_os("LEGAIA_DISC_BIN").is_none() {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return;
    }
    let Some(extracted) = extracted_dir() else {
        eprintln!("[skip] extracted/ missing - run `legaia-extract` first");
        return;
    };
    let cutscene = legaia_game_tables::new_game::OPENING_CUTSCENE_SCENE;
    let mut host = SceneHost::open_extracted(&extracted).expect("open SceneHost");
    host.enter_field_scene(cutscene, 0).expect("enter opdeene");

    let mut ticked = 0u32;
    while !host.world.cutscene_narration_active() {
        let _ = host.world.tick();
        assert_eq!(caption_quads(&host), 0, "no caption before the crawl");
        ticked += 1;
        assert!(ticked < 600, "the timeline reaches the first crawl");
    }
    let mut first = None;
    let mut most = 0;
    for tick in 0..6000 {
        let _ = host.world.tick();
        let n = caption_quads(&host);
        most = most.max(n);
        if n > 0 && first.is_none() {
            first = Some((tick, host.world.cutscene_narration_active()));
        }
        if first.is_some_and(|(at, _)| tick > at + 120) {
            break;
        }
    }
    eprintln!("[ran] caption first drawn {first:?}, {most} quads");
    let (_, over_crawl) = first.expect("the caption draws");
    assert!(!over_crawl, "the caption waits for the crawl to scroll out");
    assert_eq!(most, 2, "a face and its shadow, once");
}
