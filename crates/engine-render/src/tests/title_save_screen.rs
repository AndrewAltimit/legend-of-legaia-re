use super::*;
use legaia_engine_ui::BattleChromeRects;
use legaia_engine_ui::NOW_CHECKING_PANEL_POS;
use legaia_engine_ui::NOW_CHECKING_PANEL_SIZE;
use legaia_engine_ui::SAVE_SELECT_CURSOR_POS;
use legaia_engine_ui::SAVE_SELECT_SLOT_PITCH_Y;
use legaia_engine_ui::SAVE_SELECT_SLOT1_POS;
use legaia_engine_ui::SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE;
use legaia_engine_ui::SAVE_SELECT_TITLE_COLOR;
use legaia_engine_ui::SLOT_GRID_ORIGIN;
use legaia_engine_ui::SLOT_GRID_PITCH_X;
use legaia_engine_ui::SLOT_GRID_PITCH_Y;
use legaia_engine_ui::SLOT_GRID_ROW_STAGGER_X;
use legaia_engine_ui::SLOT_INFO_CAPTION_CENTER_X;
use legaia_engine_ui::SLOT_INFO_PANEL_PARKED_Y;
use legaia_engine_ui::SLOT_INFO_PANEL_SIZE;
use legaia_engine_ui::SaveMenuAtlasRects;
use legaia_engine_ui::SaveSelectRow;
use legaia_engine_ui::SlotGridCell;
use legaia_engine_ui::SlotInfoMember;
use legaia_engine_ui::SlotInfoView;
use legaia_engine_ui::card_banner_text_draws_for;
use legaia_engine_ui::dialog_advance_hand_sprite;
use legaia_engine_ui::dialog_option_hand_sprite;
use legaia_engine_ui::dialog_window_chrome_draws_for;
use legaia_engine_ui::menu_window_chrome_draws_for;
use legaia_engine_ui::now_checking_panel_draws_for;
use legaia_engine_ui::save_select_chrome_draws_for;
use legaia_engine_ui::save_select_cursor_draw_for;
use legaia_engine_ui::save_select_draws_for;
use legaia_engine_ui::scale_stage_text_draws;
use legaia_engine_ui::slot_info_caption_draws_for;
use legaia_engine_ui::slot_info_caption_sprites_for;
use legaia_engine_ui::slot_info_panel_draws_for;
use legaia_engine_ui::slot_info_panel_text_draws_for;
use legaia_engine_ui::slot_preview_grid_draws_at;
use legaia_engine_ui::title_draws_for;

#[test]
fn title_phase_2_renders_three_rows() {
    let font = legaia_font::synthetic_for_tests();
    let draws = title_draws_for(&font, 2, 0, true, true, false, (96, 100));
    // At least three rows (NEW GAME / CONTINUE / OPTIONS) plus a cursor.
    assert!(!draws.is_empty());
}

#[test]
fn title_phase_1_blink_off_is_empty() {
    let font = legaia_font::synthetic_for_tests();
    let draws = title_draws_for(&font, 1, 0, true, false, false, (96, 100));
    // blink off → no glyphs.
    assert!(draws.is_empty());
}

#[test]
fn title_continue_dimmed_when_disabled() {
    let font = legaia_font::synthetic_for_tests();
    let draws = title_draws_for(&font, 2, 0, false, true, false, (96, 100));
    // dim color is [0.45,0.45,0.45]; gold is [1.0,0.85,0.3]; white is [1,1,1].
    let any_dim = draws.iter().any(|d| d.color[0] < 0.5 && d.color[3] >= 0.99);
    assert!(any_dim);
}

#[test]
fn title_phase_1_press_start_suppressed_with_atlas() {
    let font = legaia_font::synthetic_for_tests();
    // Without atlas: blink_on emits the font-rendered "PRESS START".
    let without = title_draws_for(&font, 1, 0, true, true, false, (96, 100));
    assert!(
        !without.is_empty(),
        "phase 1 with blink should emit text when no atlas"
    );
    // With atlas: the title TIM's "PRESS START BUTTON" band covers
    // it, so the font overlay stays empty.
    let with_atlas = title_draws_for(&font, 1, 0, true, true, true, (96, 100));
    assert!(
        with_atlas.is_empty(),
        "phase 1 must not emit font text when title atlas is uploaded"
    );
}

#[test]
fn save_select_renders_with_present_and_empty_rows() {
    let font = legaia_font::synthetic_for_tests();
    let rows = [
        SaveSelectRow {
            label: "Slot 1",
            present: true,
            party_lv: 12,
            play_time_seconds: 3 * 3600 + 5 * 60 + 7,
            money: 4500,
            location: "Town01",
        },
        SaveSelectRow {
            label: "Slot 2",
            present: false,
            party_lv: 0,
            play_time_seconds: 0,
            money: 0,
            location: "",
        },
    ];
    let draws = save_select_draws_for(&font, "LOAD", &rows, 0, None, (0, 0), 1, true);
    assert!(!draws.is_empty());
}

/// Each char of the title word ("Load") must be emitted at the
/// retail-pinned dst position (stage `(35, 13)` for L; subsequent
/// glyphs advance by `width + INTER_GLYPH_PAD` per the dialog-font
/// widths CSV) and tinted with `SAVE_SELECT_TITLE_COLOR`, NOT pure
/// white. Retail-pinned at sstate9 - see `SAVE_SELECT_TITLE_POS` /
/// `SAVE_SELECT_TITLE_COLOR` doc comments. Regression-guard so a
/// future "tidy up the centering math" patch can't silently revert
/// the byte-equal alignment.
#[test]
fn save_select_title_uses_retail_pinned_pos_and_color() {
    // `synthetic_for_tests` widths are not retail's, but the layout
    // pen advances by `widths[c] + INTER_GLYPH_PAD` regardless of
    // backing font - the property under test is that the FIRST
    // glyph is placed at the centred title pos in stage pixels and
    // every title glyph carries SAVE_SELECT_TITLE_COLOR. That's
    // what makes the engine port byte-equal to retail's 4-sprite
    // emit at stage (35,13)/(42,13)/(48,13)/(55,13).
    let font = legaia_font::synthetic_for_tests();
    let rows: [SaveSelectRow<'_>; 0] = [];
    let stage_origin = (0, 0);
    let stage_scale = 1u32;
    let draws = save_select_draws_for(
        &font,
        "Load",
        &rows,
        0,
        None,
        stage_origin,
        stage_scale,
        false,
    );
    // First glyph dst must equal the centred title pos (1:1 stage).
    assert!(!draws.is_empty(), "title must emit at least one glyph");
    let first = &draws[0];
    // The word centres on the tab (`FUN_801E3EE0`), so the pin is the
    // retail font's; the synthetic font centres by its own widths.
    assert_eq!(
        (first.dst.0, first.dst.1),
        legaia_engine_ui::save_select_title_pos(&font, "Load"),
        "first title glyph must start at the centred stage pos"
    );
    // First four draws are the title glyphs; assert all share the
    // retail tint (no white / gold sneaking in).
    for (i, d) in draws.iter().take(4).enumerate() {
        assert_eq!(
            d.color, SAVE_SELECT_TITLE_COLOR,
            "title glyph {i} must use SAVE_SELECT_TITLE_COLOR (retail tint)"
        );
    }
    // Sanity: the title tint is the dialog-font CLUT row 13 bright
    // text entry (206, 206, 206) at VRAM (208, 510). Locked in
    // hex/float so the constant can't drift to "true white".
    assert_eq!(
        SAVE_SELECT_TITLE_COLOR,
        [206.0 / 255.0, 206.0 / 255.0, 206.0 / 255.0, 1.0]
    );
}

#[test]
fn save_select_with_confirm_prompt() {
    let font = legaia_font::synthetic_for_tests();
    let rows = [SaveSelectRow {
        label: "Slot 1",
        present: true,
        party_lv: 1,
        play_time_seconds: 0,
        money: 0,
        location: "T",
    }];
    let draws = save_select_draws_for(
        &font,
        "LOAD",
        &rows,
        0,
        Some(("Load this slot?", 0)),
        (0, 0),
        1,
        true,
    );
    assert!(!draws.is_empty());
}

/// Helper: build a [`SaveMenuAtlasRects`] populated with the
/// byte-pinned retail tile coords. The unit tests use these to
/// verify the 9-slice composition math (the menu-overlay tests reuse
/// it for the status-page icon sprites).
pub(super) fn pinned_save_menu_rects() -> SaveMenuAtlasRects {
    SaveMenuAtlasRects {
        class0_dark: None,
        panel_tl: (160, 0, 4, 4),
        panel_tr: (188, 0, 4, 4),
        panel_bl: (160, 28, 4, 4),
        panel_br: (188, 28, 4, 4),
        panel_top: (164, 0, 24, 4),
        panel_bot: (164, 28, 24, 4),
        panel_left: (160, 4, 4, 21),
        panel_right: (188, 4, 4, 21),
        slot1: (33, 97, 45, 15),
        slot2: (33, 113, 45, 15),
        cursor: (152, 64, 16, 16),
        panel_interior: (128, 0, 32, 29),
        panel_filigree: (0, 200, 32, 29),
        label_lv: (40, 232, 16, 10),
        label_hp: (60, 232, 16, 10),
        label_mp: (80, 232, 16, 10),
        icon_money: (110, 216, 12, 12),
        label_time: (124, 216, 24, 10),
        label_coin: (150, 216, 24, 10),
        label_max_hp: (190, 216, 20, 10),
        label_max_mp: (212, 216, 20, 10),
        gauge_cap: (40, 200, 24, 16),
        gauge_trough: (66, 200, 56, 16),
        gauge_short: 0,
        gauge_box: (124, 200, 16, 16),
        gauge_tip: (142, 200, 8, 16),
        gauge_digits: (152, 200, 60, 6),
        gauge_100: (214, 200, 16, 6),
        gauge_fill: (232, 200, 2, 6),
        dialog_fill: (240, 200, 4, 32),
        icon_weapon: (40, 216, 12, 12),
        icon_helmet: (54, 216, 12, 12),
        icon_armor: (68, 216, 12, 12),
        icon_boot: (82, 216, 12, 12),
        icon_goods: (96, 216, 12, 12),
        icon_worn: (176, 216, 12, 12),
        pager_left: (104, 232, 16, 16),
        pager_right: (124, 232, 16, 16),
        tab_cap_l: (144, 232, 8, 20),
        tab_body: (154, 232, 16, 20),
        tab_cap_r: (172, 232, 8, 20),
        atr_icons: [(184, 232, 28, 12), (212, 232, 28, 12), (184, 244, 28, 12)],
        load_empty_frame: Some((200, 64, 32, 32)),
        load_used_frame: Some((0, 80, 32, 32)),
        save_icons: std::array::from_fn(|t| match t {
            0..=2 => Some((200 + 16 * t as u32, 96, 16, 16)),
            _ => None,
        }),
        // The battle screen's own cells, at their baked atlas seats
        // (`save_menu_atlas::ATLAS_RECT_BATTLE_*` / `_HUD_DIGITS`).
        battle: Some(BattleChromeRects {
            panel_bg: (0, 0, 102, 48),
            plate_cap_l: (208, 0, 8, 20),
            plate_body: (192, 0, 16, 20),
            plate_cap_r: (216, 0, 8, 20),
            separator: (96, 64, 8, 16),
            digits: Some((0, 244, 80, 12)),
            // `save_menu_atlas::atlas_rect_hud_digits_ink`: tier 7 at its
            // seat, the other nine three to a row below the 256-row plane.
            ink_digits: Some(std::array::from_fn(|s| {
                if s == 7 {
                    return (0, 244, 80, 12);
                }
                let i = if s > 7 { s - 1 } else { s } as u32;
                ((i % 3) * 80, 256 + (i / 3) * 12, 80, 12)
            })),
            cross_out: None,
            rot_stamp: None,
            curse_plate: None,
        }),
    }
}

#[test]
fn save_select_sprite_cursor_anchors_to_active_pill() {
    let rects = pinned_save_menu_rects();
    // Cursor for SLOT 1 at stage_scale=2, origin=(0, 0).
    let draw_row0 = save_select_cursor_draw_for(&rects, 0, (0, 0), 2);
    // src must be the byte-pinned (152, 64, 16, 16) sprite.
    assert_eq!(draw_row0.src, (152, 64, 16, 16));
    // dst.x = SAVE_SELECT_CURSOR_POS.x = 114, ×scale=2 → 228.
    assert_eq!(draw_row0.dst.0, SAVE_SELECT_CURSOR_POS.0 * 2);
    // dst.y = SAVE_SELECT_CURSOR_POS.y = 100, ×scale=2 → 200.
    assert_eq!(draw_row0.dst.1, SAVE_SELECT_CURSOR_POS.1 * 2);
    // dst size = src size × scale = 32x32.
    assert_eq!((draw_row0.dst.2, draw_row0.dst.3), (32, 32));

    // Cursor for SLOT 2 must shift down by SLOT_PITCH_Y × scale = 34.
    let draw_row1 = save_select_cursor_draw_for(&rects, 1, (0, 0), 2);
    assert_eq!(
        draw_row1.dst.1 - draw_row0.dst.1,
        SAVE_SELECT_SLOT_PITCH_Y * 2
    );
}

#[test]
fn save_select_chrome_emits_9slice_panel_and_pills() {
    let rects = pinned_save_menu_rects();
    let draws = save_select_chrome_draws_for(&rects, &[0, 1], SAVE_SELECT_SLOT1_POS, (10, 20), 2);
    // 3 interior tiles + 14 border tiles + 2 pills = 19.
    // (Interior: 2 full 32-wide + 1 17-wide remainder for the 81-
    //  wide panel.) Border: 4 corners + 3 top + 3 bottom + 1 top-rem
    // + 1 bot-rem + 1 left + 1 right = 14.
    assert_eq!(draws.len(), 19);
    let origin = (10, 20);
    // Interior tile #1 at stage (6, 4), sized 32x29. Screen scale=2:
    // dst = (10 + 6*2, 20 + 4*2, 32*2, 29*2) = (22, 28, 64, 58).
    assert_eq!(draws[0].dst, (22, 28, 64, 58));
    assert_eq!(draws[0].src, (128, 0, 32, 29));
    // Interior tile #3 (remainder) at stage (70, 4), sized 17x29.
    // Src width narrowed to 17 to match retail's quad sampling.
    assert_eq!(draws[2].src, (128, 0, 17, 29));
    // Top-left corner draws AFTER interior (idx 3), at stage (6, 4):
    assert_eq!(draws[3].dst, (22, 28, 8, 8));
    assert_eq!(draws[3].src, (160, 0, 4, 4));
    // Top-right corner draws after (idx 4):
    assert_eq!(draws[4].dst, (176, 28, 8, 8));
    assert_eq!(draws[4].src, (188, 0, 4, 4));
    // The 1-pixel remainder tile must use a 1-wide src rect at
    // (164, 0, 1, 4) - verifies the remainder slicing logic.
    let has_remainder = draws.iter().any(|d| d.src == (164, 0, 1, 4));
    assert!(
        has_remainder,
        "9-slice composition must include the 1-pixel top remainder tile"
    );
    // Left edge at stage (6, 4 + 4) = (6, 8), 4x21.
    // dst = (10 + 6*2, 20 + 8*2, 4*2, 21*2) = (22, 36, 8, 42).
    let left_edge = draws.iter().find(|d| d.src == (160, 4, 4, 21)).unwrap();
    assert_eq!(left_edge.dst, (22, 36, 8, 42));
    // Slot pills sit at SAVE_SELECT_SLOT1_POS = (137, 97) with
    // SAVE_SELECT_SLOT_PITCH_Y = 16 between rows; scale=2 origin (10, 20).
    let slot1 = draws.iter().find(|d| d.src == (33, 97, 45, 15)).unwrap();
    assert_eq!(slot1.dst.0, 10 + SAVE_SELECT_SLOT1_POS.0 * 2);
    assert_eq!(slot1.dst.1, 20 + SAVE_SELECT_SLOT1_POS.1 * 2);
    assert_eq!((slot1.dst.2, slot1.dst.3), (90, 30));
    let slot2 = draws.iter().find(|d| d.src == (33, 113, 45, 15)).unwrap();
    assert_eq!(slot2.dst.0, slot1.dst.0);
    assert_eq!(slot2.dst.1 - slot1.dst.1, SAVE_SELECT_SLOT_PITCH_Y * 2);
    // All draws use white (no gold tint - CLUT row 2 has the
    // gold gradient baked in).
    for d in &draws {
        assert_eq!(d.color, [1.0, 1.0, 1.0, 1.0]);
    }
    // origin must not get scaled out from under us when scale=2.
    for d in &draws {
        assert!(d.dst.0 >= origin.0);
        assert!(d.dst.1 >= origin.1);
    }
}

#[test]
fn save_select_chrome_zero_slots_emits_panel_only() {
    let rects = pinned_save_menu_rects();
    let draws = save_select_chrome_draws_for(&rects, &[], SAVE_SELECT_SLOT1_POS, (0, 0), 1);
    // 3 interior + 14 border = 17 panel tiles, no pills.
    assert_eq!(draws.len(), 17);
}

#[test]
fn save_select_chrome_selected_pill_only_draws_one_pill_at_natural_row() {
    // Retail's NowChecking + SlotPreview phases hide every pill
    // except the one the user picked, but the selected pill stays
    // pinned to its natural row position. `pills = &[1]` must emit
    // SLOT 2's sprite (at SLOT_PITCH_Y * 1 below SLOT 1) and no
    // SLOT 1 sprite.
    let rects = pinned_save_menu_rects();
    let draws = save_select_chrome_draws_for(&rects, &[1], SAVE_SELECT_SLOT1_POS, (0, 0), 1);
    // 17 panel tiles + 1 pill = 18.
    assert_eq!(draws.len(), 18);
    // SLOT 1 sprite (33, 97, 45, 15) must NOT appear.
    let any_slot1 = draws.iter().any(|d| d.src == (33, 97, 45, 15));
    assert!(!any_slot1, "SLOT 1 sprite must be suppressed");
    // SLOT 2 sprite must appear at row 1's y (SLOT1.y + PITCH).
    let slot2 = draws.iter().find(|d| d.src == (33, 113, 45, 15)).unwrap();
    assert_eq!(slot2.dst.0, SAVE_SELECT_SLOT1_POS.0);
    assert_eq!(
        slot2.dst.1,
        SAVE_SELECT_SLOT1_POS.1 + SAVE_SELECT_SLOT_PITCH_Y
    );
}

#[test]
fn save_select_chrome_load_active_anchor_relocates_pill() {
    // During NowChecking / SlotPreview retail moves the SLOT 1
    // pill up under the Load panel (parked quad (24, 40), visible
    // crop anchor (25, 41)). Passing SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE
    // as `pill_anchor` must land the pill there instead of the
    // Browsing position.
    let rects = pinned_save_menu_rects();
    let draws =
        save_select_chrome_draws_for(&rects, &[0], SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE, (0, 0), 1);
    let slot1 = draws.iter().find(|d| d.src == (33, 97, 45, 15)).unwrap();
    assert_eq!(
        slot1.dst.0, SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE.0,
        "Load-active anchor must relocate SLOT 1 pill X"
    );
    assert_eq!(
        slot1.dst.1, SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE.1,
        "Load-active anchor must relocate SLOT 1 pill Y"
    );
}

#[test]
fn save_select_chrome_tile_count_matches_retail_scan() {
    // Retail's `scan_panel_prims.py` against load_screen_ram.bin
    // returned 14 unique panel-chrome primitives + 3 interior
    // textured-gouraud quads + 4 "Load" text glyphs. Our chrome
    // emitter mirrors the 14 border + 3 interior = 17 primitive
    // count.
    let rects = pinned_save_menu_rects();
    let draws = save_select_chrome_draws_for(&rects, &[], SAVE_SELECT_SLOT1_POS, (0, 0), 1);
    assert_eq!(
        draws.len(),
        17,
        "must produce 17 panel chrome+interior tiles"
    );
}

#[test]
fn menu_window_chrome_frames_arbitrary_rect() {
    // The reusable primitive must emit the 4 corners + tiled edges +
    // tiled interior for any rect, and stay inside the requested box.
    let rects = pinned_save_menu_rects();
    let (px, py, pw, ph) = (40, 30, 120, 96);
    let draws = menu_window_chrome_draws_for(&rects, (px, py, pw, ph), (0, 0), 1);
    assert!(draws.len() >= 8, "at least interior + 4 corners + edges");
    // Every tile must land within the requested window box.
    for d in &draws {
        let (dx, dy, dw, dh) = d.dst;
        assert!(dx >= px && dy >= py, "tile before window origin");
        assert!(
            dx + dw as i32 <= px + pw && dy + dh as i32 <= py + ph,
            "tile past window extent"
        );
    }
    // The four corner source rects must all be present.
    for corner in [
        rects.panel_tl,
        rects.panel_tr,
        rects.panel_bl,
        rects.panel_br,
    ] {
        assert!(
            draws.iter().any(|d| d.src == corner),
            "missing a corner tile"
        );
    }
}

#[test]
fn dialog_window_chrome_fill_then_border() {
    // The dialog box (FUN_8002C69C port): first draw = the translucent
    // gradient fill, then the same 9-slice border the menu windows
    // use. `dst_stage` is the retail centre rect; the skin extends 8 px
    // beyond it on every side (retail `v0_1_tetsu_dialogue_accept`
    // framebuffer: centre (38,16,244,42) -> footprint x 30..289,
    // y 8..65) with the gradient fill spanning centre+4.
    let rects = pinned_save_menu_rects();
    let (px, py, pw, ph) = (0x26, 0x10, 0xF4, 42);
    let draws = dialog_window_chrome_draws_for(&rects, (px, py, pw, ph), (0, 0), 1);
    assert!(draws.len() >= 5, "fill + 4 corners + edges");
    // Fill quad first, sampling the baked gradient column, spanning
    // the centre rect inflated by 4.
    let fill = &draws[0];
    assert_eq!(fill.src, rects.dialog_fill);
    assert_eq!(
        fill.dst,
        (px - 4, py - 4, pw as u32 + 8, ph as u32 + 8),
        "fill spans centre+4 (retail interior x 34..285, y 12..61)"
    );
    // The four border corners are present and inside the footprint
    // (centre inflated by 8).
    for corner in [
        rects.panel_tl,
        rects.panel_tr,
        rects.panel_bl,
        rects.panel_br,
    ] {
        assert!(
            draws.iter().any(|d| d.src == corner),
            "missing a corner tile"
        );
    }
    for d in &draws {
        let (dx, dy, dw, dh) = d.dst;
        assert!(dx >= px - 8 && dy >= py - 8, "tile before footprint origin");
        assert!(
            dx + dw as i32 <= px + pw + 8 && dy + dh as i32 <= py + ph + 8,
            "tile past footprint extent"
        );
    }
    // No filigree tile: the dialog interior is the gradient, not the
    // pause-menu damask.
    assert!(
        !draws
            .iter()
            .any(|d| (d.src.0, d.src.1) == (rects.panel_filigree.0, rects.panel_filigree.1)),
        "dialog box must not tile the pause-menu filigree"
    );
}

#[test]
fn dialog_hand_sprites_anchor_to_box() {
    let rects = pinned_save_menu_rects();
    // Option hand: retail FUN_8002B994 kind 0 at (box_x - 6,
    // box_y + cursor*0xF), 16x16 cursor sprite.
    let hand = dialog_option_hand_sprite(&rects, (0x26, 0x96), 2, (0, 0), 1);
    assert_eq!(hand.src, rects.cursor);
    assert_eq!(hand.dst.0, 0x26 - 6);
    assert_eq!(hand.dst.1, 0x96 + 2 * 0xF);
    // Advance hand: kind 1 at the lower-right rim - retail draws it at
    // literal x = 0x10A, which for the standard reading box centre rect
    // (0x26, 0x10, 0xF4, lines*0xF - 3) is x + w - 0x10; retail
    // y = box_y + lines*0xF - 0x13 = centre bottom - 0x10.
    let adv = dialog_advance_hand_sprite(&rects, (0x26, 0x10, 0xF4, 42), (0, 0), 1);
    assert_eq!(adv.dst.0, 0x26 + 0xF4 - 0x10);
    assert_eq!(adv.dst.0, 0x10A);
    assert_eq!(adv.dst.1, 0x10 + 42 - 0x10);
    // Gold tint distinguishes it from the silver option hand.
    assert!(adv.color[2] < hand.color[2]);
}

#[test]
fn menu_window_chrome_honors_stage_origin_and_scale() {
    let rects = pinned_save_menu_rects();
    let base = menu_window_chrome_draws_for(&rects, (10, 10, 80, 40), (0, 0), 1);
    let moved = menu_window_chrome_draws_for(&rects, (10, 10, 80, 40), (5, 7), 2);
    assert_eq!(base.len(), moved.len());
    // Top-left corner (first tile after the interior fill) must scale
    // and translate: dst = origin + stage*scale, size = src*scale.
    let tl_base = base.iter().find(|d| d.src == rects.panel_tl).unwrap();
    let tl_moved = moved.iter().find(|d| d.src == rects.panel_tl).unwrap();
    assert_eq!(tl_moved.dst.0, 5 + tl_base.dst.0 * 2);
    assert_eq!(tl_moved.dst.1, 7 + tl_base.dst.1 * 2);
    assert_eq!(tl_moved.dst.2, tl_base.dst.2 * 2);
}

#[test]
fn scale_stage_text_maps_stage_px_to_surface() {
    let mut draws = vec![
        TextDraw {
            dst: (10, 20, 6, 12),
            src: (0, 0, 6, 12),
            color: [1.0; 4],
        },
        TextDraw {
            dst: (0, 0, 8, 8),
            src: (0, 0, 8, 8),
            color: [1.0; 4],
        },
    ];
    scale_stage_text_draws(&mut draws, (100, 50), 3);
    // dst = origin + stage*scale; size = src*scale.
    assert_eq!(draws[0].dst, (100 + 30, 50 + 60, 18, 36));
    assert_eq!(draws[1].dst, (100, 50, 24, 24));
    // src is untouched.
    assert_eq!(draws[0].src, (0, 0, 6, 12));
}

// ── Load-screen NowChecking + SlotPreview rendering ──────────────────

#[test]
fn now_checking_panel_draws_a_9_slice_frame_at_centered_pos() {
    let rects = pinned_save_menu_rects();
    let draws = now_checking_panel_draws_for(&rects, (0, 0), 1, (0, 0));
    // 9-slice: 4 corners + N top/bot edge tiles + N left/right edge
    // tiles + interior fill (variable). At minimum we expect the
    // four corners + at least one top/bot/left/right tile each.
    assert!(
        draws.len() >= 4 + 4 + 2,
        "expected at least 10 sprites for the 9-slice panel + interior; got {}",
        draws.len()
    );
    // Every sprite's dst.x is within the panel rect bounds.
    let (px, py) = NOW_CHECKING_PANEL_POS;
    let (pw, ph) = NOW_CHECKING_PANEL_SIZE;
    for d in &draws {
        assert!(
            d.dst.0 >= px && d.dst.0 < px + pw as i32 + 4,
            "sprite dst.x {} outside panel x range [{}, {})",
            d.dst.0,
            px,
            px + pw as i32
        );
        assert!(
            d.dst.1 >= py && d.dst.1 < py + ph as i32 + 4,
            "sprite dst.y {} outside panel y range [{}, {})",
            d.dst.1,
            py,
            py + ph as i32
        );
    }
}

#[test]
fn now_checking_text_emits_two_lines_at_distinct_y() {
    let font = legaia_font::synthetic_for_tests();
    let draws = card_banner_text_draws_for(
        &font,
        ("Now checking.", "Do not remove MEMORY CARD"),
        (0, 0),
        1,
        (0, 0),
    );
    // Two text lines → expect glyphs at two distinct y positions.
    let ys: std::collections::HashSet<i32> = draws.iter().map(|d| d.dst.1).collect();
    assert!(
        ys.len() >= 2,
        "expected >= 2 distinct y positions, got {ys:?}"
    );
    // Sanity check: the message starts above the second line.
    let min_y = ys.iter().min().copied().unwrap();
    let max_y = ys.iter().max().copied().unwrap();
    assert!(max_y > min_y, "line 2 must be below line 1");
}

#[test]
fn slot_preview_grid_emits_one_frame_per_cell_plus_faces_plus_cursor() {
    let rects = pinned_save_menu_rects();
    // Cells 0..2 hold saves (faces = tiles 0..2, the cell's own number);
    // cell 8 holds a save whose tile the atlas lacks; cell 12 is foreign.
    let mut cells = [SlotGridCell::default(); 15];
    for c in 0..3u8 {
        cells[c as usize] = SlotGridCell {
            present: true,
            icon_tile: Some(c),
            foreign: false,
        };
    }
    cells[8] = SlotGridCell {
        present: true,
        icon_tile: Some(8),
        foreign: false,
    };
    cells[12] = SlotGridCell {
        present: false,
        icon_tile: None,
        foreign: true,
    };
    let draws = slot_preview_grid_draws_at(
        &rects,
        &cells,
        0,
        legaia_engine_ui::SLOT_GRID_SLIDE_LANDED,
        (0, 0),
        1,
    );
    assert_eq!(
        draws.len(),
        15 + 3 + 1,
        "expected 15 frames + 3 faces + 1 cursor; got {}",
        draws.len()
    );
    // Cell `n`'s face is save-icon tile `n`.
    let face_srcs: Vec<_> = draws
        .iter()
        .filter(|d| d.dst.2 == 16 && d.src != rects.cursor)
        .map(|d| d.src)
        .collect();
    assert_eq!(
        face_srcs,
        vec![
            rects.save_icons[0].unwrap(),
            rects.save_icons[1].unwrap(),
            rects.save_icons[2].unwrap()
        ]
    );
    // The foreign cell wears the "USED" frame, every other the empty one.
    let frames: Vec<_> = draws.iter().filter(|d| d.dst.2 == 32).collect();
    assert_eq!(frames.len(), 15);
    assert_eq!(
        frames
            .iter()
            .filter(|d| Some(d.src) == rects.load_used_frame)
            .count(),
        1
    );
    // Cursor (the last sprite) sits to the left of slot 0's cell.
    let cursor = draws.last().unwrap();
    assert_eq!(cursor.src, rects.cursor);
    // GP0 pin: cursor sprite at (88, 32) against the focused cell
    // quad (98, 28) = visible cell (104, 34) + (-16, -2).
    assert_eq!(cursor.dst.0, SLOT_GRID_ORIGIN.0 - 16);
    assert_eq!(cursor.dst.1, SLOT_GRID_ORIGIN.1 - 2);
}

#[test]
fn slot_preview_grid_rows_carry_the_retail_stagger_and_dim() {
    let rects = pinned_save_menu_rects();
    let cells = [SlotGridCell::default(); 15];
    let draws = slot_preview_grid_draws_at(
        &rects,
        &cells,
        0,
        legaia_engine_ui::SLOT_GRID_SLIDE_LANDED,
        (0, 0),
        1,
    );
    // Cell quads land at the GP0-pinned positions: row 0 starts at
    // (98, 28), each row below shifts +4 px right and +20 down.
    assert_eq!((draws[0].dst.0, draws[0].dst.1), (98, 28));
    assert_eq!((draws[5].dst.0, draws[5].dst.1), (102, 48));
    assert_eq!((draws[10].dst.0, draws[10].dst.1), (106, 68));
    // Focused cell draws full-bright; every other cell dims to 75%
    // (retail's 0x60-vs-0x80 modulation).
    assert_eq!(draws[0].color, [1.0, 1.0, 1.0, 1.0]);
    assert_eq!(draws[1].color, [0.75, 0.75, 0.75, 1.0]);
}

#[test]
fn slot_preview_grid_cursor_follows_selected_slot() {
    let rects = pinned_save_menu_rects();
    let cells = [SlotGridCell::default(); 15];
    // Slot 7 = row 1 col 2. Row 1 carries the retail +4 px row
    // stagger; the cursor rides the same slant.
    let draws = slot_preview_grid_draws_at(
        &rects,
        &cells,
        7,
        legaia_engine_ui::SLOT_GRID_SLIDE_LANDED,
        (0, 0),
        1,
    );
    let cursor = draws.last().unwrap();
    let expected_x = SLOT_GRID_ORIGIN.0 + 2 * SLOT_GRID_PITCH_X + SLOT_GRID_ROW_STAGGER_X - 16;
    let expected_y = SLOT_GRID_ORIGIN.1 + SLOT_GRID_PITCH_Y - 2;
    assert_eq!(
        (cursor.dst.0, cursor.dst.1),
        (expected_x, expected_y),
        "cursor should anchor to row 1 col 2"
    );
}

const VAHN: [SlotInfoMember<'static>; 1] = [SlotInfoMember {
    id: 0,
    name: "Vahn",
    level: 2,
    hp: (203, 221),
    mp: (27, 27),
}];

fn one_member_info() -> SlotInfoView<'static> {
    SlotInfoView {
        labels: ["Old Filename", "Time "],
        slot_no: 1,
        location: "Drake Kingdom",
        location_valid: true,
        old_filename: false,
        play_time: (0, 43, 9),
        members: &VAHN,
    }
}

#[test]
fn slot_info_panel_draws_the_retail_sprite_set() {
    let rects = pinned_save_menu_rects();
    let info = one_member_info();
    let chrome_with = slot_info_panel_draws_for(&rects, Some(&info), 0, (0, 0), 1);
    let chrome_none = slot_info_panel_draws_for(&rects, None, 0, (0, 0), 1);
    // Badge (2) + face + LV / HP / MP labels + numerals (level 1, HP 3 + 3,
    // MP 2 + 2, time 6). The two `/` cells are the glyph page's, in the
    // text half.
    assert_eq!(
        chrome_with.len() - chrome_none.len(),
        2 + 1 + 3 + 1 + 6 + 4 + 6
    );
    // The label sprites sit at the pinned column-0 offsets off the
    // parked panel y (138 + 33/46/59).
    for (src, dy) in [
        (rects.label_lv, 33),
        (rects.label_hp, 46),
        (rects.label_mp, 59),
    ] {
        let d = chrome_with
            .iter()
            .find(|d| d.src == src)
            .expect("label sprite emitted");
        assert_eq!((d.dst.0, d.dst.1), (16, 138 + dy));
    }
    // The numerals fill their fields from the right: HP 203 in the 4-cell
    // field at x 32 starts one cell in; the 2-cell level field at 48 holds
    // "2" in its right cell.
    let strip = rects.battle.unwrap().digits.unwrap();
    let digit_at = |y: i32| -> Vec<i32> {
        let mut xs: Vec<i32> = chrome_with
            .iter()
            .filter(|d| d.src.1 == strip.1 && d.dst.1 == y)
            .map(|d| d.dst.0)
            .collect();
        xs.sort();
        xs
    };
    assert_eq!(digit_at(138 + 33), vec![56]);
    assert_eq!(digit_at(138 + 46), vec![40, 48, 56, 85, 93, 101]);
    // MP 27 in the 3-cell fields at 40 and 85.
    assert_eq!(digit_at(138 + 59), vec![48, 56, 93, 101]);
    // The time is three zero-padded pairs at 236 / 260 / 284.
    assert_eq!(digit_at(138 + 4), vec![236, 244, 260, 268, 284, 292]);
}

#[test]
fn slot_info_panel_columns_and_tiers_follow_the_summary() {
    let rects = pinned_save_menu_rects();
    let members = [
        SlotInfoMember {
            id: 0,
            name: "Vahn",
            level: 29,
            hp: (836, 1673),
            mp: (144, 288),
        },
        SlotInfoMember {
            id: 1,
            name: "Noa",
            level: 29,
            hp: (390, 1560),
            mp: (62, 248),
        },
        SlotInfoMember {
            id: 2,
            name: "Gala",
            level: 29,
            hp: (837, 1673),
            mp: (0, 339),
        },
    ];
    let info = SlotInfoView {
        labels: ["Old Filename", "Time "],
        members: &members,
        ..one_member_info()
    };
    let draws = slot_info_panel_draws_for(&rects, Some(&info), 0, (0, 0), 1);
    // One face per member, at the 96-px column pitch, tile = party id.
    for (i, m) in members.iter().enumerate() {
        let face = rects.save_icons[m.id as usize].unwrap();
        let d = draws.iter().find(|d| d.src == face).expect("member face");
        assert_eq!((d.dst.0, d.dst.1), (16 + 96 * i as i32, 138 + 16));
    }
    // Tier picks: HP row (y 184) - Vahn gold, Noa orange, Gala normal. A
    // tier is a CLUT pick, so each draws unmodulated from its own tier's
    // strip (staging 6 / 9 / 7), not from the tier-7 strip scaled.
    let strips = rects.battle.unwrap().ink_digits.unwrap();
    let strip_of = |src: (u32, u32, u32, u32)| {
        strips
            .iter()
            .position(|s| src.1 == s.1 && src.0 >= s.0 && src.0 < s.0 + s.2)
    };
    let strip_at = |x0: i32, y: i32| {
        let d = draws
            .iter()
            .find(|d| {
                strip_of(d.src).is_some() && d.dst.1 == y && d.dst.0 >= x0 && d.dst.0 < x0 + 96
            })
            .unwrap();
        assert_eq!(d.color, [1.0; 4]);
        strip_of(d.src).unwrap()
    };
    assert_eq!(strip_at(16, 184), 6);
    assert_eq!(strip_at(112, 184), 9);
    assert_eq!(strip_at(208, 184), 7);
    // MP row (y 197): gold, orange, orange.
    assert_eq!(strip_at(16, 197), 6);
    assert_eq!(strip_at(112, 197), 9);
    assert_eq!(strip_at(208, 197), 9);
}

#[test]
fn slot_info_panel_with_an_invalid_location_draws_only_the_badge() {
    let rects = pinned_save_menu_rects();
    let font = legaia_font::synthetic_for_tests();
    let info = SlotInfoView {
        labels: ["Old Filename", "Time "],
        location_valid: false,
        ..one_member_info()
    };
    let with = slot_info_panel_draws_for(&rects, Some(&info), 0, (0, 0), 1);
    let none = slot_info_panel_draws_for(&rects, None, 0, (0, 0), 1);
    assert_eq!(with.len() - none.len(), 2, "the No. + numeral badge alone");
    assert!(
        slot_info_panel_text_draws_for(&font, Some(&info), 0, (0, 0), 1, Some(&rects)).is_empty()
    );
}

#[test]
fn able_to_save_carries_the_blocks_face_and_badge() {
    let rects = pinned_save_menu_rects();
    let draws = slot_info_caption_sprites_for(&rects, 1, 0, (0, 0), 1);
    let face = draws
        .iter()
        .find(|d| Some(d.src) == rects.save_icons[1])
        .expect("face");
    assert_eq!((face.dst.0, face.dst.1), (0x58, 138 + 0x1C));
    let frame = draws
        .iter()
        .find(|d| Some(d.src) == rects.load_empty_frame)
        .expect("frame");
    assert_eq!((frame.dst.0, frame.dst.1), (0x50, 138 + 0x14));
    assert_eq!(draws.len(), 4, "face + frame + badge pair");
}

#[test]
fn slot_info_caption_is_centred_at_the_retail_position() {
    let font = legaia_font::synthetic_for_tests();
    let draws = slot_info_caption_draws_for(&font, "No data", 0, (0, 0), 1);
    assert!(!draws.is_empty(), "the caption must draw something");

    // Retail hands its text emitter `x - width/2`, so the glyph run
    // straddles x=160. Bound the right edge by the last glyph's x rather
    // than its advance, which is all a TextDraw exposes.
    let left = draws.iter().map(|d| d.dst.0).min().unwrap();
    let right = draws
        .iter()
        .map(|d| d.dst.0 + d.dst.2 as i32)
        .max()
        .unwrap();
    let mid = (left + right) / 2;
    assert!(
        (mid - SLOT_INFO_CAPTION_CENTER_X).abs() <= 2,
        "caption centred at {mid}, want ~{SLOT_INFO_CAPTION_CENTER_X}"
    );

    // And it sits inside the panel, not at the panel's own origin.
    let top = draws.iter().map(|d| d.dst.1).min().unwrap();
    assert!(
        top >= SLOT_INFO_PANEL_PARKED_Y,
        "caption at y={top} floated above the panel top {SLOT_INFO_PANEL_PARKED_Y}"
    );
    assert!(
        top < SLOT_INFO_PANEL_PARKED_Y + SLOT_INFO_PANEL_SIZE.1 as i32,
        "caption at y={top} fell out the bottom of the panel"
    );
}

#[test]
fn slot_info_caption_rides_the_panel_slide() {
    let font = legaia_font::synthetic_for_tests();
    let landed = slot_info_caption_draws_for(&font, "Able to save.", 0, (0, 0), 1);
    let sliding = slot_info_caption_draws_for(&font, "Able to save.", 40, (0, 0), 1);
    let y_landed = landed.iter().map(|d| d.dst.1).min().unwrap();
    let y_sliding = sliding.iter().map(|d| d.dst.1).min().unwrap();
    assert_eq!(
        y_sliding - y_landed,
        40,
        "the caption must travel with the panel it sits in"
    );
}

#[test]
fn slot_info_panel_text_emits_its_rows() {
    let font = legaia_font::synthetic_for_tests();
    let info = one_member_info();
    let draws = slot_info_panel_text_draws_for(&font, Some(&info), 0, (0, 0), 1, None);
    // Empty-save case must emit zero glyphs.
    assert!(slot_info_panel_text_draws_for(&font, None, 0, (0, 0), 1, None).is_empty());
    // Without the atlas every element is a glyph: title row, name, and the
    // LV / HP / MP rows - at least four distinct y values.
    let ys: std::collections::HashSet<i32> = draws.iter().map(|d| d.dst.1).collect();
    assert!(
        ys.len() >= 4,
        "expected >= 4 distinct y positions across the info-panel rows; got {ys:?}"
    );
}

#[test]
fn slot_info_panel_slide_offset_shifts_everything_below_parked() {
    let rects = pinned_save_menu_rects();
    let font = legaia_font::synthetic_for_tests();
    let info = one_member_info();
    let chrome_landed = slot_info_panel_draws_for(&rects, Some(&info), 0, (0, 0), 1);
    let chrome_slid = slot_info_panel_draws_for(&rects, Some(&info), 50, (0, 0), 1);
    assert_eq!(chrome_landed.len(), chrome_slid.len());
    for (a, b) in chrome_landed.iter().zip(chrome_slid.iter()) {
        assert_eq!(a.dst.0, b.dst.0, "x must not change with slide");
        assert_eq!(
            b.dst.1 - a.dst.1,
            50,
            "y must shift by exactly slide offset"
        );
    }
    let text_landed = slot_info_panel_text_draws_for(&font, Some(&info), 0, (0, 0), 1, None);
    let text_slid = slot_info_panel_text_draws_for(&font, Some(&info), 50, (0, 0), 1, None);
    assert_eq!(text_landed.len(), text_slid.len());
    for (a, b) in text_landed.iter().zip(text_slid.iter()) {
        assert_eq!(b.dst.1 - a.dst.1, 50);
    }
}
