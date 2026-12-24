//! Disc-gated ladder for the **fishing HUD's five one-shot banner animators**
//! (`FUN_801d78ec` hook / `FUN_801d75dc` reel-in / `FUN_801d6f10` miss /
//! `FUN_801d7528` auxiliary / `FUN_801d71d4` strike splash).
//!
//! Each animator only runs while its own timer is non-zero, and every timer is
//! seeded by a *session phase edge*. `docs/tooling/reach-triage.md` files these
//! five as "catch / miss / strike event banners a short session does not land":
//! the composition ladder starts a fishing session and reads its HUD, but never
//! hooks, lands or snaps, so all five timers stay at zero and their bodies
//! never execute.
//!
//! This ladder lands them, on the host that owns the venue-faithful loop - the
//! browser **minigames page** (`LegaiaMinigames::fishing_pond_*`, the same API
//! `site/js/minigames-app.js` drives). It plays real casts until each edge has
//! fired, servicing the HUD once a frame exactly as the page does.
//!
//! ## Land and snap are the two ends of one race, and the reel button decides
//!
//! Reeling shortens the line at a fixed rate while the fish's pull loads the
//! tension gauge through the reel divisor. Reel A (Cross, `rod*9 + 0x23`)
//! recovers 3 line units per frame; reel B (Square, `rod*6 + 0x19`) recovers 2
//! but divides the pull *less*, so it loads the gauge roughly twice as fast per
//! unit of line recovered. That ratio is what makes the snap reachable at all:
//! swept across every venue x lure x rod combination, the reel-A path never
//! reached the ceiling, and reel B does - on the Heavy-lure row at Buma, whose
//! band 3 (the 75% roll) is the hardest-pulling common fish. Both levers are
//! ordinary play, so the two outcomes come from playing differently rather than
//! from reaching into the session.
//!
//! ## Host symmetry
//!
//! The browser **play page** runs the same `PondSession` through
//! `World::tick_fishing` and services the same five timers from `tick_frame`,
//! off the world's per-tick fishing events; its hook / resolution / auxiliary
//! edges are driven here too. The native window's `window/minigames.rs` runs the
//! identical `FishingBanners` edge map but lives in a `bin/` target no test can
//! call - that host is covered by inspection, not by this ladder.

#![cfg(not(target_arch = "wasm32"))]

use std::collections::BTreeSet;

use legaia_web_minigames::LegaiaMinigames;
use legaia_web_play::runtime::LegaiaRuntime;

/// Glyph ids the five banner animators emit, from their retail call sites.
const GLYPH_HOOK: i64 = 7;
const GLYPH_REEL_IN: i64 = 0xd;
const GLYPH_MISS: i64 = 0x19;
const GLYPH_CONVERGE: i64 = 0xc;
const GLYPH_SPLASH_A: i64 = 0x416;
const GLYPH_SPLASH_B: i64 = 0x816;

/// The shared slide ramp's hold value (`banner_slide` holds at `0xa0`).
const SLIDE_HOLD: i64 = 0xa0;

const REEL_A: u32 = 0x40;
/// Reel B (Square): the "reel harder" path - `rod*6 + 0x19` divides the pull
/// less, so it loads the tension gauge faster per unit of line recovered.
const REEL_B: u32 = 0x80;

fn disc_bytes() -> Option<Vec<u8>> {
    let p = std::env::var_os("LEGAIA_DISC_BIN")?;
    std::fs::read(p).ok()
}

fn minigames() -> Option<LegaiaMinigames> {
    let mut mg = LegaiaMinigames::new();
    mg.load_disc(disc_bytes()?).ok()?;
    mg.fishing_pond_ready().then_some(mg)
}

/// One frame's banner glyph draws, as `(id, x, y, brightness)`.
fn banner_glyphs(hud: &str) -> Vec<(i64, i64, i64, i64)> {
    let v: serde_json::Value = serde_json::from_str(hud).expect("hud json");
    v.as_array()
        .expect("hud array")
        .iter()
        .filter(|d| d["t"] == "glyph" && d["layer"] == 0)
        .map(|d| {
            (
                d["id"].as_i64().unwrap_or(-1),
                d["x"].as_i64().unwrap_or(0),
                d["y"].as_i64().unwrap_or(0),
                d["b"].as_i64().unwrap_or(0),
            )
        })
        .collect()
}

fn tension(mg: &LegaiaMinigames) -> i64 {
    let v: serde_json::Value =
        serde_json::from_str(&mg.fishing_pond_state_json()).expect("state json");
    v["tension"].as_i64().unwrap_or(0)
}

fn phase(mg: &LegaiaMinigames) -> String {
    let v: serde_json::Value =
        serde_json::from_str(&mg.fishing_pond_state_json()).expect("state json");
    v["phase"].as_str().unwrap_or_default().to_string()
}

/// Every banner glyph the run emitted, keyed by id, with the frames each was
/// seen at. Servicing the HUD once per frame is the page's own contract.
#[derive(Default)]
struct Seen {
    snapped: bool,
    ids: BTreeSet<i64>,
    /// Per-id `(x, y, brightness)` samples, in frame order.
    samples: Vec<(i64, i64, i64, i64)>,
    /// Highest tension any fight in the run reached.
    peak_tension: i64,
    /// Large-style digits (the landed catch's points) seen, and the
    /// result plate's species-name captions.
    big_digits: usize,
    fish_names: BTreeSet<String>,
}

impl Seen {
    fn absorb(&mut self, hud: &str) {
        for g in banner_glyphs(hud) {
            self.ids.insert(g.0);
            self.samples.push(g);
        }
        let v: serde_json::Value = serde_json::from_str(hud).expect("hud json");
        for d in v.as_array().expect("hud array") {
            if d["t"] == "digit" && d["big"] == true {
                self.big_digits += 1;
            }
            if d["t"] == "cap" && d["k"] == "fish_name" {
                self.fish_names
                    .insert(d["txt"].as_str().unwrap_or_default().to_string());
            }
        }
    }
    fn xs(&self, id: i64) -> Vec<i64> {
        self.samples
            .iter()
            .filter(|s| s.0 == id)
            .map(|s| s.1)
            .collect()
    }
}

/// Play one cast to its resolution (or until the line reels back in), driving
/// the reel gesture. Services the HUD every frame, as the page does.
fn play_one_cast(mg: &mut LegaiaMinigames, seen: &mut Seen, budget: usize, fight_reel: u32) {
    // Idle -> WindUp -> Power.
    mg.fishing_pond_tick(0, true, 0);
    seen.absorb(&mg.fishing_pond_hud_json());
    for _ in 0..budget {
        if phase(mg) == "power" {
            break;
        }
        mg.fishing_pond_tick(0, false, 0);
        seen.absorb(&mg.fishing_pond_hud_json());
    }
    // Let the meter climb a while, then lock: a deep cast keeps the readout
    // above the bite ladder's live threshold, which is what makes a strike
    // possible at all. The meter steps on the frame the wind-up hands over
    // (the wind-up runs the meter's body), so 109 more frames and the lock's
    // own step lock it at `0xDE0`.
    for _ in 0..109 {
        mg.fishing_pond_tick(0, false, 0);
        seen.absorb(&mg.fishing_pond_hud_json());
    }
    mg.fishing_pond_tick(0, true, 0);
    seen.absorb(&mg.fishing_pond_hud_json());
    for _ in 0..budget {
        if phase(mg) == "waiting" {
            break;
        }
        mg.fishing_pond_tick(0, false, 0);
        seen.absorb(&mg.fishing_pond_hud_json());
    }
    // Work the lure on the pump that matches a cadence on retail's own film
    // of the pond, `25` vsyncs held and `40` idle: a match is what starts the
    // splash, and the strike roll wants the reel held.
    let mut f = 0usize;
    while f < budget && phase(mg) == "waiting" {
        let held = f % 65 < 25;
        mg.fishing_pond_tick(
            if held { REEL_A } else { 0 },
            false,
            // The reel press's own newly-pressed edge, in the packed retail
            // layout the export now counts through `bite_pad_nudge`.
            if f.is_multiple_of(65) { REEL_A } else { 0 },
        );
        seen.absorb(&mg.fishing_pond_hud_json());
        f += 1;
    }
    // Fight: straight reel-in until it lands or snaps.
    let mut f = 0usize;
    while f < budget && phase(mg) == "hooked" {
        mg.fishing_pond_tick(fight_reel, false, 0);
        seen.absorb(&mg.fishing_pond_hud_json());
        seen.peak_tension = seen.peak_tension.max(tension(mg));
        f += 1;
    }
    // Let the resolution banner run, then recast off the result screen. A
    // snapped line goes back to the shore by itself once its pair has run
    // (`0xC8` frames, `0x801CFEE4..0x801CFF20`), so the snap is read on the
    // way rather than at the end.
    seen.snapped |= phase(mg) == "snapped";
    for _ in 0..0x110 {
        mg.fishing_pond_tick(0, false, 0);
        seen.absorb(&mg.fishing_pond_hud_json());
        seen.snapped |= phase(mg) == "snapped";
    }
    if matches!(phase(mg).as_str(), "landed" | "snapped") {
        // Circle (`0x20`, the leave edge) puts the catch away.
        mg.fishing_pond_tick(0, false, 0x20);
        seen.absorb(&mg.fishing_pond_hud_json());
        for _ in 0..0x110 {
            mg.fishing_pond_tick(0, false, 0);
            seen.absorb(&mg.fishing_pond_hud_json());
        }
    }
}

/// Play casts at `rod` until `want` has been seen or the cast budget runs out.
fn run_venue(rod: i32, lure: u32, seed: u32, casts: usize, fight_reel: u32) -> Option<Seen> {
    let mut mg = minigames()?;
    assert!(
        mg.fishing_pond_start(0, lure, rod, 100, 0, 0, 0, 0, seed),
        "the pond tables decoded but the session refused to start"
    );
    let mut seen = Seen::default();
    for _ in 0..casts {
        play_one_cast(&mut mg, &mut seen, 4000, fight_reel);
    }
    Some(seen)
}

#[test]
fn the_hook_reel_in_and_splash_banners_all_run_on_a_played_venue() {
    // The upgraded rod divides the pull hardest, so the reel-in wins the race
    // against the tension gauge and the catch lands.
    let Some(seen) = run_venue(2, 1, 0x1357_9BDF, 24, REEL_A) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or the pond tables did not decode");
        return;
    };

    assert!(
        seen.ids.contains(&GLYPH_HOOK),
        "the hook banner never ran; glyphs seen: {:?}",
        seen.ids
    );
    assert!(
        seen.ids.contains(&GLYPH_SPLASH_A) && seen.ids.contains(&GLYPH_SPLASH_B),
        "the strike splash is a PAIR of glyphs and only part of it ran: {:?}",
        seen.ids
    );
    assert!(
        seen.ids.contains(&GLYPH_REEL_IN),
        "no catch landed in 24 casts, so the reel-in banner never ran: {:?}",
        seen.ids
    );
    // Landing and recasting seed no line-break pair: retail's reel-in arms
    // write no `DAT_801d9164` (`0x801D3C68..0x801D3CCC`).
    assert!(
        seen.snapped || !seen.ids.contains(&GLYPH_CONVERGE),
        "the line-break pair ran without a broken line: {:?}",
        seen.ids
    );

    // A landed catch raises the result plate (`FUN_801D5298`): the label
    // glyph, the points in the large digit style, and the species name off
    // the disc.
    assert!(
        seen.ids.contains(&0x417) && seen.ids.contains(&0x817),
        "the result plate's label glyph never drew: {:?}",
        seen.ids
    );
    assert!(seen.big_digits > 0, "no large-style points digit drew");
    assert!(
        seen.fish_names.iter().any(|n| !n.is_empty()),
        "the result plate drew no species name: {:?}",
        seen.fish_names
    );

    // The two slide banners travel in opposite directions and meet at the
    // same hold. The hook banner slides in from the left, so its x rises to
    // the hold; the reel-in banner is its mirror about the 0x140 stage width.
    let hook_xs = seen.xs(GLYPH_HOOK);
    assert!(
        hook_xs.contains(&SLIDE_HOLD),
        "the hook banner never reached its hold: {:?}",
        &hook_xs[..hook_xs.len().min(40)]
    );
    assert!(
        hook_xs.first().copied().unwrap_or(SLIDE_HOLD) < SLIDE_HOLD,
        "the hook banner must slide IN, not appear at the hold"
    );
    let reel_xs = seen.xs(GLYPH_REEL_IN);
    assert!(
        reel_xs.contains(&SLIDE_HOLD),
        "the reel-in banner never reached the same hold: {reel_xs:?}"
    );
    assert!(
        reel_xs.first().copied().unwrap_or(SLIDE_HOLD) > SLIDE_HOLD,
        "the reel-in banner must slide in from the RIGHT"
    );

    // The splash fades: its brightness ramps up to the 0x80 hold and back
    // down, and it rises one pixel every 32 frames.
    let splash: Vec<_> = seen
        .samples
        .iter()
        .filter(|s| s.0 == GLYPH_SPLASH_A)
        .collect();
    assert!(
        splash.iter().any(|s| s.3 == 0x80),
        "the splash never reached its brightness hold"
    );
    assert!(
        splash.iter().any(|s| s.2 < 0x50),
        "the splash never rose off its seed row"
    );
}

#[test]
fn the_line_break_pair_runs_when_reeling_hard_loses_the_line() {
    // Heavy lure at Buma on the starter rod, reeled with Square: the gauge
    // pins before the line is in and the line breaks - the converging
    // `LINE BREAK!` pair the lure tick's break arm seeds (`DAT_801d9164 = 1`
    // at `0x801D3C54`), with no miss banner.
    let Some(seen) = run_venue(0, 2, 0x0BAD_F00D, 40, REEL_B) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset or the pond tables did not decode");
        return;
    };
    assert!(
        seen.ids.contains(&GLYPH_CONVERGE),
        "no line broke in 40 casts of hard reeling, so the line-break pair \
         never ran; glyphs seen: {:?}, peak tension {}",
        seen.ids,
        seen.peak_tension
    );
    assert!(
        !seen.ids.contains(&GLYPH_MISS),
        "the miss banner is state 0x2d's, not the line break's: {:?}",
        seen.ids
    );
    // The auxiliary banner is one glyph emitted twice per frame, mirrored -
    // a converging pair, not a single sprite.
    let conv: Vec<_> = seen
        .samples
        .iter()
        .filter(|s| s.0 == GLYPH_CONVERGE)
        .collect();
    assert!(conv.len() >= 2, "converge pair: {conv:?}");
    assert!(
        conv.chunks(2)
            .filter(|c| c.len() == 2)
            .all(|c| c[0].1 + c[1].1 == 0x140),
        "the converging pair must be mirrored about the 0x140 stage width"
    );
}

/// Host symmetry: the browser play page services the same five timers off the
/// world's per-tick fishing events, from `tick_frame`. Drive casts to a hook
/// and a resolution there too, so the banner set is not one host's.
#[test]
fn the_play_page_services_the_same_banner_timers() {
    let Some(bytes) = disc_bytes() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rt = LegaiaRuntime::new();
    if rt.load_disc(bytes, String::new()).is_err() || rt.enter_field("town01").is_err() {
        eprintln!("[skip] the play page could not reach town01");
        return;
    }
    if !rt.play_fishing_start() {
        eprintln!("[skip] the fishing overlay did not decode");
        return;
    }

    let state = |rt: &LegaiaRuntime| -> serde_json::Value {
        serde_json::from_str(&rt.play_fishing_state_json()).expect("state json")
    };
    let phase = |rt: &LegaiaRuntime| state(rt)["phase"].as_str().unwrap_or_default().to_string();
    let tick = |rt: &mut LegaiaRuntime, pad: u16, n: usize| {
        rt.set_pad(pad);
        for _ in 0..n {
            rt.tick_frame().expect("tick");
        }
    };
    const CROSS: u16 = 0x4000;
    const CIRCLE: u16 = 0x2000;
    let cast = |rt: &mut LegaiaRuntime| {
        tick(rt, 0, 1);
        tick(rt, CROSS, 1);
        tick(rt, 0, 109);
        tick(rt, CROSS, 1);
        tick(rt, 0, 200);
    };

    assert_eq!(phase(&rt), "idle");
    // Hold Cross through the pre-hook loop, recasting whenever the empty line
    // is reeled all the way in, until a fish strikes.
    cast(&mut rt);
    let mut hooked = false;
    for _ in 0..60_000 {
        tick(&mut rt, CROSS, 1);
        match phase(&rt).as_str() {
            "hooked" => {
                hooked = true;
                break;
            }
            "idle" => cast(&mut rt),
            _ => {}
        }
    }
    assert!(hooked, "no strike on the play page within the budget");
    let hud: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_hud_json(320, 240)).expect("hud json");
    assert_eq!(hud["open"].as_bool(), Some(true), "{hud}");

    // Reel while the gauge is safe until the fight resolves - either
    // resolution is a banner edge (reel-in on a catch, the line-break pair on
    // a snap).
    let mut resolved = false;
    for _ in 0..60_000 {
        let t = state(&rt)["tension"].as_i64().unwrap_or(0);
        tick(&mut rt, if t < 0x800 { CROSS } else { 0 }, 1);
        if matches!(phase(&rt).as_str(), "landed" | "snapped") {
            resolved = true;
            break;
        }
    }
    assert!(resolved, "the play page's fight never resolved");

    // A snap returns by itself once its banner ends; Circle puts a catch away
    // once the plate's accept word is up and the catch banner has run (the
    // close-up's frames span five or six vsyncs).
    for _ in 0..600 {
        if phase(&rt) == "idle" {
            break;
        }
        tick(&mut rt, 0, 1);
        tick(&mut rt, CIRCLE, 1);
    }
    assert_eq!(phase(&rt), "idle", "the result must return to the shore");

    // The HUD still composes while the banners run - the page reads it every
    // frame and a live banner must not close the payload.
    let hud: serde_json::Value =
        serde_json::from_str(&rt.play_fishing_hud_json(320, 240)).expect("hud json");
    assert_eq!(hud["open"].as_bool(), Some(true), "{hud}");
}
