use super::*;
use legaia_minigame_formats::baka_opponents::BakaActionSet;

#[test]
fn every_dispatcher_case_is_a_distinct_ascending_state() {
    for pair in CABINET_STATES.windows(2) {
        assert!(pair[0] < pair[1], "{pair:?} out of order");
    }
    assert!(is_cabinet_state(ST_DUEL));
    assert!(is_cabinet_state(ST_EXIT));
    // The editor band `FUN_801D4FC8` gates on is exactly two states.
    assert!(is_cabinet_state(0x190) && is_cabinet_state(0x191));
    assert!(!is_cabinet_state(0x192));
    assert!(!is_cabinet_state(3));
}

#[test]
fn secret_gate_is_stage_and_score_keyed_and_strict() {
    assert_eq!(secret_opponent_gate(5, 250_001), SecretOpponent::First);
    // Strict: exactly on the threshold does not qualify.
    assert_eq!(secret_opponent_gate(5, 250_000), SecretOpponent::None);
    assert_eq!(secret_opponent_gate(4, 999_999), SecretOpponent::None);
    assert_eq!(secret_opponent_gate(13, 700_001), SecretOpponent::Second);
    assert_eq!(secret_opponent_gate(13, 700_000), SecretOpponent::None);
}

#[test]
fn a_pending_secret_rung_suppresses_the_stage_advance() {
    assert_eq!(
        advance_stage(5, SecretOpponent::None),
        StageAdvance {
            stage: 6,
            all_clear: false
        }
    );
    assert_eq!(
        advance_stage(5, SecretOpponent::First),
        StageAdvance {
            stage: 5,
            all_clear: false
        }
    );
    // Reaching the wrap raises the all-clear and restarts at 0, so the
    // second lap serves roster ids 3 and 4 from stages 0 and 1.
    assert_eq!(
        advance_stage(13, SecretOpponent::None),
        StageAdvance {
            stage: 0,
            all_clear: true
        }
    );
    assert_eq!(rung_fold(0, SecretOpponent::None), (3, 5));
    assert_eq!(rung_fold(2, SecretOpponent::None), (5, 7));
    assert_eq!(rung_fold(9, SecretOpponent::First), (3, 5));
    assert_eq!(rung_fold(9, SecretOpponent::Second), (4, 6));
}

#[test]
fn the_bonus_row_pays_more_for_a_shutout() {
    assert_eq!(match_bonus(0), PERFECT_BONUS);
    assert_eq!(match_bonus(1), MATCH_BONUS);
    const { assert!(PERFECT_BONUS > MATCH_BONUS) };
}

#[test]
fn cursor_wraps_in_retails_clamp_order() {
    assert_eq!(
        cursor_step(0, 3, CABINET_LEFT, CABINET_LEFT, CABINET_RIGHT).0,
        2
    );
    assert_eq!(
        cursor_step(2, 3, CABINET_RIGHT, CABINET_LEFT, CABINET_RIGHT).0,
        0
    );
    assert_eq!(
        cursor_step(1, 3, 0, CABINET_LEFT, CABINET_RIGHT),
        (1, false)
    );
    // Both edges in one frame cancel out and still count as a move.
    assert_eq!(
        cursor_step(
            1,
            3,
            CABINET_LEFT | CABINET_RIGHT,
            CABINET_LEFT,
            CABINET_RIGHT
        ),
        (1, true)
    );
    // A span of 2 is what retail's `& 1` fold does.
    assert_eq!(
        cursor_step(0, 2, CABINET_LEFT, CABINET_LEFT, CABINET_RIGHT).0,
        1
    );
    assert_eq!(
        cursor_step(1, 2, CABINET_RIGHT, CABINET_LEFT, CABINET_RIGHT).0,
        0
    );
}

#[test]
fn the_modulo_cursors_are_sticky_at_the_top() {
    // Down wraps at the bottom, the same as the clamped fold.
    assert_eq!(
        cursor_step_mod(2, 3, CABINET_DOWN, CABINET_UP, CABINET_DOWN).0,
        0
    );
    assert_eq!(
        cursor_step_mod(4, 5, CABINET_DOWN, CABINET_UP, CABINET_DOWN).0,
        0
    );
    // Up off row 0 does *not* wrap: `-1` as a u32 is divisible by both 3
    // and 5, so it folds back to 0.
    assert_eq!(
        cursor_step_mod(0, 3, CABINET_UP, CABINET_UP, CABINET_DOWN).0,
        0
    );
    assert_eq!(
        cursor_step_mod(0, 5, CABINET_UP, CABINET_UP, CABINET_DOWN).0,
        0
    );
    // Which is exactly where it differs from the player-select fold.
    assert_eq!(cursor_step(0, 3, CABINET_UP, CABINET_UP, CABINET_DOWN).0, 2);
    // Ordinary steps behave.
    assert_eq!(
        cursor_step_mod(1, 5, CABINET_UP, CABINET_UP, CABINET_DOWN).0,
        0
    );
    assert_eq!(
        cursor_step_mod(1, 5, CABINET_DOWN, CABINET_UP, CABINET_DOWN).0,
        2
    );
}

#[test]
fn shake_always_terminates() {
    let mut a = 0x400;
    for _ in 0..200 {
        a = shake_decay(a, 1);
    }
    assert_eq!(a, 0);
    let mut b = -0x400;
    for _ in 0..200 {
        b = shake_decay(b, 1);
    }
    assert_eq!(b, 0);
    // A single step never crosses zero.
    assert_eq!(shake_decay(1, 1), 0);
    assert_eq!(shake_decay(-1, 1), 0);
}

#[test]
fn vital_bar_is_one_pixel_per_32_hp() {
    let full = vital_bar(0, FULL_HP);
    assert_eq!(full.x1 - full.x0, 0x64);
    assert_eq!(full.x1, VITAL_ANCHOR_LEFT);
    assert_eq!(full.rgb_far, [VITAL_RED, 0x64, 0]);
    let empty = vital_bar(0, 0);
    assert_eq!(empty.x0, empty.x1);
    // The opponent fills the other way from its own anchor.
    let opp = vital_bar(1, FULL_HP);
    assert_eq!(opp.x0, VITAL_ANCHOR_RIGHT);
    assert_eq!(opp.x1, VITAL_ANCHOR_RIGHT + 0x64);
}

#[test]
fn vital_frames_tile_from_each_side_anchor() {
    use legaia_minigame_formats::baka_opponents::BakaBarFrameCell;
    let cell = |width, u: u8| BakaBarFrameCell {
        width,
        uv: [(u, 0), (u + 7, 0), (u, 15), (u + 7, 15)],
    };
    let cells = [cell(8, 0x18), cell(100, 0x20), cell(8, 0x28)];
    let left = vital_frame_cells(0, &cells);
    assert_eq!(
        left.iter().map(|c| (c.x0, c.x1)).collect::<Vec<_>>(),
        vec![(0x1C, 0x24), (0x24, 0x88), (0x88, 0x90)]
    );
    assert!(left.iter().all(|c| (c.y0, c.y1) == (0x20, 0x30)));
    // The frames hold the fill bars' full-HP extent and its scanlines.
    let full = vital_bar(0, FULL_HP);
    assert!(left[0].x0 <= full.x0 && full.x1 <= left[2].x1);
    assert!(left.iter().all(|c| c.y0 < full.y0 && full.y1 < c.y1));
    let right = vital_frame_cells(1, &cells);
    assert_eq!((right[0].x0, right[2].x1), (0xB0, 0xB0 + 116));
    let opp = vital_bar(1, FULL_HP);
    assert!(right[0].x0 <= opp.x0 && opp.x1 <= right[2].x1);
}

#[test]
fn pip_rows_grow_toward_each_other() {
    let p = round_win_pips(0, 1, 2);
    assert_eq!(
        p,
        vec![(0x70, PIP_Y, PIP_U_FILLED), (0x80, PIP_Y, PIP_U_EMPTY)]
    );
    let o = round_win_pips(1, 0, 2);
    assert_eq!(
        o,
        vec![(0xC0, PIP_Y, PIP_U_EMPTY), (0xB0, PIP_Y, PIP_U_EMPTY)]
    );
}

#[test]
fn lit_icon_level_dips_then_snaps_back() {
    assert_eq!(icon_lit_level(0), 0xF0);
    assert_eq!(icon_lit_level(3), 0xF0);
    assert_eq!(icon_lit_level(4), 0xE0);
    assert_eq!(icon_lit_level(5), 0xD0);
    assert_eq!(icon_lit_level(6), 0xC0);
    // From 7 the `10 - t < 4` test fires and it is full again.
    assert_eq!(icon_lit_level(7), 0xF0);
    assert_eq!(icon_lit_level(50), 0xF0);
}

#[test]
fn only_the_chosen_row_lights_and_each_side_reads_its_own_block() {
    let l = attack_icon_levels([2, 0], [5, 9]);
    assert_eq!(l[0], [HUD_CELL_LEVEL, 0xD0, HUD_CELL_LEVEL]);
    assert_eq!(l[1], [HUD_CELL_LEVEL; 3], "type 0 lights nothing");
    let special = attack_icon_levels([4, 1], [0, 0]);
    assert_eq!(special[0], [HUD_CELL_LEVEL; 3], "the special has no row");
    assert_eq!(special[1][0], 0xF0);
}

#[test]
fn stage_digits_split_at_ten() {
    assert_eq!(stage_digits(1), vec![(0x48, 0x1E, 1)]);
    assert_eq!(stage_digits(9), vec![(0x48, 0x1E, 9)]);
    assert_eq!(stage_digits(14), vec![(0x40, 0x1E, 1), (0x48, 0x1E, 4)]);
}

#[test]
fn high_score_reads_left_aligned_at_0x28_bar_the_all_nines_quirk() {
    assert_eq!(high_score_x(0), None);
    // The leading digit of a d-digit score sits in field cell 8 - d, so the
    // field origin `0x28 - cell * 8` puts it on 0x28.
    assert_eq!(high_score_places(1), 7);
    assert_eq!(high_score_places(10), 6);
    assert_eq!(high_score_places(12_345), 3);
    for score in [1, 10, 12_345, 4_000_000] {
        let x0 = high_score_x(score).unwrap();
        let lead = crate::baka_fighter::right_aligned_number_cells(score)[0];
        assert_eq!(x0 + lead.x_offset, 0x28, "score {score}");
    }
    // The `10^k - 1` test passes one power early on all nines, which puts
    // the readout one cell right of 0x28.
    assert_eq!(high_score_places(9), 6);
    assert_eq!(high_score_places(99), 5);
    let x0 = high_score_x(9).unwrap();
    assert_eq!(
        x0 + crate::baka_fighter::right_aligned_number_cells(9)[0].x_offset,
        0x30
    );
}

#[test]
fn max_streak_latch_never_falls() {
    let mut l = 0;
    for s in [3, 7, 2, 5, 1] {
        l = max_streak_latch(l, s);
    }
    assert_eq!(l, 7);
}

fn run(cab: &mut BakaCabinet, frames: usize, input: &CabinetInput) -> Vec<u32> {
    (0..frames).map(|_| cab.tick(input).state).collect()
}

#[test]
fn boot_walks_to_the_player_select_screen() {
    let mut cab = BakaCabinet::new();
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    assert_eq!(cab.tick(&idle).state, ST_ATTRACT);
    // The attract card waits for the start edge indefinitely.
    run(&mut cab, 500, &idle);
    assert_eq!(cab.state(), ST_ATTRACT);
    let start = CabinetInput {
        pad_edge: CABINET_START,
        ..idle
    };
    let f = cab.tick(&start);
    assert_eq!(f.state, ST_ATTRACT_OUT);
    assert_eq!(f.cues, vec![crate::baka_fighter::BAKA_CUE_CONFIRM]);
    run(&mut cab, 0x40, &idle);
    assert_eq!(cab.state(), ST_SELECT);
}

#[test]
fn the_front_end_draws_its_prompt_banner_and_seats_the_pick() {
    let mut cab = BakaCabinet::new();
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    cab.tick(&idle); // boot -> attract
    // The prompt blinks on bit 4 of the post-increment phase, and the
    // card is called with the clock before its increment.
    let levels: Vec<i32> = (0..0x20)
        .map(|_| {
            let f = cab.tick(&idle);
            assert_eq!(f.widgets.len(), 1);
            assert_eq!(f.widgets[0].widget, WIDGET_PRESS_START);
            f.widgets[0].brightness
        })
        .collect();
    assert_eq!(levels[0], 0x80); // phase 1
    assert_eq!(levels[15], 0x40); // phase 16
    assert_eq!(cab.intro_clock(), 0x20);
    let start = CabinetInput {
        pad_edge: CABINET_START,
        ..idle
    };
    assert_eq!(cab.tick(&start).title_card, Some(0x20));
    // The fade-out flashes the prompt at 0x100 for 0x1E steps, then
    // stops calling the card; its clock no longer advances.
    let flashed = (0..0x3D)
        .map(|_| cab.tick(&idle))
        .take_while(|f| f.title_card.is_some())
        .inspect(|f| assert_eq!(f.widgets[0].brightness, 0x100))
        .count();
    assert_eq!(flashed, 0x1E);
    assert_eq!(cab.intro_clock(), 0x21);
    let mut spawned = Vec::new();
    while cab.state() != ST_SELECT {
        spawned.extend(cab.tick(&idle).banners);
    }
    let pen = (PLAYER_SELECT_PEN.0 as i16, PLAYER_SELECT_PEN.1 as i16);
    assert!(
        matches!(spawned[..], [b] if b.id == u16::from(WIDGET_PLAYER_SELECT) && (b.x, b.y) == pen),
        "one banner actor over the lineup: {spawned:?}"
    );
    let right = CabinetInput {
        pad_edge: CABINET_RIGHT,
        ..idle
    };
    assert!(cab.tick(&right).banners.is_empty(), "spawned once");
    assert_eq!(cab.select_cursor(), 1);
    let confirm = CabinetInput {
        pad_edge: CABINET_CONFIRM,
        ..idle
    };
    cab.tick(&confirm);
    let seated = (0..0x40)
        .find_map(|_| cab.tick(&idle).install_player)
        .expect("the pose state seats the pick");
    assert_eq!(seated, 1);
    assert!(!cab.front_end());
}

#[test]
fn a_won_match_banks_the_prize_and_a_lost_one_forfeits_the_pot() {
    let mut cab = BakaCabinet::new();
    cab.enter_duel();
    let won = CabinetInput {
        frame_step: 1,
        player_round_wins: 2,
        round_clock: true,
        win_target: 2,
        rung_prize: 40,
        ..Default::default()
    };
    // The round bracket has to elapse before the win is read.
    for _ in 0..0xB6 {
        cab.tick(&won);
    }
    // The win arm records the prize for the tally; the pot itself is
    // the tally drain's to fill, never this arm's.
    assert_eq!(cab.prize, 40);
    assert_eq!(cab.pot(), 0);
    assert_eq!(cab.stage(), 3);
    assert_eq!(cab.state(), ST_PERFECT);
    assert_eq!(cab.perfect_matches(), 1, "a shutout counts");

    // A match won 2-1 still reaches the flourish - the `state = 0x65`
    // store is in the delay slot of the shutout branch, so only the
    // shutout tally is gated.
    let mut messy = BakaCabinet::new();
    messy.enter_duel();
    let scrappy = CabinetInput {
        opponent_round_wins: 1,
        round_clock: true,
        ..won
    };
    for _ in 0..0xB6 {
        messy.tick(&scrappy);
    }
    assert_eq!(messy.state(), ST_PERFECT);
    assert_eq!(messy.perfect_matches(), 0);

    // Now lose one with a pot on the table (the host mirrors the live
    // accumulator in, as the tally would have filled it).
    cab.enter_duel();
    cab.set_pot(40);
    let lost = CabinetInput {
        frame_step: 1,
        opponent_round_wins: 2,
        round_clock: true,
        win_target: 2,
        ..Default::default()
    };
    for _ in 0..0xB6 {
        cab.tick(&lost);
    }
    assert_eq!(cab.state(), ST_LOSE);
    let mut forfeit = None;
    for _ in 0..0x200 {
        let f = cab.tick(&lost);
        if f.forfeit.is_some() {
            forfeit = f.forfeit;
        }
    }
    assert_eq!(forfeit, Some(40));
    assert_eq!(cab.pot(), 0);
    assert_eq!(cab.state(), ST_EXIT);
}

#[test]
fn the_choice_sheet_lights_the_picked_side_and_swaps_the_arrows() {
    const SHEET: [i32; 4] = [0x94, 0xAC, 0x4C, 0x100];
    let s = choice_sheet(0, 0, SHEET);
    assert_eq!(
        s[0],
        SheetCell {
            widget: WIDGET_ARROW_LIT,
            x: 0x94,
            y: 0x20,
            brightness: 0xA0,
            glyph: None,
            mirror: false,
        }
    );
    assert_eq!((s[1].widget, s[1].mirror), (WIDGET_ARROW_DIM, true));
    assert_eq!((s[2].widget, s[2].brightness), (WIDGET_NEXT_GAME, 0xA0));
    assert_eq!((s[3].widget, s[3].brightness), (WIDGET_PAY_OUT, 0x40));
    assert_eq!((s[4].x, s[4].y), (0x70, 0xCC));
    let s = choice_sheet(1, 0x10, SHEET);
    assert_eq!(
        s[1],
        SheetCell {
            widget: WIDGET_ARROW_LIT,
            x: 0xAC,
            y: 0x20,
            brightness: 0x80,
            glyph: None,
            // Retail's second arrow points right on either row.
            mirror: true,
        }
    );
    assert_eq!((s[2].brightness, s[3].brightness), (0x40, 0xA0));

    let mut cab = BakaCabinet::new();
    assert!(cab.choice_sheet().is_none());
    cab.state = ST_CHOICE;
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    cab.tick(&idle);
    assert!(cab.choice_sheet().is_some());
    // The confirm frame still draws it; the frame after, NEXT GAME has
    // latched and the sheet is gone.
    cab.tick(&CabinetInput {
        pad_edge: CABINET_CONFIRM,
        ..idle
    });
    assert!(cab.choice_sheet().is_some(), "the confirm frame draws it");
    cab.tick(&idle);
    assert!(
        cab.choice_sheet().is_none(),
        "NEXT GAME taken: the sheet is gone"
    );
}

#[test]
fn pay_out_banks_the_pot_and_next_game_keeps_it_at_risk() {
    let mut cab = BakaCabinet::new();
    cab.state = ST_CHOICE;
    cab.pot = 120;
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    // Cursor right onto PAY OUT, then confirm.
    cab.tick(&CabinetInput {
        pad_edge: CABINET_RIGHT,
        ..idle
    });
    assert_eq!(cab.menu_cursor, 1);
    cab.tick(&CabinetInput {
        pad_edge: CABINET_CONFIRM,
        ..idle
    });
    assert_eq!(cab.state(), ST_EXIT);
    let mut payout = None;
    for _ in 0..0x80 {
        if let Some(p) = cab.tick(&idle).payout {
            payout = Some(p);
        }
    }
    assert_eq!(payout, Some(120));

    // NEXT GAME instead: the pot survives into the following rung.
    let mut cab = BakaCabinet::new();
    cab.state = ST_CHOICE;
    cab.pot = 120;
    cab.tick(&CabinetInput {
        pad_edge: CABINET_CONFIRM,
        ..idle
    });
    run(&mut cab, 0xD4, &idle);
    assert_eq!(cab.pot(), 120);
    assert_eq!(cab.state(), ST_ROUND_SETUP);
}

#[test]
fn the_secret_rung_is_served_instead_of_advancing_the_stage() {
    let mut cab = BakaCabinet::new();
    cab.stage = SECRET_A_STAGE;
    cab.set_high_score(SECRET_A_SCORE + 1);
    cab.enter_duel();
    let won = CabinetInput {
        frame_step: 1,
        player_round_wins: 2,
        round_clock: true,
        opponent_round_wins: 1,
        win_target: 2,
        rung_prize: 10,
        ..Default::default()
    };
    for _ in 0..0xB6 {
        cab.tick(&won);
    }
    assert_eq!(cab.secret_opponent(), SecretOpponent::First);
    assert_eq!(cab.stage(), SECRET_A_STAGE, "stage must not advance");
    assert_eq!(rung_fold(cab.stage(), cab.secret_opponent()), (3, 5));
}

#[test]
fn the_duel_menu_edge_routes_to_the_dev_menu_only_when_enabled() {
    let mut cab = BakaCabinet::new();
    cab.enter_duel();
    let menu = CabinetInput {
        frame_step: 1,
        pad_edge: CABINET_DUEL_MENU,
        win_target: 2,
        pause_ready: true,
        ..Default::default()
    };
    // Mid-exchange the combat ticks hold the pause gate down.
    cab.tick(&CabinetInput {
        pause_ready: false,
        ..menu
    });
    assert_eq!(cab.state(), ST_DUEL);
    cab.tick(&menu);
    assert_eq!(cab.state(), ST_PAUSE_3);

    let mut cab = BakaCabinet::new();
    cab.enter_duel();
    cab.tick(&CabinetInput {
        dev_menu_enabled: true,
        ..menu
    });
    assert_eq!(cab.state(), ST_DEV_MENU);
}

#[test]
fn the_editor_state_dumps_the_installed_action_tables() {
    let tables = vec![BakaActionSet {
        index: 0,
        power: [1, 2, 3, 4, 5, 6, 7, 8, 9],
        keyframes: [0, 0, 1, 2, 3, 4, 0, 0, 0],
        speed: [0; 9],
        head: [[0; 8]; 9],
        sub_keyframes: Default::default(),
    }];
    let mut cab = BakaCabinet::new().with_action_tables(tables);
    cab.state = ST_DEV_EDITOR_RUN;
    let idle = CabinetInput {
        frame_step: 1,
        ..Default::default()
    };
    assert!(cab.tick(&idle).action_dump.is_none());
    let dump = cab
        .tick(&CabinetInput {
            pad_edge: CABINET_DEV_DUMP,
            ..idle
        })
        .action_dump
        .expect("L1 dumps the table");
    assert!(dump.contains("ACT_TBL 0"));
    assert_eq!(dump.lines().filter(|l| l.starts_with("  {")).count(), 9);
    // Select leaves the editor.
    cab.tick(&CabinetInput {
        pad_edge: CABINET_DEV_EXIT,
        ..idle
    });
    assert_eq!(cab.state(), ST_SELECT_POSE);
}

#[test]
fn the_hud_pass_runs_only_in_the_duel_band() {
    let mut cab = BakaCabinet::new();
    cab.enter_duel();
    let input = CabinetInput {
        frame_step: 1,
        hp: [FULL_HP, FULL_HP / 2],
        combo_taken: [1, 4],
        chosen_type: [3, 0],
        type_hold: [5, 0],
        win_target: 2,
        ..Default::default()
    };
    let f = cab.tick(&input);
    assert!(f.draw_hud && f.draw_arena);
    let hud = f.hud.expect("the duel draws the HUD");
    assert_eq!(hud.bars[0].x1 - hud.bars[0].x0, 0x64);
    // Crossed sides: index 0 shows slot 1's streak.
    assert_eq!(hud.combo, [4, 1]);
    // The icons are not crossed: slot 0's type 3 lights its own third row.
    assert_eq!(hud.icons[0][2], icon_lit_level(5));
    assert_eq!(hud.max_streak, 4);

    // The attract card draws neither.
    let mut cab = BakaCabinet::new();
    let f = cab.tick(&input);
    assert!(f.hud.is_none());
    assert!(!f.draw_hud && !f.draw_arena);
}

#[test]
fn the_epilogue_draw_gates_are_narrower_than_the_state_list() {
    // The arena pass skips the attract pair, the tally, three all-clear
    // beats and the exit; the HUD pass is the round / duel / result band
    // only, and it excludes the tally screen.
    for s in [ST_BOOT, ST_ATTRACT, ST_ATTRACT_OUT, ST_TALLY, ST_EXIT] {
        assert!(!draws_arena(s), "{s:#x} should not draw the arena");
    }
    for s in [ST_CLEAR_B, ST_CLEAR_D, ST_CLEAR_E] {
        assert!(!draws_arena(s), "{s:#x} should not draw the arena");
    }
    for s in [ST_DUEL, ST_CHOICE, ST_DEV_MENU, ST_CLEAR_A, ST_CLEAR_C] {
        assert!(draws_arena(s), "{s:#x} should draw the arena");
    }
    assert!(!draws_arena(0x1234), "an unlisted state draws nothing");
    assert!(draws_hud(ST_DUEL) && draws_hud(ST_GAME_OVER));
    assert!(!draws_hud(ST_TALLY) && !draws_hud(ST_CHOICE));
    // Every HUD state also draws the arena.
    for s in CABINET_STATES {
        if draws_hud(s) {
            assert!(draws_arena(s), "{s:#x} draws a HUD over no arena");
        }
    }
}

fn hud_widget_table() -> Vec<legaia_minigame_formats::baka_opponents::BakaHudWidget> {
    (0..0x30u8)
        .map(|i| legaia_minigame_formats::baka_opponents::BakaHudWidget {
            scale: 0x1000,
            texpage: 5,
            clut: 0x7D80 + u16::from(i),
            u: i,
            v: 0x40,
            w: 8,
            h: 8,
            rgb_top: [0x80; 3],
            semi: 0,
            rgb_bottom: [0x80; 3],
            abr: 0,
        })
        .collect()
}

/// The duel HUD's packets come out in the renderer's link order: bars, the
/// two three-cell frames, the combo digits + "HIT!", the pips, the icon
/// columns, then the emitter's PRESS SELECT / STAGE / digit widgets.
#[test]
fn duel_hud_packets_follow_the_renderers_link_order() {
    use legaia_minigame_formats::baka_opponents::BakaBarFrameCell;
    let hud = hud_frame(&HudInput {
        hp: [FULL_HP, FULL_HP],
        round_wins: [1, 0],
        win_target: 2,
        combo_taken: [0, 12],
        chosen_type: [1, 0],
        type_hold: [0, 0],
        stage_display: 3,
        high_score: 0,
        latch: 0,
        blink: 0x10,
    });
    let cell = BakaBarFrameCell {
        width: 8,
        uv: [(0, 0), (7, 0), (0, 15), (7, 15)],
    };
    let p = duel_hud_packets(&hud, &hud_widget_table(), &[cell; 3], &Default::default());
    let cells: Vec<(&crate::baka_fighter::HudWidgetQuad, u32)> = p
        .iter()
        .filter_map(|p| match p {
            DuelHudPacket::Cell { quad, ot } => Some((quad, *ot)),
            DuelHudPacket::Bar { .. } => None,
        })
        .collect();
    assert!(matches!(p[0], DuelHudPacket::Bar { slot: 0, .. }));
    assert!(matches!(p[1], DuelHudPacket::Bar { slot: 1, .. }));
    // Six frame cells, then side 0's combo "12" (two digits) + HIT; side 1
    // took no hits, so draws no counter.
    assert_eq!(cells[0].0.x0, VITAL_FRAME_X[0]);
    assert_eq!(cells[3].0.x0, VITAL_FRAME_X[1]);
    let (units, tens, hit) = (cells[6].0, cells[7].0, cells[8].0);
    assert_eq!((units.x0, units.uv[0]), (0x30, (2 * 16, 0x20)));
    assert_eq!((tens.x0, tens.uv[0]), (0x20, (16, 0x20)));
    assert_eq!((hit.x0, hit.x1, hit.clut), (0x40, 0x5F, DUEL_HUD_CLUT_HIT));
    // Pips: two per side, the player's first filled.
    assert_eq!(cells[9].0.uv[0], (PIP_U_FILLED, 0));
    assert_eq!(cells[10].0.uv[0], (PIP_U_EMPTY, 0));
    // Icons: six cells, side 0's row 0 lit (type 1).
    let icons = &cells[13..19];
    assert_eq!(icons[0].0.rgb_top, [0xF0; 3]);
    assert_eq!(icons[1].0.rgb_top, [HUD_CELL_LEVEL; 3]);
    assert_eq!(icons[3].0.x0, ICON_X[1]);
    assert!(cells[..19].iter().all(|(_, ot)| *ot == DUEL_HUD_OT));
    // Then PRESS SELECT (lit by the blink bit), STAGE, and the stage digit
    // through widget 0x13 paged to `3 * 8`, all at the emitter's bucket.
    let tail = &cells[19..];
    assert_eq!(tail.len(), 3);
    assert_eq!(tail[0].0.clut, 0x7D80 + u16::from(WIDGET_PRESS_SELECT));
    assert_eq!(tail[1].0.clut, 0x7D80 + u16::from(WIDGET_STAGE));
    assert_eq!(tail[2].0.uv[0], (3 * 8, 0x40));
    assert!(tail.iter().all(|(_, ot)| *ot == WIDGET_OT));
}

/// The high score draws through widget 0x13 with the number drawer's forced
/// CLUT, left-aligned on 0x28 at y 0x36.
#[test]
fn duel_hud_high_score_cells_start_on_0x28() {
    let hud = hud_frame(&HudInput {
        win_target: 2,
        stage_display: 1,
        high_score: 1234,
        ..Default::default()
    });
    let p = duel_hud_packets(&hud, &hud_widget_table(), &[], &Default::default());
    let digits: Vec<_> = p
        .iter()
        .filter_map(|p| match p {
            DuelHudPacket::Cell { quad, .. } if quad.clut == NUMBER_CLUT => Some(*quad),
            _ => None,
        })
        .collect();
    assert_eq!(digits.len(), 4);
    // Centred 8x8 cells: x0 = centre - 4.
    assert_eq!(digits[0].x0 + 4, 0x28);
    assert_eq!(digits[0].uv[0].0, 8);
    assert_eq!(digits[3].x0 + 4, 0x28 + 3 * 8);
    assert_eq!(digits[0].y0 + 4, HIGH_SCORE_Y);
}

/// The cabinet's own three announcer lines - retail's `FUN_8003D53C` calls
/// inside `FUN_801CF388` - each start once, on their arm's first frame: the
/// FIGHT flash (`0x38`), NEXT GAME (`0x68`'s confirm on cursor `0`) and
/// GAME OVER (`0x97`). PAY OUT starts none.
#[test]
fn the_cabinet_arms_start_their_announcer_lines_once() {
    use crate::baka_fighter_chrome::{FIGHT_FLASH_XA, GAME_OVER_XA, NEXT_GAME_XA};
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    let lines = |cab: &mut BakaCabinet, frames: usize, first: &CabinetInput| {
        let mut out = vec![cab.tick(first).xa];
        out.extend((1..frames).map(|_| cab.tick(&idle).xa));
        out.into_iter().flatten().collect::<Vec<_>>()
    };

    let mut cab = BakaCabinet::new();
    cab.state = ST_ROUND_BANNER_A;
    assert_eq!(lines(&mut cab, 0x100, &idle), vec![FIGHT_FLASH_XA]);
    assert_eq!(cab.state(), ST_DUEL);

    let mut cab = BakaCabinet::new();
    cab.state = ST_CHOICE;
    let confirm = CabinetInput {
        pad_edge: CABINET_CONFIRM,
        ..idle
    };
    assert_eq!(lines(&mut cab, 0x40, &confirm), vec![NEXT_GAME_XA]);

    let mut cab = BakaCabinet::new();
    cab.state = ST_CHOICE;
    cab.tick(&CabinetInput {
        pad_edge: CABINET_RIGHT,
        ..idle
    });
    assert!(
        lines(&mut cab, 0x40, &confirm).is_empty(),
        "PAY OUT is silent"
    );

    let mut cab = BakaCabinet::new();
    cab.state = ST_LOSE;
    assert_eq!(lines(&mut cab, 0x100, &idle), vec![GAME_OVER_XA]);
}

/// The all-clear announcer (`FUN_801D21FC`) is the five all-clear beats'
/// own: entering `0xFA` starts its first line `0x0A`, whose start raises the
/// drive word, so the second line `0x0B` waits for the next frame with the
/// drive idle; the second fade crossing the gate runs the timer out, and the closing line is the
/// ordinary-stage `0x0C` or, at displayed stage `0x0E`, the final `0x0D`.
#[test]
fn the_all_clear_beats_run_the_announcer_and_its_captions() {
    use crate::baka_fighter_chrome::{
        COUNTDOWN_ARM_XA, COUNTDOWN_FINAL_ROUND, COUNTDOWN_FINAL_XA, COUNTDOWN_LOADED_XA,
        COUNTDOWN_ROUND_XA,
    };
    let idle = CabinetInput {
        frame_step: 1,
        win_target: 2,
        ..Default::default()
    };
    for (stage, closing, caption) in [
        (3, COUNTDOWN_ROUND_XA, 0x1C),
        (COUNTDOWN_FINAL_ROUND, COUNTDOWN_FINAL_XA, 0x1D),
    ] {
        let mut cab = BakaCabinet::new();
        cab.state = ST_CLEAR_A;
        cab.stage_display = stage;
        let first = cab.tick(&idle);
        assert_eq!(first.xa, Some(COUNTDOWN_ARM_XA));
        let ids: Vec<u8> = first.widgets.iter().map(|c| c.widget).collect();
        assert_eq!(ids, vec![0x1A, caption]);
        // While the first line plays the sequence holds.
        let busy = CabinetInput {
            xa_in_flight: true,
            ..idle
        };
        assert_eq!(cab.tick(&busy).xa, None);
        assert_eq!(cab.tick(&idle).xa, Some(COUNTDOWN_LOADED_XA));
        let mut lines = Vec::new();
        for _ in 0..2000 {
            if !(ST_CLEAR_A..=ST_CLEAR_E).contains(&cab.state) {
                break;
            }
            lines.extend(cab.tick(&idle).xa);
        }
        assert_eq!(lines, vec![closing], "stage {stage}");
    }
    // Outside the all-clear beats the announcer neither speaks nor draws.
    let mut cab = BakaCabinet::new();
    cab.state = ST_DUEL;
    let f = cab.tick(&idle);
    assert!(
        f.widgets
            .iter()
            .all(|c| ![0x1A, 0x1C, 0x1D].contains(&c.widget))
    );
}

/// The `0xFB -> 0xFC` edge spawns the all-clear fighter unless the displayed
/// stage reads `0xE`; every beat past `0xFA` ends on its subtractive quad.
#[test]
fn the_all_clear_spawns_its_fighter_and_fades_under_it() {
    let idle = CabinetInput {
        frame_step: 1,
        ..Default::default()
    };
    for (stage, want) in [(12, 1), (0xE, 0)] {
        let mut cab = BakaCabinet::new();
        cab.stage_display = stage;
        cab.state = ST_CLEAR_A;
        let (mut spawns, mut levels) = (0, Vec::new());
        for _ in 0..0x800 {
            let entry = cab.state;
            let f = cab.tick(&idle);
            spawns += i32::from(f.spawn_clear_fighter);
            if f.spawn_clear_fighter {
                assert_eq!(entry, ST_CLEAR_B);
                assert_eq!(f.state, ST_CLEAR_C);
            }
            if entry == ST_CLEAR_A {
                assert_eq!(f.clear_fade, None);
            } else if (ST_CLEAR_B..=ST_CLEAR_E).contains(&entry) {
                let level = f.clear_fade.expect("the beat's quad");
                if entry != ST_CLEAR_B {
                    levels.push(level);
                }
            }
            if cab.state == ST_EXIT {
                break;
            }
        }
        assert_eq!(spawns, want, "stage {stage}");
        assert_eq!(levels.iter().copied().min(), Some(0x50));
        assert_eq!(levels.last().copied(), Some(0xFF));
    }
}
