//! The widescreen UI layout presets on real screens: at every common
//! widescreen size, every window, panel and plate a preset places stays
//! inside the frame by `ui_layout::SAFE_MARGIN`, and no two that stand
//! apart in the retail layout overlap once placed.
//!
//! The screens are the windows retail draws, as stage rects `[x, y, w, h]`
//! (frame and border included): the pause menu's off the menu window table
//! (`MENU_WINDOW_FALLBACK`, the descriptor rects grown by the 8-pixel
//! border `MenuRects::pause_windows` adds), the battle HUD's, the field
//! readout's, the dialogue box's and the shops' as the builders place them
//! (measured off 4x Original captures of `play-window`). One quad stands for
//! each window: the layout moves whole elements, so a window's pieces and
//! glyphs land where its frame does.

use legaia_engine_camera::widescreen::UiLayoutPreset;
use legaia_engine_ui::TextDraw;
use legaia_engine_ui::pause_menu::MENU_WINDOW_FALLBACK;
use legaia_engine_ui::ui_layout::{
    LayoutFrame, SAFE_MARGIN, UiGroup, WindowElement, apply, apply_windows,
};
use legaia_game_tables::menu_windows::window_ids as w;

/// Surfaces the presets must fit: 16:9 at 720, 960 (the 4x capture), 1080,
/// 1440 and 2160 lines (and the 768-line laptop panel); 21:9 at
/// 960, 1080 and 1440; 16:10 at 960 and 1200; and a 1080p window less its
/// decorations.
const FRAMES: [(u32, u32); 12] = [
    (1280, 720),
    (1366, 768),
    (1708, 960),
    (1920, 1080),
    (2560, 1440),
    (3840, 2160),
    (2240, 960),
    (2560, 1080),
    (3440, 1440),
    (1536, 960),
    (1920, 1200),
    (1866, 1048),
];

/// How the host hands a screen to the layout.
#[derive(Clone, Copy)]
enum Kind {
    /// `apply`: elements joined from the draws.
    Joined,
    /// `apply_windows`: elements named by window.
    Windows,
}

struct Screen {
    name: &'static str,
    group: UiGroup,
    kind: Kind,
    rects: Vec<[i32; 4]>,
}

/// A pause-menu window's frame: its descriptor rect grown by the border.
fn menu_window(id: usize) -> [i32; 4] {
    let (_, (x, y, ww, hh)) = *MENU_WINDOW_FALLBACK
        .iter()
        .find(|(i, _)| *i == id)
        .expect("a pinned window");
    [x - 8, y - 8, ww + 16, hh + 16]
}

fn screens() -> Vec<Screen> {
    let menu = |name, ids: &[usize], extra: &[[i32; 4]]| Screen {
        name,
        group: UiGroup::Menu,
        kind: Kind::Windows,
        rects: ids
            .iter()
            .map(|&i| menu_window(i))
            .chain(extra.iter().copied())
            .collect(),
    };
    // The battle roster's three panels (`battle_chrome::panel_seats`).
    let panels = [[7, 164, 102, 48], [109, 164, 102, 48], [211, 164, 102, 48]];
    // The breadcrumb trail on row 8: the round, the actor, the command.
    let crumbs = [[8, 8, 50, 19], [61, 8, 41, 19], [104, 8, 62, 19]];
    vec![
        Screen {
            name: "battle roster and round prompt",
            group: UiGroup::Battle,
            kind: Kind::Joined,
            rects: panels
                .iter()
                .copied()
                .chain([[96, 50, 51, 19], [154, 52, 14, 15], [173, 50, 51, 19]])
                .collect(),
        },
        Screen {
            name: "battle command ring",
            group: UiGroup::Battle,
            kind: Kind::Joined,
            rects: vec![
                crumbs[0],
                crumbs[1],
                [196, 28, 63, 19],
                [152, 60, 63, 20],
                [220, 62, 14, 15],
                [240, 60, 63, 20],
                [196, 92, 63, 20],
                [208, 172, 103, 15],
                [8, 188, 303, 20],
            ],
        },
        Screen {
            name: "battle item window",
            group: UiGroup::Battle,
            kind: Kind::Joined,
            rects: crumbs
                .iter()
                .copied()
                .chain([[166, 28, 147, 135], [8, 122, 158, 41]])
                .chain(panels)
                .collect(),
        },
        Screen {
            name: "field party readout",
            group: UiGroup::FieldHud,
            kind: Kind::Joined,
            rects: vec![[12, 9, 94, 42], [111, 9, 95, 42], [212, 9, 96, 42]],
        },
        Screen {
            name: "dialogue box and choice",
            group: UiGroup::Dialogue,
            kind: Kind::Joined,
            rects: vec![[30, 9, 259, 56], [30, 166, 259, 56], [224, 118, 72, 44]],
        },
        menu(
            "pause root",
            &[w::TOP_COMMAND_LIST, w::TOP_MONEY_TIME, w::TOP_INFO_PANEL],
            &[],
        ),
        menu(
            "items",
            &[w::TAB_ITEMS, w::ITEMS_COMMAND, w::ITEMS_LIST, w::ITEMS_INFO],
            // The info window's widget box below it (`FUN_8002C69C`).
            &[[6, 156, 160, 56]],
        ),
        menu(
            "magic",
            &[w::TAB_MAGIC, w::MAGIC_LIST, w::MAGIC_CASTER, w::MAGIC_INFO],
            &[],
        ),
        menu("equip", &[w::TAB_EQUIP, w::EQUIP_PARTY, w::EQUIP_MAIN], &[]),
        menu(
            "status",
            &[
                w::TAB_STATUS,
                w::STATUS_PARTY_LIST,
                w::STATUS_CONDITION,
                w::STATUS_MAIN,
                w::STATUS_SUMMARY,
            ],
            &[],
        ),
        menu("options", &[w::TAB_OPTIONS, w::OPTIONS_MAIN], &[]),
        Screen {
            // The Save tab, the location bar and the slot pills with their
            // hand (the save select's composition, no card inserted).
            name: "pause save screen",
            group: UiGroup::Save,
            kind: Kind::Joined,
            rects: vec![[6, 4, 80, 29], [103, 4, 207, 29], [114, 96, 70, 32]],
        },
        Screen {
            // A slot opened on a card: the tab, the location bar, the slot
            // pill, the card's fifteen-block grid, the "Now checking" notice
            // and the slot panel under it - a stage-high composition
            // (measured off a 4x Original capture of `play-window`).
            name: "pause save screen, slot open",
            group: UiGroup::Save,
            kind: Kind::Joined,
            rects: vec![
                [7, 5, 78, 26],
                [104, 5, 205, 26],
                [25, 42, 42, 13],
                [104, 34, 187, 59],
                [66, 95, 184, 42],
                [9, 137, 298, 78],
            ],
        },
        Screen {
            name: "gold shop",
            group: UiGroup::Shop,
            kind: Kind::Windows,
            rects: vec![
                [8, 9, 135, 18],
                [194, 12, 119, 25],
                [6, 38, 122, 174],
                [130, 38, 183, 119],
                [130, 158, 183, 54],
            ],
        },
    ]
}

/// Lay `screen` out by `preset` on a `sw x sh` surface; each window's
/// surface rect `[x0, y0, x1, y1]` before and after.
fn place(screen: &Screen, preset: UiLayoutPreset, sw: u32, sh: u32) -> Vec<([i32; 4], [i32; 4])> {
    let frame = LayoutFrame::new(sw, sh, sw);
    let (o, s) = (frame.origin, frame.scale as i32);
    let quad = |r: [i32; 4]| TextDraw {
        dst: (
            o.0 + r[0] * s,
            o.1 + r[1] * s,
            (r[2] * s) as u32,
            (r[3] * s) as u32,
        ),
        src: (0, 0, 1, 1),
        color: [1.0; 4],
    };
    // A window the menus draw is a 9-slice frame over a tiled fill, never
    // one quad as large as a backdrop (which joins nothing and stays): the
    // windows-kind screens draw each window as 32-pixel tiles.
    let tiles = |r: [i32; 4]| -> Vec<[i32; 4]> {
        let mut out = Vec::new();
        let mut y = r[1];
        while y < r[1] + r[3] {
            let h = 32.min(r[1] + r[3] - y);
            let mut x = r[0];
            while x < r[0] + r[2] {
                let w = 32.min(r[0] + r[2] - x);
                out.push([x, y, w, h]);
                x += w;
            }
            y += h;
        }
        out
    };
    let pieces: Vec<(usize, [i32; 4])> = screen
        .rects
        .iter()
        .enumerate()
        .flat_map(|(i, &r)| match screen.kind {
            Kind::Joined => vec![(i, r)],
            Kind::Windows => tiles(r).into_iter().map(|t| (i, t)).collect(),
        })
        .collect();
    let mut draws: Vec<TextDraw> = pieces.iter().map(|&(_, r)| quad(r)).collect();
    let before = draws.clone();
    match screen.kind {
        Kind::Joined => apply(preset, screen.group, &frame, &mut [&mut draws]),
        Kind::Windows => {
            let windows: Vec<WindowElement> = screen
                .rects
                .iter()
                .map(|&r| WindowElement {
                    drawn: r,
                    home: r,
                    role: Default::default(),
                    reach: None,
                    side: None,
                })
                .collect();
            apply_windows(preset, screen.group, &frame, &mut [&mut draws], &windows)
        }
    }
    let corners = |d: &TextDraw| {
        [
            d.dst.0,
            d.dst.1,
            d.dst.0 + d.dst.2 as i32,
            d.dst.1 + d.dst.3 as i32,
        ]
    };
    // Each window's bounds over its pieces, before and after.
    let mut out: Vec<Option<([i32; 4], [i32; 4])>> = vec![None; screen.rects.len()];
    let grow = |u: [i32; 4], r: [i32; 4]| {
        [
            u[0].min(r[0]),
            u[1].min(r[1]),
            u[2].max(r[2]),
            u[3].max(r[3]),
        ]
    };
    for ((i, _), (b, a)) in pieces.iter().zip(before.iter().zip(&draws)) {
        let (b, a) = (corners(b), corners(a));
        out[*i] = Some(match out[*i] {
            None => (b, a),
            Some((ub, ua)) => (grow(ub, b), grow(ua, a)),
        });
    }
    out.into_iter().flatten().collect()
}

fn overlaps(a: [i32; 4], b: [i32; 4]) -> bool {
    a[0] < b[2] && b[0] < a[2] && a[1] < b[3] && b[1] < a[3]
}

#[test]
fn every_preset_keeps_each_screen_inside_the_frame_and_apart() {
    let mut failures = Vec::new();
    for screen in screens() {
        for &(sw, sh) in &FRAMES {
            let frame = LayoutFrame::new(sw, sh, sw);
            if !frame.is_wide() {
                continue;
            }
            let margin = (SAFE_MARGIN * frame.scale as f32).floor() as i32;
            for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
                let placed = place(&screen, preset, sw, sh);
                for (i, (_, r)) in placed.iter().enumerate() {
                    if r[0] < margin
                        || r[1] < margin
                        || r[2] > sw as i32 - margin
                        || r[3] > sh as i32 - margin
                    {
                        failures.push(format!(
                            "{} {preset:?} {sw}x{sh}: window {i} {r:?} is past the safe margin",
                            screen.name
                        ));
                    }
                }
                for a in 0..placed.len() {
                    for b in a + 1..placed.len() {
                        if !overlaps(placed[a].0, placed[b].0) && overlaps(placed[a].1, placed[b].1)
                        {
                            failures.push(format!(
                                "{} {preset:?} {sw}x{sh}: windows {a} and {b} overlap ({:?} / {:?})",
                                screen.name, placed[a].1, placed[b].1
                            ));
                        }
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn wide_large_sits_between_wide_and_a_quarter_larger() {
    // The battle roster at 1080p: Wide Large draws its panels larger than
    // Wide's, and short of a quarter larger.
    let screen = &screens()[0];
    let width = |preset| {
        let p = place(screen, preset, 1920, 1080);
        p[0].1[2] - p[0].1[0]
    };
    let (wide, large) = (
        width(UiLayoutPreset::Wide),
        width(UiLayoutPreset::WideLarge),
    );
    assert!(large > wide, "{large} > {wide}");
    assert!(
        (large as f32) < wide as f32 * 1.2,
        "{large} short of a quarter on {wide}"
    );
}

#[test]
fn original_moves_nothing() {
    for screen in screens() {
        for &(sw, sh) in &FRAMES {
            for (before, after) in place(&screen, UiLayoutPreset::Original, sw, sh) {
                assert_eq!(before, after, "{} {sw}x{sh}", screen.name);
            }
        }
    }
}

/// The Items and Magic lists widen only where both screens still fit with
/// the wider list: a column more on 21:9 under either wide preset, none on
/// 16:9 or 16:10 (no room beside the left column), never under Original.
#[test]
fn list_windows_widen_only_where_both_screens_fit() {
    use legaia_engine_ui::pause_menu::MenuRects;
    let rects = MenuRects::new(None);
    for &(sw, sh) in &FRAMES {
        let frame = LayoutFrame::new(sw, sh, sw);
        let cols = |p| rects.fitting_list_columns(p, &frame, 3);
        assert_eq!(cols(UiLayoutPreset::Original), 1, "{sw}x{sh}");
        let ultrawide = sw * 9 > sh * 20;
        for p in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
            assert_eq!(cols(p), if ultrawide { 2 } else { 1 }, "{p:?} {sw}x{sh}");
        }
    }
}

/// The Save / Load screen grows as a slot opens (the card's block grid, the
/// notice and the slot panel slide in under the pills). Its scale and place
/// are the whole screen's from the first frame: the tab and the location bar
/// stand where they stood before the panel came in, at every size, under
/// every preset. Measured as drawn, the short screen took the larger scale
/// and the whole screen jumped back to the stage's as the panel arrived on a
/// 720-, 768- or 960-line surface.
#[test]
fn the_save_screen_keeps_one_place_as_a_slot_opens() {
    let all = screens();
    let short = all
        .iter()
        .find(|s| s.name == "pause save screen")
        .expect("the save screen");
    // The slot-open screen, its tab and location bar where the short one
    // draws them: the same two windows, with the panel and grid under them.
    let mut open: Vec<[i32; 4]> = short.rects[..2].to_vec();
    open.extend([
        [25, 42, 42, 13],
        [104, 34, 187, 59],
        [66, 95, 184, 42],
        [9, 137, 298, 78],
    ]);
    let tall = Screen {
        name: "pause save screen, slot opening",
        group: UiGroup::Save,
        kind: Kind::Joined,
        rects: open,
    };
    let mut failures = Vec::new();
    for &(sw, sh) in &FRAMES {
        for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
            let a = place(short, preset, sw, sh);
            let b = place(&tall, preset, sw, sh);
            for i in 0..2 {
                if a[i].1 != b[i].1 {
                    failures.push(format!(
                        "{preset:?} {sw}x{sh}: window {i} at {:?} before the slot opens, {:?} after",
                        a[i].1, b[i].1
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// A pause screen of two columns parts them evenly: its left-most window's
/// left edge moves out as far as its right-most window's right edge does
/// (within a few stage pixels: the columns scale about the stage's edges).
/// Screens with a window spanning most of the stage (Equip, Options) keep
/// that window centred and are not two columns. The Status page's main
/// window, wider than the other lists but no spanning window, stayed centred
/// while the left column parted, a gap of the frame's extra width on 21:9.
#[test]
fn two_column_screens_part_evenly() {
    let mut failures = Vec::new();
    for screen in screens() {
        if !matches!(screen.name, "pause root" | "magic" | "status") {
            continue;
        }
        for &(sw, sh) in &FRAMES {
            let frame = LayoutFrame::new(sw, sh, sw);
            if !frame.is_wide() {
                continue;
            }
            let tolerance = 4 * frame.scale as i32;
            for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
                let placed = place(&screen, preset, sw, sh);
                let left = placed.iter().min_by_key(|(b, _)| b[0]).expect("a window");
                let right = placed.iter().max_by_key(|(b, _)| b[2]).expect("a window");
                let out_left = left.0[0] - left.1[0];
                let out_right = right.1[2] - right.0[2];
                if (out_left - out_right).abs() > tolerance {
                    failures.push(format!(
                        "{} {preset:?} {sw}x{sh}: the left column moves out {out_left}, the right {out_right}",
                        screen.name
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The battle's message banner (a Seru absorbed, a magic level up) is one
/// frame across the top row. Its pieces abut rather than overlap, so joined
/// from the draws it fell apart into runs and the top row's two rules took
/// its halves to the frame's two sides, the picture showing between them.
/// The HUD builder names it as one piece
/// (`battle_hud_chrome::message_banner_glide`): under every preset, at every
/// size and on every step of its slide, its placed chrome spans one
/// unbroken run, centred on the frame, as wide as the stage's banner at the
/// rule's scale.
#[test]
fn the_battle_message_banner_stays_one_frame() {
    use legaia_engine_ui::ui_layout::{apply_glides, step_scale};
    use legaia_engine_ui::{BattleHudFrame, SaveMenuAtlasRects, battle_hud_draws_for};
    let font = legaia_font::synthetic_for_tests();
    let rects = SaveMenuAtlasRects {
        panel_tl: (160, 0, 4, 4),
        panel_tr: (188, 0, 4, 4),
        panel_bl: (160, 28, 4, 4),
        panel_br: (188, 28, 4, 4),
        panel_top: (164, 0, 24, 4),
        panel_bot: (164, 28, 24, 4),
        panel_left: (160, 4, 4, 21),
        panel_right: (188, 4, 4, 21),
        panel_interior: (128, 0, 32, 29),
        panel_filigree: (0, 200, 32, 29),
        dialog_fill: (240, 200, 4, 32),
        ..Default::default()
    };
    let mut failures = Vec::new();
    for (sw, sh) in FRAMES {
        for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
            for dy in [-38, -20, -6, 0] {
                let mut d = battle_hud_draws_for(
                    &font,
                    &BattleHudFrame {
                        surface: (sw, sh),
                        chrome: Some(&rects),
                        banner: Some("Meta acquired the power of Gimard."),
                        banner_dy: dy,
                        target_plaque: Some(("Gimard", None)),
                        ..Default::default()
                    },
                    (0, 0),
                );
                // The banner's own pieces: the sprites inside its frame.
                let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(sw, sh);
                let s = scale as i32;
                let top = origin.1 + (4 + dy) * s;
                let ours: Vec<usize> = (0..d.sprites.len())
                    .filter(|&i| {
                        let q = d.sprites[i].dst;
                        q.1 >= top && q.1 + q.3 as i32 <= top + 28 * s && q.2 > 0 && q.3 > 0
                    })
                    .collect();
                assert!(!ours.is_empty(), "the banner draws");
                let frame = LayoutFrame::new(sw, sh, sw);
                if !frame.is_wide() {
                    continue;
                }
                apply_glides(
                    preset,
                    UiGroup::Battle,
                    &frame,
                    &mut [&mut d.sprites, &mut d.text],
                    &d.glides,
                );
                let mut runs: Vec<(i32, i32)> = ours
                    .iter()
                    .map(|&i| {
                        let q = d.sprites[i].dst;
                        (q.0, q.0 + q.2 as i32)
                    })
                    .collect();
                runs.sort();
                let (x0, mut x1) = runs[0];
                let mut gap = 0;
                for &(a, b) in &runs[1..] {
                    gap = gap.max(a - x1);
                    x1 = x1.max(b);
                }
                let k = if preset == UiLayoutPreset::WideLarge {
                    step_scale(scale, 1.125)
                } else {
                    scale as f32
                };
                // The frame is the fixed 280 content box, or the line where
                // it runs wider (`message_banner_content`).
                let seat = d
                    .glides
                    .iter()
                    .max_by_key(|g| g.from[2])
                    .map(|g| g.from)
                    .unwrap_or_default();
                let banner_w = seat[2];
                assert!(banner_w >= 296, "the banner is named");
                let want_w = (banner_w as f32 * k).round() as i32;
                let centre = (x0 + x1) as f32 / 2.0;
                // Held about the stage's centre column at the rule's scale.
                let mid = origin.0 as f32
                    + 160.0 * scale as f32
                    + (seat[0] as f32 + seat[2] as f32 / 2.0 - 160.0) * k;
                if gap > 0 || (x1 - x0 - want_w).abs() > 2 || (centre - mid).abs() > k + 1.0 {
                    failures.push(format!(
                        "{preset:?} {sw}x{sh} dy {dy}: banner spans {x0}..{x1} (want {want_w} wide about {mid}), widest gap {gap}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The message bar rises over the plates on its row and covers them from
/// below: the rows above its frame stay drawn, and nothing of a plate, its
/// name included, shows over the frame.
#[test]
fn a_rising_message_bar_covers_the_plate_row_by_row() {
    use legaia_engine_ui::{BattleHudFrame, battle_hud_draws_for};
    let font = legaia_font::synthetic_for_tests();
    let rows = |message_bar_dy: i32| {
        let d = battle_hud_draws_for(
            &font,
            &BattleHudFrame {
                surface: (320, 240),
                message_bar: Some("x"),
                message_bar_dy,
                target_plaque: Some(("Gimard", None)),
                ..Default::default()
            },
            (0, 0),
        );
        // The name's glyphs: those that start above the message's own pen.
        d.text
            .iter()
            .filter(|q| q.dst.1 < 192 + message_bar_dy && q.dst.3 > 0)
            .map(|q| (q.dst.1, q.dst.1 + q.dst.3 as i32))
            .collect::<Vec<_>>()
    };
    // At dy 42 the frame (top 226) is clear of the plate; at 14 its top
    // stands at row 198, half way up it; at 0 it covers it whole.
    let clear = rows(42);
    assert!(clear.iter().any(|r| r.1 > 198), "{clear:?}");
    let half = rows(14);
    assert!(!half.is_empty());
    assert!(half.iter().all(|r| r.1 <= 198), "{half:?}");
    assert!(rows(0).iter().all(|r| r.0 < 188), "{:?}", rows(0));
}
