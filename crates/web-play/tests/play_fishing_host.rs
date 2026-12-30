//! Disc-gated oracle for the browser play page's **fishing host**
//! (`LegaiaRuntime::play_fishing_*`, blitted by `site/js/play-app.js`).
//!
//! The thing under test is not the HUD's pixels - those come from the shared
//! `legaia_engine_ui::fishing_hud_draws_for` consumer that the native window
//! already exercises. It is the three host-side facts the HUD reads, each of
//! which a draw call alone cannot supply:
//!
//! 1. **A session exists.** `play_fishing_start` has to lift the fishing
//!    overlay (PROT 0972) through the static-overlay map and decode its species,
//!    spawn and cadence tables off the visitor's own disc. A page that draws
//!    the HUD without this renders a readout of state nothing produces.
//! 2. **Cast / reel input reaches the session.** The page adds no input path of
//!    its own: it routes a pad word, and `World::tick_fishing` is the driver.
//!    So the contract is that pad-word + `tick_frame` alone walks the retail
//!    phase machine (shore -> wind-up -> power -> flight -> waiting), which the
//!    cast test pins.
//! 3. **The persistent words round-trip.** `exit_fishing` banks the session's
//!    points and cast counter into `World::minigames`, and the suspended scene
//!    mode comes back - otherwise entering the minigame would strand the field.
//!
//! No Sony bytes are asserted, only structural facts. Skips + passes when
//! `LEGAIA_DISC_BIN` is unset.

#![cfg(not(target_arch = "wasm32"))]

use legaia_web_play::runtime::LegaiaRuntime;

const CROSS: u16 = 0x4000;

fn loaded_in_town() -> Option<LegaiaRuntime> {
    let disc = std::env::var("LEGAIA_DISC_BIN").ok()?;
    let bytes = std::fs::read(&disc).ok()?;
    let mut rt = LegaiaRuntime::new();
    rt.load_disc(bytes, String::new()).ok()?;
    rt.enter_field("town01").ok()?;
    Some(rt)
}

/// A session installs off the disc, and the HUD it feeds actually produces
/// quads. The negative half matters as much as the positive one: with no
/// session the payload must report closed, so a page that polls every frame
/// draws nothing until fishing starts.
#[test]
fn fishing_session_starts_and_the_hud_draws() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert!(
        !rt.play_fishing_active(),
        "no session should be live before the page starts one"
    );
    let closed: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_hud_json(960, 720)).expect("hud json");
    assert_eq!(closed["open"].as_bool(), Some(false));

    assert!(
        rt.play_fishing_start(),
        "the fishing overlay (PROT 0972) + species table must decode from the disc"
    );
    assert!(rt.play_fishing_active());

    let hud: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_hud_json(960, 720)).expect("hud json");
    assert_eq!(hud["open"].as_bool(), Some(true), "{hud}");
    let texts = hud["texts"].as_array().expect("texts array");
    assert!(
        !texts.is_empty(),
        "the persistent HUD rows go through fishing_hud_draws_for and must \
         produce font quads: {hud}"
    );
    // Every quad is a real rect inside the surface - the stage transform was
    // applied, not skipped.
    for q in texts {
        let dst = q["dst"].as_array().expect("dst");
        assert!(dst[2].as_i64().unwrap_or(0) > 0, "zero-width quad: {q}");
        assert!(dst[3].as_i64().unwrap_or(0) > 0, "zero-height quad: {q}");
    }
    let stage = hud["stage"].as_array().expect("stage transform");
    assert!(
        stage[2].as_i64().unwrap_or(0) >= 1,
        "stage scale must be at least 1: {hud}"
    );

    // The phase line, the reel hint and the session affordances are the
    // caption's - strings for the strip under the canvas, not glyph quads in
    // the frame. All three session actions are named.
    let cap: serde_json::Value =
        serde_json::from_str(&rt.play_mg_caption_json()).expect("caption json");
    assert_eq!(cap["game"].as_str(), Some("fishing"), "{cap}");
    let rows = cap["rows"].as_array().expect("rows");
    let kinds: Vec<_> = rows.iter().filter_map(|r| r["kind"].as_str()).collect();
    assert_eq!(kinds, ["readout", "hint", "hint"], "{cap}");
    assert!(
        rows[0]["clauses"][0]
            .as_str()
            .is_some_and(|s| s.starts_with("FISHING")),
        "{cap}"
    );
    let keys: Vec<_> = rows[2]["clauses"]
        .as_array()
        .expect("clauses")
        .iter()
        .filter_map(|c| c.as_str())
        .collect();
    assert_eq!(keys.len(), 3, "{cap}");
    for (clause, action) in keys.iter().zip(["= menu", "= quit", "= prizes"]) {
        assert!(
            clause.ends_with(action),
            "{clause:?} should name {action:?}"
        );
    }
    // The frame's own text is the retail HUD's, and none of it is a row the
    // caption carries. The regression this pins: the status rows used to be
    // glyph quads in this list, each starting at the stage's x = 8 pen on
    // one of three fixed lines, where the retail rows have no glyph.
    let (x0, y0, scale) = (
        stage[0].as_i64().unwrap_or(0),
        stage[1].as_i64().unwrap_or(0),
        stage[2].as_i64().unwrap_or(1),
    );
    for q in texts {
        let dst = q["dst"].as_array().expect("dst");
        let at = (dst[0].as_i64().unwrap_or(0), dst[1].as_i64().unwrap_or(0));
        for line in [62, 80, 98] {
            assert_ne!(
                at,
                (x0 + 8 * scale, y0 + line * scale),
                "a status row is back in the frame: {q}"
            );
        }
    }

    rt.play_fishing_stop();
    let cap: serde_json::Value =
        serde_json::from_str(&rt.play_mg_caption_json()).expect("caption json");
    assert!(cap["game"].is_null(), "the caption clears on quit: {cap}");
}

/// The page contributes no cast/reel input path of its own - the pad word it
/// already routes plus `tick_frame` is the whole path, because the driver is
/// `World::tick_fishing`. Pin that: a Cross edge starts the wind-up, the power
/// meter sweeps, a second Cross edge locks it, the lure flies and lands (the
/// persistent cast counter increments), and holding Cross reels the empty
/// line back in.
#[test]
fn pad_word_and_tick_frame_drive_the_cast() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert!(rt.play_fishing_start());

    let state = |rt: &LegaiaRuntime| -> serde_json::Value {
        serde_json::from_str(&rt.play_fishing_state_json()).expect("state json")
    };
    let phase = |rt: &LegaiaRuntime| state(rt)["phase"].as_str().unwrap_or_default().to_string();
    // The page hands the pad over before every tick, which is what makes a
    // press one edge.
    let tick = |rt: &mut LegaiaRuntime, pad: u16, n: usize| {
        for _ in 0..n {
            rt.set_pad(pad);
            rt.tick_frame().expect("tick");
        }
    };
    assert_eq!(phase(&rt), "idle", "a session opens at the shore");
    let casts = state(&rt)["casts"].as_i64().expect("casts");

    // Cross edge -> wind-up; the meter opens after the wind-up frames, and an
    // unanswered meter closes again. A shore frame spans two or three vsyncs,
    // so a press is held for three and the meter is waited for.
    tick(&mut rt, 0, 1);
    tick(&mut rt, CROSS, 3);
    assert_eq!(phase(&rt), "windup", "Cross starts the cast");
    let mut waited = 0;
    while phase(&rt) == "windup" && waited < 110 {
        tick(&mut rt, 0, 1);
        waited += 1;
    }
    assert_eq!(phase(&rt), "power", "the meter opens after {waited} ticks");
    // A throw locked near the bottom of the meter falls on the shore, so the
    // press waits for the upper half.
    let power = |rt: &LegaiaRuntime, key: &str| state(rt)[key].as_i64().unwrap_or(0);
    let mut swept = 0;
    while power(&rt, "cast_power") * 2 < power(&rt, "cast_max") && swept < 200 {
        tick(&mut rt, 0, 1);
        swept += 1;
    }
    assert!(
        power(&rt, "cast_power") > 0 && swept < 200,
        "the cast meter sweeps"
    );
    // A second Cross edge locks the power; the lure flies and lands.
    tick(&mut rt, 0, 1);
    tick(&mut rt, CROSS, 3);
    assert_eq!(phase(&rt), "flight", "Cross locks the power meter");
    for _ in 0..600 {
        if phase(&rt) != "flight" {
            break;
        }
        tick(&mut rt, 0, 1);
    }
    assert_eq!(phase(&rt), "waiting", "the lure lands in the pre-hook loop");
    assert_eq!(
        state(&rt)["casts"].as_i64(),
        Some(casts + 1),
        "the landing increments the persistent cast counter"
    );
    // The catch HUD is up once a cast is out. With the disc's sprite table
    // decoded its gauge fills are screen primitives of the sprite pass (drawn
    // over the frames, as retail orders them), so the JS `bars` fallback
    // channel stays empty and the frame carries screen prims instead.
    let hud: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_hud_json(960, 720)).expect("hud json");
    assert!(
        hud["bars"].as_array().expect("bars array").is_empty(),
        "the sprite pass owns the gauge fills: {hud}"
    );
    assert!(
        rt.play_screen_prim_count() > 0,
        "the catch HUD's sprites and fills compose as screen prims"
    );
    // Holding Cross reels the line in: the record shortens frame by frame.
    let record = state(&rt)["record"].as_i64().expect("record");
    tick(&mut rt, CROSS, 8);
    let st = state(&rt);
    let reeled = st["record"].as_i64().expect("record");
    assert!(
        reeled < record || st["phase"] != "waiting",
        "holding a reel button must shorten the line ({record} -> {reeled})"
    );
}

/// The fishing venue actors run on this host too, through the shared engine
/// kernel (`fishing_venue::tick_fishing_venue_on_host`) the native window's
/// minigame frame calls. With the page's `tick_fishing_actors` unwired the
/// wander actor is never armed, the held D-pad steers nothing and no retarget
/// ripple is seated. A ripple is the overlay's own move-VM ring part
/// (`FishingVenue::ripple_fx`), not an effect-pool part, and the page draws
/// it in the pond's pass from `play_mg_fishing_ripple_*`: a seated ripple
/// that never reached those accessors would be one the page never draws.
#[test]
fn the_venue_actors_run_on_the_play_page() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert!(rt.play_fishing_start());
    let state = |rt: &LegaiaRuntime| -> serde_json::Value {
        serde_json::from_str(&rt.play_fishing_state_json()).expect("state json")
    };
    rt.set_pad(0);
    rt.tick_frame().expect("tick");
    let st = state(&rt);
    let facing0 = st["wander"]["facing"]
        .as_i64()
        .unwrap_or_else(|| panic!("the wander actor was never armed: {st}"));
    // Hold D-pad right at the idle shore: the fish turns, and its retarget
    // rolls seat ripple parts.
    const RIGHT: u16 = 0x0020;
    rt.set_pad(RIGHT);
    let mut peak_parts = 0;
    let mut peak_drawn = 0;
    for _ in 0..600 {
        rt.tick_frame().expect("tick");
        peak_parts = peak_parts.max(state(&rt)["ripple_parts"].as_i64().unwrap_or(0));
        let verts = rt.play_mg_fishing_ripple_vertex_count();
        if verts > 0 {
            let idx = rt.play_mg_fishing_ripple_indices();
            assert!(
                !idx.is_empty() && idx.iter().all(|&i| i < verts),
                "the ripple mesh indexes its own {verts} vertices"
            );
            assert_eq!(
                rt.play_mg_fishing_ripple_positions().len(),
                verts as usize * 3
            );
            assert_eq!(
                rt.play_mg_fishing_ripple_flat_rgba().len(),
                verts as usize * 4
            );
        }
        peak_drawn = peak_drawn.max(verts);
    }
    let st = state(&rt);
    assert_ne!(
        st["wander"]["facing"].as_i64(),
        Some(facing0),
        "the held D-pad did not steer the wander: {st}"
    );
    assert!(peak_parts > 0, "no retarget ripple part was seated");
    assert!(
        peak_drawn > 0,
        "seated ripples never reached the page's ripple mesh (peak {peak_parts} parts)"
    );
}

/// Leaving the minigame has to restore the suspended scene and bank the
/// points, or entering it once would strand the field for the rest of the
/// session.
#[test]
fn leaving_restores_the_scene_and_banks_the_points() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let mode_before = rt.scene_mode();
    assert!(rt.play_fishing_start());
    assert_ne!(
        rt.scene_mode(),
        mode_before,
        "entering fishing must suspend the field mode"
    );

    let banked = rt.play_fishing_stop();
    assert!(banked >= 0, "stop must report the banked point total");
    assert!(!rt.play_fishing_active());
    assert_eq!(
        rt.scene_mode(),
        mode_before,
        "leaving fishing must restore the suspended mode"
    );
    // A second stop is a no-op rather than a panic (the page's button can be
    // double-clicked).
    assert_eq!(rt.play_fishing_stop(), -1);
}

/// The prize-exchange rows decode alongside the species table, with the retail
/// availability gating applied against the live pool. This is the surface that
/// gives the point record a purpose.
#[test]
fn prize_rows_decode_with_retail_gating() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert!(rt.play_fishing_start());
    let v: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_prizes_json(1)).expect("prizes json");
    assert_eq!(v["venue"].as_u64(), Some(1), "{v}");
    let rows = v["rows"].as_array().expect("rows");
    assert_eq!(rows.len(), 6, "each venue page carries six prize rows: {v}");
    // Row 0 of Vidna is the one-time prize hidden until affordable; with a
    // fresh pool it is neither available nor visible.
    assert_eq!(rows[0]["one_time"].as_bool(), Some(true), "{v}");
    assert_eq!(rows[0]["available"].as_bool(), Some(false), "{v}");
    assert_eq!(v["first_visible"].as_u64(), Some(1), "{v}");
    // Buying an unaffordable row is refused rather than granted.
    assert_eq!(rt.play_fishing_prize_buy(1, 0), -1);
}

/// A session **walked into** through the venue door (the mode-24 warp, sub-id
/// `0`) carries the point-exchange pages too. They used to be decoded only by
/// each host's own launcher (the page's `play_fishing_start`, the native `L`
/// key), so the exchange was unusable on the player-reachable path on both
/// hosts; the shared `SceneHost::enter_fishing_from_overlay` decodes them now.
#[test]
fn a_door_entered_fishing_session_has_the_prize_exchange() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    assert_eq!(
        rt.play_fishing_prizes_json(0),
        "null",
        "no pages before any fishing session"
    );
    assert!(rt.play_mg_debug_warp(0), "a scene must be loaded");
    for _ in 0..2 {
        rt.tick_frame().expect("tick_frame");
    }
    assert_eq!(rt.scene_mode(), "Fishing", "the door warp lands in fishing");
    for venue in 0..2u32 {
        let v: serde_json::Value =
            serde_json::from_str(&rt.play_fishing_prizes_json(venue)).expect("prizes json");
        let rows = v["rows"].as_array().map_or(0, |r| r.len());
        eprintln!("[ok] door-entered venue {venue}: {rows} prize rows");
        assert!(
            rows > 0,
            "venue {venue} exchange pages missing on the door path: {v}"
        );
        assert!(
            v["rows"][0]["name"]
                .as_str()
                .is_some_and(|n| !n.starts_with("item 0x")),
            "rows are named off the boot's SCUS item table: {v}"
        );
    }
}

/// The door-entered venue plays its own music on the page, through the
/// director both hosts share: the warp releases the departure's track
/// (`FUN_800266E0(0x8007052C)` in the fishing init `FUN_801CF070`,
/// `0x801CF26C..0x801CF274`) and the shore starts the venue's track, which the
/// init stages at the asset buffer's head (raw TOC `0x3EF`,
/// `0x801CF2CC..0x801CF2E0`), whatever the departure scene played. The
/// venue's own event-scripts container is the runtime SFX bank.
#[test]
fn a_door_entered_fishing_session_plays_the_venue_track() {
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    // The page's director, as `audio_init` builds it (off wasm, over the
    // device-free sink).
    assert!(rt.audio_director().is_some(), "the page's director builds");
    for _ in 0..4 {
        rt.tick_frame().expect("tick_frame");
    }
    let venue = legaia_engine_mode::minigame_entry::FISHING_VENUE_BGM_ID;
    assert!(rt.play_mg_debug_warp(0), "a scene must be loaded");
    let mut started = None;
    for _ in 0..240 {
        rt.tick_frame().expect("tick_frame");
        started = rt.scene_host.director().and_then(|d| d.last_started);
        if started == Some(venue) {
            break;
        }
    }
    assert_eq!(rt.scene_mode(), "Fishing", "the door warp lands in fishing");
    assert_eq!(started, Some(venue), "the shore starts the venue's track");
    assert!(
        rt.debug_session()
            .is_some_and(|s| !s.host.world.minigames.fishing_sfx_bundle.is_empty()),
        "the venue's own SFX bank is installed"
    );
}

/// The minigames page reads the purse out of the framed game and hands a
/// loaded save's record in: a running pond or cabinet answers with its own
/// copy, and the carried record brings a rod and lures to fish with.
#[test]
fn the_purse_follows_the_running_game_and_takes_a_saves_record() {
    let mut rt = LegaiaRuntime::new();
    assert_eq!(rt.play_mg_wallet_json(), "null");
    assert!(!rt.play_mg_set_fishing_record(1, 0, 0, 0, 0, 0, 0));
    let Some(mut rt) = loaded_in_town() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated)");
        return;
    };
    let purse = |rt: &LegaiaRuntime| -> serde_json::Value {
        serde_json::from_str(&rt.play_mg_wallet_json()).expect("wallet json")
    };
    // Out-of-range tackle is held to what the pond has.
    assert!(rt.play_mg_set_fishing_record(4321, 9, 7, 250, 3, 12, 0b101));
    let carried = serde_json::json!({
        "points": 4321, "lure": 2, "rod": 2, "best": 250,
        "best_fish": 3, "casts": 12, "purchased": 0b101,
    });
    assert_eq!(purse(&rt)["fishing"], carried);
    {
        use legaia_engine_fishing::fishing::{lure_item_id, rod_item_id};
        let bag = &rt.scene_host.host().expect("host").world.party.inventory;
        assert_eq!(bag.get(&(lure_item_id(2) as u8)), Some(&99));
        assert_eq!(bag.get(&(rod_item_id(2) as u8)), Some(&1));
    }
    // The pond opens on the record, and its own copy is the one read.
    assert!(rt.play_fishing_start());
    assert_eq!(purse(&rt)["fishing"]["points"], 4321);
    let world = &mut rt.scene_host.host_mut().expect("host").world;
    world.minigames.fishing_points = 1;
    assert_eq!(purse(&rt)["fishing"]["points"], 4321);
    assert_eq!(rt.play_fishing_stop(), 4321);
    // The same of the cabinet's coins.
    let world = &mut rt.scene_host.host_mut().expect("host").world;
    world.minigames.casino_coins = 777;
    assert_eq!(purse(&rt)["coins"], 777);
    assert!(rt.play_mg_debug_warp(3));
    for _ in 0..2 {
        rt.tick_frame().expect("tick");
    }
    assert_eq!(rt.scene_mode(), "SlotMachine");
    let world = &mut rt.scene_host.host_mut().expect("host").world;
    world.minigames.casino_coins = 5;
    assert_eq!(purse(&rt)["coins"], 777);
}
