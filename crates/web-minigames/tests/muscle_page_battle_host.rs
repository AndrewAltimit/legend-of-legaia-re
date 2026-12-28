//! Disc-free: the minigames page fights a Muscle Dome contest **as the
//! ordinary battle**, on the play page's runtime, by default.
//!
//! Retail's fight start `FUN_801D1510` hands each round to the shared battle
//! (formation cell, map id `0x4C6`, game mode `0x14`), and both play hosts do
//! the same (`World::start_muscle_battle_leg`). The page has no `World` of its
//! own, so it opens the contest in an embedded `play.html` launched straight
//! into the arena; the dome session's own panel stays only as the free-play
//! "one foe" host. Read off the repo's own HTML, as the host-drift gates do.
//!
//! No Sony bytes.

#![cfg(not(target_arch = "wasm32"))]

use std::path::PathBuf;

fn repo(rel: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../..")
        .join(rel);
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("read {}: {e}", path.display()))
}

/// `text` up to and with the first `end`: a whole element or function, however
/// long the page makes it.
fn through<'a>(text: &'a str, end: &str) -> &'a str {
    let at = text
        .find(end)
        .unwrap_or_else(|| panic!("no {end:?} after the start"));
    &text[..at + end.len()]
}

#[test]
fn the_contest_defaults_to_the_battle_host() {
    let page = repo("site/_content/minigames.html");
    let sel = page.find("id=\"muscle-host\"").expect("the host picker");
    let body = through(&page[sel..], "</select>");
    let battle = body
        .find("value=\"battle\" selected")
        .expect("battle is the default");
    let panel = body
        .find("value=\"panel\"")
        .expect("the panel stays as an option");
    assert!(battle < panel);
    assert!(
        page.contains("id=\"muscle-battle\""),
        "the embedded runtime frame"
    );
    let start = page
        .find("function muscleBattleStart()")
        .expect("the launcher");
    let launch = through(&page[start..], "\n  }\n");
    assert!(
        launch.contains("minigame: '5'"),
        "launches the arena sub-id"
    );
    assert!(
        launch.contains("'play.html?'"),
        "on the play page's runtime"
    );
}

#[test]
fn the_play_page_opens_a_minigame_off_its_query() {
    let play = repo("site/_content/play.html");
    let at = play
        .find("function startPendingMinigame()")
        .expect("the query launch");
    let open = at
        + play[at..]
            .find("function openPendingMinigame(req)")
            .expect("what it runs on the casino floor");
    let end = open + play[open..].find("\n  }\n").expect("its last line");
    let body = &play[at..end];
    assert!(body.contains("enter('koin1')"), "from the casino floor");
    assert!(
        body.contains("play_mg_choose_muscle_course"),
        "the course menu's pick"
    );
    assert!(
        body.contains("play_mg_debug_warp(req.sub)"),
        "through the door warp"
    );
    let rs = repo("crates/web-play/src/play_minigames.rs");
    assert!(rs.contains("pub fn play_mg_choose_muscle_course"));
}

/// The other four games can run on the play page's runtime too, through the
/// same door warp, and only when asked: this page's own sessions stay the
/// default, so nothing changes for a visitor who never touches the picker.
#[test]
fn the_other_games_take_the_engine_host_only_when_picked() {
    let page = repo("site/_content/minigames.html");
    let sel = page.find("id=\"mg-host\"").expect("the host picker");
    let body = through(&page[sel..], "</select>");
    let own = body
        .find("value=\"page\" selected")
        .expect("this page is the default");
    let engine = body.find("value=\"engine\"").expect("the engine option");
    assert!(own < engine);
    assert!(
        page.contains("id=\"mg-engine\""),
        "the embedded runtime frame"
    );
    // The warp sub-ids are the field VM's (`play_mg_debug_warp`'s doc).
    assert!(page.contains("const ENGINE_SUB = { slot: 3, baka: 4, dance: 6, fishing: 0 };"));
    let rs = repo("crates/web-play/src/play_minigames.rs");
    assert!(rs.contains("`3` = slot machine, `4` ="));
    assert!(rs.contains("Baka Fighter, `5` = Muscle Dome, `6` = dance, `0` = fishing"));
}
