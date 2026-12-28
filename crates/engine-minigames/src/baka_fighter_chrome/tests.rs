use super::*;

#[test]
fn a_won_round_raises_you_win_split_about_the_centre_with_its_line() {
    let mut c = BakaChrome::default();
    c.raise_result(RoundResult::Win, true);
    let f = c.step(&ChromeTick {
        pool_delta: 30 * 4,
        ..Default::default()
    });
    let words: Vec<(u8, i16, i16, i32)> = f
        .draws
        .iter()
        .map(|d| (d.widget, d.x, d.y, d.brightness))
        .collect();
    assert!(
        words.contains(&(0x08, 0xD0, 0x78, 0x7F)),
        "WIN! right of centre"
    );
    assert!(
        words.contains(&(0x07, 0x70, 0x78, 0x7F)),
        "YOU left of centre"
    );
    assert_eq!(
        f.xa,
        Some(XaCue {
            clip: 0x20,
            chan: 2,
            dur: 0x45
        })
    );
    // The line starts once; the words hold until cleared.
    let g = c.step(&ChromeTick::default());
    assert_eq!(g.xa, None);
    assert_eq!(g.draws.len(), 2);
    c.clear_result();
    assert!(c.step(&ChromeTick::default()).draws.is_empty());
}

/// The next round's banner (the cabinet's, from its round setup on) takes the
/// screen from a result still up.
#[test]
fn the_round_banner_takes_the_screen_from_the_result() {
    let mut c = BakaChrome::default();
    c.raise_result(RoundResult::Lose, true);
    c.step(&ChromeTick::default());
    assert!(!c.result_sprites().is_empty());
    let f = c.round_banner_step(0, 1);
    assert!(c.result_sprites().is_empty(), "the banner takes the centre");
    assert_eq!(f.xa, Some(round_banner_xa(1)));
}

/// A result word's level over its life, at the values retail's actor `+0x78`
/// holds under a special's rate divisor `4`: the climb, the hold, the fall,
/// the halt ahead of the 93rd draw; and slow frames saturate it at `0x1000`.
#[test]
fn a_result_word_climbs_holds_and_falls() {
    let mut life = BannerLife::default();
    let levels: Vec<u16> =
        std::iter::from_fn(|| life.step(BannerScript::Word, 4).map(|l| l.0)).collect();
    assert_eq!(levels.len(), 92);
    assert_eq!(levels[..4], [68, 136, 204, 272]);
    assert!(levels[30..71].iter().all(|&l| l == 31 * 68));
    assert_eq!(levels[71], 30 * 68);
    let mut slow = BannerLife::default();
    let mut at = |delta| slow.step(BannerScript::Word, delta).map(|l| l.0);
    let last = (0..31).filter_map(|_| at(3 * 4)).last();
    assert_eq!(last, Some(0x1000));
    let fall: Vec<u16> = (31..92).filter_map(|_| at(4)).collect();
    assert_eq!(fall.last(), Some(&2668));
    assert_eq!(at(4), None);
}

/// A secret challenger's line, at the sizes and levels retail's actor holds
/// at the arm's step `4`.
#[test]
fn the_challengers_line_shrinks_in_and_holds() {
    let mut life = BannerLife::default();
    let seen: Vec<(u16, u16)> =
        std::iter::from_fn(|| life.step(BannerScript::Phrase, 4 * 8)).collect();
    assert_eq!(seen[..3], [(2048, 3648), (4096, 3200), (4096, 2752)]);
    assert_eq!(seen[7], (4096, 512));
    assert_eq!(seen.len(), 33);
    assert!(seen[8..].iter().all(|&s| s == (4096, 512)));
}

/// "GAME OVER" climbs to `2176` in 17 ticks and stands until retired.
#[test]
fn the_game_over_word_stands_until_the_cabinet_retires_it() {
    let mut c = BakaChrome::default();
    c.spawn_banner(crate::baka_cabinet::BannerSpawn {
        id: GAME_OVER_SPRITE,
        x: 0xA0,
        y: 0x78,
        script: BannerScript::GameOver,
    });
    let tick = ChromeTick {
        pool_delta: 4,
        ..Default::default()
    };
    let mut last = ChromeFrame::default();
    for _ in 0..120 {
        last = c.step(&tick);
    }
    let [word] = last.draws[..] else {
        panic!("{:?}", last.draws);
    };
    assert_eq!(
        (word.widget, word.x, word.y, word.brightness),
        (GAME_OVER_SPRITE as u8, 0xA0, 0x78, 2176 >> 4)
    );
    c.retire_game_over();
    assert!(c.step(&tick).draws.is_empty());
}

#[test]
fn draw_and_perfect_stand_alone_at_the_centre_and_lose_splits() {
    assert_eq!(
        result_banner_spawns(RoundResult::Draw, true),
        vec![(0x0A, 0xA0, 0x78)]
    );
    assert_eq!(
        result_banner_spawns(RoundResult::Perfect, true),
        vec![(0x11, 0xA0, 0x78)]
    );
    assert_eq!(
        result_banner_spawns(RoundResult::Lose, true),
        vec![(0x09, 0xD0, 0x78), (0x07, 0x70, 0x78)]
    );
    assert_eq!(result_xa(RoundResult::Lose).chan, 3);
    assert_eq!(result_xa(RoundResult::Draw).chan, 4);
    assert_eq!(result_xa(RoundResult::Perfect).chan, 5);
}

#[test]
fn the_editor_band_is_an_unsigned_window_above_the_round_band() {
    assert!(!editor_band_open(100));
    assert!(!editor_band_open(399));
    assert!(editor_band_open(400));
    assert!(editor_band_open(499));
    assert!(!editor_band_open(500));
    // The unsigned test also rejects everything below the base.
    assert!(!editor_band_open(-1));
}

#[test]
fn outside_the_band_the_editor_retires_and_does_nothing() {
    let mut g = EditorGlobals {
        match_timer: 100,
        action: 5,
        ..Default::default()
    };
    let (mut ed, mut fi) = (EditorActor::default(), EditorActor::default());
    let t = editor_tick(&mut g, &mut ed, &mut fi, &mut [], |_| 8, |_| {});
    assert!(t.retired);
    assert_eq!((ed.flags, fi.flags), (8, 8));
    assert_eq!(g.prev_action, 0, "nothing else ran");
}

fn editor_rows() -> Vec<EditorAction> {
    vec![
        EditorAction {
            speed: 3,
            power: 7,
            keys: vec![
                EditorKey {
                    offset: [1, 2, 3],
                    frame: 2,
                },
                EditorKey {
                    offset: [4, 5, 6],
                    frame: 5,
                },
            ],
        };
        2
    ]
}

#[test]
fn a_held_frame_cursor_on_a_keyframe_loads_its_offset() {
    let mut g = EditorGlobals {
        match_timer: EDITOR_PHASE_BASE,
        frame: 5,
        prev_frame: 1,
        paused: 1,
        ..Default::default()
    };
    let mut ed = EditorActor {
        pos: [100, 200, 300],
        ..Default::default()
    };
    let mut fi = EditorActor {
        flags: 2,
        ..Default::default()
    };
    let mut rows = editor_rows();
    let t = editor_tick(&mut g, &mut ed, &mut fi, &mut rows, |_| 8, |_| {});
    assert!(!t.retired);
    assert_eq!((g.key, g.key_sel, g.has_key), (1, 1, 1));
    assert_eq!(g.offset, [4, 5, 6]);
    assert_eq!(fi.pos, [104, 205, 306]);
    assert_eq!(fi.flags & 2, 0, "the fighter shows");
    // Held still, the clip cursor follows the frame cursor.
    assert_eq!((ed.cursor, ed.rate), (5 << 4, 0));
    assert_eq!(
        t.edit,
        EditorKeyEdit::None,
        "the stubbed menu edits nothing"
    );
}

#[test]
fn the_editor_wraps_its_cursors_as_retail_tests_them() {
    let mut g = EditorGlobals {
        match_timer: EDITOR_PHASE_BASE,
        fighter: -1,
        fighter_at_entry: -1,
        frame: 7,
        paused: 1,
        ..Default::default()
    };
    let (mut ed, mut fi) = (EditorActor::default(), EditorActor::default());
    let mut rows = editor_rows();
    editor_tick(&mut g, &mut ed, &mut fi, &mut rows, |_| 8, |_| {});
    // Unsigned: -1 wraps to 0, not 0x10; and leaving the entry fighter
    // re-enters the editor.
    assert_eq!(g.fighter, 0);
    assert_eq!(g.match_timer, EDITOR_REENTRY_PHASE);
    // `frame >= count - 1` resets the frame cursor.
    assert_eq!(g.frame, 0);
}

#[test]
fn a_menu_edit_of_the_mode_flag_installs_or_removes_the_key() {
    let mut g = EditorGlobals {
        match_timer: EDITOR_PHASE_BASE,
        frame: 2,
        prev_frame: 2,
        paused: 1,
        has_key: 1,
        ..Default::default()
    };
    let (mut ed, mut fi) = (EditorActor::default(), EditorActor::default());
    let mut rows = editor_rows();
    let t = editor_tick(
        &mut g,
        &mut ed,
        &mut fi,
        &mut rows,
        |_| 8,
        |g| g.has_key = 0,
    );
    assert_eq!(t.edit, EditorKeyEdit::Remove);
    assert_eq!(rows[0].keys.len(), 1);
    assert_eq!(rows[0].keys[0].frame, 5);
}

#[test]
fn impact_pair_mirrors_by_slot_and_lifts_by_the_special_latch() {
    let a = impact_effect_pair(0, (100, 20, 300), (5, 6, 7), true, false);
    assert_eq!(a[0].pos, (105, 26, 307 - IMPACT_Z_LIFT));
    assert_eq!(a[0].rot, (0, 0, 0));
    assert_eq!(a[0].template, IMPACT_TEMPLATE_A[0]);
    assert_eq!(a[1].rot, (0, IMPACT_YAW[0], 0));
    assert_eq!(a[1].template, IMPACT_TEMPLATE_B[0]);

    // A clear facing flag subtracts the keyframe X instead.
    let b = impact_effect_pair(1, (100, 20, 300), (5, 6, 7), false, true);
    assert_eq!(b[0].pos, (95, 26, 307));
    assert_eq!(b[1].rot, (0, IMPACT_YAW[1], 0));
    assert_eq!(IMPACT_YAW[0], -IMPACT_YAW[1]);
}

#[test]
fn impact_keyframe_index_honours_the_reset_argument() {
    assert_eq!(impact_keyframe_index(4, false), 4);
    assert_eq!(impact_keyframe_index(4, true), 0);
}

#[test]
fn sprite_blit_biases_the_source_rect_off_the_table_entry() {
    let c = sprite_blit(0, [0x40, 0x10]).unwrap();
    assert_eq!(c.src_x, 0x10 + BLIT_SRC_X_BASE);
    assert_eq!(c.src_y, 0x10 + BLIT_SRC_Y_BASE);
    assert_eq!(c.size, (6, 0x18));
    // The destination is fixed, not table-driven.
    assert_eq!((c.dst_x, c.dst_y), (0x340, BLIT_DST_Y));
    // Only mode 0 is a defined call.
    assert!(sprite_blit(1, [0x40, 0x10]).is_none());
}

#[test]
fn an_empty_live_mask_retires_the_afterimage() {
    let f = afterimage_pass(0, 0, 1, 0, 1, 1);
    assert!(f.retire);
    assert!(f.passes.is_empty());
}

#[test]
fn afterimage_ghosts_lag_three_frames_each_and_darken() {
    // Both bits live, one frame past the spawn: step 8 at n = 1 advances
    // 16 (one whole frame); the ghosts sit 3 and 6 frames behind it and
    // both are still before the clip start.
    let f = afterimage_pass(0b11, 0, 1, 8, 1, 30);
    assert_eq!(f.cursor, 16);
    assert_eq!(f.passes[0].cursor, 16 - 0x30);
    assert_eq!(f.passes[1].cursor, 16 - 0x60);
    assert_eq!(f.passes[0].cue, AFTERIMAGE_CUE_START);
    assert_eq!(f.passes[1].cue, AFTERIMAGE_CUE_START + AFTERIMAGE_CUE_STEP);
    assert!(f.passes.iter().all(|p| !p.drawn && !p.expired));
    assert_eq!(f.drawn(), 0, "nothing for the frame's price");
}

#[test]
fn afterimage_ghosts_expire_on_the_clip_end() {
    // Cursor far past a one-frame clip: both expire, mask clears.
    let f = afterimage_pass(0b11, 0x400, 0, 0, 1, 1);
    assert!(f.passes.iter().all(|p| p.expired && !p.drawn));
    assert_eq!(f.live_mask, 0);
    assert_eq!(f.cursor, 0x400);
    // Inside the clip a ghost draws.
    let f = afterimage_pass(0b01, 0x100, 0, 0, 1, 0x40);
    assert!(f.passes[0].drawn);
    assert_eq!((f.live_mask, f.drawn()), (0b01, 1));
}

#[test]
fn afterimage_spawn_halves_the_special_speed() {
    // `speed * 4 >> 3`, rounded toward zero.
    assert_eq!(AfterimageActor::spawn(1, 13).step, 6);
    assert_eq!(AfterimageActor::spawn(0, -3).step, -1);
    let mut a = AfterimageActor::spawn(0, 8);
    assert_eq!((a.live_mask, a.cursor, a.step), (3, 0, 4));
    // n = 1: the pass doubles the step, so the ghost clip runs at the
    // pre-special rate while the fighter plays at half.
    a.tick(1, Some((1, 30)));
    assert_eq!(a.cursor, 8);
}

#[test]
fn cameo_walks_in_turns_poses_and_walks_out() {
    let p = cameo_pose(0).unwrap();
    assert_eq!(
        (p.x, p.yaw, p.clip, p.blit_index),
        (0x100, 0x400, CAMEO_CLIP_WALK, 0)
    );
    assert_eq!((p.y, p.z), (CAMEO_Y, CAMEO_Z));
    assert_eq!(cameo_pose(0x10).unwrap().x, 0x80);
    let p = cameo_pose(0x30).unwrap();
    assert_eq!((p.x, p.yaw), (0, 0x200));
    let p = cameo_pose(0x40).unwrap();
    assert_eq!(
        (p.yaw, p.clip, p.hold_last_frame, p.blit_index),
        (0, CAMEO_CLIP_POSE, true, 1)
    );
    let p = cameo_pose(0xA0).unwrap();
    assert_eq!(
        (p.yaw, p.clip, p.hold_last_frame),
        (0x200, CAMEO_CLIP_WALK, false)
    );
    let p = cameo_pose(0xC0).unwrap();
    assert_eq!(
        (p.x, p.yaw, p.blit_index, p.retire),
        (-0x80, 0x400, 1, false)
    );
    assert!(cameo_pose(CAMEO_RETIRE_PHASE).unwrap().retire);
    assert!(cameo_pose(-1).is_none());
    assert!(cameo_spawns(0x10) && cameo_spawns(0x110) && !cameo_spawns(0x40));
}

#[test]
fn intro_fires_each_announcer_line_once() {
    let mut st = IntroTitle::default();
    let mut lines = Vec::new();
    for t in 0..200 {
        if let Some(c) = st.frame(t).xa {
            lines.push((c.clip, c.chan, c.dur));
        }
    }
    assert_eq!(lines, vec![(0x20, 0x0E, 0x3F), (0x20, 0x0F, 0x76)]);
    assert_eq!(st.announced, 2);
}

#[test]
fn intro_logo_brightness_ramps_then_holds() {
    let mut st = IntroTitle::default();
    assert!(st.frame(29).draws.is_empty());
    let f = st.frame(30);
    assert_eq!(f.draws[0].brightness, 0);
    let mut st = IntroTitle::default();
    assert_eq!(st.frame(40).draws[0].brightness, 80);
    let mut st = IntroTitle::default();
    // The multiplier clamps at 0x10 once t - 30 reaches 0x11.
    assert_eq!(st.frame(60).draws[0].brightness, 0x80);
    let mut st = IntroTitle::default();
    assert_eq!(st.frame(99).draws[0].brightness, 0x80);
}

#[test]
fn intro_subtitle_shrinks_and_flashes_the_clut() {
    let mut st = IntroTitle::default();
    let f = st.frame(100);
    assert_eq!(f.banner_clut, Some(BANNER_CLUT_FLASH));
    assert_eq!(f.tint, Some(ScreenTint { colour: 0xFF }));
    assert_eq!(f.tint.unwrap().rgb(), [0xFF, 0, 0], "a red flash");
    let sub = f.draws.iter().find(|d| d.widget == 0x22).unwrap();
    assert_eq!(sub.size, (0x10 << 11) + 0x1000);
    let mut st = IntroTitle::default();
    let f = st.frame(116);
    assert_eq!(f.banner_clut, Some(BANNER_CLUT_IDLE));
    let sub = f.draws.iter().find(|d| d.widget == 0x22).unwrap();
    assert_eq!(sub.size, 0x1000);
    assert!(f.tint.is_none());
}

#[test]
fn intro_caption_ramp_walks_four_cells() {
    let cell = |t: i32| {
        let f = IntroTitle { announced: 2 }.frame(t);
        f.draws
            .iter()
            .find(|d| (0x24..=0x27).contains(&d.widget))
            .map(|d| d.widget)
    };
    assert_eq!(cell(140), None);
    assert_eq!(cell(147), Some(0x24));
    assert_eq!(cell(152), Some(0x25));
    assert_eq!(cell(156), Some(0x26));
    assert_eq!(cell(160), Some(0x27));
    assert_eq!(cell(164), None);
}

#[test]
fn intro_tint_fades_white_to_black_over_64_frames() {
    let g = |t: i32| {
        let [r, g, b] = IntroTitle { announced: 2 }.frame(t).tint.unwrap().rgb();
        assert!(r == g && g == b);
        r
    };
    assert_eq!(g(140), 0xFF);
    assert_eq!(g(150), 0xFF - 40);
    assert_eq!(g(204), 0x00);
    assert_eq!(g(400), 0x00);
}

#[test]
fn banner_voice_channel_is_the_round_index() {
    let f = round_banner_frame(0, 2);
    assert_eq!(
        f.xa,
        Some(XaCue {
            clip: 0x1F,
            chan: 2,
            dur: 0x48
        })
    );
    assert!(round_banner_frame(1, 2).xa.is_none());
}

#[test]
fn banner_converges_then_parts() {
    // Slide in: the offset walks 0xB4 -> 0 in 6px steps.
    assert_eq!(round_banner_frame(0, 0).draws[0].x, 0xB4 + 0x90);
    assert_eq!(round_banner_frame(29, 0).draws[0].x, 0xB4 - 29 * 6 + 0x90);
    // Joined pose: level ramps 0x80 -> 0xFF over 30 frames.
    assert_eq!(round_banner_frame(30, 0).draws[0].brightness, 0x80);
    assert_eq!(round_banner_frame(60, 0).draws[0].brightness, 0xFF);
    // Held at the clamp until the part starts.
    assert_eq!(round_banner_frame(89, 0).draws[0].brightness, 0xFF);
    // Parting: level falls from 0xC8, halved for the parted pose.
    assert_eq!(round_banner_frame(90, 0).draws[0].brightness, 0xC8 / 2);
}

#[test]
fn banner_digit_is_round_plus_one() {
    let f = round_banner_frame(0, 3);
    let g = f.draws.iter().find(|d| d.widget == GLYPH_WIDGET).unwrap();
    assert_eq!(g.glyph, Some(4));
    assert_eq!(glyph_u(4), 96);
}

#[test]
fn banner_blends_while_parted() {
    assert!(round_banner_semi(0));
    assert!(!round_banner_semi(30));
    assert!(!round_banner_semi(89));
    assert!(round_banner_semi(90));
    for t in [0, 30, 89, 90] {
        let f = round_banner_frame(t, 0);
        assert!(f.draws.iter().all(|d| d.opaque != round_banner_semi(t)));
    }
}

#[test]
fn countdown_walks_its_four_states() {
    let mut st = Countdown::default();
    let f = countdown_frame(&mut st, 1, false, 0, 0, 0);
    // The first line raises the drive word, so the second waits for it.
    assert_eq!(st.state, 1);
    assert_eq!(f.xa.unwrap().chan, 0x0A);
    assert!(countdown_frame(&mut st, 1, true, 0, 0, 0).xa.is_none());
    assert_eq!(st.state, 1);
    let f = countdown_frame(&mut st, 1, false, 0, 0, 0);
    assert_eq!(st.state, 2);
    assert_eq!(f.xa.unwrap().chan, 0x0B);
    assert_eq!(st.timer, COUNTDOWN_TIMER);
    // Below the fade gate nothing decays.
    countdown_frame(&mut st, 4, false, 0x10, 0, 0);
    assert_eq!(st.timer, COUNTDOWN_TIMER);
    for _ in 0..8 {
        countdown_frame(&mut st, 4, false, 0x11, 0, 0);
    }
    // Eight ticks land the timer exactly on zero - the transition needs
    // the ninth, because retail tests the post-decrement value for `< 0`.
    assert_eq!(st.timer, 0);
    assert_eq!(st.state, 2);
    countdown_frame(&mut st, 4, false, 0x11, 0, 0);
    assert_eq!(st.timer, 0);
    assert_eq!(st.state, 3);
}

#[test]
fn countdown_final_round_swaps_line_and_widget() {
    let mut st = Countdown { state: 2, timer: 1 };
    let f = countdown_frame(&mut st, 4, false, 0x20, 0, COUNTDOWN_FINAL_ROUND);
    assert_eq!(f.xa.unwrap().chan, 0x0D);
    assert!(f.draws.iter().any(|d| d.widget == 0x1D));
    let mut st = Countdown { state: 2, timer: 1 };
    let f = countdown_frame(&mut st, 4, false, 0x20, 0, 0);
    assert_eq!(f.xa.unwrap().chan, 0x0C);
    assert!(f.draws.iter().any(|d| d.widget == 0x1C));
}

#[test]
fn countdown_loading_freezes_the_sequence_but_still_draws() {
    let mut st = Countdown::default();
    let f = countdown_frame(&mut st, 4, true, 0x40, 0x40, 0);
    assert_eq!(st.state, 1);
    assert_eq!(f.draws.len(), 2);
    assert_eq!(f.draws[0].brightness, 0x20);
}

#[test]
fn actor_draw_conditions_the_fade_level() {
    let a = ChromeActor {
        x: 10,
        y: 20,
        id: 7,
        size: 0x800,
        fade: 0x100,
    };
    let d = chrome_actor_draw(&a, 0, 0).draw.unwrap();
    assert_eq!(d.brightness, 0x10);
    assert_eq!(d.size, 0x800);
    // Above 0x4000 the level is discarded, not clamped.
    let a = ChromeActor { fade: 0x4001, ..a };
    assert_eq!(chrome_actor_draw(&a, 0, 0).draw.unwrap().brightness, 0);
    // Saturation at 0xFF.
    let a = ChromeActor { fade: 0x4000, ..a };
    assert_eq!(chrome_actor_draw(&a, 0, 0).draw.unwrap().brightness, 0xFF);
}

#[test]
fn actor_draw_modes() {
    let a = ChromeActor {
        x: 1,
        y: 2,
        id: 3,
        size: 0x1000,
        fade: 0x800,
    };
    assert!(!chrome_actor_draw(&a, 0, 1).retire);
    assert!(chrome_actor_draw(&a, 1, 1).retire);
    assert!(!chrome_actor_draw(&a, 1, 0).retire);
    let g = chrome_actor_draw(&a, 2, 0).draw.unwrap();
    assert_eq!(g.widget, GLYPH_WIDGET);
    assert_eq!(g.glyph, Some(3));
    assert_eq!(g.size, 0x1000);
    assert!(chrome_actor_draw(&a, 3, 0).draw.is_none());
}

#[test]
fn anim_slots_reuse_then_append_then_saturate() {
    let mut keys = Vec::new();
    let a = anim_slot_install(&mut keys, 0x30);
    assert_eq!((a.slot, a.reused, a.count), (0, false, 1));
    let b = anim_slot_install(&mut keys, 0x3F);
    // 0x3F >> 4 == 3 == 0x30 >> 4, so it lands back in slot 0.
    assert_eq!((b.slot, b.reused, b.count), (0, true, 1));
    // Key 3 is already resident, so seven fresh keys fill the table.
    for k in 4..11 {
        anim_slot_install(&mut keys, k * 0x10);
    }
    assert_eq!(keys.len(), 8);
    assert!(anim_slot_install(&mut keys, 0x900).full);
    assert_eq!(keys.len(), 8);
}

#[test]
fn anim_slot_delete_compacts_and_reports_the_index() {
    let mut keys = Vec::new();
    for k in 0..4 {
        anim_slot_install(&mut keys, k * 0x10);
    }
    assert_eq!(keys, vec![0, 1, 2, 3]);

    // A miss changes nothing and reports `-1` (here: `None`).
    let miss = anim_slot_delete(&mut keys, 0x90);
    assert_eq!(miss.slot, None);
    assert_eq!(miss.count, 4);
    assert_eq!(keys, vec![0, 1, 2, 3]);

    // The query takes the same `>> 4` the installer used, so 0x1F finds
    // the slot 0x10 installed.
    let hit = anim_slot_delete(&mut keys, 0x1F);
    assert_eq!(hit.slot, Some(1));
    assert_eq!(hit.count, 3);
    // Everything above the hole moved down one place.
    assert_eq!(keys, vec![0, 2, 3]);

    // Deleting the last live slot needs no move at all.
    let tail = anim_slot_delete(&mut keys, 0x30);
    assert_eq!((tail.slot, tail.count), (Some(2), 2));
    assert_eq!(keys, vec![0, 2]);
}

#[test]
fn anim_slot_key_truncates_toward_zero_on_both_sides() {
    // The `+0xF` bias is what makes the arithmetic shift truncate toward
    // zero instead of toward negative infinity.
    assert_eq!(anim_slot_key(0x1F), 1);
    assert_eq!(anim_slot_key(-0x1F), -1);
    assert_eq!(anim_slot_key(-0x20), -2);
    assert_eq!(anim_slot_key(-1), 0);
}

#[test]
fn the_runner_drives_the_banner_timeline() {
    let mut c = BakaChrome::default();
    assert!(!c.busy());
    let f = c.round_banner_step(0, 0);
    assert!(c.busy());

    // Clock 0 fires the banner's announce line and draws the banner's four
    // quads - and nothing of the all-clear announcer, which is the
    // cabinet's (`0xFA..0xFE`), not the banner's.
    assert_eq!(f.xa, Some(round_banner_xa(0)));
    assert_eq!(f.draws.len(), 4);
    assert!(
        f.draws
            .iter()
            .all(|d| ![0x1A, 0x1C, 0x1D].contains(&d.widget))
    );
    // Later clocks draw without restarting the line.
    assert_eq!(c.round_banner_step(1, 0).xa, None);
}

#[test]
fn the_banner_runs_only_on_the_frames_the_cabinet_draws_it() {
    let mut c = BakaChrome::default();
    let tick = ChromeTick::default();
    c.step(&tick);
    c.round_banner_step(0, 0);
    assert!(c.busy());
    let f = c.step(&tick);
    assert!(!c.busy(), "no banner arm ran this frame");
    assert!(
        f.draws.is_empty(),
        "`FUN_801D5C7C` spawns nothing: with no banner arm, nothing stays up"
    );
}

#[test]
fn the_intro_card_runs_only_while_armed() {
    let mut plain = BakaChrome::default();
    let tick = ChromeTick::default();
    assert!(plain.step(&tick).draws.is_empty());

    let mut c = BakaChrome::with_intro();
    assert!(c.busy());
    // The card is silent before its first range opens.
    assert!(c.step(&tick).draws.is_empty());
    for _ in 0..INTRO_LOGO_IN {
        c.step(&tick);
    }
    assert!(!c.step(&tick).draws.is_empty());
    for _ in 0..INTRO_END {
        c.step(&tick);
    }
    assert!(!c.busy());
}

#[test]
fn glyph_u_wraps_like_the_byte_store() {
    assert_eq!(glyph_u(0), 0);
    assert_eq!(glyph_u(1), 24);
    assert_eq!(glyph_u(10), 240);
    assert_eq!(glyph_u(11), 8);
}

/// A disc whose WIN cell holds the whole phrase spawns it alone, centred.
#[test]
fn a_whole_phrase_result_stands_alone() {
    for (r, id) in [
        (RoundResult::Win, RESULT_WIN_SPRITE),
        (RoundResult::Lose, RESULT_LOSE_SPRITE),
    ] {
        assert_eq!(result_banner_spawns(r, false), vec![(id, 0xA0, 0x78)]);
    }
}
