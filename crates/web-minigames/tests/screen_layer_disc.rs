//! Disc-gated: the standalone page's screen layer. The cabinet and the dance
//! hall stage the lists the play hosts draw (`engine-screens::minigame_hud`)
//! over the page's own runs.
//!
//! Structural facts only - no Sony bytes asserted. Skips + passes when
//! `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_minigames::LegaiaMinigames;

fn page() -> Option<LegaiaMinigames> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN") else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return None;
    };
    let mut mg = LegaiaMinigames::new();
    mg.load_disc(std::fs::read(disc).expect("read disc"))
        .expect("load disc");
    Some(mg)
}

/// The runs cover the index list, and every index names a staged vertex.
fn check_stream(mg: &LegaiaMinigames) {
    let idx = mg.prims_indices();
    let verts = mg.prims_vertex_bytes().len() as u32 / 48;
    assert!(idx.iter().all(|&i| i < verts));
    let drawn: u32 = mg
        .prims_runs()
        .as_chunks::<3>()
        .0
        .iter()
        .map(|r| r[2])
        .sum();
    assert_eq!(drawn as usize, idx.len());
}

#[test]
fn the_cabinet_stages_its_layer_from_the_attract_card_on() {
    let Some(mut mg) = page() else { return };
    assert_eq!(mg.baka_prims_stage(), 0, "no run, no layer");
    assert!(mg.baka_start_cabinet());
    let mut most = 0;
    for _ in 0..240 {
        mg.baka_frame(0, 0);
        assert!(mg.baka_scene_frame() >= 0);
        most = most.max(mg.baka_prims_stage());
        check_stream(&mg);
    }
    assert!(most > 0, "the attract card draws");
}

#[test]
fn the_dance_hall_stages_ready_then_the_rating_banners() {
    let Some(mut mg) = page() else { return };
    assert!(mg.dance_start_mode(0, false));
    let hud = mg.dance_prims_stage();
    assert!(hud > 0, "the score boxes draw before READY");
    let mut ready = 0;
    while mg.dance_countin_step()[7] == 0 {
        ready = ready.max(mg.dance_prims_stage());
        check_stream(&mg);
    }
    assert!(ready > hud, "READY draws over the HUD");
    // One press a frame until a wrong one is judged: `Miss!` joins the HUD.
    mg.dance_countin_step();
    let plain = mg.dance_prims_stage();
    let mut missed = false;
    let mut most = 0;
    for _ in 0..600 {
        missed |= mg.dance_tick_pressing(1, 1) == "miss";
        most = most.max(mg.dance_prims_stage());
        if missed && most > plain {
            break;
        }
    }
    assert!(missed && most > plain, "{missed} {most} {plain}");
}

/// The lesson's load gate holds the hall ahead of READY, with no triangles
/// dealt, as it does on the play hosts.
#[test]
fn the_lesson_parks_the_hall_ahead_of_ready() {
    let Some(mut mg) = page() else { return };
    assert!(mg.dance_start_mode(2, false));
    for _ in 0..200 {
        let c = mg.dance_countin_step();
        assert_eq!((c[0], c[1], c[7]), (1, 0, 0), "parked, no READY");
        mg.dance_tutorial_step(0);
    }
    let st: serde_json::Value = serde_json::from_str(&mg.dance_state_json()).unwrap();
    assert_eq!(st["triangles"], 0);
}
