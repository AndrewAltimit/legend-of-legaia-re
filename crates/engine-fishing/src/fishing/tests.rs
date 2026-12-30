use super::*;

fn species(index: usize, score_value: i32, strike_gate: i32) -> FishingSpecies {
    FishingSpecies {
        index,
        name_ptr_va: 0,
        score_value,
        pull_factor: 250,
        dart_factor: 60,
        sink_factor: 4,
        depth_gate: 1024,
        roll_cutoff_a: 200,
        roll_cutoff_b: 512,
        roll_cutoff_c: 90,
        strike_gate,
    }
}

/// `is_available` folds three refusals together; `is_latched` asks only
/// about the one-time bit. Reading availability as the latch is what
/// printed "sold" beside every unaffordable one-time prize on a fresh
/// save.
#[test]
fn engine_pad_input_counts_retail_pad_nudges() {
    use legaia_engine_system::pad::PadButton as B;
    let m = |bs: &[B]| bs.iter().fold(0u16, |a, b| a | b.mask());
    // Cross + Square pressed together: ONE nudge (the reel pair is one
    // mask at `0x801D3458`), both reel bits held.
    let i = PondInput::from_engine_pad(m(&[B::Cross, B::Square]), 0);
    assert_eq!(i.edge_bonus, 1);
    assert_eq!(i.reel_mask, REEL_A_PAD_BIT | REEL_B_PAD_BIT);
    // Left + Right + a reel: three.
    let i = PondInput::from_engine_pad(m(&[B::Left, B::Right, B::Cross]), 0);
    assert_eq!(i.edge_bonus, 3);
    // Retail casts on the reel pair's press (`& 0xC0`), and Circle / L2 is
    // the leave edge (`& 0x21`), neither a cast nor a nudge.
    let i = PondInput::from_engine_pad(m(&[B::Cross]), 0);
    assert!(i.cast_edge && !i.leave_edge);
    let i = PondInput::from_engine_pad(m(&[B::Square]), 0);
    assert!(i.cast_edge && !i.leave_edge);
    for b in [B::Circle, B::L2] {
        let i = PondInput::from_engine_pad(b.mask(), 0);
        assert!(i.leave_edge && !i.cast_edge);
        assert_eq!(i.edge_bonus, 0);
    }
    // A held (not newly pressed) button nudges nothing.
    let held = m(&[B::Left, B::Cross]);
    let i = PondInput::from_engine_pad(held, held);
    assert_eq!(i.edge_bonus, 0);
    // The held word carries the held D-pad side too - the rod's roll
    // reads it - in the packed layout.
    assert_eq!(i.reel_mask, REEL_A_PAD_BIT | ROD_PAD_LEFT);
}

#[test]
fn the_one_time_latch_is_not_the_same_question_as_availability() {
    let rows = vec![
        PrizeRow {
            row: 0,
            limit: 1,
            price: 500,
            item_id: 0x70,
            name: None,
        },
        PrizeRow {
            row: 1,
            limit: 99,
            price: 100,
            item_id: 0x71,
            name: None,
        },
    ];
    let ex = PrizeExchange {
        venue: 0,
        rows,
        cursor: 0,
    };
    // Broke, nothing bought: row 0 is unavailable and NOT latched.
    assert!(!ex.is_available(0, 0, 0, 0));
    assert!(!ex.is_latched(0, 0));
    // Rich, nothing bought: available, still not latched.
    assert!(ex.is_available(0, 10_000, 0, 0));
    assert!(!ex.is_latched(0, 0));
    // Bought: latched, and unavailable however rich the player is.
    let mask = 1u32 << ex.purchase_bit(0);
    assert!(ex.is_latched(0, mask));
    assert!(!ex.is_available(0, 10_000, 0, mask));
    // Its neighbour's bit is untouched.
    assert!(!ex.is_latched(1, mask));
}

/// State `1` compares the backed-up departure-scene id against the two
/// overworld `#define`s and leaves the variant alone for anything else.
#[test]
fn the_departure_scene_picks_the_venue() {
    assert_eq!(venue_for_departure_scene(VENUE_SCENE_VIDNA, 0), 1);
    assert_eq!(venue_for_departure_scene(VENUE_SCENE_BUMA, 1), 0);
    assert_eq!(venue_for_departure_scene(1195, 0), 0);
    assert_eq!(venue_for_departure_scene(1195, 1), 1);
}

/// A session built from the tables and the persistent words hands the
/// same words back, and its catch HUD is dark at the shore.
#[test]
fn a_session_round_trips_its_persistent_words() {
    let tables = FishingTables {
        species: (0..10).map(|i| species(i, 1000, 400)).collect(),
        spawn: [vec![[0u32; 8]; 8], vec![[0u32; 8]; 8]],
        cadence: templates(),
    };
    let persist = FishingPersist {
        lure: 2,
        rod: 1,
        casts: 77,
        record: FishingRecord {
            points: 50,
            best_points: 9,
            best_fish: 3,
        },
        purchased_mask: 0x101,
    };
    let s = PondSession::from_tables(&tables, 1, persist, 7);
    assert_eq!(s.venue, 1);
    assert_eq!(s.persist(), persist);
    assert!(!s.catch_hud().visible, "no catch HUD before a cast");
    let (line, hint) = s.status_rows("S", "C", "Z", "X");
    assert!(line.contains("S = cast"), "{line}");
    assert!(hint.contains('Z') && hint.contains('X'), "{hint}");
}

#[test]
fn reel_decoder_matches_retail_three_way_branch() {
    // Cross (0x40) -> reel A.
    assert_eq!(ReelInput::from_pad_mask(0x40), ReelInput::ReelA);
    // Square (0x80) without Cross -> reel B.
    assert_eq!(ReelInput::from_pad_mask(0x80), ReelInput::ReelB);
    // Both reel buttons held: Cross takes priority (not a blend).
    assert_eq!(ReelInput::from_pad_mask(0xC0), ReelInput::ReelA);
    // Neither reel button -> idle, even with other buttons down.
    assert_eq!(ReelInput::from_pad_mask(0), ReelInput::Idle);
    assert_eq!(ReelInput::from_pad_mask(0x20), ReelInput::Idle); // Circle = cast
    assert_eq!(ReelInput::from_pad_mask(0x100), ReelInput::Idle);
    // Exhaustive cross-check of the low byte against the retail formula
    // `(m & 0x40) ? 1 : ((m >> 6) & 2)`.
    for m in 0u32..0x1_0000 {
        let want = if m & 0x40 != 0 {
            ReelInput::ReelA
        } else if (m >> 6) & 2 != 0 {
            ReelInput::ReelB
        } else {
            ReelInput::Idle
        };
        assert_eq!(ReelInput::from_pad_mask(m), want, "mask {m:#x}");
    }
}

#[test]
fn rod_gate_rejects_an_empty_tacklebox() {
    let mut idx = 0;
    assert!(!select_owned_rod(&mut idx, |_| 0));
    assert_eq!(idx, 0, "index untouched when nothing is owned");
}

#[test]
fn rod_gate_repoints_the_index_at_the_next_owned_lure() {
    // Only the third lure (0x9f) is held; a selection sitting on the first
    // must walk forward to it.
    let mut idx = 0;
    assert!(select_owned_rod(&mut idx, |id| i32::from(id == 0x9f)));
    assert_eq!(idx, 2);
    // Already on an owned kind: no movement.
    let mut idx = 2;
    assert!(select_owned_rod(&mut idx, |id| i32::from(id == 0x9f)));
    assert_eq!(idx, 2);
}

#[test]
fn rod_gate_wraps_past_the_last_kind() {
    // Only the first lure is held, selection parked on the last -> wraps.
    let mut idx = 2;
    assert!(select_owned_rod(&mut idx, |id| i32::from(id == 0x9d)));
    assert_eq!(idx, 0);
}

#[test]
fn cast_power_oscillates_within_bounds_and_locks() {
    let mut c = CastPower::new();
    assert_eq!(c.value(), 0);
    // Sweep up to the ceiling and confirm it bounces back down.
    for _ in 0..200 {
        c.advance(0x40);
    }
    assert!(c.value() >= CAST_POWER_MIN && c.value() <= CAST_POWER_MAX);
    let locked = c.lock();
    assert!(c.is_locked());
    assert_eq!(locked, c.value());
    // Locked meter no longer moves.
    c.advance(0x40);
    assert_eq!(c.value(), locked);
}

#[test]
fn cast_power_bounces_at_ceiling() {
    let mut c = CastPower::new();
    // Big step jumps straight to the ceiling and flips direction.
    c.advance(CAST_POWER_MAX + 1);
    assert_eq!(c.value(), CAST_POWER_MAX);
    c.advance(0x40);
    assert!(
        c.value() < CAST_POWER_MAX,
        "direction flipped downward at ceiling"
    );
}

#[test]
fn tension_rises_on_reel_and_bleeds_when_idle() {
    let mut g = TensionGauge::new(0);
    // Reel button A with a load raises tension (rod_stat 0 -> div 0x23).
    g.apply_load(0x40, 0x1000, 1);
    let after_reel = g.tension();
    assert!(after_reel > 0, "reeling raised tension");
    // Idle bleeds it off by (0*0x40 + 0x4a) * 1 = 0x4a per frame.
    g.apply_load(0, 0, 1);
    assert_eq!(g.tension(), (after_reel - REEL_RELEASE_ADD).max(0));
}

#[test]
fn tension_clamps_at_bounds() {
    let mut g = TensionGauge::new(0);
    // Huge reel spike pins at the ceiling.
    g.apply_load(0xC0, i32::MAX / 2, 1);
    assert_eq!(g.tension(), TENSION_MAX);
    assert!(g.at_max());
    // Idle can't drive below zero.
    for _ in 0..1000 {
        g.apply_load(0, 0, 1);
    }
    assert_eq!(g.tension(), TENSION_MIN);
}

#[test]
fn rod_stat_softens_the_reel_spike() {
    let mut weak = TensionGauge::new(0);
    let mut strong = TensionGauge::new(10);
    weak.apply_load(0x40, 0x1000, 1);
    strong.apply_load(0x40, 0x1000, 1);
    assert!(
        strong.tension() < weak.tension(),
        "a higher rod stat divides the tension spike down"
    );
}

#[test]
fn record_credit_caps_and_tracks_best() {
    let mut r = FishingRecord::default();
    r.credit(3, 100);
    assert_eq!(r.points, 100);
    assert_eq!((r.best_points, r.best_fish), (100, 3));
    // A smaller catch adds points but doesn't beat the best.
    r.credit(1, 40);
    assert_eq!(r.points, 140);
    assert_eq!((r.best_points, r.best_fish), (100, 3));
    // A bigger catch takes the best.
    r.credit(7, 250);
    assert_eq!((r.best_points, r.best_fish), (250, 7));
    // Points cap at 999999.
    r.credit(0, FISH_POINTS_CAP);
    assert_eq!(r.points, FISH_POINTS_CAP);
}

fn exchange() -> PrizeExchange {
    // Shaped like a venue page: a one-time top prize + repeatables.
    let rows = [
        (1u32, 20_000u32, 0x6Fu32),
        (1, 6_500, 0xE5),
        (99, 200, 0x98),
    ];
    let rows: Vec<_> = rows
        .iter()
        .enumerate()
        .map(|(row, &(limit, price, item_id))| {
            legaia_minigame_formats::fishing_exchange::ExchangeRow {
                row,
                limit,
                price,
                item_id,
            }
        })
        .collect();
    PrizeExchange::from_asset(1, &rows, None)
}

#[test]
fn exchange_row0_hidden_until_strictly_affordable() {
    let ex = exchange();
    assert_eq!(ex.first_visible(19_999), 1);
    assert_eq!(ex.first_visible(20_000), 1); // strict less-than
    assert_eq!(ex.first_visible(20_001), 0);
}

#[test]
fn exchange_availability_gates() {
    let ex = exchange();
    // Affordable + unowned + unlatched = available.
    assert!(ex.is_available(1, 6_500, 0, 0));
    // Unaffordable.
    assert!(!ex.is_available(1, 6_499, 0, 0));
    // Inventory pinned at the 99 cap.
    assert!(!ex.is_available(2, 1_000, 99, 0));
    // One-time bit latched (venue 1 -> bits 8..).
    let latched = 1 << ex.purchase_bit(1);
    assert!(!ex.is_available(1, 6_500, 0, latched));
    assert_eq!(ex.purchase_bit(1), 9);
}

#[test]
fn exchange_max_qty_and_buy() {
    let ex = exchange();
    // Repeatable row: min(points/price, limit - owned).
    assert_eq!(ex.max_qty(2, 1_000, 0, 0), 5);
    assert_eq!(ex.max_qty(2, 1_000_000, 90, 0), 9);
    // One-time row not yet latched treats owned as 0.
    assert_eq!(ex.max_qty(1, 6_500, 1, 0), 1);
    let p = ex.buy(2, 3, 1_000, 0, 0).expect("buys");
    assert_eq!(
        (p.item_id, p.qty, p.cost, p.latched_bit),
        (0x98, 3, 600, None)
    );
    // One-time buy latches its venue-offset bit.
    let p = ex.buy(1, 1, 6_500, 0, 0).expect("buys");
    assert_eq!(p.latched_bit, Some(9));
    // Over-quantity and unavailable rows refuse.
    assert!(ex.buy(2, 6, 1_000, 0, 0).is_none());
    assert!(ex.buy(1, 1, 6_500, 0, 1 << 9).is_none());
}

// -- help_panel_layout (overlay_fishing 0x801D72A0) ----------------

#[test]
fn help_panel_page0_has_14_lines_at_13px_pitch() {
    let l = help_panel_layout(0x20, 0x18, false);
    assert_eq!(l.lines.len(), 14);
    assert_eq!(
        l.lines[0],
        HelpPanelLine {
            string_index: 0,
            x: 0x20,
            y: 0x18
        }
    );
    assert_eq!(l.lines[13].y, 0x18 + 13 * 13);
    assert_eq!(l.footer, (0xE0, 0xCA));
    assert_eq!(l.frame, (0x20, 0x18, 0x119, 0xC3));
}

#[test]
fn help_panel_page1_has_15_lines() {
    let l = help_panel_layout(0, 0, true);
    assert_eq!(l.lines.len(), 15);
    assert_eq!(l.lines[14].y, 13 * 14);
}

// -- FishingMenu (overlay_fishing 0x801D0474) ----------------------

#[test]
fn fishing_menu_cursor_wraps_by_snapping() {
    let mut m = FishingMenu::default();
    // Up from row 0: cursor goes -1, snap to 4.
    let t = m.tick(0x1000, true);
    assert_eq!(m.cursor, 4);
    assert_eq!(t.sfx, Some(0x21));
    // Down from row 4: cursor goes 5, snap to 0.
    m.tick(0x4000, true);
    assert_eq!(m.cursor, 0);
    assert_eq!(m.cursor_pos(), (0x5B, 0x58));
}

#[test]
fn fishing_menu_confirm_maps_rows_to_states() {
    for (row, want) in FISHING_MENU_ROW_STATES.iter().enumerate() {
        let mut m = FishingMenu { cursor: row as i32 };
        let t = m.tick(0x40, true);
        assert_eq!(t.next_state, Some(*want), "row {row}");
        assert_eq!(t.sfx, Some(0x20));
        assert_eq!(t.snapshot_points, row == 2 || row == 3, "row {row}");
        assert_eq!(t.leave_venue, row == 4, "row {row}");
    }
}

#[test]
fn fishing_menu_cancel_and_non_interactive() {
    let mut m = FishingMenu { cursor: 2 };
    let t = m.tick(0x20, true);
    assert_eq!(t.next_state, Some(0x0A));
    assert_eq!(t.sfx, Some(0x37));
    // Non-interactive: pad ignored entirely.
    let mut m = FishingMenu { cursor: 2 };
    let t = m.tick(0xFFFF, false);
    assert_eq!(t.next_state, None);
    assert_eq!(t.sfx, None);
    assert_eq!(m.cursor, 2);
}

// Inventory helper for the rod/lure select tests: `owned` lists the item
// ids the player holds (count 1 each).
fn inv(owned: &[u32]) -> impl FnMut(u32) -> i32 + '_ {
    move |id| owned.contains(&id) as i32
}

#[test]
fn rod_lure_select_equips_owned_lure() {
    // Cursor on lure row 1; the paired lure item 0x9e is owned. Accept
    // (Cross 0x40) equips lure index 1 with the confirm SFX.
    let mut s = RodLureSelect { cursor: 1 };
    let t = s.tick(0x40, 0, true, inv(&[0x9e, 0xa0]));
    assert_eq!(t.equip_lure, Some(1));
    assert_eq!(t.equip_rod, None);
    assert_eq!(t.sfx, Some(0x20));
}

#[test]
fn rod_lure_select_refuses_unowned_lure() {
    // Lure row 2 whose item 0x9f is not owned: accept refuses (SFX 0x22),
    // nothing equipped.
    let mut s = RodLureSelect { cursor: 2 };
    let t = s.tick(0x40, 0, true, inv(&[0x9d, 0xa0]));
    assert_eq!(t.equip_lure, None);
    assert_eq!(t.sfx, Some(0x22));
}

#[test]
fn rod_lure_select_walks_owned_rods() {
    // Player owns rod slots 0 and 2 (item 0xa0, 0xa2), so two rod rows show
    // at cursor 3 and 4. Rod row 4 (cursor-3 = 1) is the *second* owned rod
    // = slot 2, skipping the unowned slot 1.
    let mut s = RodLureSelect { cursor: 4 };
    let t = s.tick(0x40, 0, true, inv(&[0xa0, 0xa2]));
    assert_eq!(t.equip_rod, Some(2));
    assert_eq!(t.equip_lure, None);
    assert_eq!(t.sfx, Some(0x20));
    // Rod row 3 (cursor-3 = 0) is the first owned rod = slot 0.
    let mut s = RodLureSelect { cursor: 3 };
    let t = s.tick(0x40, 0, true, inv(&[0xa0, 0xa2]));
    assert_eq!(t.equip_rod, Some(0));
}

#[test]
fn rod_lure_select_cursor_wraps_against_owned_rods() {
    // Two owned rods -> max cursor = owned_rods + 2 = 4. Moving down past it
    // snaps to 0; moving up below 0 snaps to 4.
    let mut s = RodLureSelect { cursor: 4 };
    let t = s.tick(0, 0x4000, true, inv(&[0xa0, 0xa2])); // down
    assert_eq!(t.sfx, Some(0x21));
    assert_eq!(s.cursor, 0);
    let mut s = RodLureSelect { cursor: 0 };
    s.tick(0, 0x1000, true, inv(&[0xa0, 0xa2])); // up
    assert_eq!(s.cursor, 4);
}

#[test]
fn rod_lure_select_cancel_and_non_interactive() {
    // Cancel (Circle 0x20) leaves with the cancel SFX.
    let mut s = RodLureSelect { cursor: 1 };
    let t = s.tick(0x20, 0, true, inv(&[0x9d]));
    assert!(t.leave);
    assert_eq!(t.sfx, Some(0x37));
    // Non-interactive: no pad acted, but the snap-wrap still runs. An
    // out-of-range cursor with one owned rod (max 3) snaps to 0.
    let mut s = RodLureSelect { cursor: 9 };
    let t = s.tick(0xFFFF, 0xFFFF, false, inv(&[0xa0]));
    assert_eq!(t.sfx, None);
    assert!(!t.leave);
    assert_eq!(s.cursor, 0);
}

// --- retail species selection ------------------------------------------

use legaia_minigame_formats::fishing_species::{CadenceStep, CadenceTemplate};

#[test]
fn band_roll_matches_the_cutoff_table() {
    assert_eq!(band_roll(0), 3);
    assert_eq!(band_roll(0xc00), 3);
    assert_eq!(band_roll(0xc01), 2);
    assert_eq!(band_roll(0xe70), 2);
    assert_eq!(band_roll(0xe71), 1);
    assert_eq!(band_roll(0xf38), 1);
    assert_eq!(band_roll(0xf39), 0);
    assert_eq!(band_roll(0xfff), 0);
}

/// What the strike ladder is *for*: a shallow cast cannot bite. Retail
/// gets that from the far band replacing the credit base with `-100`
/// against a `2000` modulus, not from a length test.
#[test]
fn a_shallow_cast_can_never_strike() {
    let mut b = BandCheck::default();
    let mut rng = BiosRand::new(0xC0FFEE);
    for readout in [0, 50, 99, 100, 150, 199] {
        for _ in 0..5000 {
            assert!(
                !b.tick(&mut rng, None, readout + 300, readout, 3, 0, true, 1),
                "readout {readout} struck"
            );
        }
    }
}

/// And the other half: a cadence match arms the bite. The credit base
/// jumps from `countdown + 2` to the `0x40` hold length against the same
/// `1000` modulus, which is the ~30x swing the doc describes.
#[test]
fn a_cadence_match_arms_the_bite() {
    let readout = 1000;
    let count = |cadence: Option<usize>| {
        let mut b = BandCheck::default();
        let mut rng = BiosRand::new(7);
        let mut n = 0;
        for _ in 0..4000 {
            // Re-arm every frame so the hold does not decay away.
            b.countdown = 0;
            if b.tick(&mut rng, cadence, readout + 300, readout, 0, 0, true, 1) {
                n += 1;
            }
        }
        n
    };
    let bare = count(None);
    let matched = count(Some(2));
    assert!(
        matched > bare * 10,
        "cadence {matched} vs bare {bare} - the credit override is inert"
    );
}

#[test]
fn band4_gate_conditions() {
    // Buma: > 50 casts, even, Normal Lure, third rod, band 0, then 1/16.
    let mut hits = 0;
    for seed in 0..64u32 {
        let mut rng = BiosRand::new(seed);
        if band4_gate(0, 1, 2, 0, 52, &mut rng) {
            hits += 1;
        }
    }
    assert!(hits > 0, "1/16 roll never fired over 64 seeds");
    // Any failed precondition short-circuits without advancing the rng.
    let mut rng = BiosRand::new(7);
    let before = rng;
    assert!(!band4_gate(0, 1, 2, 0, 51, &mut rng)); // odd counter
    assert!(!band4_gate(0, 1, 2, 0, 40, &mut rng)); // even but under the 0x32 threshold
    assert!(!band4_gate(0, 0, 2, 0, 52, &mut rng)); // wrong lure
    assert!(!band4_gate(0, 1, 1, 0, 52, &mut rng)); // wrong rod
    assert!(!band4_gate(0, 1, 2, 1, 52, &mut rng)); // wrong band
    assert_eq!(rng, before, "short-circuit must not advance the rng");
    // Vidna: Heavy Lure, no cast-count threshold, 1/4.
    let mut hits = 0;
    for seed in 0..16u32 {
        let mut rng = BiosRand::new(seed);
        if band4_gate(1, 2, 2, 0, 0, &mut rng) {
            hits += 1;
        }
    }
    assert!(hits > 0, "1/4 roll never fired over 16 seeds");
}

fn templates() -> Vec<CadenceTemplate> {
    // The disc's four shapes (doc table; durations as on the USA disc).
    let t = |steps: &[(i32, u8)], window: i32| CadenceTemplate {
        history_window: window,
        steps: steps
            .iter()
            .map(|&(duration, button)| CadenceStep { duration, button })
            .collect(),
    };
    vec![
        t(&[(40, 0), (25, 1), (40, 0), (15, 2)], 0x8c),
        t(&[(15, 2), (25, 1), (0, 0)], 0x8c),
        t(&[(15, 2), (40, 0), (15, 2)], 0x82),
        t(&[(25, 1), (40, 0), (25, 1)], 0x96),
    ]
}

/// Drive the recogniser through `seq` = [(button, frames)] and return the
/// first match.
fn drive(c: &mut ReelCadence, seq: &[(u8, i32)]) -> Option<usize> {
    for &(b, frames) in seq {
        for _ in 0..frames {
            if let Some(t) = c.feed(b, 1) {
                return Some(t);
            }
        }
    }
    None
}

#[test]
fn cadence_recogniser_matches_template_3() {
    // Cross 25, idle 40, Cross 25 - the natural pump rhythm.
    let mut c = ReelCadence::new(templates());
    let got = drive(&mut c, &[(0, 30), (1, 25), (0, 40), (1, 25)]);
    assert_eq!(got, Some(3));
}

#[test]
fn cadence_recogniser_matches_template_0_with_tolerance() {
    // idle 40, Cross 25, idle 40, Square 15 - within 9 on each step.
    let mut c = ReelCadence::new(templates());
    let got = drive(&mut c, &[(0, 45), (1, 20), (0, 35), (2, 18)]);
    assert_eq!(got, Some(0));
}

#[test]
fn cadence_recogniser_rejects_out_of_tolerance_holds() {
    let mut c = ReelCadence::new(templates());
    // Cross held far too long between the idles: no template fits.
    let got = drive(&mut c, &[(0, 40), (1, 60), (0, 40)]);
    assert_eq!(got, None);
}

#[test]
fn cadence_match_resets_the_ring() {
    let mut c = ReelCadence::new(templates());
    assert_eq!(
        drive(&mut c, &[(0, 30), (1, 25), (0, 40), (1, 25)]),
        Some(3)
    );
    // Immediately after the reset the same tail can't re-match.
    assert_eq!(c.feed(1, 1), None);
}

#[test]
fn band_check_holds_a_matched_band_and_boosts_credit() {
    let mut b = BandCheck::default();
    let mut rng = BiosRand::new(1);
    // A cadence match stores the template id as the band and arms the
    // countdown + splash.
    b.tick(&mut rng, Some(0), 1000, 700, 0, 0, false, 1);
    assert_eq!(b.band, 0);
    assert!(b.splash);
    assert_eq!(b.countdown, BAND_HOLD_FRAMES);
    // While held, unmatched frames keep the band (countdown decays).
    b.tick(&mut rng, None, 1000, 700, 0, 0, false, 1);
    assert_eq!(b.band, 0);
    assert!(!b.splash);
    assert_eq!(b.countdown, BAND_HOLD_FRAMES - 1);
}

#[test]
fn band_check_strike_requires_reel_and_readout() {
    let mut rng = BiosRand::new(2);
    let mut b = BandCheck::default();
    // Readout below the floor: no strike regardless of credit.
    for _ in 0..200 {
        assert!(!b.tick(&mut rng, Some(0), 1000, 150, 5, 0, true, 1));
    }
    // Reel not held: no strike.
    let mut b = BandCheck::default();
    for _ in 0..200 {
        assert!(!b.tick(&mut rng, Some(0), 1000, 700, 5, 0, false, 1));
    }
}

#[test]
fn spawn_lookup_uses_lure_row_and_band_column() {
    let mut table = vec![[0u32; 8]; 8];
    table[1] = [5, 5, 3, 5, 9, 0, 0, 0];
    assert_eq!(spawn_species(&table, 1, 0), Some(5));
    assert_eq!(spawn_species(&table, 1, 4), Some(9));
    assert_eq!(spawn_species(&table, 9, 0), None);
    table[2][0] = 99; // out-of-table species id
    assert_eq!(spawn_species(&table, 2, 0), None);
}

fn pond() -> PondSession {
    let species: Vec<FishingSpecies> = (0..10)
        .map(|i| species(i, 1000 * (i as i32 + 1), 400))
        .collect();
    let mut spawn = vec![[0u32; 8]; 8];
    spawn[0] = [3, 3, 5, 5, 0, 0, 0, 0];
    spawn[1] = [5, 5, 3, 5, 9, 0, 0, 0];
    spawn[2] = [7, 1, 4, 2, 0, 0, 0, 0];
    PondSession::new(
        species,
        spawn,
        templates(),
        0,
        1,
        2,
        60,
        FishingRecord::default(),
        0,
        0xC0FFEE,
    )
}

#[test]
fn pond_session_full_loop_hooks_fights_and_lands() {
    let mut p = pond();
    assert_eq!(p.phase(), PondPhase::Idle);
    // Cast press -> wind-up -> power.
    p.tick(
        PondInput {
            cast_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    for _ in 0..WINDUP_FRAMES {
        p.tick(PondInput::default(), 1, 0x80);
    }
    assert_eq!(p.phase(), PondPhase::Power);
    // Sweep to a deep cast, then lock.
    for _ in 0..24 {
        p.tick(PondInput::default(), 1, 0x80);
    }
    p.tick(
        PondInput {
            cast_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    assert_eq!(p.phase(), PondPhase::Flight);
    let casts_before = p.casts;
    while p.phase() == PondPhase::Flight {
        p.tick(PondInput::default(), 1, 0x80);
    }
    assert_eq!(p.phase(), PondPhase::Waiting);
    assert_eq!(p.casts, casts_before + 1, "landing increments the counter");
    assert!(p.line_record() > BAND_CHECK_MIN_RECORD);

    // Hold reel A until a strike hooks a fish (bounded). A bare held reel
    // is the *slow* hook path: the strike roll is `rand % 1000 < 2` for a
    // deep cast, so this needs several casts' worth of frames. The fast
    // path is a reel cadence, which replaces the credit base with the
    // `0x40` hold length - see `a_cadence_match_arms_the_bite` below.
    let mut hooked = false;
    for _ in 0..8000 {
        p.tick(
            PondInput {
                reel_edge: 0,
                reel_mask: 0x40,
                ..Default::default()
            },
            1,
            0x80,
        );
        if p.phase() == PondPhase::Hooked {
            hooked = true;
            break;
        }
        if p.phase() == PondPhase::Idle {
            // Fully reeled in without a strike: cast again, once the shore
            // has faded back in.
            settle_shore(&mut p);
            p.tick(
                PondInput {
                    cast_edge: true,
                    ..Default::default()
                },
                1,
                0x80,
            );
            for _ in 0..WINDUP_FRAMES + 40 {
                p.tick(PondInput::default(), 1, 0x80);
            }
            p.tick(
                PondInput {
                    cast_edge: true,
                    ..Default::default()
                },
                1,
                0x80,
            );
            while p.phase() == PondPhase::Flight {
                p.tick(PondInput::default(), 1, 0x80);
            }
        }
    }
    assert!(hooked, "no strike over 8000 held-reel frames");
    let events = p.take_events();
    assert!(
        events.iter().any(|e| matches!(e, PondEvent::Hooked(_))),
        "{events:?}"
    );
    let id = p.hooked().expect("species").index;
    // The hooked species came from the lure row of the spawn table.
    assert!([5usize, 3, 9].contains(&id), "id {id} not in lure-1 row");
    // The hook summed the fight strength once: no venue, so the off-water
    // weight `10`; the render scale is the same sum `+ 0x400`.
    let hooked_strength = p.strength();
    let line = p.line_record() / 32 + 10;
    let rod1 = p.rod + 1;
    assert!(
        (line + 50 * rod1..line + 50 * rod1 + 10 + 600 + 100 * p.rod).contains(&hooked_strength),
        "strength {hooked_strength} outside the hook sum's range"
    );
    assert_eq!(p.fish_scale(), (hooked_strength + 0x400) as u16);

    // Fight: alternate reeling and resting so tension never pins, until
    // the fish lands.
    let mut landed = false;
    for i in 0..20000 {
        let reel = if p.tension() < 0x800 { 0x40 } else { 0 };
        p.tick(
            PondInput {
                reel_edge: 0,
                reel_mask: reel,
                ..Default::default()
            },
            1,
            0x80,
        );
        match p.phase() {
            PondPhase::Landed => {
                landed = true;
                break;
            }
            PondPhase::Snapped => panic!("line snapped under the safe reel policy at {i}"),
            _ => {}
        }
    }
    assert!(landed, "fight never resolved");
    // The fight itself never moves the strength: the score reads the hook sum.
    assert_eq!(p.strength(), hooked_strength);
    let sp = *p.hooked().unwrap();
    assert_eq!(p.last_award(), sp.score_for(hooked_strength));
    // The record waits for the result actor (`FUN_801D5298`): nothing is
    // credited on the landing frame.
    let (points_before, best_before) = (p.record.points, p.record.best_points);
    assert!(p.last_award() > 0);
    let events = p.take_events();
    assert!(events.iter().any(|e| matches!(e, PondEvent::Landed(_))));
    // The result plate waits out the landed fish's lift: no result actor
    // until the line actor's `+0x22` passes `0xD2` (`FUN_801D4948` sub-state
    // `4`), which at step `1` is frame `0xD4` counting the landing as the
    // first; the actor spawned off it counts from the next frame.
    assert!(p.catch_result().is_none(), "no plate on the landing frame");
    for f in 2..=LIFT_SEAT_FRAMES + 1 {
        p.tick(PondInput::default(), 1, 0x80);
        assert!(
            p.catch_result().is_none(),
            "plate during the lift, frame {f}"
        );
    }
    // The seat frame leaves the counter at 0 with the award and the species
    // the fight hooked; from the next frame it climbs `4` per frame step and
    // holds at `0x1000` (`FUN_801D5298`).
    p.tick(PondInput::default(), 1, 0x80);
    let r = p
        .catch_result()
        .expect("the seated result actor shows its plate");
    assert_eq!((r.ramp, r.points, r.species), (0, p.last_award(), id));
    assert_eq!(
        p.record.points, points_before,
        "the record moves with the plate"
    );
    p.tick(PondInput::default(), 3, 0x80);
    assert_eq!(p.catch_result().unwrap().ramp, 12);
    // The plate's first tick credits the total (`+0x2A == 0`); the best
    // catch waits for the plate to settle at `0x280` (`+0x2A == 1`).
    assert_eq!(p.record.points, points_before + p.last_award());
    assert_eq!(p.record.best_points, best_before);
    while p.catch_result().unwrap().ramp < RESULT_ACCEPT_RAMP - 4 {
        p.tick(PondInput::default(), 1, 0x80);
    }
    assert_eq!(
        p.record.best_points, best_before,
        "best weighed before the plate settled"
    );
    p.tick(PondInput::default(), 1, 0x80);
    assert_eq!(p.record.best_points, best_before.max(p.last_award()));
    assert_eq!(
        p.record.points,
        points_before + p.last_award(),
        "credited once"
    );
    for _ in 0..0x500 {
        p.tick(PondInput::default(), 1, 0x80);
    }
    assert_eq!(p.catch_result().unwrap().ramp, 0x1000);
    // A cast press does not leave the plate; the leave edge does.
    p.tick(
        PondInput {
            cast_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    assert_eq!(p.phase(), PondPhase::Landed);
    p.tick(
        PondInput {
            leave_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    assert_eq!(p.phase(), PondPhase::Idle);
}

#[test]
fn pond_session_is_deterministic_for_a_seed() {
    let run = || {
        let mut p = pond();
        let mut log = Vec::new();
        for i in 0..4000u32 {
            let input = PondInput {
                reel_edge: 0,
                reel_mask: if i % 90 < 45 { 0x40 } else { 0 },
                cast_edge: i % 200 == 0,
                ..Default::default()
            };
            p.tick(input, 1, 0x80);
            log.push((p.phase() as u8 as u32, p.tension(), p.line_record()));
        }
        (log, p.record.points, p.casts)
    };
    assert_eq!(run(), run());
}

#[test]
fn pond_snaps_when_tension_pins() {
    let mut p = pond();
    // Cast deep.
    p.tick(
        PondInput {
            cast_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    for _ in 0..WINDUP_FRAMES + 30 {
        p.tick(PondInput::default(), 1, 0x80);
    }
    p.tick(
        PondInput {
            cast_edge: true,
            ..Default::default()
        },
        1,
        0x80,
    );
    while p.phase() == PondPhase::Flight {
        p.tick(PondInput::default(), 1, 0x80);
    }
    // Hold reel forever: the session must terminate (a weak fish lands
    // before tension pins; a strong pull snaps the line; an empty reel-in
    // returns to Idle) - it must never wedge in the fight.
    let mut resolved = None;
    for _ in 0..30000 {
        p.tick(
            PondInput {
                reel_edge: 0,
                reel_mask: 0x40,
                ..Default::default()
            },
            1,
            0x80,
        );
        if let ph @ (PondPhase::Snapped | PondPhase::Landed | PondPhase::Idle) = p.phase() {
            resolved = Some(ph);
            break;
        }
    }
    assert!(resolved.is_some(), "held-reel session never resolved");
    // And the snap edge itself is exercised directly by the gauge: a
    // strong pull with the reel held pins the ceiling.
    let mut g = TensionGauge::new(2);
    for _ in 0..0x1000 {
        g.apply_load(0x40, 4000, 1);
    }
    assert!(g.at_max());
}

/// The line breaks on a one-in-ten roll per frame at the tension ceiling
/// (`FUN_801D26CC`, `0x801D3B9C..0x801D3BE4`), not on the first frame it
/// pins, and the break spends one of the equipped lure (`0x801D3C20`).
#[test]
fn the_line_breaks_on_a_roll_at_the_ceiling_and_spends_the_lure() {
    let mut p = pond();
    p.fight_species = Some(9);
    p.phase = PondPhase::Hooked;
    p.line_record = 0x7FFF_0000; // far from the reel-in gate
    let mut frames = 0;
    while p.phase() == PondPhase::Hooked && frames < 1000 {
        // Pin the gauge each frame, as a fish out-pulling the reel does.
        p.gauge.tension = TENSION_MAX;
        p.tick(
            PondInput {
                reel_edge: 0,
                reel_mask: 0x40,
                ..Default::default()
            },
            1,
            0x80,
        );
        frames += 1;
    }
    assert_eq!(
        p.phase(),
        PondPhase::Snapped,
        "the ceiling roll breaks the line"
    );
    assert_eq!(
        p.take_spent_lures(),
        vec![lure_item_id(1)],
        "one lure spent"
    );
    assert!(p.take_spent_lures().is_empty(), "drained");
    // Over many pinned frames the break is a roll, not the first frame:
    // across seeds the mean frame count sits near ten.
    let mut total = 0u32;
    let runs = 200u32;
    for seed in 0..runs {
        let mut p = pond();
        p.rng = BiosRand::new(seed * 7919 + 1);
        p.fight_species = Some(9);
        p.phase = PondPhase::Hooked;
        p.line_record = 0x7FFF_0000;
        let mut n = 0;
        while p.phase() == PondPhase::Hooked && n < 1000 {
            p.gauge.tension = TENSION_MAX;
            p.tick(
                PondInput {
                    reel_edge: 0,
                    reel_mask: 0x40,
                    ..Default::default()
                },
                1,
                0x80,
            );
            n += 1;
        }
        total += n;
    }
    let mean = total / runs;
    assert!((5..=20).contains(&mean), "mean frames to break {mean}");
}

/// A hooked fish run out past record `0x899` strains the line by
/// `step * 300` a frame on top of the reel arms (`FUN_801D26CC`,
/// `0x801D3B34..0x801D3B8C`): a slack reel that bleeds the gauge everywhere
/// else climbs it out there, and one record short of the threshold it does
/// not.
#[test]
fn a_fish_run_far_out_strains_the_line() {
    let mut g = TensionGauge::new(0);
    assert!(!g.far_record_strain(FAR_RECORD_STRAIN_FROM - 1, 1));
    assert_eq!(g.tension(), 0);
    assert!(g.far_record_strain(FAR_RECORD_STRAIN_FROM, 2));
    assert_eq!(g.tension(), 2 * FAR_RECORD_STRAIN);
    g.tension = TENSION_MAX - 1;
    g.far_record_strain(FAR_RECORD_STRAIN_FROM, 1);
    assert_eq!(g.tension(), TENSION_MAX, "the ceiling test clamps it");

    // Through the session: a slack reel near the rod bleeds to zero, the
    // same slack reel far out climbs until the ceiling roll breaks it.
    for (record, expect_break) in [(0x600, false), (0x2000, true)] {
        let mut p = pond();
        p.fight_species = Some(9);
        p.phase = PondPhase::Hooked;
        p.line_record = record;
        let mut peak = 0;
        for _ in 0..600 {
            if p.phase() != PondPhase::Hooked {
                break;
            }
            // Hold the fish's distance: only the strain is under test.
            p.line_record = record;
            p.tick(PondInput::default(), 1, 0x80);
            peak = peak.max(p.gauge.tension());
        }
        if expect_break {
            assert_eq!(p.phase(), PondPhase::Snapped, "far run breaks the line");
        } else {
            assert_eq!(p.phase(), PondPhase::Hooked, "near slack line holds");
            assert_eq!(peak, 0, "near slack line never takes tension");
        }
    }
}

#[test]
fn entry_rod_scan_keeps_a_held_rod_and_falls_back_to_zero() {
    // The saved rod is held: the scan keeps it and probes nothing else.
    let mut probes = Vec::new();
    assert_eq!(
        entry_rod_index(2, |id| {
            probes.push(id);
            i32::from(id == rod_item_id(2))
        }),
        2
    );
    assert_eq!(probes, vec![rod_item_id(2)]);

    // Saved rod not held: step forward, wrapping past the last kind.
    assert_eq!(entry_rod_index(2, |id| i32::from(id == rod_item_id(0))), 0);
    assert_eq!(entry_rod_index(1, |id| i32::from(id == rod_item_id(2))), 2);

    // Nothing held at all lands on rod 0, and stops after the probe cap
    // rather than spinning.
    let mut n = 0;
    assert_eq!(
        entry_rod_index(1, |_| {
            n += 1;
            0
        }),
        0
    );
    assert_eq!(n, ENTRY_ROD_PROBES);

    // A stale out-of-range index still terminates on the same cap.
    assert_eq!(entry_rod_index(9, |_| 0), 0);
}

#[test]
fn the_rod_family_is_not_the_lure_family() {
    // Two persistent indices, two item bands - reading one gate as the
    // other ties the reel divisors to the lure the player happens to hold.
    for k in 0..ROD_KINDS {
        assert_eq!(rod_item_id(k), 0xa0 + k);
        assert_eq!(lure_item_id(k), 0x9d + k);
        assert_ne!(rod_item_id(k), lure_item_id(k));
    }
}

#[test]
fn the_floor_lut_is_one_tier_per_nibble_at_a_fixed_step() {
    assert_eq!(FISHING_FLOOR_LUT[0], 0);
    for n in 1..FISHING_FLOOR_LUT.len() {
        assert_eq!(FISHING_FLOOR_LUT[n] - FISHING_FLOOR_LUT[n - 1], 0x20);
    }
    // The LUT is indexed by a map cell's low nibble, so it must cover
    // every value a nibble can take.
    assert_eq!(FISHING_FLOOR_LUT.len(), 16);
}

#[test]
fn the_hook_sums_strength_from_three_draws_in_retail_order() {
    // `FUN_801D26CC` `0x801D3708..0x801D3814`: rand1 against the water
    // weight, rand2 against 600, rand3 against `rod + 1`.
    for (seed, weight, record, rod) in [
        (1u32, 10, 1300, 0),
        (0xBEEF, 100, 900, 1),
        (77, 300, 2000, 2),
        (12345, 500, -40, 2),
    ] {
        let mut a = BiosRand::new(seed);
        let mut b = BiosRand::new(seed);
        let (r1, r2, r3) = (
            i32::from(b.next_u15()),
            i32::from(b.next_u15()),
            i32::from(b.next_u15()),
        );
        let want =
            r1 % weight + (record / 32 + 10) + r2 % 600 + 100 * (r3 % (rod + 1)) + 50 * (rod + 1);
        let got = hook_strength(&mut a, weight, record, rod);
        assert_eq!(got.strength, want, "seed {seed}");
        assert_eq!(got.fish_scale, (want + 0x400) as u16);
        // Exactly three draws: both streams stand at the same point.
        assert_eq!(a.next_u15(), b.next_u15());
    }
    // `sra` after the `+0x1f` bias rounds a negative line record toward zero.
    let mut r = BiosRand::new(5);
    let s = hook_strength(&mut r, 1, -31, 0);
    let mut r = BiosRand::new(5);
    let t = hook_strength(&mut r, 1, 0, 0);
    assert_eq!(s.strength, t.strength);
}

/// A hooked fish with its countdown parked, so no re-roll runs.
fn held_fish(state: FishMove) -> FishAi {
    let mut f = FishAi::hooked();
    f.state = state;
    f.timer = 10_000;
    f
}

/// The reel load is `(k * (pull / 16) * depth + 0x200) >> 12`, with `k` the
/// arm's factor - `4` sinking, `52` on the run, `32` darting
/// (`0x801D41E8` / `0x801D42A4` / `0x801D4384`) - and `depth` the line depth
/// after the frame's `+0x14` rise (`FUN_801D4004`, `0x801D4494..0x801D44B4`).
#[test]
fn the_reel_load_scales_by_state_and_by_depth() {
    let mut sp = species(0, 1000, 400);
    sp.sink_factor = 0; // hold the sinking arm's depth still
    for (state, k) in [
        (FishMove::Sink, 4),
        (FishMove::Run, 52),
        (FishMove::DartLeft, 32),
        (FishMove::DartRight, 32),
    ] {
        for start in [0x400, 0x800] {
            let mut fish = held_fish(state);
            let mut rng = BiosRand::new(7);
            let mut depth = start;
            let f = fish.tick(&sp, 0x600, &mut depth, 0x600, 0, &mut rng, 1);
            let d = start + FIGHT_DEPTH_RISE;
            assert_eq!(f.load, (k * (f.pull / 16) * d + 0x200) >> 12, "{state:?}");
        }
    }
    // The pull carries the hook's bias: `((rand & 0xff) + bias) * f08 / 150`.
    let mut fish = held_fish(FishMove::Sink);
    let mut rng = BiosRand::new(7);
    let mut probe = rng;
    let mut depth = 0x800;
    let f = fish.tick(&sp, 0x600, &mut depth, 0x600, 0, &mut rng, 1);
    let r = (probe.next_u15() & 0xff) as i32;
    assert_eq!(f.pull, (r + 0x600) * sp.pull_factor / 150);
}

/// Each held reel bit runs its own arm (`0x801D44D4` / `0x801D4548`): with
/// both held, both add to the gauge and both nudge the line depth.
#[test]
fn each_held_reel_bit_runs_its_arm() {
    let sp = species(0, 1000, 400);
    let mut a = TensionGauge::new(0);
    let mut both = TensionGauge::new(0);
    a.apply_load(0x40, 3000, 1);
    both.apply_load(0xC0, 3000, 1);
    assert_eq!(a.tension(), 1000 / 0x23);
    assert_eq!(both.tension(), 1000 / 0x23 + 1000 / 0x19);
    let run = |mask| {
        let mut fish = held_fish(FishMove::Run);
        let mut rng = BiosRand::new(1);
        let mut depth = 0x800;
        fish.tick(&sp, 0x600, &mut depth, 0x600, mask, &mut rng, 1);
        depth
    };
    assert_eq!(run(0), 0x800 + FIGHT_DEPTH_RISE);
    assert_eq!(run(0x40), 0x800 + FIGHT_DEPTH_RISE - 0x4A);
    assert_eq!(run(0xC0), 0x800 + FIGHT_DEPTH_RISE - 2 * 0x4A);
}

/// The run tires the fish - the depth ceiling falls `2` a frame and the line
/// depth is held at half of it - and drops back to sinking once the line is
/// reeled above depth `0x258` (`0x801D4204..0x801D4234`).
#[test]
fn the_run_tires_and_ends_when_reeled_shallow() {
    let sp = species(0, 1000, 400);
    let mut fish = held_fish(FishMove::Run);
    let mut rng = BiosRand::new(3);
    let mut depth = FIGHT_DEPTH_SEED;
    let mut frames = 0;
    while fish.state == FishMove::Run && frames < 1000 {
        fish.tick(&sp, 0x600, &mut depth, 0x600, 0x40, &mut rng, 1);
        assert!(depth <= fish.ceiling / 2);
        frames += 1;
    }
    assert_eq!(fish.state, FishMove::Sink);
    assert_eq!(fish.ceiling, FIGHT_DEPTH_CEILING - 2 * frames);
    // The exit test reads the depth after the frame's rise and ahead of its
    // nudge: frame `n` sees `0x1000 - n * (0x4A - 0x14) + 0x14`.
    let n = (FIGHT_DEPTH_SEED + FIGHT_DEPTH_RISE - 0x258) / (0x4A - 0x14) + 1;
    assert_eq!(frames, n + 1);
}

/// The re-roll reloads the countdown per state: `rand % 20 + 20` sinking,
/// `rand % 100 + 120` running, `rand % 60 + 100` darting
/// (`0x801D4858..0x801D4920`); a line record at or past `0x709` always darts.
#[test]
fn the_reroll_reloads_per_state() {
    let sp = species(0, 1000, 400);
    let mut seen = [false; 4];
    for seed in 0..400 {
        let mut fish = FishAi::hooked();
        let mut rng = BiosRand::new(seed);
        let mut depth = 0x800;
        let record = if seed % 2 == 0 { 0x600 } else { 0x709 };
        fish.tick(&sp, 0x600, &mut depth, record, 0, &mut rng, 1);
        let range = match fish.state {
            FishMove::Sink => 20..40,
            FishMove::Run => 120..220,
            _ => 100..160,
        };
        assert!(
            range.contains(&fish.timer),
            "{:?} {}",
            fish.state,
            fish.timer
        );
        if record >= 0x709 {
            assert!(matches!(
                fish.state,
                FishMove::DartLeft | FishMove::DartRight
            ));
        }
        seen[fish.state as usize] = true;
    }
    assert_eq!(seen, [true; 4]);
}

fn press(cast: bool, leave: bool) -> PondInput {
    PondInput {
        cast_edge: cast,
        leave_edge: leave,
        ..Default::default()
    }
}

/// The wind-up falls through into the power meter's body (`FUN_801CF3BC`
/// case `0xD` has no `break` ahead of case `0x14`): the meter runs from the
/// run-loop init's `0x40` seed through the wind-up, the exit zeroes it
/// (`0x801CFA60`) before that frame's step, and a lock press during the
/// wind-up throws the cast.
#[test]
fn the_wind_up_runs_the_meter_and_takes_the_lock() {
    let mut p = pond();
    p.tick(press(true, false), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::WindUp);
    for k in 1..WINDUP_FRAMES {
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
        assert_eq!(p.phase(), PondPhase::WindUp);
        assert_eq!(p.cast_power(), CAST_POWER_SEED + CAST_POWER_STEP * k);
    }
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Power);
    assert_eq!(p.cast_power(), CAST_POWER_STEP, "zeroed, then one step");

    let mut p = pond();
    p.tick(press(true, false), 1, CAST_POWER_STEP);
    for _ in 0..4 {
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    }
    p.tick(press(true, false), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Flight, "the wind-up takes the lock");
}

/// The leave edge (`_DAT_8007B874 & 0x21`, `0x801D0318`) is honoured only
/// where the mode SM's `$s7` gate is open: the wind-up and power meter
/// (`li s7,1` at `0x801CFB68`) and the lure in the water, state `0x19`
/// (`0x801CFD2C`). The shore and the flight leave it shut.
#[test]
fn the_leave_edge_gives_up_a_cast_only_where_retail_opens_the_gate() {
    let mut p = pond();
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle);
    assert!(p.take_events().is_empty(), "the shore has no leave");

    p.tick(press(true, false), 1, CAST_POWER_STEP);
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle, "the wind-up gives the cast up");
    assert_eq!(p.take_events(), vec![PondEvent::Recast]);
    settle_shore(&mut p);

    // A cast with the meter run up, so the lure comes down past `0x136`; a
    // shorter one is an empty line on its landing frame.
    p.tick(press(true, false), 1, CAST_POWER_STEP);
    for _ in 0..60 {
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    }
    p.tick(press(true, false), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Flight);
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(
        p.phase(),
        PondPhase::Flight,
        "the flight has no case, so no gate"
    );
    while p.phase() == PondPhase::Flight {
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    }
    assert_eq!(p.phase(), PondPhase::Waiting);
    p.take_events();
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle, "state 0x19 gives the cast up");
    assert_eq!(p.take_events(), vec![PondEvent::Recast]);
}

/// The catch is put away only once the result plate's accept word is up
/// (`DAT_801D90BC`, set at plate counter `0x280`, `FUN_801D5298`) and the
/// from-right banner `DAT_801D915C` has stopped (`clear s7` at
/// `0x801D01F8`): two hundred frames from the catch at step `1`.
#[test]
fn the_catch_plate_waits_for_its_accept_word_and_the_banner() {
    let mut p = pond();
    p.phase = PondPhase::Landed;
    p.fight_species = Some(0);
    p.result_ramp = 0;
    // Seeded as the catch's tick seeds it, ahead of that tick's tail.
    p.catch_banner = 1;
    for f in 0..BANNER_FRAMES {
        p.tick(press(false, true), 1, CAST_POWER_STEP);
        assert_eq!(p.phase(), PondPhase::Landed, "left on frame {f}");
    }
    assert!(p.result_ramp >= RESULT_ACCEPT_RAMP);
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle);

    // With the banner done but the plate still dark, the gate stays shut.
    let mut p = pond();
    p.phase = PondPhase::Landed;
    p.fight_species = Some(0);
    p.result_ramp = RESULT_ACCEPT_RAMP - 8;
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Landed);
    p.tick(press(false, true), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle);
}

/// An empty line wound in goes through state `0x32` to state `10`, whose arm
/// keys the reel's whirr off (`0x801CF830`) with the button still held.
#[test]
fn an_empty_line_wound_in_stops_the_whirr() {
    let mut p = pond();
    p.phase = PondPhase::Waiting;
    p.line_record = LAND_RECORD - 1;
    p.reel_voice.push(true);
    p.reel_in_empty_line();
    assert_eq!(p.phase(), PondPhase::Idle);
    assert_eq!(
        p.take_reel_voice().last(),
        Some(&true),
        "the tick keys nothing off"
    );
    p.shore_fade_step(2);
    assert_eq!(p.take_reel_voice(), [false]);
}

/// Back at the shore, state `0xB`'s lure gate (`FUN_801D712C`) re-points a
/// spent lure at one still held, and with none held parks state `0x96`, which
/// leaves the venue on a face-button edge (state `200`).
#[test]
fn the_shore_gate_repoints_the_lure_or_parks_the_no_lure_screen() {
    let mut p = pond();
    p.lure = 1;
    // Lure 1 spent, lure 2 still held: re-pointed, the cast loop runs on.
    assert!(p.shore_lure_gate(|id| i32::from(id == lure_item_id(2))));
    assert_eq!((p.phase(), p.persist().lure), (PondPhase::Idle, 2));
    // A cast press on the parked screen casts nothing.
    assert!(!p.shore_lure_gate(|_| 0));
    assert_eq!(p.phase(), PondPhase::NoLure);
    assert!(!p.catch_hud().visible);
    let cast = PondInput {
        cast_edge: true,
        ..Default::default()
    };
    p.tick(cast, 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::NoLure);
    assert!(
        !p.take_exit_request(),
        "no face edge in the cast press alone"
    );
    p.tick(
        PondInput {
            face_edge: true,
            ..Default::default()
        },
        1,
        CAST_POWER_STEP,
    );
    // The edge starts state `200`'s fade, which leaves once the grey
    // reaches `0x100`: 32 frame steps.
    assert_eq!(p.exit_fade_level(), Some(0));
    for frame in 1..32 {
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
        assert!(!p.take_exit_request(), "frame {frame}");
        assert_eq!(p.exit_fade_level(), Some(frame * 8));
    }
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert_eq!(p.exit_fade_level(), Some(0xFF));
    assert!(p.take_exit_request());
    assert!(!p.take_exit_request(), "drained");
    // The gate leaves a session away from the shore alone.
    let mut p = pond();
    p.phase = PondPhase::Hooked;
    assert!(p.shore_lure_gate(|_| 0));
    assert_eq!(p.phase(), PondPhase::Hooked);
}

/// A broken line parks state `0x28` on the converging pair and returns to
/// the shore by itself the frame `FUN_801D7528` stops drawing (`0xC8`); the
/// leave edge does nothing meanwhile.
#[test]
fn a_broken_line_returns_to_the_shore_when_its_banner_ends() {
    let mut p = pond();
    p.phase = PondPhase::Snapped;
    p.break_banner = 1;
    for _ in 1..BANNER_FRAMES {
        p.tick(press(true, true), 1, CAST_POWER_STEP);
        assert_eq!(p.phase(), PondPhase::Snapped);
    }
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle);
    assert_eq!(p.take_events(), vec![PondEvent::Recast]);
}

/// The break arm leaves the hooked word set (`0x801D3C0C..0x801D3C64`), so
/// the gauges stand under the `LINE BREAK!` pair and go with it. A line that
/// broke with no fish on never had any.
#[test]
fn the_gauges_stand_until_the_break_banner_ends() {
    let mut p = pond();
    p.phase = PondPhase::Snapped;
    p.break_banner = 1;
    assert!(!p.live_catch_hud().gauges_visible, "no fish on");
    p.fight_species = Some(0);
    for frame in 1..BANNER_FRAMES {
        assert!(p.live_catch_hud().gauges_visible, "frame {frame}");
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    }
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Idle);
    assert!(!p.live_catch_hud().gauges_visible);
}

/// State `0x1E` clears the catch-HUD word `DAT_801D9058` (`sw zero` at
/// `0x801CFD44`), so the catch HUD goes with the catch. The landing frame
/// still draws it: the lure tick lands the fish after the driver's tail drew
/// that frame's HUD - the retail catch film shows the `LINE` / `POWER` /
/// `DEPTH` block on the close-up's first frame and not after.
#[test]
fn the_catch_hud_goes_the_frame_after_the_landing() {
    let mut p = pond();
    p.phase = PondPhase::Hooked;
    p.tick_entry = PondPhase::Hooked;
    assert!(p.catch_hud().visible);
    // The landing frame: the tick started hooked and ended landed.
    p.phase = PondPhase::Landed;
    assert!(p.catch_hud().visible, "the landing frame still draws it");
    p.fight_species = Some(0);
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Landed);
    assert!(!p.catch_hud().visible, "gone through the close-up");
}

/// The shore's arm clears the word ahead of its press test (`0x801CF9A4`), so
/// the frame the wind-up is pressed on draws no catch HUD and the wind-up's
/// first frame does; the frame that hands back to the shore still draws it.
#[test]
fn the_catch_hud_follows_the_state_a_frame_opened_in() {
    let mut p = pond();
    let press = PondInput {
        cast_edge: true,
        ..Default::default()
    };
    p.tick(press, 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::WindUp);
    assert!(!p.catch_hud().visible, "the press frame");
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert!(p.catch_hud().visible, "the wind-up's own frame");
    p.phase = PondPhase::Idle;
    p.tick_entry = PondPhase::Snapped;
    assert!(p.catch_hud().visible, "the frame that leaves for the shore");
    p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    assert!(!p.catch_hud().visible, "the shore's own frame");
}

/// The pond runs a game frame on the step the frame driver's law gives its
/// cost: the shore's frames run on `3`, as every retail film of the venue
/// reads them. A press on a vsync between two game frames is held for the
/// next.
#[test]
fn the_shore_runs_at_step_three_and_holds_a_press_for_it() {
    let mut p = pond();
    let press = PondInput {
        cast_edge: true,
        ..Default::default()
    };
    // The session opens on the floor; the shore's first frame costs past
    // two vsyncs, spans three and lifts the step.
    assert_eq!(p.vsync(PondInput::default(), 0x20), VENUE_FRAME_STEP);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 3);
    // The press lands between two game frames: nothing runs on it ...
    assert_eq!(p.vsync(press, 0x20), 0);
    assert_eq!(p.phase(), PondPhase::Idle);
    assert_eq!(p.vsync_step(), 0);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
    // ... and the next game frame takes it, the button already up.
    assert_eq!(p.vsync(PondInput::default(), 0x20), 3);
    assert_eq!(p.phase(), PondPhase::WindUp);
    // The wind-up counts frame steps past `0xC`: five frames at step 3,
    // fifteen vsyncs, as the films read it.
    let mut vsyncs = 0;
    while p.phase() == PondPhase::WindUp {
        p.vsync(PondInput::default(), 0x20);
        vsyncs += 1;
    }
    assert_eq!(vsyncs, 15);
}

/// With the frame cost off the pond keeps the floor: a game frame every
/// second vsync.
#[test]
fn the_floor_pace_ticks_every_second_vsync() {
    let mut p = pond();
    p.set_frame_cost(false);
    for _ in 0..10 {
        assert_eq!(p.vsync(PondInput::default(), 0x20), VENUE_FRAME_STEP);
        assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
    }
}

/// The cast spawns the lure `200 * step` units out of the lead
/// (`FUN_801D7BB8`'s scale). A lock in the meter's first sixteen frames runs
/// on the wind-up's step `3` and throws `600` out, as a retail film locking
/// eight meter frames in reads (`z` `5080` against the lead's `4480`); a
/// lock once the meter has settled to the floor throws `400`, where
/// `minigame_fishing_retail_lure_cast` holds it (`4880`).
#[test]
fn the_cast_spawns_the_lure_where_the_retail_cast_did() {
    for (meter_frames, out) in [(8, 600), (40, 400)] {
        let mut p = pond();
        p.attach_venue(PondVenue {
            map: Vec::new(),
            region_block: None,
            anchor_x: 5888,
            anchor_z: 4480,
            anchor_y: -64,
            facing: 0x800,
            rod_mesh: None,
        });
        let press = PondInput {
            cast_edge: true,
            ..Default::default()
        };
        p.vsync(press, 0x20);
        while p.phase() != PondPhase::Power {
            p.vsync(PondInput::default(), 0x20);
        }
        let mut frames = 1;
        while frames < meter_frames {
            if p.vsync(PondInput::default(), 0x20) != 0 {
                frames += 1;
            }
        }
        // Lock on a game frame.
        while p.vsync(press, 0x20) == 0 {}
        let lure = p.lure_actor().expect("the lock spawns the lure");
        assert_eq!(lure.spawn, (5888, 4480 + out), "{meter_frames}");
    }
}

/// The band countdown `DAT_801D90EC` falls through a fight: its store sits in
/// the delay slot of the hooked branch (`0x801D31BC`), so a hooked frame
/// decays it by the step like a waiting one. The retail catch film reads it
/// from `0x40` down past `-800` by the close-up.
#[test]
fn the_band_countdown_falls_through_a_fight() {
    let mut p = pond();
    p.phase = PondPhase::Hooked;
    p.fight_species = Some(0);
    p.line_record = 1000;
    p.band.countdown = BAND_HOLD_FRAMES;
    p.tick(PondInput::default(), 3, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Hooked);
    assert_eq!(p.band_countdown(), BAND_HOLD_FRAMES - 3);
}

/// The prize list's draw (`FUN_801D0C3C`): a hidden row 0 drops its row and
/// shortens the panel from the top, and the cursor shows only while live,
/// on the entry clamp's row.
#[test]
fn the_prize_list_draws_from_its_floor_with_the_clamped_cursor() {
    use legaia_minigame_formats::fishing_exchange::ExchangeRow;
    let rows: Vec<ExchangeRow> = (0..6)
        .map(|row| ExchangeRow {
            row,
            limit: 99,
            price: if row == 0 { 50_000 } else { 200 },
            item_id: 0x10 + row as u32,
        })
        .collect();
    let ex = PrizeExchange::from_asset(1, &rows, None);
    let l = ex.list_draw(true, 1640, |r| r != 2);
    assert_eq!(l.rows.len(), 5);
    assert_eq!(l.rows[0].name_at, (0x52, 0x58));
    assert_eq!(l.rows[0].price, (200, 6, 0xD4, 0x58));
    assert!(!l.rows[1].available);
    assert_eq!(l.panel, (0xA6, 0x50, 0xD0, 0x70));
    // Cursor 0 sits under the floor: the entry clamp draws it on row 5.
    assert_eq!(l.cursor, Some((0x42, 0x48 + 16 * 5)));
    assert_eq!(l.points, (1640, 6, 0xD4, 0xB8));
    assert_eq!(ex.list_draw(false, 2_000_000, |_| true).points.0, 999_999);
    assert_eq!(ex.list_draw(false, 1640, |_| true).cursor, None);
}

/// The cast's two presses each store a cue into ring slot 0
/// (`0x801CF9DC`, `0x801CFBD8`); no other phase change does.
#[test]
fn the_cast_presses_store_their_cues() {
    use PondPhase as P;
    assert_eq!(cast_cue(P::Idle, P::WindUp), Some(0x20));
    assert_eq!(cast_cue(P::Power, P::Flight), Some(0x202));
    // The wind-up falls through into the meter, so a lock edge inside it
    // throws from there with no state `0x14` frame behind it.
    assert_eq!(cast_cue(P::WindUp, P::Flight), Some(0x202));
    assert_eq!(cast_cue(P::WindUp, P::Power), None);
    assert_eq!(cast_cue(P::Flight, P::Waiting), None);
    assert_eq!(cast_cue(P::Idle, P::Idle), None);
}

/// Run the shore's fade-in out (states `10` / `0xB`).
fn settle_shore(p: &mut PondSession) {
    for _ in 0..64 {
        if p.shore_fade_level().is_none() {
            return;
        }
        p.tick(PondInput::default(), 1, CAST_POWER_STEP);
    }
    panic!("the shore never faded in");
}

/// A return to the shore runs state `10` (the level seeded `0xFF`) and then
/// state `0xB`, which takes `step << 4` off it a frame and hands the shore
/// the pad on the frame it goes negative: on the shore's step of `3`, six
/// frames, as a retail film of a line break reads them (eighteen vsyncs).
/// A press inside the fade is not a cast.
#[test]
fn a_return_to_the_shore_fades_in_before_it_takes_the_pad() {
    let cast = PondInput {
        cast_edge: true,
        ..Default::default()
    };
    let mut p = pond();
    p.tick(cast, 1, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::WindUp);
    // The leave edge gives the wind-up up: back to state `10`.
    p.tick(
        PondInput {
            leave_edge: true,
            ..Default::default()
        },
        1,
        CAST_POWER_STEP,
    );
    assert_eq!(p.phase(), PondPhase::Idle);
    assert_eq!(p.shore_fade_level(), Some(0), "state 10 has not run yet");
    p.tick(cast, 3, CAST_POWER_STEP);
    assert_eq!(p.shore_fade_level(), Some(0xFF), "state 10 seeds the level");
    let mut levels = Vec::new();
    for _ in 0..6 {
        p.tick(cast, 3, CAST_POWER_STEP);
        assert_eq!(p.phase(), PondPhase::Idle, "no cast inside the fade");
        levels.push(p.shore_fade_level());
    }
    assert_eq!(
        levels,
        [Some(207), Some(159), Some(111), Some(63), Some(15), None]
    );
    p.tick(cast, 3, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::WindUp, "the shore takes the press");
}

/// The driver's tail draws the catch HUD ahead of the actor list
/// (`0x801D0304`), so a frame the lure's tick moves the line on still shows
/// the record and the height it found; the camera's in-water pose reads the
/// same words. The power word is the driver's own and is current.
#[test]
fn the_catch_hud_shows_the_words_the_frame_found() {
    let mut p = pond();
    let press = PondInput {
        cast_edge: true,
        ..Default::default()
    };
    p.tick(press, 3, CAST_POWER_STEP);
    for _ in 0..40 {
        p.tick(PondInput::default(), 3, CAST_POWER_STEP);
        assert_eq!(p.catch_hud().cast_power, p.cast_power());
        assert_eq!(p.in_water_from(), None);
    }
    p.tick(press, 3, CAST_POWER_STEP);
    assert_eq!(p.phase(), PondPhase::Flight);
    // The driver spawned the rod before the list ran.
    assert!(p.rod_actor().is_some());
    let (mut moved, mut posed) = (false, false);
    for _ in 0..400 {
        let entry = p.phase();
        let found = (p.line_record(), p.cast_power());
        p.tick(PondInput::default(), 3, CAST_POWER_STEP);
        if entry == PondPhase::Flight {
            assert_eq!((p.catch_hud().record, p.catch_hud().cast_power), found);
            moved |= p.line_record() != found.0;
            assert_eq!(p.in_water_from(), None, "the landing frame poses nothing");
        } else if entry == PondPhase::Waiting && p.phase() == PondPhase::Waiting {
            assert_eq!(p.in_water_from().map(|f| f.record), Some(found.0));
            posed = true;
        }
    }
    assert!(moved && posed);
}

/// A harness's frame word replaces the pacer's: a held vsync runs nothing, an
/// opened one runs on the step it names.
#[test]
fn a_seated_frame_opens_on_its_own_step() {
    let mut p = pond();
    p.seat_frame(None);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
    p.seat_frame(Some(5));
    assert_eq!(p.vsync(PondInput::default(), 0x20), 5);
    p.seat_frame(None);
    assert_eq!(p.vsync(PondInput::default(), 0x20), 0);
}
