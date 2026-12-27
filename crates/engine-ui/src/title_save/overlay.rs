//! The save-select screen as **one** composition: the panel title and pill
//! rows, the pills and their cursor, the "Now checking" beat, the preview's
//! block grid + info panel (or its caption), and the confirm messagebox -
//! both halves, text and sprites.
//!
//! Every play host reaches the same screen from two doors (the boot Continue
//! -> Load path and the pause menu's Load / Save rows), and each host used to
//! sequence the overlays itself, the text half in one function and the
//! sprite half in another. The page also returned before its text overlays
//! whenever the chrome atlas was absent, so a session without the atlas
//! showed the title and nothing else where the native window still printed
//! every line. Here the text half always draws and the sprite half draws
//! when `rects` is present, with the atlas-only label sprites switching the
//! text half's ASCII stand-ins off.
//!
//! The model comes from `legaia_engine_menus::save_select::overlay_model`,
//! which a host borrows into [`SaveSelectOverlayView`]; the slide positions
//! are resolved here from the session's two 12-bit timers because the
//! endpoints are this crate's constants.

use crate::*;

/// The picked block's preview: the 5x3 grid, the info panel (or its
/// caption when the block holds nothing loadable) and the panel's slide.
#[derive(Clone, Copy)]
pub struct SaveSelectPreviewView<'a> {
    pub cells: &'a [SlotGridCell],
    /// The focused grid cell.
    pub cell: u8,
    pub info: Option<SlotInfoView<'a>>,
    pub caption: Option<&'a str>,
    /// The block whose face and badge the caption carries: "Able to save."
    /// on a Save (view mode 3, `0x801E0EB8`). `None` for every other
    /// caption, which is the one line alone.
    pub caption_icon: Option<u8>,
    /// The focused cell draws lit, with the hand beside it.
    pub cell_lit: bool,
    /// The info panel's slide delta from its parked y (`0` = landed).
    pub panel_y_offset: i32,
    /// The grid's slide timer ([`slot_preview_grid_draws_at`]).
    pub grid_t: u16,
}

/// A save-select screen for [`save_select_overlay_draws`].
#[derive(Clone, Copy)]
pub struct SaveSelectOverlayView<'a> {
    /// The disc's own wording of the screen's fixed lines; the strings of
    /// this view are the USA disc's. `None` draws those.
    pub text: Option<&'a legaia_game_tables::save_text::SaveScreenText>,
    /// The header tab's word (`Load` / `Save`); empty draws no tab.
    pub title: &'a str,
    pub rows: &'a [SaveSelectRow<'a>],
    /// The row the text cursor sits on.
    pub cursor: usize,
    /// Only the committed card's pill, sliding up under the panel.
    pub single_pill: bool,
    /// Which pills draw.
    pub pills: &'a [u8],
    /// Draw the pointing hand on the pill row, at this row.
    pub pill_cursor: Option<usize>,
    /// The pills' grey (`0x80` is full): retail fades them in on the
    /// title's Continue screen.
    pub pill_shade: u8,
    /// The session's slide timer (`0..=0x1000`): the pill relocation and the
    /// "Now checking" panel ride it.
    pub slide_t: u16,
    /// The info-panel timer.
    pub info_t: u16,
    pub now_checking: bool,
    /// The "Now checking" dialog's own slide timer (retail `DAT_801ef160`).
    pub now_checking_t: u16,
    /// A card-operation messagebox over the preview: the write / read beat
    /// and the result line after a confirmed Save or Load (two lines; an
    /// empty second line centres the first). Drawn on the "Now checking"
    /// panel.
    pub banner: Option<CardBannerView<'a>>,
    pub preview: Option<SaveSelectPreviewView<'a>>,
    /// The confirm prompt and its Yes / No cursor.
    pub confirm: Option<(&'a str, u8)>,
    /// The confirm box's own slide timer (retail `DAT_801ef1a4`).
    pub confirm_t: u16,
    /// The current place name, for a screen opened from the game rather
    /// than the title: retail's header tab carries a second box beside it
    /// holding the string `_DAT_8007B44C` points at, whenever the title
    /// flag `_DAT_8007BB00` is clear (`0x801E1D7C..0x801E1DBC`). `None`
    /// on the title's Continue screen.
    pub location_tab: Option<&'a str>,
    /// Stage pixels the view shows past each side of the stage, where the
    /// widescreen UI layout places the screen
    /// (`ui_layout::LayoutFrame::side_room`); `0` is retail's screen. The
    /// pieces that slide in from the right start that much further out, so
    /// they come in from the frame's edge as they do from the stage's.
    pub side: i32,
}

/// The in-game location box beside the header tab:
/// `FUN_801E36C4(48 + 0xA0, 6, 0xBF, 0xD)` through the messagebox
/// inflation, footprint `(208 - 95 - 10, 4, 191 + 16, 13 + 16)`.
pub const SAVE_SELECT_LOCATION_TAB_RECT: (i32, i32, i32, i32) = (103, 4, 207, 29);
/// Where the location string starts: the raw emitter at `(48 + 0x40, 6 + 6)`.
pub const SAVE_SELECT_LOCATION_TAB_TEXT: (i32, i32) = (112, 12);

/// [`save_select_overlay_draws`]'s output.
#[derive(Default)]
pub struct SaveSelectOverlayDraws {
    pub texts: Vec<TextDraw>,
    pub sprites: Vec<SpriteDraw>,
    /// The active panel's subtractive darkening, when one is up: see
    /// [`SaveScreenDarken`].
    pub darken: Option<SaveScreenDarken>,
}

/// The darkening `FUN_801E1C1C` pushes under its active panel:
/// `FUN_80024EE4(1, 2, grey * 0x010101)` - one full-screen `B - F` quad
/// (ABR `2`) linked into the same ordering-table bucket the panel uses, after
/// the panel's own primitives. A later link in a bucket draws earlier, so the
/// quad lands **under** the panel and **over** everything the dispatcher's
/// tail links afterwards (header tab, pill, grid, info panel) and every deeper
/// bucket. The grey level is per mode, off the panel's own slide timer:
///
/// | Mode | Panel | Grey |
/// |---|---|---|
/// | `0` | "Now checking" | `min(DAT_801EF160 >> 5, 0x50)` (`0x801E1D14..0x801E1D34`) |
/// | `3` | the confirm | `min(DAT_801EF1A4 >> 5, 0x50)` (same tail) |
/// | `4` | the write / read panel | `min(_DAT_801F01CC >> 4, 0xFF)` (`0x801E2D50..0x801E2D88`) |
///
/// `sprite` indexes [`SaveSelectOverlayDraws::sprites`]: that entry is the
/// quad (a white texel tinted `grey / 255`), to be blended `B - F`; every
/// sprite before it is under the darkening. Both hosts draw their text after
/// their sprites, so each text under it carries the grey in its tint's alpha
/// (`ui_tint::subtract_alpha`): the native text shader subtracts it after
/// the modulation, and the browser page draws those texts before its
/// subtraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SaveScreenDarken {
    pub sprite: usize,
    pub level: u8,
}

/// Mode `0` / `3`'s grey for a slide timer `t`.
fn darken_level_small(t: u16) -> u8 {
    (i32::from(t) >> 5).min(0x50) as u8
}

/// Mode `4`'s grey for its slide timer `t`.
fn darken_level_panel(t: u16) -> u8 {
    (i32::from(t) >> 4).min(0xFF) as u8
}

/// Push the darkening quad under the panel about to be emitted and darken
/// the texts already emitted. A zero level pushes nothing. The quad covers
/// the stage and the `side` of room past it a piece may be sliding through.
fn darken_under(
    out: &mut SaveSelectOverlayDraws,
    level: u8,
    rects: Option<&SaveMenuAtlasRects>,
    stage_origin: (i32, i32),
    stage_scale: u32,
    side: i32,
) {
    if level == 0 || out.darken.is_some() {
        return;
    }
    let g = f32::from(level) / 255.0;
    // With the quad, each opaque text under it carries the grey in its alpha
    // (`ui_tint::subtract_alpha`) and the hosts take it off after the texture
    // modulation, as retail's quad does: a glyph's outline texel floors at
    // black where a darkened tint left it two 5-bit steps over. Without the
    // quad (no atlas) the tint is darkened, which is exact for the ink.
    let marked = rects.is_some();
    for t in &mut out.texts {
        if marked && t.color[3] == 1.0 {
            t.color[3] = legaia_render_kernels::ui_tint::subtract_alpha(level);
            continue;
        }
        for c in &mut t.color[..3] {
            *c = (*c - g).max(0.0);
        }
    }
    if rects.is_none() {
        return;
    }
    let scale = stage_scale.max(1);
    let (tx, ty, _, _) = legaia_ui_formats::title_pak::SAVE_MENU_ATLAS_WHITE_TEXEL;
    // PSX mode takes the flat quad's colour as the GPU cuts it, `grey >> 3`;
    // the white texel's own 5-bit modulate of `grey / 255` reads a step under.
    let quad = if legaia_render_kernels::ui_tint::fill_rows() {
        f32::from(level >> 3) / 31.0
    } else {
        g
    };
    out.darken = Some(SaveScreenDarken {
        sprite: out.sprites.len(),
        level,
    });
    out.sprites.push(SpriteDraw {
        dst: (
            stage_origin.0 - side * scale as i32,
            stage_origin.1,
            (STAGE_W + 2 * side) as u32 * scale,
            STAGE_H as u32 * scale,
        ),
        src: (tx + 1, ty + 1, 2, 2),
        color: [quad, quad, quad, 1.0],
    });
}

/// The stage the darkening quad covers (retail's 320x240 display rect).
const STAGE_W: i32 = 320;
/// Companion to [`STAGE_W`].
const STAGE_H: i32 = 240;

/// Retail's slide, `FUN_801E1C1C`: `start + (target - start) * t / 0x1000`
/// (the engine's `save_select::interpolate_anim`).
fn slide(start: i32, target: i32, t: u16) -> i32 {
    start + (target - start) * i32::from(t) / 0x1000
}

/// How much further right a piece `t` into its slide stands for `side`
/// stage pixels of room past the stage.
fn slide_room(side: i32, t: u16) -> i32 {
    side * (0x1000 - i32::from(t.min(0x1000))) / 0x1000
}

/// Move the draws from `start` on `dx` stage pixels right.
fn shift_right(draws: &mut [TextDraw], dx: i32, stage_scale: u32) {
    for d in draws {
        d.dst.0 += dx * stage_scale.max(1) as i32;
    }
}

/// Compose the save-select screen. `rects` is the system-UI atlas; without
/// it only the text half draws, with ASCII stand-ins for the cursor and the
/// info panel's labels.
pub fn save_select_overlay_draws(
    font: &legaia_font::Font,
    rects: Option<&SaveMenuAtlasRects>,
    view: &SaveSelectOverlayView<'_>,
    stage_origin: (i32, i32),
    stage_scale: u32,
) -> SaveSelectOverlayDraws {
    let chrome = rects.is_some();
    let own = |usa: &str| view.text.map_or_else(|| usa.to_string(), |t| t.get(usa));
    let banner = view.banner.as_ref().map(|b| {
        (
            [own(b.lines.0), own(b.lines.1), own(b.note)],
            CardBannerView { ..*b },
        )
    });
    let banner = banner.as_ref().map(|(own, b)| CardBannerView {
        lines: (&own[0], &own[1]),
        note: &own[2],
        ..*b
    });
    // Once the write / read panel has slid all the way in, retail stops
    // drawing everything under it: the dispatcher's shared tail emits the
    // header tab, the pill and the block grid only while the panel's slide
    // timer `_DAT_801F01CC` is short of `0x1000` (`0x801DFCDC..0x801DFCE4`
    // in `FUN_801DD35C`), and the panel's own subtractive push
    // (`FUN_80024EE4(1, 2, t >> 4)`) has blacked the frame by then. The
    // result line keeps the parked timer, so it sits on black too. That
    // push still runs on every parked frame - mode 4 reaches
    // `0x801E2D50..0x801E2D88` whatever the timer reads, grey `0xFF` once it
    // has parked - so the quad goes in under the panel here too: without it
    // whatever the host drew under the overlay (the field behind a pause-menu
    // save) stayed lit around the panel.
    if let Some(banner) = banner.as_ref()
        && banner.slide_t >= 0x1000
    {
        let mut out = SaveSelectOverlayDraws::default();
        if banner.work {
            darken_under(
                &mut out,
                darken_level_panel(banner.slide_t),
                rects,
                stage_origin,
                stage_scale,
                view.side,
            );
        }
        let block = view.preview.as_ref().map(|p| p.cell);
        let (sprites, texts) =
            card_banner_draws_for(font, rects, banner, block, stage_origin, stage_scale);
        out.sprites.extend(sprites);
        out.texts.extend(texts);
        // A clean result line fades to black on the launch ramp: the
        // dispatcher's top pushes the quad at the front link, over
        // everything (`0x801DD774..0x801DD7B8`).
        darken_under(
            &mut out,
            darken_level_panel(banner.fade_t),
            rects,
            stage_origin,
            stage_scale,
            view.side,
        );
        return out;
    }
    let mut out = SaveSelectOverlayDraws {
        texts: save_select_draws_for(
            font,
            &own(view.title),
            view.rows,
            view.cursor,
            None,
            stage_origin,
            stage_scale,
            !chrome,
        ),
        sprites: Vec::new(),
        darken: None,
    };
    if let Some(rects) = rects {
        // The committed card's pill slides on SLOT 1's track whichever card
        // it is: mode 2 of `FUN_801E1C1C` draws the one quad, its tile picked
        // by `_DAT_8007B834`, at the slid point itself (`0x801E2284..`), so
        // SLOT 2's pill leaves from SLOT 1's row and parks under the panel
        // too. The pill drawer adds a pitch per card index; take it back off.
        // PORT: FUN_801E1C1C (mode `2`, `0x801E2284..0x801E24CC`, the committed pill)
        let row = view.pills.first().map_or(0, |&p| i32::from(p));
        let anchor = if view.single_pill {
            (
                slide(
                    SAVE_SELECT_SLOT1_POS.0,
                    SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE.0,
                    view.slide_t,
                ),
                slide(
                    SAVE_SELECT_SLOT1_POS.1,
                    SAVE_SELECT_SLOT1_POS_LOAD_ACTIVE.1,
                    view.slide_t,
                ) - row * SAVE_SELECT_SLOT_PITCH_Y,
            )
        } else {
            SAVE_SELECT_SLOT1_POS
        };
        let start = out.sprites.len();
        out.sprites.extend(save_select_chrome_draws_for(
            rects,
            view.pills,
            anchor,
            stage_origin,
            stage_scale,
        ));
        if view.title.is_empty() {
            out.sprites
                .retain(|s| s.src == rects.slot1 || s.src == rects.slot2);
        }
        // The browsing row only: with the slide timer running, mode 2 takes
        // the committed pill's path at full grey (`0x801E1DD4`).
        let grey = if view.single_pill {
            1.0
        } else {
            f32::from(view.pill_shade) / 128.0
        };
        for s in &mut out.sprites[start..] {
            if s.src == rects.slot1 || s.src == rects.slot2 {
                // Retail takes the pill's silhouette off the screen behind
                // and adds its texels, both at the grey, so an early pill
                // shows the art through. The art is no brighter than half
                // white, so it is gone by half the ramp: a cover of twice
                // the grey, the texels at the grey.
                let cover = (2.0 * grey).min(1.0);
                for c in &mut s.color[..3] {
                    *c *= if cover > 0.0 { grey / cover } else { 0.0 };
                }
                s.color[3] *= cover;
            }
        }
        if view.location_tab.is_some() {
            nine_slice_panel_into(
                &mut out.sprites,
                rects,
                SAVE_SELECT_LOCATION_TAB_RECT,
                stage_origin,
                stage_scale,
                false,
            );
        }
        if let Some(row) = view.pill_cursor {
            out.sprites.push(save_select_cursor_draw_for(
                rects,
                row,
                stage_origin,
                stage_scale,
            ));
        }
    }
    if let Some(place) = view.location_tab {
        let scale = stage_scale.max(1);
        let (x, y) = SAVE_SELECT_LOCATION_TAB_TEXT;
        for g in &font.layout_ascii(place).glyphs {
            out.texts.push(TextDraw {
                dst: (
                    stage_origin.0 + (x + g.dst_x) * scale as i32,
                    stage_origin.1 + (y + g.dst_y) * scale as i32,
                    g.width * scale,
                    g.height * scale,
                ),
                src: (g.atlas_x, g.atlas_y, g.width, g.height),
                color: SAVE_SELECT_TITLE_COLOR,
            });
        }
    }
    // The preview is linked after the "Now checking" panel, so under its
    // darkening and its box: drawn first here (the grid and the empty info
    // panel come up under the dialog once the card answers).
    if let Some(p) = view.preview.as_ref() {
        if let Some(rects) = rects {
            let start = out.sprites.len();
            out.sprites.extend(slot_preview_grid_draws_at(
                rects,
                p.cells,
                // No cell takes the light or the hand under a card notice.
                if p.cell_lit { p.cell } else { u8::MAX },
                p.grid_t,
                stage_origin,
                stage_scale,
            ));
            shift_right(
                &mut out.sprites[start..],
                slide_room(view.side, p.grid_t),
                stage_scale,
            );
            out.sprites.extend(slot_info_panel_draws_for(
                rects,
                p.info.as_ref(),
                p.panel_y_offset,
                stage_origin,
                stage_scale,
            ));
        }
        out.texts.extend(slot_info_panel_text_draws_for(
            font,
            p.info.as_ref(),
            p.panel_y_offset,
            stage_origin,
            stage_scale,
            rects,
        ));
        if p.info.is_none()
            && let Some(caption) = p.caption
        {
            if let (Some(rects), Some(block)) = (rects, p.caption_icon) {
                out.sprites.extend(slot_info_caption_sprites_for(
                    rects,
                    block,
                    p.panel_y_offset,
                    stage_origin,
                    stage_scale,
                ));
            }
            out.texts.extend(slot_info_caption_draws_for(
                font,
                &own(caption),
                p.panel_y_offset,
                stage_origin,
                stage_scale,
            ));
        }
    }
    let draw_banner = |out: &mut SaveSelectOverlayDraws| {
        let Some(banner) = banner.as_ref() else {
            return;
        };

        if banner.work {
            darken_under(
                out,
                darken_level_panel(banner.slide_t),
                rects,
                stage_origin,
                stage_scale,
                view.side,
            );
        }
        let block = view.preview.as_ref().map(|p| p.cell);
        let (mut sprites, mut texts) =
            card_banner_draws_for(font, rects, banner, block, stage_origin, stage_scale);
        let room = slide_room(view.side, banner.x_t);
        shift_right(&mut sprites, room, stage_scale);
        shift_right(&mut texts, room, stage_scale);
        if rects.is_some()
            && let Some((x, y, w, h)) = super::now_checking::card_banner_frame(Some(font), banner)
        {
            let mut frames = vec![(x + room, y, w, h)];
            if banner.work {
                let (x, y, w, h) = super::now_checking::card_work_tube_frame(banner);
                frames.push((x + room, y, w, h));
            }
            occlude_text_under_frames(&mut out.texts, &frames, stage_origin, stage_scale);
        }
        out.sprites.extend(sprites);
        out.texts.extend(texts);
    };
    // A one-line box stands under the "Now checking" dialog as that slides out
    // (a card notice comes up on the scan's last frame), the write panel over
    // everything.
    if view.banner.as_ref().is_some_and(|b| !b.work) {
        draw_banner(&mut out);
    }
    if view.now_checking {
        darken_under(
            &mut out,
            darken_level_small(view.now_checking_t),
            rects,
            stage_origin,
            stage_scale,
            view.side,
        );
        let x = slide(
            NOW_CHECKING_SLIDE_START_X,
            NOW_CHECKING_SLIDE_TARGET_X,
            view.now_checking_t,
        );
        let offset = (
            x - NOW_CHECKING_SLIDE_TARGET_X + slide_room(view.side, view.now_checking_t),
            0,
        );
        if let Some(rects) = rects {
            let (px, py) = NOW_CHECKING_PANEL_POS;
            let (pw, ph) = NOW_CHECKING_PANEL_SIZE;
            occlude_text_under_frames(
                &mut out.texts,
                &[(px + offset.0, py + offset.1, pw as i32, ph as i32)],
                stage_origin,
                stage_scale,
            );
            out.sprites.extend(now_checking_panel_draws_for(
                rects,
                stage_origin,
                stage_scale,
                offset,
            ));
        }
        out.texts.extend(card_banner_text_draws_for(
            font,
            (&own("Now checking."), &own("Do not remove MEMORY CARD")),
            stage_origin,
            stage_scale,
            offset,
        ));
    }
    // The confirm is retail's centred messagebox (mode 3 of the slide-in
    // primitive), sliding up from below the stage on top of the preview.
    if let Some((prompt, cursor)) = view.confirm {
        // The write panel slides in over the box, which stays landed under it.
        // Its own quad darkens the box too: one quad under the box takes both
        // greys off the screen behind, and the box's draws take the panel's.
        let over = view
            .banner
            .as_ref()
            .filter(|b| b.work)
            .map_or(0, |b| darken_level_panel(b.slide_t));
        let y = slide(
            CONFIRM_DIALOG_SLIDE_START_Y,
            CONFIRM_DIALOG_SLIDE_TARGET_Y,
            view.confirm_t,
        );
        darken_under(
            &mut out,
            darken_level_small(view.confirm_t).saturating_add(over),
            rects,
            stage_origin,
            stage_scale,
            view.side,
        );
        let sprites_from = out.sprites.len();
        if let Some(rects) = rects {
            // The two boxes are linked after the info panel, so their opaque
            // fill hides the panel's lines under them - "Rogue's Tower" cut
            // at the Yes / No box's left edge on a parked overwrite prompt.
            // The hosts draw every text quad after every sprite, so the
            // covered glyphs go here, before the confirm's own text joins.
            occlude_text_under_frames(
                &mut out.texts,
                &super::now_checking::confirm_dialog_frames(y),
                stage_origin,
                stage_scale,
            );
            out.sprites.extend(confirm_dialog_panel_draws_for(
                rects,
                y,
                stage_origin,
                stage_scale,
            ));
            // The badge sits on the prompt bar, so it draws after it.
            if let Some(p) = view.preview.as_ref() {
                out.sprites.extend(confirm_dialog_badge_draws_for(
                    font,
                    prompt,
                    p.cell,
                    y,
                    stage_origin,
                    stage_scale,
                ));
            }
            out.sprites.push(confirm_dialog_hand_draw_for(
                rects,
                cursor,
                y,
                stage_origin,
                stage_scale,
            ));
        }
        let texts_from = out.texts.len();
        out.texts.extend(confirm_dialog_text_draws_for(
            font,
            (&own(prompt), [&own("Yes"), &own("No")]),
            y,
            stage_origin,
            stage_scale,
        ));
        // Retail's second quad subtracts from the box's pixels. Both hosts
        // take one quad a frame, so the box is shaded instead: its frame and
        // fill about half as bright as its white ink, so twice as fast.
        let g = f32::from(over) / 255.0;
        let shade = |color: &mut [f32; 4], g: f32| {
            for c in &mut color[..3] {
                *c *= (1.0 - g).max(0.0);
            }
        };
        for d in &mut out.sprites[sprites_from..] {
            shade(&mut d.color, 2.0 * g);
        }
        for d in &mut out.texts[texts_from..] {
            shade(&mut d.color, g);
        }
    }
    if view.banner.as_ref().is_some_and(|b| b.work) {
        draw_banner(&mut out);
    }
    out
}

/// Cut the text emitted so far down to what `frames` (stage rects, each a
/// 9-slice footprint about to be drawn over it) leave showing - for a
/// messagebox composed over a screen whose text the hosts would otherwise
/// draw on top of it ([`crate::pause_menu::clip_text_under_frame`]).
pub fn occlude_text_under_frames(
    texts: &mut Vec<TextDraw>,
    frames: &[(i32, i32, i32, i32)],
    stage_origin: (i32, i32),
    stage_scale: u32,
) {
    let s = stage_scale.max(1) as i32;
    for &(x, y, w, h) in frames {
        crate::pause_menu::clip_text_under_frame(
            texts,
            (stage_origin.0 + x * s, stage_origin.1 + y * s, w * s, h * s),
        );
    }
}

#[cfg(test)]
mod tests {
    /// The room past the stage moves where a sliding piece starts, never
    /// where it lands.
    #[test]
    fn the_side_room_is_spent_by_the_end_of_a_slide() {
        assert_eq!(super::slide_room(53, 0), 53);
        assert_eq!(super::slide_room(53, 0x800), 26);
        assert_eq!(super::slide_room(53, 0x1000), 0);
        assert_eq!(super::slide_room(0, 0), 0);
    }

    use super::*;

    /// Without the chrome atlas the phase overlays still print: the
    /// confirm's prompt and the caption reach the text half.
    #[test]
    fn the_text_half_draws_without_the_atlas() {
        let font = legaia_font::Font::placeholder();
        let cells = [SlotGridCell::default(); 15];
        let base = SaveSelectOverlayView {
            text: None,
            side: 0,
            title: "Save",
            rows: &[],
            cursor: 0,
            single_pill: true,
            pills: &[0],
            pill_cursor: None,
            pill_shade: 0x80,
            slide_t: 0x1000,
            info_t: 0x1000,
            now_checking: false,
            now_checking_t: 0,
            banner: None,
            preview: None,
            confirm: None,
            confirm_t: 0x1000,
            location_tab: None,
        };
        let title_only = save_select_overlay_draws(&font, None, &base, (0, 0), 1);
        let view = SaveSelectOverlayView {
            text: None,
            preview: Some(SaveSelectPreviewView {
                cells: &cells,
                cell: 0,
                info: None,
                caption: Some("Free block"),
                caption_icon: None,
                cell_lit: true,
                panel_y_offset: 0,
                grid_t: SLOT_GRID_SLIDE_LANDED,
            }),
            confirm: Some(("Do you wish to save?", 0)),
            confirm_t: 0x1000,
            ..base
        };
        let out = save_select_overlay_draws(&font, None, &view, (0, 0), 1);
        assert!(out.sprites.is_empty(), "no atlas, no sprites");
        assert!(
            out.texts.len() > title_only.texts.len(),
            "caption + confirm text drew"
        );
    }

    /// The confirm points at its row with the save screen's hand, as retail's
    /// mode 3 does: on `No` (the box's default) at `(134, 140)` once parked,
    /// on `Yes` one row up. Without it a confirm pressed straight through the
    /// default backed out with nothing saved and nothing on screen to say why.
    #[test]
    fn the_confirm_draws_the_hand_on_its_row() {
        let font = legaia_font::Font::placeholder();
        // Every panel tile needs a size: the 9-slice walks its edges in
        // tile-width steps.
        let t = (0, 0, 8, 8);
        let rects = SaveMenuAtlasRects {
            cursor: (7, 9, 16, 16),
            panel_tl: t,
            panel_tr: t,
            panel_bl: t,
            panel_br: t,
            panel_top: t,
            panel_bot: t,
            panel_left: t,
            panel_right: t,
            panel_interior: t,
            panel_filigree: t,
            slot1: t,
            slot2: t,
            dialog_fill: t,
            ..SaveMenuAtlasRects::default()
        };
        let cells = [SlotGridCell::default(); 15];
        let view = |cursor| SaveSelectOverlayView {
            text: None,
            side: 0,
            title: "Save",
            rows: &[],
            cursor: 0,
            single_pill: true,
            pills: &[0],
            pill_cursor: None,
            pill_shade: 0x80,
            slide_t: 0x1000,
            info_t: 0x1000,
            now_checking: false,
            now_checking_t: 0,
            banner: None,
            preview: Some(SaveSelectPreviewView {
                cells: &cells,
                cell: 3,
                info: None,
                caption: Some("Able to save."),
                caption_icon: None,
                cell_lit: true,
                panel_y_offset: 0,
                grid_t: SLOT_GRID_SLIDE_LANDED,
            }),
            confirm: Some(("Do you wish to save?", cursor)),
            confirm_t: 0x1000,
            location_tab: None,
        };
        let hands = |cursor| -> Vec<(i32, i32)> {
            save_select_overlay_draws(&font, Some(&rects), &view(cursor), (0, 0), 1)
                .sprites
                .iter()
                .filter(|s| s.src == rects.cursor)
                .map(|s| (s.dst.0, s.dst.1))
                .collect()
        };
        // One hand on the grid's focused cell, one on the confirm's row.
        let no = hands(1);
        assert!(no.contains(&(134, 140)), "hand on No: {no:?}");
        let yes = hands(0);
        assert!(yes.contains(&(134, 124)), "hand on Yes: {yes:?}");
        assert_eq!(no.len(), 2);
    }

    /// The confirm's two boxes hide the info panel's lines under them, as
    /// retail's later-linked boxes do (a parked overwrite prompt cuts
    /// "Rogue's Tower" at the `Yes` / `No` box's left edge). Every host draws
    /// text after sprites, so without the cut the location and play-time
    /// lines printed straight across the box (#628).
    #[test]
    fn the_confirm_boxes_hide_the_info_panel_text_under_them() {
        let font = legaia_font::Font::placeholder();
        let t = (0, 0, 8, 8);
        let rects = SaveMenuAtlasRects {
            cursor: (7, 9, 16, 16),
            panel_tl: t,
            panel_tr: t,
            panel_bl: t,
            panel_br: t,
            panel_top: t,
            panel_bot: t,
            panel_left: t,
            panel_right: t,
            panel_interior: t,
            panel_filigree: t,
            slot1: t,
            slot2: t,
            dialog_fill: t,
            ..SaveMenuAtlasRects::default()
        };
        let cells = [SlotGridCell::default(); 15];
        let info = SlotInfoView {
            labels: ["Old Filename", "Time "],
            slot_no: 5,
            location: "West Voz Forest",
            location_valid: true,
            old_filename: false,
            play_time: (4, 29, 14),
            members: &[],
        };
        let prompt = "Do you wish to overwrite?";
        let view = |confirm| SaveSelectOverlayView {
            text: None,
            side: 0,
            title: "Save",
            rows: &[],
            cursor: 0,
            single_pill: true,
            pills: &[0],
            pill_cursor: None,
            pill_shade: 0x80,
            slide_t: 0x1000,
            info_t: 0x1000,
            now_checking: false,
            now_checking_t: 0,
            banner: None,
            preview: Some(SaveSelectPreviewView {
                cells: &cells,
                cell: 4,
                info: Some(info),
                caption: None,
                caption_icon: None,
                cell_lit: true,
                panel_y_offset: 0,
                grid_t: SLOT_GRID_SLIDE_LANDED,
            }),
            confirm,
            confirm_t: 0x1000,
            location_tab: None,
        };
        let frames =
            super::super::now_checking::confirm_dialog_frames(CONFIRM_DIALOG_SLIDE_TARGET_Y);
        let inside = |d: &TextDraw| {
            let (x0, y0) = (d.dst.0, d.dst.1);
            let (x1, y1) = (x0 + d.dst.2 as i32, y0 + d.dst.3 as i32);
            frames
                .iter()
                .any(|&(x, y, w, h)| x0 < x + w && x1 > x && y0 < y + h && y1 > y)
        };
        let bare = save_select_overlay_draws(&font, Some(&rects), &view(None), (0, 0), 1);
        assert!(
            bare.texts.iter().any(inside),
            "the info panel prints where the boxes land"
        );
        let own: Vec<_> = confirm_dialog_text_draws_for(
            &font,
            (prompt, ["Yes", "No"]),
            CONFIRM_DIALOG_SLIDE_TARGET_Y,
            (0, 0),
            1,
        )
        .into_iter()
        .map(|d| (d.dst, d.src))
        .collect();
        let up =
            save_select_overlay_draws(&font, Some(&rects), &view(Some((prompt, 1))), (0, 0), 1);
        let stray: Vec<_> = up
            .texts
            .iter()
            .filter(|d| inside(d) && !own.contains(&(d.dst, d.src)))
            .map(|d| d.dst)
            .collect();
        assert!(stray.is_empty(), "panel text under the confirm: {stray:?}");
    }

    /// A parked write panel is drawn alone: the header, pills and grid stop
    /// under it, as retail's dispatcher tail stops them at `0x1000`.
    #[test]
    fn a_parked_write_panel_hides_the_screen_under_it() {
        let font = legaia_font::Font::placeholder();
        let cells = [SlotGridCell::default(); 15];
        let banner = |slide_t| CardBannerView {
            lines: ("  Saving to MEMORY CARD", "Do not remove MEMORY CARD"),
            note: "",
            line_y: 0,
            work: true,
            slide_t,
            x_t: slide_t,
            progress_t: 0,
            fade_t: 0,
        };
        let base = SaveSelectOverlayView {
            text: None,
            side: 0,
            title: "Save",
            rows: &[],
            cursor: 0,
            single_pill: true,
            pills: &[0],
            pill_cursor: None,
            pill_shade: 0x80,
            slide_t: 0x1000,
            info_t: 0x1000,
            now_checking: false,
            now_checking_t: 0,
            banner: Some(banner(0x800)),
            preview: Some(SaveSelectPreviewView {
                cells: &cells,
                cell: 0,
                info: None,
                caption: Some("Able to save."),
                caption_icon: None,
                cell_lit: true,
                panel_y_offset: 0,
                grid_t: SLOT_GRID_SLIDE_LANDED,
            }),
            confirm: None,
            confirm_t: 0x1000,
            location_tab: None,
        };
        let sliding = save_select_overlay_draws(&font, None, &base, (0, 0), 1);
        let parked = save_select_overlay_draws(
            &font,
            None,
            &SaveSelectOverlayView {
                text: None,
                banner: Some(banner(0x1000)),
                ..base
            },
            (0, 0),
            1,
        );
        let (_, alone) = card_banner_draws_for(&font, None, &banner(0x1000), Some(0), (0, 0), 1);
        assert_eq!(parked.texts.len(), alone.len(), "only the banner draws");
        assert!(sliding.texts.len() > parked.texts.len());
    }

    /// The grey levels are retail's: modes 0 / 3 `min(t >> 5, 0x50)`, mode
    /// 4 `min(t >> 4, 0xFF)`.
    #[test]
    fn darken_levels_follow_the_slide_timers() {
        assert_eq!(darken_level_small(0), 0);
        assert_eq!(darken_level_small(0x400), 0x20);
        assert_eq!(darken_level_small(0x1000), 0x50);
        assert_eq!(darken_level_panel(0x800), 0x80);
        assert_eq!(darken_level_panel(0x1000), 0xFF);
    }

    /// The confirm's darkening sits between the preview it covers and the
    /// confirm panel it leaves alone, and the texts already emitted come out
    /// darker by the subtracted grey.
    #[test]
    fn the_confirm_darkens_what_is_under_it_and_not_itself() {
        let font = legaia_font::Font::placeholder();
        let cells = [SlotGridCell::default(); 15];
        let base = SaveSelectOverlayView {
            text: None,
            side: 0,
            title: "Save",
            rows: &[],
            cursor: 0,
            single_pill: true,
            pills: &[0],
            pill_cursor: None,
            pill_shade: 0x80,
            slide_t: 0x1000,
            info_t: 0x1000,
            now_checking: false,
            now_checking_t: 0,
            banner: None,
            preview: Some(SaveSelectPreviewView {
                cells: &cells,
                cell: 0,
                info: None,
                caption: Some("Able to save."),
                caption_icon: None,
                cell_lit: true,
                panel_y_offset: 0,
                grid_t: SLOT_GRID_SLIDE_LANDED,
            }),
            confirm: None,
            confirm_t: 0x1000,
            location_tab: None,
        };
        let plain = save_select_overlay_draws(&font, None, &base, (0, 0), 1);
        let confirm = save_select_overlay_draws(
            &font,
            None,
            &SaveSelectOverlayView {
                text: None,
                confirm: Some(("Do you wish to save?", 1)),
                ..base
            },
            (0, 0),
            1,
        );
        let g = 0x50 as f32 / 255.0;
        for (a, b) in plain.texts.iter().zip(&confirm.texts) {
            assert!((b.color[0] - (a.color[0] - g).max(0.0)).abs() < 1e-6);
        }
        assert!(plain.darken.is_none());
        assert!(confirm.darken.is_none(), "no atlas, no quad");
    }

    /// With the atlas the quad goes in, and each opaque text under it keeps
    /// its ink and carries the grey for the host to take off after the
    /// modulation (`ui_tint::subtract_alpha`); a faded one is darkened.
    #[test]
    fn texts_under_the_quad_carry_its_grey() {
        let text = |a: f32| TextDraw {
            dst: (0, 0, 8, 8),
            src: (0, 0, 8, 8),
            color: [0.5, 0.25, 1.0, a],
        };
        let mut out = SaveSelectOverlayDraws {
            texts: vec![text(1.0), text(0.5)],
            ..Default::default()
        };
        let rects = SaveMenuAtlasRects::default();
        darken_under(&mut out, 0x50, Some(&rects), (0, 0), 1, 0);
        assert_eq!(
            out.darken,
            Some(SaveScreenDarken {
                sprite: 0,
                level: 0x50
            })
        );
        assert_eq!(out.texts[0].color[..3], [0.5, 0.25, 1.0]);
        assert_eq!(
            legaia_render_kernels::ui_tint::subtract_level(out.texts[0].color[3]),
            Some(0x50)
        );
        let g = 0x50 as f32 / 255.0;
        assert!((out.texts[1].color[0] - (0.5 - g)).abs() < 1e-6);
        assert_eq!(out.texts[1].color[3], 0.5);
    }

    #[test]
    fn the_slide_matches_the_retail_lerp_endpoints() {
        assert_eq!(slide(416, 160, 0), 416);
        assert_eq!(slide(416, 160, 0x1000), 160);
        assert_eq!(slide(344, 88, 0x800), 216);
    }
}
