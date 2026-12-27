//! Every piece that slides in from, or out to, a seat past the stage's left
//! or right edge comes in from and leaves past the edge of the **picture**
//! (`ui_layout::SideSlide`).
//!
//! Retail's off-stage seats stand just past the 320-pixel stage, which lies
//! inside a widened picture. Each slide here is walked pass by pass, as the
//! glide stepper runs it, at every common wide size, under both revamped
//! presets and a modder's layout file, and checked against the 4:3 stage:
//! what is off the stage is off the picture on the same pass.

use legaia_engine_camera::widescreen::UiLayoutPreset;
use legaia_engine_ui::arts_input as ai;
use legaia_engine_ui::battle_command_ui as bcu;
use legaia_engine_ui::battle_item_ui as biu;
use legaia_engine_ui::pause_menu::stage_transform;
use legaia_engine_ui::ui_layout::{
    Glide, LayoutFile, LayoutFrame, LayoutSpec, Measure, SideSlide, UiGroup, WindowElement,
    WindowRole, apply_glides_spec, apply_windows_spec,
};
use legaia_engine_ui::{BattleHudFrame, SaveMenuAtlasRects, TextDraw, battle_hud_draws_for};

/// The passes of a glide (`ctx[+0x1C] = 0x10`).
const PASSES: i32 = 16;

/// `(surface, view width)`: 16:9, 16:10, 21:9 and 32:9, then a 16:9 view on
/// a 21:9 surface (bars at its sides).
const FRAMES: [((u32, u32), u32); 10] = [
    ((1280, 720), 1280),
    ((1366, 768), 1366),
    ((1920, 1080), 1920),
    ((3840, 2160), 3840),
    ((1536, 960), 1536),
    ((1920, 1200), 1920),
    ((2240, 960), 2240),
    ((3440, 1440), 3440),
    ((3840, 1080), 3840),
    ((3440, 1440), 2560),
];

/// A modder's battle HUD: everything pulled half way to the left edge, a
/// quarter larger.
const MOD_FILE: &str = r#"
[wide.battle]
join = "overlap"
[[wide.battle.rules]]
name = "all"
region = [-1000, -1000, 2000, 2000]
h = "left"
v = "middle"
pull = 0.5
scale = 1.25
"#;

fn specs() -> Vec<(&'static str, LayoutSpec)> {
    let wide = LayoutSpec::builtin(UiLayoutPreset::Wide).clone();
    let file = LayoutFile::from_toml(MOD_FILE).expect("the layout file parses");
    let mut modded = wide.clone();
    modded.battle = file.wide.battle.expect("its battle group");
    vec![
        ("wide", wide),
        (
            "wide-large",
            LayoutSpec::builtin(UiLayoutPreset::WideLarge).clone(),
        ),
        ("layout file", modded),
    ]
}

/// Where a glide from the far seat to rest stands at `pass`: the stepper's
/// `start + (target - start) * elapsed / total`, as an offset from rest.
fn at(off: i32, pass: i32) -> i32 {
    off - off * pass / PASSES
}

fn rects() -> SaveMenuAtlasRects {
    let piece = |w, h| (0, 0, w, h);
    SaveMenuAtlasRects {
        panel_tl: piece(4, 4),
        panel_tr: piece(4, 4),
        panel_bl: piece(4, 4),
        panel_br: piece(4, 4),
        panel_top: piece(24, 4),
        panel_bot: piece(24, 4),
        panel_left: piece(4, 21),
        panel_right: piece(4, 21),
        panel_interior: piece(32, 29),
        panel_filigree: piece(32, 29),
        cursor: piece(16, 16),
        tab_cap_l: piece(8, 20),
        tab_body: piece(16, 20),
        tab_cap_r: piece(8, 20),
        gauge_cap: piece(24, 16),
        gauge_trough: piece(56, 16),
        gauge_fill: piece(1, 6),
        gauge_box: piece(16, 16),
        gauge_digits: piece(60, 6),
        gauge_tip: piece(8, 16),
        gauge_100: piece(16, 6),
        battle: Some(chrome()),
        ..Default::default()
    }
}

fn chrome() -> legaia_engine_ui::BattleChromeRects {
    legaia_engine_ui::BattleChromeRects {
        plate_cap_l: (0, 0, 8, 20),
        plate_body: (0, 0, 16, 20),
        plate_cap_r: (0, 0, 8, 20),
        ..Default::default()
    }
}

type Built = (Vec<TextDraw>, Vec<Glide>);

/// One slide: its draws and glides at `pass` (`0` on the far seat,
/// [`PASSES`] at rest) for a surface.
struct Slide {
    name: String,
    /// To the right edge.
    right: bool,
    build: Box<dyn Fn(i32, (u32, u32)) -> Built>,
}

fn cluster(name: &str, phase: bcu::ChipPhase, offs: [i32; 4], keep: [bool; 4]) -> Slide {
    let right = offs.iter().zip(keep).any(|(o, k)| k && *o > 0);
    Slide {
        name: name.into(),
        right,
        build: Box::new(move |pass, (w, h)| {
            let font = legaia_font::synthetic_for_tests();
            let (origin, scale) = stage_transform(w, h);
            let chips = vec![("Attack".to_string(), true); phase.seats().len()];
            let views = bcu::command_chip_views(&chips);
            let frame = bcu::BattleCommandMenuFrame {
                chips: &views,
                cursor: None,
                phase,
                offsets: offs.map(|o| (at(o, pass), 0)),
                hidden: keep.map(|k| !k),
                dpad: false,
            };
            let mut draws = bcu::battle_command_menu_sprites(
                &chrome(),
                None,
                &frame,
                Default::default(),
                origin,
                scale,
            );
            let mut runs = Default::default();
            bcu::chip_plate_runs(&mut runs, &frame, [0; 4], 0);
            let at = draws.len();
            draws.extend(bcu::battle_command_chip_text(
                &font, &frame, [0; 4], &mut runs, at, origin, scale,
            ));
            let glides = bcu::chip_glides(&frame, offs, None, &draws, &runs, origin, scale);
            (draws, glides)
        }),
    }
}

fn hud(name: &str, right: bool, frame: fn(i32) -> BattleHudFrame<'static>) -> Slide {
    Slide {
        name: name.into(),
        right,
        build: Box::new(move |pass, surface| {
            let font = legaia_font::synthetic_for_tests();
            let rects = rects();
            let d = battle_hud_draws_for(
                &font,
                &BattleHudFrame {
                    surface,
                    chrome: Some(&rects),
                    ..frame(pass)
                },
                (0, 0),
            );
            let mut draws = d.sprites;
            draws.extend(d.text);
            (draws, d.glides)
        }),
    }
}

fn arts_frame(pass: i32, costs: [u16; 4]) -> ai::ArtsInputFrame<'static> {
    ai::ArtsInputFrame {
        bar_dy: 0,
        glides: &[],
        retreat: None,
        chip_slide: (pass < PASSES).then_some((pass as u8, PASSES as u8)),
        chip_exit: None,
        dpad: false,
        buffer: &[],
        spent: &[],
        chip_costs: costs,
        chip_icons: ai::ArtsInputFrame::PLAIN_CHIP_ICONS,
        pool: 100,
        pool_max: 100,
        plate_value: 100,
        list_page: None,
        list_pages: 0,
        phase: ai::ArtsInputScreen::Entering,
    }
}

/// Commit-log rows `slide_x` off their seats.
fn log_rows(slide_x: i32) -> &'static [legaia_engine_battle_vm::battle_commit_log::CommitLogRow] {
    use legaia_engine_battle_vm::battle_commit_log as log;
    let row = |name: &str, target: &str| log::CommitLogRow {
        name: name.into(),
        command: "Attack".into(),
        command_record: log::RECORD_CHIP_ATTACK,
        target: log::CommitLogTarget::Single(target.into()),
        side_label: None,
        target_badge: None,
        slide_x: slide_x as i16,
        slide_y: [0; 3],
    };
    Box::leak(Box::new([row("Vahn", "Gobu Gobu"), row("Noa", "Gimard")]))
}

/// Every battle HUD piece with a seat past the stage's side.
fn slides() -> Vec<Slide> {
    use bcu::ChipPhase as P;
    let all = [true; 4];
    let two = [true, true, false, false];
    let mut out = vec![
        cluster("ring arms", P::CommandRing, [168; 4], all),
        cluster(
            "ring arms less the chosen",
            P::CommandRing,
            [168; 4],
            [true, false, true, true],
        ),
        cluster("attack-mode prompt", P::AttackMode, [168, 168, 0, 0], two),
        cluster(
            "commit exit, Begin",
            P::CommitConfirm,
            [-148, 0, 0, 0],
            [true, false, false, false],
        ),
        cluster(
            "commit exit, Reselect",
            P::CommitConfirm,
            [0, 148, 0, 0],
            [false, true, false, false],
        ),
        cluster(
            "round prompt, Begin",
            P::RoundPrompt,
            [-148, 0, 0, 0],
            [true, false, false, false],
        ),
        cluster(
            "round prompt, Run",
            P::RoundPrompt,
            [0, 148, 0, 0],
            [false, true, false, false],
        ),
        hud("AP plate", true, |pass| BattleHudFrame {
            ap_plate_value: Some(100),
            ap_plate_dx: at(120, pass),
            ..Default::default()
        }),
        hud("target name, in", true, |pass| BattleHudFrame {
            target_select: Some(("Gobu Gobu", None)),
            target_select_glide: (pass < PASSES).then_some((pass as u8, PASSES as u8)),
            ..Default::default()
        }),
        hud("target name, out", true, |pass| BattleHudFrame {
            target_select: Some(("Gobu Gobu", None)),
            target_select_glide: (pass > 0).then(|| ((PASSES - pass) as u8, PASSES as u8)),
            target_select_leaving: true,
            ..Default::default()
        }),
        hud("commit log", false, |pass| BattleHudFrame {
            commit_log: log_rows(at(-320, pass)),
            ..Default::default()
        }),
    ];
    for (name, costs) in [
        ("arts chips", ai::ArtsInputFrame::FAVORED_CHIP_COSTS),
        ("arts chips, widened", [54, 42, 42, 54]),
    ] {
        out.push(Slide {
            name: name.into(),
            right: true,
            build: Box::new(move |pass, (w, h)| {
                let (origin, scale) = stage_transform(w, h);
                let rects = ai::ArtsInputAtlasRects::BAKED;
                let frame = arts_frame(pass, costs);
                let draws = ai::arts_input_chrome_draws(&rects, &frame, origin, scale);
                let glides = frame.chip_glides(&rects, origin, scale);
                // The bar stays; only the chips are on the slide.
                let top = origin.1 + 130 * scale as i32;
                let chips = draws.into_iter().filter(|d| d.dst.1 < top).collect();
                (chips, glides)
            }),
        });
    }
    out.push(Slide {
        name: "arts list".into(),
        right: false,
        build: Box::new(|pass, (w, h)| {
            let (origin, scale) = stage_transform(w, h);
            let dx = at(ai::LIST_OFFSCREEN_X - ai::LIST_RECT.0, pass);
            let (_, y, ww, hh) = ai::LIST_RECT;
            let draws = legaia_engine_ui::battle_hud_chrome::text_actor_frame_draws_for(
                &rects(),
                (ai::LIST_RECT.0 + dx, y, ww, hh),
                origin,
                scale,
            );
            let [x, _, fw, _] = ai::LIST_FRAME;
            let side = SideSlide::new([x, x + fw], dx, ai::LIST_OFFSCREEN_X - ai::LIST_RECT.0);
            let glide = Glide::sliding(
                ai::LIST_FRAME,
                legaia_engine_ui::ui_layout::glide_members(&draws),
                side,
            );
            (draws, vec![glide])
        }),
    });
    for right in [true, false] {
        out.push(Slide {
            name: format!("item {}", if right { "list" } else { "description" }),
            right,
            build: Box::new(move |pass, (w, h)| {
                let (origin, scale) = stage_transform(w, h);
                let frame = biu::BattleItemMenuFrame {
                    rows: &[biu::BattleItemRowView {
                        name: "Healing Leaf",
                        count: 5,
                        admissible: true,
                    }],
                    cursor: Some(0),
                    description: Some("Recover 200HP Ally"),
                    slide: biu::WindowSlide {
                        list: (at(biu::LIST_WINDOW_OFF_DX, pass), 0),
                        desc: (at(biu::DESC_WINDOW_OFF_DX, pass), 0),
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut draws =
                    biu::battle_item_window_sprites(&rects(), &frame, origin, scale, (-2, 0));
                draws.extend(biu::battle_item_window_text(
                    &legaia_font::synthetic_for_tests(),
                    &frame,
                    true,
                    origin,
                    scale,
                ));
                let glides =
                    biu::window_glides(biu::ITEM_SCREEN, &frame.slide, &draws, origin, scale);
                // The half this slide is.
                let g = if glides.len() == 1 {
                    let mid = origin.0 + 152 * scale as i32;
                    draws.retain(|d| (d.dst.0 + d.dst.2 as i32 / 2 >= mid) == right);
                    glides
                } else {
                    let g = glides[usize::from(!right)].clone();
                    draws.retain(|d| g.members.contains(&(d.dst, d.src)));
                    vec![g]
                };
                (draws, g)
            }),
        });
    }
    out
}

/// The columns a list spans, zero-sized draws aside.
fn span(draws: &[TextDraw]) -> Option<(i32, i32)> {
    draws
        .iter()
        .filter(|d| d.dst.2 > 0 && d.dst.3 > 0)
        .map(|d| (d.dst.0, d.dst.0 + d.dst.2 as i32))
        .reduce(|a, b| (a.0.min(b.0), a.1.max(b.1)))
}

/// Walk `slide` under `place` and report what stands wrong: on the far seat
/// or with its leading edge off the stage it is off the picture, it moves
/// one way, and no step is more than twice the slide's even one.
fn walk(
    slide: &Slide,
    what: &str,
    surface: (u32, u32),
    view_w: u32,
    place: impl Fn(&mut Vec<TextDraw>, &[Glide]),
    failures: &mut Vec<String>,
) {
    let (origin, scale) = stage_transform(surface.0, surface.1);
    let s = scale as i32;
    let picture = (
        (surface.0 - view_w) as i32 / 2,
        (surface.0 + view_w) as i32 / 2,
    );
    let mut edges = Vec::new();
    for pass in 0..=PASSES {
        let (mut draws, glides) = (slide.build)(pass, surface);
        assert!(!draws.is_empty(), "{}: draws", slide.name);
        let stage = span(&draws).expect("a span");
        place(&mut draws, &glides);
        let Some(placed) = span(&draws) else {
            edges.push(None);
            continue;
        };
        let off_stage = if slide.right {
            stage.0 >= origin.0 + 320 * s
        } else {
            stage.1 <= origin.0
        };
        let off_picture = if slide.right {
            placed.0 >= picture.1
        } else {
            placed.1 <= picture.0
        };
        if (off_stage || pass == 0) && !off_picture {
            failures.push(format!(
                "{} {what}: pass {pass} stands at {placed:?} in the picture {picture:?}",
                slide.name
            ));
        }
        edges.push(Some(if slide.right { placed.0 } else { -placed.1 }));
    }
    let drawn: Vec<i32> = edges.iter().flatten().copied().collect();
    let steps: Vec<i32> = drawn.windows(2).map(|p| p[0] - p[1]).collect();
    let even = (drawn[0] - drawn[drawn.len() - 1]) / steps.len().max(1) as i32;
    if steps.iter().any(|&d| d < 0 || d > 2 * even + 2 * s) {
        failures.push(format!("{} {what}: uneven steps {steps:?}", slide.name));
    }
}

#[test]
fn every_battle_slide_starts_and_ends_past_the_pictures_edge() {
    let mut failures = Vec::new();
    for slide in slides() {
        for (spec_name, spec) in specs() {
            for (surface, view_w) in FRAMES {
                let frame = LayoutFrame::new(surface.0, surface.1, view_w);
                assert!(frame.is_wide());
                walk(
                    &slide,
                    &format!("{spec_name} {surface:?}/{view_w}"),
                    surface,
                    view_w,
                    |draws, glides| {
                        apply_glides_spec(&spec, UiGroup::Battle, &frame, &mut [draws], glides)
                    },
                    &mut failures,
                );
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

/// The slide lands where the piece stands with no slide named, and the 4:3
/// picture is the builders' own on every pass.
#[test]
fn a_side_slide_lands_on_its_seat_and_leaves_the_stage_alone() {
    for slide in slides() {
        for (_, spec) in specs() {
            for (surface, view_w) in FRAMES {
                let frame = LayoutFrame::new(surface.0, surface.1, view_w);
                let (draws, glides) = (slide.build)(PASSES, surface);
                let (mut named, mut plain) = (draws.clone(), draws);
                apply_glides_spec(&spec, UiGroup::Battle, &frame, &mut [&mut named], &glides);
                apply_glides_spec(&spec, UiGroup::Battle, &frame, &mut [&mut plain], &[]);
                assert!(
                    glides.iter().all(|g| g.side.is_none()),
                    "{}: at rest",
                    slide.name
                );
                let (a, b) = (span(&named), span(&plain));
                // A list window is named at rest too, and keeps its own rule.
                if glides.is_empty() {
                    assert_eq!(a, b, "{} {surface:?}", slide.name);
                }
            }
            for surface in [(960, 720), (320, 240), (1440, 1080)] {
                let frame = LayoutFrame::new(
                    surface.0,
                    surface.1,
                    320 * stage_transform(surface.0, surface.1).1,
                );
                for pass in 0..=PASSES {
                    let (draws, glides) = (slide.build)(pass, surface);
                    let mut placed = draws.clone();
                    apply_glides_spec(&spec, UiGroup::Battle, &frame, &mut [&mut placed], &glides);
                    assert!(
                        placed
                            .iter()
                            .zip(&draws)
                            .all(|(a, b)| (a.dst, a.src) == (b.dst, b.src)),
                        "{}: 4:3 is untouched",
                        slide.name
                    );
                }
            }
        }
    }
}

/// A minigame's title banner starts with its centre on the stage's edge, part
/// of it in view: it stands so at the picture's edge, on the same frames, and
/// lands on the same seat. The stage's own picture is untouched.
#[test]
fn a_title_banner_stands_at_the_pictures_edge_as_at_the_stages() {
    use legaia_engine_ui::HudDraw;
    use legaia_engine_ui::ui_layout::banner_slide_x;
    let x_of = |d: Option<HudDraw>| match d {
        Some(HudDraw::Glyph { x, .. }) => Some(x),
        _ => None,
    };
    for draw in [
        legaia_engine_ui::banner_from_left_draw,
        legaia_engine_ui::banner_from_right_draw,
        legaia_engine_ui::banner_miss_draw,
    ] {
        let xs: Vec<i32> = (0..).map_while(|t| x_of(draw(t))).collect();
        assert!(xs[0] == 0 || xs[0] == 320, "starts on an edge: {}", xs[0]);
        for side in [0, 54, 120, 267] {
            let wide: Vec<i32> = xs.iter().map(|&x| banner_slide_x(160, x, side)).collect();
            for (&x, &w) in xs.iter().zip(&wide) {
                match x {
                    160 => assert_eq!(w, 160),
                    ..=0 => assert_eq!(w, x - side),
                    320.. => assert_eq!(w, x + side),
                    _ => assert!((w - 160).abs() >= (x - 160).abs()),
                }
                assert!(side != 0 || w == x);
            }
            let way = (xs[xs.len() - 1] - xs[0]).signum();
            assert!(wide.windows(2).all(|p| (p[1] - p[0]) * way >= 0));
        }
    }
}

/// The pause menu's and the shops' windows park past the stage's sides too
/// (`park_position` classes 2 and 6): each comes in from the picture's edge.
#[test]
fn every_menu_window_parks_past_the_pictures_edge() {
    // `[x, y, w, h]` of a frame and its park's offset: left of the stage by
    // its width and 0x14, right of it by 0xC (the frame's border inside).
    let homes = [[8, 16, 120, 120], [144, 16, 168, 200], [40, 60, 240, 100]];
    let mut failures = Vec::new();
    for group in [UiGroup::Menu, UiGroup::Shop] {
        for home in homes {
            for right in [true, false] {
                let off = if right {
                    324 - home[0]
                } else {
                    -(home[0] + home[2] + 4)
                };
                let slide = Slide {
                    name: format!("{group:?} window {home:?}"),
                    right,
                    build: Box::new(move |pass, (w, h)| {
                        let (o, s) = stage_transform(w, h);
                        let s = s as i32;
                        let q = TextDraw {
                            dst: (
                                o.0 + (home[0] + at(off, pass)) * s,
                                o.1 + home[1] * s,
                                (home[2] * s) as u32,
                                (home[3] * s) as u32,
                            ),
                            src: (0, 0, home[2] as u32, home[3] as u32),
                            color: [1.0; 4],
                        };
                        (vec![q], Vec::new())
                    }),
                };
                for (spec_name, spec) in specs() {
                    for (surface, view_w) in FRAMES {
                        let frame = LayoutFrame::new(surface.0, surface.1, view_w);
                        let (o, s) = stage_transform(surface.0, surface.1);
                        walk(
                            &slide,
                            &format!("{spec_name} {surface:?}/{view_w}"),
                            surface,
                            view_w,
                            |draws, _| {
                                let dx = (draws[0].dst.0 - o.0) / s as i32 - home[0];
                                let window = WindowElement {
                                    drawn: [home[0] + dx, home[1], home[2], home[3]],
                                    home,
                                    role: WindowRole::Open,
                                    reach: None,
                                    side: SideSlide::parked([home[0], home[0] + home[2]], dx),
                                };
                                apply_windows_spec(
                                    &spec,
                                    group,
                                    &frame,
                                    &mut [draws],
                                    Measure::default(),
                                    &[window],
                                );
                            },
                            &mut failures,
                        );
                    }
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}
