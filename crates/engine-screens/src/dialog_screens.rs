//! The dialog reading box both play hosts draw: the plain-string snapshot of
//! the live pager, its stage layout, and the box's sprite and text halves.
//!
//! Each host used to carry its own `DialogSnapshot`, `from_panel` and
//! `dialog_stage_layout`, and the two layouts disagreed on the box height
//! (see [`dialog_stage_layout`]).

use legaia_engine_core::world::World;
use legaia_engine_dialog::dialog::OwnedDialogPanel;
use legaia_engine_field::dialog_state::{DIALOG_BOX_SKIN, DialogBoxRegister};
use legaia_engine_ui::{SaveMenuAtlasRects, SpriteDraw, TextDraw};

/// A stage-pixel rect `(x, y, w, h)`.
pub type StageRect = (i32, i32, i32, i32);

/// Plain-string view of the live dialog panel, shared by the text and chrome
/// layers.
#[derive(Debug, Clone)]
pub struct DialogSnapshot {
    /// Current typed-out page, `|` (0x7C) separating rows.
    pub page: String,
    /// Whole pixels the rows draw above their slots (the pager window's
    /// scroll, `<= 0`).
    pub scroll_px: i32,
    /// The pager window's height in rows (`None` for the plain-MES panel,
    /// whose box grows with its page); also the text clip band.
    pub box_rows: Option<usize>,
    /// Decoded option labels when a picker menu is open (empty otherwise).
    pub options: Vec<String>,
    /// Selected option row.
    pub cursor: usize,
    /// The picker box's rect this frame, from the engine's slide
    /// (`OwnedDialogPanel::picker_rect`); `None` before it starts.
    pub picker_rect: Option<StageRect>,
    /// The picker box's slide along its row, `(where it stands, where it
    /// starts)` off its rest seat: the Yes / No box comes in from past the
    /// stage's right edge, the lists rise and have none.
    pub picker_slide: Option<(i32, i32)>,
    /// The option hand is drawn (the slide rests).
    pub picker_hand: bool,
    /// The option hand's idle bob (X, stage pixels).
    pub hand_bob: i32,
    /// The page mark's strip frame, `None` when the pager draws none (no
    /// wait, or an automatic press counting down).
    pub advance_icon: Option<u8>,
    /// The collapse ramp of a box going away (`_DAT_801F274C`), `0` otherwise.
    pub box_ramp: i32,
    /// The box origin, the scene block's `+0x12` / `+0x14`: `(0x26, 0x10)`
    /// unless op `0x4F` moved it.
    pub box_origin: (i32, i32),
    /// The widget record the frame draws in, `None` for a frameless box
    /// (`DialogBoxRegister::frame_skin`).
    pub box_skin: Option<u16>,
}

impl Default for DialogSnapshot {
    fn default() -> Self {
        let reg = DialogBoxRegister::SCENE_RESET;
        Self {
            page: String::new(),
            scroll_px: 0,
            box_rows: None,
            options: Vec::new(),
            cursor: 0,
            picker_rect: None,
            picker_slide: None,
            picker_hand: false,
            hand_bob: 0,
            advance_icon: None,
            box_ramp: 0,
            box_origin: (i32::from(reg.x), i32::from(reg.y)),
            box_skin: reg.frame_skin(),
        }
    }
}

/// Stage-pixel dialog box layout: the reading-box centre rect and the option
/// picker's rect when a menu is open.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DialogStageLayout {
    pub main: StageRect,
    pub picker: Option<StageRect>,
}

fn to_ascii(bytes: &[u8]) -> String {
    bytes
        .iter()
        .map(|&b| {
            if (0x20..=0x7E).contains(&b) {
                b as char
            } else {
                '?'
            }
        })
        .collect()
}

/// Snapshot one panel. `require_text` drops a panel whose page is empty (the
/// script-driven sources, between pages); the page mark's frame is the
/// world's read (`World::page_mark_frame`), which carries the retail
/// comparison's seat when one is set.
pub fn dialog_snapshot_from_panel(
    world: &World,
    panel: &OwnedDialogPanel,
    require_text: bool,
) -> Option<DialogSnapshot> {
    let page = legaia_engine_ui::dialog_page_string(&panel.page_bytes());
    // A collapsing box has no rows left and still draws, the call that
    // clears its rows at full height included.
    if require_text && page.is_empty() && !panel.box_collapsing() {
        return None;
    }
    let (options, cursor) = match (panel.menu_active(), panel.picker()) {
        (true, Some(_)) => (
            panel.picker_labels().iter().map(|l| to_ascii(l)).collect(),
            panel.picker_cursor(),
        ),
        _ => (Vec::new(), 0),
    };
    Some(DialogSnapshot {
        page,
        scroll_px: panel.scroll_px(),
        box_rows: panel.box_rows(),
        options,
        cursor,
        picker_rect: panel.picker_rect(),
        picker_slide: panel.picker_slide().and_then(|s| {
            let rest = i32::from(s.target.0);
            Some((s.rect()?.0 - rest, i32::from(s.start.0) - rest))
        }),
        picker_hand: panel.picker_hand_drawn(),
        hand_bob: panel.picker_hand_bob(),
        advance_icon: world.page_mark_frame(panel),
        box_ramp: panel.box_ramp(),
        box_origin: (
            i32::from(world.dialog.box_register.x),
            i32::from(world.dialog.box_register.y),
        ),
        box_skin: world.dialog.box_register.frame_skin(),
    })
}

/// The live dialog source this frame, in precedence order: the host's own
/// typed-out panel (`host_panel`, the native window's pre-field-VM fallback;
/// `None` on a host without one), then a title card's pager, the
/// cutscene-timeline / script panel and a card's held rows, then the
/// inline-script field-VM runner.
pub fn dialog_snapshot(
    world: &World,
    host_panel: Option<&OwnedDialogPanel>,
) -> Option<DialogSnapshot> {
    if let Some(panel) = host_panel {
        return dialog_snapshot_from_panel(world, panel, false);
    }
    world_dialog_snapshot(world).or_else(|| closing_box_snapshot(world))
}

/// The box a press closed, folding to its centre line: rows on the press's
/// own frame, then the empty box at the pager's reset height of three rows.
/// The battle overlay loads over the pager's, so none folds there.
fn closing_box_snapshot(world: &World) -> Option<DialogSnapshot> {
    if world.mode == legaia_engine_mode::mode::SceneMode::Battle {
        return None;
    }
    let ramp = world.dialog.pager_rest.box_ramp()?;
    let panel = world.dialog.closing_box.as_ref()?;
    let snap = dialog_snapshot_from_panel(world, panel, false)?;
    if ramp == 0 {
        return Some(DialogSnapshot {
            advance_icon: None,
            ..snap
        });
    }
    Some(DialogSnapshot {
        page: String::new(),
        scroll_px: 0,
        box_rows: Some(legaia_engine_dialog::dialog_window::WINDOW_ROWS),
        options: Vec::new(),
        cursor: 0,
        picker_rect: None,
        picker_slide: None,
        picker_hand: false,
        advance_icon: None,
        box_ramp: ramp,
        ..snap
    })
}

fn world_dialog_snapshot(world: &World) -> Option<DialogSnapshot> {
    // A context parked on a title card: the pager's box under its automatic
    // press, which draws no page mark while the press counts
    // (`0x801D9818..0x801D9828`).
    if let Some(panel) = world.card_pager_panel()
        && let Some(mut snap) = dialog_snapshot_from_panel(world, panel, true)
    {
        snap.advance_icon = None;
        return Some(snap);
    }
    if let Some(panel) = world.script_dialog_panel()
        && let Some(snap) = dialog_snapshot_from_panel(world, panel, true)
    {
        return Some(snap);
    }
    // The rows a card's press left up, until the next line takes them.
    if let Some(panel) = world.card_held_panel()
        && let Some(snap) = dialog_snapshot_from_panel(world, panel, true)
    {
        return Some(snap);
    }
    let inline = world.dialog.inline.as_ref()?;
    // Between boxes the pager still draws the box its last press dispatched
    // (`InlineDialogue::held_box`) - on the field: the battle overlay loads
    // over the pager's, so a talk that runs into its fight draws no box there.
    let held = (world.mode != legaia_engine_mode::mode::SceneMode::Battle)
        .then(|| inline.held_box.as_ref().map(|h| &h.panel))
        .flatten();
    inline
        .panel
        .as_ref()
        .and_then(|p| dialog_snapshot_from_panel(world, p, true))
        .or_else(|| dialog_snapshot_from_panel(world, held?, true))
}

/// The reading box's centre rect for a box `lines` rows tall at `origin`:
/// `(x, y, 0xF4, lines*0xF - 3)`.
///
/// `FUN_801D84D0` frames the box with `FUN_8002C69C(ctx+0x12, ctx+0x14 + y,
/// 0xF4, h - 8)` where `h = rows*0xF + 5` (`0x801D9964..0x801D99D4`, `rows`
/// the word at `0x801F2740`, scaled by the open ramp while it grows). The
/// origin is the scene block's pair, `(0x26, 0x10)` from the scene reset -
/// the top of the stage, with or without a picker - until op `0x4F` stores
/// another (`DialogBoxRegister`).
pub fn dialog_reading_box_rect(origin: (i32, i32), lines: i32) -> StageRect {
    (origin.0, origin.1, 0xF4, lines * 0xF - 3)
}

/// The page mark's X, a constant of the pager's call (`li a2,0x10a` at
/// `0x801D9834`): the mark does not follow a box op `0x4F` moved sideways.
pub const PAGE_MARK_X: i32 = 0x10A;

/// The reading box under the collapse ramp `a` (`0x801D9970..0x801D99A0`):
/// with `h` the frame height plus 8, it goes out at `y + h*a >> 13` and
/// `h*(0x1000 - a) >> 12` tall, so it shrinks to its centre line.
pub fn collapsed_box_rect(rect: StageRect, ramp: i32) -> StageRect {
    if ramp == 0 {
        return rect;
    }
    let (x, y, w, frame) = rect;
    let h = frame + 8;
    (
        x,
        y + ((h * ramp) >> 13),
        w,
        ((h * (0x1000 - ramp)) >> 12) - 8,
    )
}

/// The stage layout for a snapshot.
///
/// The box is `rows` tall where `rows` is the pager's own window height word
/// (`_DAT_801F2740`: three unless op `4C E0` set another). The frame height
/// at `0x801D9964` and the clip band at `0x801D98D8` both read that word with
/// no clamp, so a four- or five-row pager window frames four or five rows;
/// only the plain-MES panel (no window word) sizes off its page, clamped to
/// `3..=4` ([`legaia_engine_ui::dialog_reading_box_lines`]). The picker rect
/// is the engine's slide rect, drawn only while options are up.
pub fn dialog_stage_layout(snap: &DialogSnapshot) -> DialogStageLayout {
    let lines = legaia_engine_ui::dialog_reading_box_lines(&snap.page, snap.box_rows);
    DialogStageLayout {
        main: collapsed_box_rect(
            dialog_reading_box_rect(snap.box_origin, lines),
            snap.box_ramp,
        ),
        picker: if snap.options.is_empty() {
            None
        } else {
            snap.picker_rect
        },
    }
}

/// The picker box sliding in from past the stage's right edge, for the
/// widescreen UI layout: its own of `sprites` and `texts` (both in surface
/// pixels). `None` at rest and for a list, which rises from below.
pub fn dialog_picker_glide(
    snap: &DialogSnapshot,
    sprites: &[SpriteDraw],
    texts: &[TextDraw],
    origin: (i32, i32),
    scale: u32,
) -> Option<legaia_engine_ui::ui_layout::Glide> {
    use legaia_engine_ui::ui_layout::{Glide, SideSlide, draws_in};
    let (x, y, w, h) = legaia_engine_ui::dialog_window_footprint(dialog_stage_layout(snap).picker?);
    let (dx, off) = snap.picker_slide?;
    let rest = [x - dx, y, w, h];
    let side = SideSlide::new([rest[0], rest[0] + w], dx, off)?;
    let mut members = draws_in(sprites, [x, y, w, h], origin, scale);
    members.extend(draws_in(texts, [x, y, w, h], origin, scale));
    Some(Glide::sliding(rest, members, Some(side)))
}

/// The reading box's sprite half: the window chrome around the reading box
/// and the picker, the option hand once the slide rests (`FUN_8002B994`
/// kind 0) or, with no picker, the two-frame page mark while the pager waits
/// (kind 1).
pub fn dialog_box_chrome_draws(
    rects: &SaveMenuAtlasRects,
    snap: &DialogSnapshot,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    let lay = dialog_stage_layout(snap);
    let mut out = match snap.box_skin {
        // The fold's last frame is `-8` tall: its top and bottom borders
        // meet on the centre line, and the fill between them has no rows.
        Some(skin) if lay.main.3 >= -8 => {
            reading_box_frame_draws(rects, skin, lay.main, origin, scale)
        }
        _ => Vec::new(),
    };
    if let Some(prect) = lay.picker {
        out.extend(legaia_engine_ui::dialog_window_chrome_draws_for(
            rects, prect, origin, scale,
        ));
        if snap.picker_hand {
            push_cursor_prim(
                &mut out,
                legaia_engine_ui::dialog_option_hand_sprite(
                    rects,
                    (prect.0 + snap.hand_bob, prect.1),
                    snap.cursor,
                    origin,
                    scale,
                ),
            );
        }
    } else if let Some(frame) = snap.advance_icon {
        push_cursor_prim(
            &mut out,
            legaia_engine_ui::dialog_page_mark_sprite(
                legaia_engine_menus::save_menu_atlas::ATLAS_RECT_ADVANCE_ICON
                    [usize::from(frame) & 1],
                // `dialog_page_mark_sprite` hangs the mark `0x10` inside the
                // rect's right edge; the pager's X is its own constant.
                (
                    PAGE_MARK_X + 0x10 - lay.main.2,
                    lay.main.1,
                    lay.main.2,
                    lay.main.3,
                ),
                origin,
                scale,
            ),
        );
    }
    out
}

/// The reading box's frame in widget record `skin`, as the pager's
/// `FUN_8002C69C(x, y, 0xF4, h)` draws it after `FUN_80034B6C(skin)`.
///
/// Record `0x61` is the reading box's own translucent gradient. Records
/// `0`, `3` and `0x44` are the class-0 blue marble. Record `0x0B` - the one
/// other value a script on the disc stores, `4F 0B 26 50` on the ending's
/// closing card - is record `0x43`'s dark marble with bit `0x80` of its
/// palette byte raised, which makes the emitter's border sprites and the
/// fill's quads semi-transparent (`andi 0x80` at `0x8002C874` picks code
/// `0x66` over `0x64`, and at `0x8002BEF4` code `0x3E` over `0x3C`). A record
/// with no skin here draws the reading box's.
///
/// REF: FUN_8002C69C, FUN_8002BDC4, FUN_80034B6C
fn reading_box_frame_draws(
    rects: &SaveMenuAtlasRects,
    skin: u16,
    rect: StageRect,
    origin: (i32, i32),
    scale: u32,
) -> Vec<SpriteDraw> {
    let (x, y, w, h) = rect;
    let dark = |alpha: f32| {
        rects.class0_dark.as_ref().map(|dark| {
            let mut draws = legaia_engine_ui::battle_hud_chrome::class0_skin_frame_draws_at(
                dark,
                (x, y),
                (w, h + 8),
                origin,
                scale,
            );
            for d in &mut draws {
                d.color[3] = alpha;
            }
            draws
        })
    };
    let framed = match skin {
        DIALOG_BOX_SKIN => None,
        0 | 3 | 0x44 => Some(legaia_engine_ui::battle_hud_chrome::class0_box_draws_for(
            rects, rect, origin, scale,
        )),
        0x43 => dark(1.0),
        0x0B => dark(0.5),
        _ => None,
    };
    framed.unwrap_or_else(|| {
        legaia_engine_ui::dialog_window_chrome_draws_for(rects, rect, origin, scale)
    })
}

/// Both the picker hand and the page mark are `FUN_8002B994` calls (kinds
/// `0` and `1`), whose quad shows 15 texels over 16 pixels
/// (`legaia_engine_ui::cursor_prim_texel_span`).
fn push_cursor_prim(out: &mut Vec<SpriteDraw>, d: SpriteDraw) {
    let (body, edge) = legaia_engine_ui::cursor_prim_texel_span(d);
    out.push(body);
    out.extend(edge);
}

/// The reading box's text half, in **stage** pixels: the pager's row window
/// at the retail 15-px pitch from the box origin, offset by its scroll and
/// clipped to the rows band (`FUN_801D84D0` draws `FUN_80036888(row, 0, 0,
/// ctx+0x12, ctx+0x14 + (scroll >> 4) + i*0xF)`), then the picker labels.
pub fn dialog_box_text_draws(
    font: &legaia_font::Font,
    snap: &DialogSnapshot,
    has_chrome: bool,
) -> Vec<TextDraw> {
    let lay = dialog_stage_layout(snap);
    let (bx, by, _, _) = lay.main;
    let mut out = legaia_engine_ui::dialog_reading_box_text_draws_for(
        font,
        &snap.page,
        (bx, by),
        snap.scroll_px,
        snap.box_rows,
    );
    if let Some((px, py, _, _)) = lay.picker {
        out.extend(legaia_engine_ui::dialog_picker_label_draws_for(
            font,
            &snap.options,
            snap.cursor,
            (px, py),
            has_chrome,
        ));
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A closed box keeps its rows for the press's frame, folds empty for
    /// four calls at frame step 2 and is gone on the next, with no talk left
    /// to own it. The rects are the ones `geremi`'s arts master's box draws.
    #[test]
    fn a_closed_box_folds_to_its_centre_line() {
        let mut world = World::new();
        world.mode = legaia_engine_mode::mode::SceneMode::Field;
        let bytes = std::sync::Arc::new(b"\x1FHi\0\x48".to_vec());
        let mut panel = OwnedDialogPanel::at_segment(bytes, 0);
        for _ in 0..200 {
            panel.tick();
        }
        let held = legaia_engine_field::inline_dialogue::HeldBox::after_press(&panel, Some(0x48));
        assert!(dialog_snapshot(&world, None).is_none());
        world.dialog.close_box(&held);
        let press = dialog_snapshot(&world, None).expect("the press's own frame draws");
        assert_eq!((press.page.as_str(), press.advance_icon), ("Hi", None));
        let mut folds = Vec::new();
        for _ in 0..4 {
            world.dialog.step_pager_rest(2);
            let snap = dialog_snapshot(&world, None).expect("the fold draws");
            assert!(snap.page.is_empty());
            let (_, y, _, h) = dialog_stage_layout(&snap).main;
            folds.push((y - 8, h + 16));
            let draws = dialog_box_chrome_draws(&test_rects(), &snap, (0, 0), 1);
            assert!(!draws.is_empty());
        }
        assert_eq!(folds, [(14, 45), (20, 33), (26, 20), (33, 8)]);
        world.dialog.step_pager_rest(2);
        assert!(dialog_snapshot(&world, None).is_none());
        // The battle overlay loads over the pager's.
        world.dialog.close_box(&held);
        world.mode = legaia_engine_mode::mode::SceneMode::Battle;
        assert!(dialog_snapshot(&world, None).is_none());
    }

    /// Atlas cells with the system-UI skin's tile sizes.
    fn test_rects() -> SaveMenuAtlasRects {
        SaveMenuAtlasRects {
            panel_tl: (0, 0, 4, 4),
            panel_tr: (0, 0, 4, 4),
            panel_bl: (0, 0, 4, 4),
            panel_br: (0, 0, 4, 4),
            panel_top: (0, 0, 24, 4),
            panel_bot: (0, 0, 24, 4),
            panel_left: (0, 0, 4, 24),
            panel_right: (0, 0, 4, 24),
            cursor: (0, 0, 16, 16),
            dialog_fill: (0, 0, 1, 32),
            ..Default::default()
        }
    }

    /// The standard reading box: 3 rows, centre rect `(0x26, 0x10, 0xF4,
    /// 0x2A)` - the geometry the `v0_1_tetsu_dialogue_accept` capture pins.
    #[test]
    fn standard_reading_box_is_three_rows_at_the_top() {
        let snap = DialogSnapshot {
            box_ramp: 0,
            box_rows: Some(3),
            ..Default::default()
        };
        assert_eq!(dialog_stage_layout(&snap).main, (0x26, 0x10, 0xF4, 0x2A));
    }

    /// A pager window word other than 3 frames that many rows: retail reads
    /// `_DAT_801F2740` unclamped for both the frame and the clip band.
    #[test]
    fn the_pager_window_word_sets_the_box_height() {
        let snap = DialogSnapshot {
            box_ramp: 0,
            box_rows: Some(5),
            ..Default::default()
        };
        assert_eq!(dialog_stage_layout(&snap).main.3, 5 * 0xF - 3);
    }

    /// Op `0x4F`'s origin moves the box, its rows and the page mark's row;
    /// the mark's column is the pager's constant.
    #[test]
    fn a_moved_box_keeps_the_page_mark_in_its_column() {
        let rects = test_rects();
        let font = legaia_font::Font::placeholder();
        let mark_x = |origin| {
            let snap = DialogSnapshot {
                page: "abc".to_string(),
                box_rows: Some(3),
                advance_icon: Some(0),
                box_origin: origin,
                ..Default::default()
            };
            let lay = dialog_stage_layout(&snap);
            assert_eq!((lay.main.0, lay.main.1), origin);
            let text = dialog_box_text_draws(&font, &snap, true);
            assert!(
                text.iter()
                    .all(|d| d.dst.0 >= origin.0 && d.dst.1 >= origin.1 - 1)
            );
            let draws = dialog_box_chrome_draws(&rects, &snap, (0, 0), 1);
            // The mark is the last sprite pushed (body, then its edge).
            let mark = draws[draws.len() - 2];
            (mark.dst.0, mark.dst.1)
        };
        assert_eq!(mark_x((0x26, 0x10)), (PAGE_MARK_X, 0x10 + 3 * 0xF - 0x13));
        assert_eq!(mark_x((0x58, 0x58)), (PAGE_MARK_X, 0x58 + 3 * 0xF - 0x13));
    }

    /// Frame style `1` draws the rows and no frame: only the page mark is
    /// left of the chrome pass.
    #[test]
    fn a_frameless_box_draws_no_chrome() {
        let rects = test_rects();
        let framed = DialogSnapshot {
            page: "abc".to_string(),
            box_rows: Some(3),
            ..Default::default()
        };
        assert_eq!(framed.box_skin, Some(DIALOG_BOX_SKIN));
        assert!(!dialog_box_chrome_draws(&rects, &framed, (0, 0), 1).is_empty());
        let frameless = DialogSnapshot {
            box_skin: None,
            box_origin: (0x38, 0x5A),
            ..framed
        };
        assert!(dialog_box_chrome_draws(&rects, &frameless, (0, 0), 1).is_empty());
        let font = legaia_font::Font::placeholder();
        assert!(!dialog_box_text_draws(&font, &frameless, false).is_empty());
    }

    /// The plain-MES panel grows with its page, three to four rows.
    #[test]
    fn a_plain_page_sizes_three_to_four_rows() {
        for (page, rows) in [("a", 3), ("a|b|c|d", 4), ("a|b|c|d|e", 4)] {
            let snap = DialogSnapshot {
                box_ramp: 0,
                page: page.to_string(),
                ..Default::default()
            };
            assert_eq!(dialog_stage_layout(&snap).main.3, rows * 0xF - 3);
        }
    }

    /// The Yes / No box starts past a widened picture's edge, not the
    /// stage's, and is off the picture whenever it is off the stage; the
    /// reading box beside it never moves, and the 4:3 lists are untouched.
    #[test]
    fn the_picker_slides_in_from_the_pictures_edge() {
        use legaia_engine_camera::widescreen::UiLayoutPreset;
        use legaia_engine_dialog::dialog_picker_slide::PickerSlide;
        use legaia_engine_ui::ui_layout::{LayoutFrame, UiGroup, apply_glides};
        let font = legaia_font::synthetic_for_tests();
        for (w, h) in [
            (960, 720),
            (1920, 1080),
            (1920, 1200),
            (3440, 1440),
            (3840, 1080),
        ] {
            let frame = LayoutFrame::new(w, h, w);
            let (origin, scale) = (frame.origin, frame.scale);
            for preset in [UiLayoutPreset::Wide, UiLayoutPreset::WideLarge] {
                let mut slide = PickerSlide::pressed(0x2A);
                let mut last: Option<(i32, i32)> = None;
                let mut main = None;
                loop {
                    slide.call(2);
                    let rect = slide.rect().expect("a box");
                    let rest = i32::from(slide.target.0);
                    let snap = DialogSnapshot {
                        page: "Stay the night?".into(),
                        box_rows: Some(3),
                        options: vec!["Yes".into(), "No".into()],
                        picker_rect: Some(rect),
                        picker_slide: Some((rect.0 - rest, i32::from(slide.start.0) - rest)),
                        ..Default::default()
                    };
                    let mut sprites = dialog_box_chrome_draws(&test_rects(), &snap, origin, scale);
                    let mut texts = dialog_box_text_draws(&font, &snap, true);
                    legaia_engine_ui::scale_stage_text_draws(&mut texts, origin, scale);
                    let glide = dialog_picker_glide(&snap, &sprites, &texts, origin, scale);
                    assert_eq!(glide.is_some(), slide.count != 0);
                    let (was, n) = (sprites.clone(), sprites.len());
                    let glides: Vec<_> = glide.into_iter().collect();
                    apply_glides(
                        preset,
                        UiGroup::Dialogue,
                        &frame,
                        &mut [&mut sprites, &mut texts],
                        &glides,
                    );
                    if w == 960 {
                        assert!(sprites.iter().zip(&was).all(|(a, b)| a.dst == b.dst));
                    }
                    // The picker's chrome is the second half of the list.
                    let span = |d: &[SpriteDraw]| {
                        let l = d.iter().map(|d| d.dst.0).min().expect("draws");
                        let r = d.iter().map(|d| d.dst.0 + d.dst.2 as i32).max();
                        (l, r.expect("draws"))
                    };
                    let split = (0..n)
                        .find(|&i| was[i].dst.1 >= origin.1 + 66 * scale as i32)
                        .expect("the picker's frame");
                    let (box_at, now) = (span(&sprites[..split]), span(&sprites[split..]));
                    assert_eq!(*main.get_or_insert(box_at), box_at, "the box stands still");
                    if rect.0 - 8 >= 320 {
                        assert!(now.0 >= w as i32, "{preset:?} {w}x{h}: {now:?}");
                    }
                    if let Some(l) = last {
                        assert!(now.0 < l.0, "{preset:?} {w}x{h}: one way");
                    }
                    last = Some(now);
                    if slide.count == 0 {
                        break;
                    }
                }
            }
        }
    }
}
