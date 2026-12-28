//! The battle HUD draw builder.

use super::*;
use crate::battle_hud_chrome::{
    STATUS_BADGE_PANEL_SEAT, STATUS_BADGE_SIZE, STATUS_BADGE_TAG_DY,
    message_banner_chrome_draws_for, message_banner_content, message_banner_text_draws_for,
};
use crate::hud_stack::HudPiece;

/// Build the battle-HUD draw lists ([`BattleHudDraws`]).
///
/// The default (retail-shaped) surface:
///
/// * **The party strip** - ONE full-width strip across the bottom of the
///   320x240 stage, per the retail captures (see [`STRIP_STAGE_X`] for the
///   per-constant provenance): ornate frame + blue-gradient interior
///   (system-UI atlas chrome via [`BattleHudFrame::chrome`]), and per
///   member the name, the gold `HP` label sprite with right-aligned
///   `cur / max` numerals, and the green `MP` label sprite with numerals.
///   Numerals take the whole-gauge law (`HudSlotView::hp_fill` / `mp_fill`,
///   `FUN_80046A20`); a dead member's numerals dim. Retail
///   draws **no HP/MP bars and no AP pips in the strip** - the captured
///   strip is numerals-only - so the engine draws none by default.
/// * **The plaque** - the acting actor's name as clean text at the
///   top-left plaque inset ([`BattleHudFrame::plaque`]).
/// * **Status badge** - when a slot's retail-selected status element
///   ([`HudSlotView::status_sprite`], `FUN_8002C2E4`'s ladder) is an
///   ailment, a labelled badge above the member's strip section (the
///   selection is retail; badge art + placement are engine approximations).
/// * Damage popups + the log column.
///
/// Retail draws **no monster gauge at all**
/// (`docs/subsystems/battle-action.md`), so monster rows, the per-slot
/// LV / AP readouts and the thin bars only draw under
/// [`BattleHudFrame::diag`] - the debug surface, off by default.
///
/// All filled rects ride [`BattleHudFrame::solid_src`]; without it the
/// builder emits text only. Chrome sprites ride
/// [`BattleHudFrame::chrome`]; without it the strip backdrop degrades to
/// solid-texel rects and the labels to tinted text.
pub fn battle_hud_draws_for(
    font: &legaia_font::Font,
    frame: &BattleHudFrame<'_>,
    pen: (i32, i32),
) -> BattleHudDraws {
    const LINE_H: i32 = 14;
    /// Diagnostic-row column origins (surface px, relative to `pen.x`): HP
    /// numerals, K.O. tag, status element, LV/AP tail. Sized from measured
    /// advances of the retail dialog font (longest monster name 69 px +
    /// gutter).
    const HP_X: i32 = 78;
    const KO_X: i32 = 150;
    const STATUS_X: i32 = 190;
    const DIAG_TAIL_X: i32 = 230;
    const POPUP_X: i32 = 80;
    /// Diagnostic HP bar width / height, surface px.
    const MBAR_W: i32 = 60;
    const MBAR_H: i32 = 3;

    let white: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
    // Glyph ink of every battle caption - the plaques, the tabs, the move
    // name and the message bar. Retail draws them all through the font's
    // tier-7 CLUT, whose entry 15 is `(206, 206, 206)` on screen, not white:
    // `white` stays the neutral modulation of the textured sprites.
    let ink: [f32; 4] = READOUT_NORMAL;
    let monster: [f32; 4] = [1.0, 0.7, 0.7, 1.0];
    let dim: [f32; 4] = [0.5, 0.5, 0.5, 1.0];
    let red: [f32; 4] = [1.0, 0.4, 0.4, 1.0];
    let green: [f32; 4] = [0.5, 1.0, 0.5, 1.0];
    let yellow: [f32; 4] = [1.0, 0.95, 0.4, 1.0];
    let cyan: [f32; 4] = [0.5, 0.85, 1.0, 1.0];
    // Fallback strip chrome (no system-UI atlas): interior + outline tints
    // approximating the captured strip's navy interior and light-blue rim.
    let strip_bg: [f32; 4] = [0.13, 0.13, 0.35, 0.85];
    let strip_frame: [f32; 4] = [0.58, 0.58, 0.84, 0.95];
    let bar_back: [f32; 4] = [0.10, 0.10, 0.12, 0.90];
    // Fallback label tints when the atlas sprites are unavailable: the
    // captured labels are gold "HP" / green "MP".
    let label_gold: [f32; 4] = [1.0, 0.78, 0.15, 1.0];
    let label_green: [f32; 4] = [0.25, 0.92, 0.55, 1.0];

    // The boot/menu stage transform: integer upscale of the 320x240 stage,
    // centred in the surface.
    let scale = (frame.surface.0 / BOOT_UI_STAGE_W)
        .min(frame.surface.1 / BOOT_UI_STAGE_H)
        .clamp(1, crate::BOOT_UI_STAGE_MAX_SCALE) as i32;
    let origin = (
        (frame.surface.0 as i32 - BOOT_UI_STAGE_W as i32 * scale) / 2,
        (frame.surface.1 as i32 - BOOT_UI_STAGE_H as i32 * scale) / 2,
    );

    let mut text: Vec<TextDraw> = Vec::new();
    let mut sprites: Vec<SpriteDraw> = Vec::new();
    let mut glides: Vec<crate::ui_layout::Glide> = Vec::new();
    let mut pieces = crate::hud_stack::HudPieces::default();
    // Solid rect in stage pixels (scaled into the surface).
    let stage_rect = |out: &mut Vec<TextDraw>, x: i32, y: i32, w: i32, h: i32, c: [f32; 4]| {
        if let Some(src) = frame.solid_src
            && w > 0
            && h > 0
        {
            out.push(TextDraw {
                dst: (
                    origin.0 + x * scale,
                    origin.1 + y * scale,
                    (w * scale) as u32,
                    (h * scale) as u32,
                ),
                src,
                color: c,
            });
        }
    };
    // Text laid out at a stage-pixel pen, upscaled with the stage transform
    // (same shape as `scale_stage_text_draws`, applied per burst).
    let stage_text = |out: &mut Vec<TextDraw>,
                      font: &legaia_font::Font,
                      s: &str,
                      x: i32,
                      y: i32,
                      c: [f32; 4]| {
        let layout = font.layout_ascii(s);
        let mut draws = text_draws_for(&layout, (x, y), c);
        scale_stage_text_draws(&mut draws, origin, scale as u32);
        out.extend(draws);
    };

    // Retail readout-tint law -> HUD palette. Every tier but "normal" takes
    // retail's own CLUT colour ([`gauge_fill_color`]); the normal tier keeps
    // the caller's base so the diagnostic monster rows stay row-tinted.
    let tint = |idx: u8, base: [f32; 4]| -> [f32; 4] {
        match idx {
            2 | 3 | 6 | 9 => gauge_fill_color(idx),
            _ => base,
        }
    };

    // Per-slot popup anchor, filled in as rows/panels are laid out. Surface px.
    let mut popup_anchor: Vec<(i32, i32)> = frame
        .slots
        .iter()
        .enumerate()
        .map(|(i, _)| (pen.0 + POPUP_X, pen.1 + i as i32 * LINE_H - 16))
        .collect();

    // ---- The retail party strip ----
    //
    // ONE full-width strip across the stage bottom (see [`STRIP_STAGE_X`]
    // for the per-constant provenance). Solo lays the single member's
    // name / HP / MP across the measured retail columns; a pair or trio
    // takes one section per member at the pinned `FUN_801D84C0` anchors
    // with the rows stacked (approximation - no multi-member retail
    // capture pins the section contents).
    let live_party: Vec<(usize, &HudSlotView<'_>)> = frame
        .slots
        .iter()
        .enumerate()
        .filter(|(_, s)| s.is_party && !s.name.is_empty())
        .collect();

    // Sprite blit in stage pixels.
    let stage_sprite = |out: &mut Vec<SpriteDraw>, src: (u32, u32, u32, u32), x: i32, y: i32| {
        out.push(SpriteDraw {
            dst: (
                origin.0 + x * scale,
                origin.1 + y * scale,
                src.2 * scale as u32,
                src.3 * scale as u32,
            ),
            src,
            color: white,
        });
    };
    // LV / HP / MP label: the resident system-UI atlas sprites
    // (`OVERLAY_SYSTEM_UI_LABEL_LV` / `_HP` / `_MP`, `legaia_ui_formats::title_pak`).
    // Retail packs all three into **one** sub-palette - the gold-vs-green
    // difference is baked into the texels, not a per-label CLUT - so they
    // draw untinted. Without an atlas they degrade to tinted text at the same
    // seats.
    let label =
        |sprites: &mut Vec<SpriteDraw>, text: &mut Vec<TextDraw>, which: u8, x: i32, y: i32| {
            match frame.chrome {
                Some(rects) => {
                    let src = match which {
                        0 => rects.label_hp,
                        1 => rects.label_mp,
                        _ => rects.label_lv,
                    };
                    stage_sprite(sprites, src, x, y);
                }
                None => {
                    let (s, c) = match which {
                        0 => ("HP", label_gold),
                        1 => ("MP", label_green),
                        _ => ("LV", label_gold),
                    };
                    stage_text(text, font, s, x, y, c);
                }
            }
        };
    // The battle screen's own cells, when the atlas carries them.
    let battle = frame.chrome.and_then(|r| r.battle);
    // The `/` between a current and a maximum: retail's 8x16 sheet sprite,
    // which seats four rows **above** its numerals. Without the atlas it
    // degrades to a font glyph on the numeral row.
    let separator =
        |sprites: &mut Vec<SpriteDraw>, text: &mut Vec<TextDraw>, x: i32, y: i32, c: [f32; 4]| {
            match battle {
                Some(b) => sprites.push(SpriteDraw {
                    dst: (
                        origin.0 + x * scale,
                        origin.1 + y * scale,
                        b.separator.2 * scale as u32,
                        b.separator.3 * scale as u32,
                    ),
                    src: b.separator,
                    // Untinted whatever the readout's tier: retail draws it
                    // through the system-UI sheet's fixed sub-palette 5
                    // (CLUT `(80, 511)`, colour word `0x808080`) while the
                    // numerals either side switch to the tier's font CLUT
                    // (`(16 * (tier + 6), 510)`), dead tier included
                    // (`cort_mystic_circle_mid_cast`'s display list).
                    color: white,
                }),
                None => stage_text(text, font, "/", x, y + 4, c),
            }
        };
    // A number, in retail's own numeral cells: 8x12 sprites off the
    // menu-glyph atlas strip, right-aligned so the field grows leftward one
    // cell per digit.
    //
    // This - not the dialog font - is how retail draws every HP, MP and
    // level on the battle screen, and it is what the seats above were
    // measured against. A proportional-font `9999` is wider than four cells
    // and overruns the roster panel's 102-px plate; four cells do not.
    //
    // Without the strip (an atlas built without the menu-glyph TIM, or no
    // atlas at all) the digits fall back to font glyphs **centred in the
    // same cells**, so the layout is identical and only the letterforms
    // differ.
    //
    // A figure field is `cells` wide and the number record's draw
    // (`FUN_80031D00`, `0x80032064..0x80032148`) walks nine places from the
    // field's left edge: a leading zero at a place inside the field leaves a
    // blank cell, one past it no cell at all. So a figure of more digits than
    // the field holds starts on the field's left edge and runs past its
    // right one: a wrapped `65518` in the three-cell MP field overwrites the
    // `/` (a Seru cast past the caster's MP, `0x801E458C`).
    let numerals = |sprites: &mut Vec<SpriteDraw>,
                    text: &mut Vec<TextDraw>,
                    value: u32,
                    (right, cells): (i32, i32),
                    y: i32,
                    c: [f32; 4]| {
        // The record's own place walk, from the field's left edge.
        let field_left = right - cells * DIGIT_W;
        let value = i32::try_from(value).unwrap_or(i32::MAX);
        for (dx, digit) in crate::battle_chrome::number_record_cells(value, cells as i16) {
            let cell_x = field_left + i32::from(dx);
            let d = u32::from(digit);
            let ch = b'0' + digit.min(9);
            match battle.and_then(|b| crate::hud_numeral_cell(&b, d, c)) {
                Some((src, color)) => sprites.push(SpriteDraw {
                    dst: (
                        origin.0 + cell_x * scale,
                        origin.1 + y * scale,
                        src.2 * scale as u32,
                        src.3 * scale as u32,
                    ),
                    src,
                    color,
                }),
                None => {
                    let glyph = [ch];
                    let g = std::str::from_utf8(&glyph).unwrap_or("0");
                    let advance = font.layout_ascii(g).advance_x as i32;
                    stage_text(text, font, g, cell_x + (DIGIT_W - advance) / 2, y, c);
                }
            }
        }
    };
    // A hidden figure: `cells` copies of the `?` separator glyph, right-
    // aligned on the field's edge. Retail's type-5 number record
    // (`FUN_80031D00`, `0x80031FAC..0x80032008`) calls `FUN_8003C1F8(0xC,
    // x + 8 * i, y)` once per cell and never reads its value; glyph `0xC`
    // is the 8x12 `?` at `uv = (0xB0, 0xD0)` on the menu-glyph page.
    let question_cells = |text: &mut Vec<TextDraw>, cells: i32, right: i32, y: i32, c: [f32; 4]| {
        let left = right - cells * DIGIT_W;
        for i in 0..cells {
            let cell_x = left + i * DIGIT_W;
            match crate::menu_numeral_cell(font, true, HIDDEN_READOUT_GLYPH, c) {
                Some((cell, tint)) => text.push(TextDraw {
                    dst: (
                        origin.0 + cell_x * scale,
                        origin.1 + y * scale,
                        cell.w * scale as u32,
                        cell.h * scale as u32,
                    ),
                    src: (cell.atlas_x, cell.atlas_y, cell.w, cell.h),
                    color: tint,
                }),
                None => {
                    let advance = font.layout_ascii("?").advance_x as i32;
                    stage_text(text, font, "?", cell_x + (DIGIT_W - advance) / 2, y, c);
                }
            }
        }
    };
    // Fallback skin for a plate or panel with no atlas at all: a solid
    // interior plus a 1-px rim, which is what keeps a chrome-less host
    // readable.
    let flat_skin = |text: &mut Vec<TextDraw>, rect: (i32, i32, i32, i32)| {
        stage_rect(text, rect.0, rect.1, rect.2, rect.3, strip_bg);
        stage_rect(text, rect.0, rect.1, rect.2, 1, strip_frame);
        stage_rect(text, rect.0, rect.1 + rect.3 - 1, rect.2, 1, strip_frame);
        stage_rect(text, rect.0, rect.1, 1, rect.3, strip_frame);
        stage_rect(text, rect.0 + rect.2 - 1, rect.1, 1, rect.3, strip_frame);
    };
    // One plate run: retail's 3-slice out of the system-UI sheet - an 8-px
    // cap, body tiles filling the interior with the **last tile clipped** to
    // the remainder, and a closing cap. Total width is `interior + 16`, and
    // the clipped final tile is retail's behaviour rather than a rounding of
    // it (`battle_chrome::plate_run`).
    //
    // `art` picks the sheet row: the blue row (`v = 0`) for the bar and the
    // command chips, the carved-gold row (`v = 64`) for the actor plaque.
    // The gold row is the same tiles the field menu's tab banner samples,
    // which is why they are the atlas's `tab_*` rects.
    let plate_run = |text: &mut Vec<TextDraw>,
                     sprites: &mut Vec<SpriteDraw>,
                     x: i32,
                     y: i32,
                     interior_w: i32,
                     gold: bool| {
        let tiles = match (frame.chrome, battle) {
            (Some(r), Some(_)) if gold => Some((r.tab_cap_l, r.tab_body, r.tab_cap_r)),
            (Some(_), Some(b)) => Some((b.plate_cap_l, b.plate_body, b.plate_cap_r)),
            _ => {
                flat_skin(text, (x, y, interior_w + 2 * PLATE_CAP_W, PLATE_H));
                None
            }
        };
        let Some((cap_l, body, cap_r)) = tiles else {
            return;
        };
        let mut blit = |src: (u32, u32, u32, u32), bx: i32, w: u32| {
            sprites.push(SpriteDraw {
                dst: (
                    origin.0 + bx * scale,
                    origin.1 + y * scale,
                    w * scale as u32,
                    src.3 * scale as u32,
                ),
                src: (src.0, src.1, w, src.3),
                color: white,
            });
        };
        blit(cap_l, x, cap_l.2);
        let interior_x = x + PLATE_CAP_W;
        let mut done = 0;
        while done < interior_w {
            let w = (body.2 as i32).min(interior_w - done);
            blit(body, interior_x + done, w as u32);
            done += w;
        }
        blit(cap_r, interior_x + interior_w, cap_r.2);
    };
    // The roster panel's own background: retail blits the whole 102x48
    // marbled plate as one sprite, not as a 9-slice.
    let panel_plate =
        |text: &mut Vec<TextDraw>, sprites: &mut Vec<SpriteDraw>, rect: (i32, i32, i32, i32)| {
            match battle {
                Some(b) => sprites.push(SpriteDraw {
                    dst: (
                        origin.0 + rect.0 * scale,
                        origin.1 + rect.1 * scale,
                        b.panel_bg.2 * scale as u32,
                        b.panel_bg.3 * scale as u32,
                    ),
                    src: b.panel_bg,
                    color: white,
                }),
                None => flat_skin(text, rect),
            }
        };
    // The retail readout-tint law, per slot (`FUN_800349EC` / `FUN_80035EA8`).
    //
    // Two things the port used to get backwards, both read off a retail frame
    // whose third party member is at 0 HP:
    //
    // * a downed member's **name** is drawn in the ordinary readout colour,
    //   not dimmed - retail's name glyphs take CLUT `(208, 510)` on all three
    //   panels, the live pair and the downed one alike;
    // * a downed member's HP **and** MP readouts both take the dead tier,
    //   which is retail's brightest red, not a grey-out. The MP field takes it
    //   even when its own ratio would say "normal", so the death override sits
    //   above the per-bar bands.
    //
    // The death the tier reads is the **displayed** HP's (`+0x172`, the
    // `FUN_80046A20` arm `gauge_colors` ports), not the live HP's: a member
    // the hit downed keeps its per-bar tiers while the readout drains. A
    // retail RAM image of Neo Star Slash's arm 6 holds Noa at live HP `0`,
    // displayed `1`, status `0`, and the frame draws her HP in the low tier
    // and her full MP in the normal colour; both turn red with the readout's
    // last step to `0`.
    //
    // The figures are the four number records the readout spawner registers
    // (`crate::battle_chrome::readout_records_inked`): a shown readout's
    // records sit in the gauge cells `0x801C8FA0` names, which the frame
    // driver re-inks from the whole-gauge law every frame (`FUN_80046A20`,
    // `0x80046C10..0x80046CB0`, a status overriding to tier `3`); a hidden
    // one's never reach a cell and keep the spawn ink `7`. The `/`
    // separators are not records: the sheet sprite draws untinted and its
    // font fallback takes the gauge tier, hidden or not.
    type Ink = [f32; 4];
    let tints = |slot: &HudSlotView<'_>,
                 surface: crate::battle_chrome::ReadoutSurface|
     -> (Ink, Ink, Ink, Ink, Ink) {
        let base = READOUT_NORMAL;
        let hp = tint(slot.hp_fill, READOUT_NORMAL);
        let mp = tint(slot.mp_fill, READOUT_NORMAL);
        let records = crate::battle_chrome::readout_records_inked(
            surface,
            slot.hidden_readout,
            (slot.hp_fill, slot.mp_fill),
        );
        let ink = |field| {
            records
                .iter()
                .find(|r| r.field == field)
                .map_or(base, |r| tint(r.tier, READOUT_NORMAL))
        };
        let hp_figures = ink(crate::battle_chrome::ReadoutField::Hp);
        let mp_figures = ink(crate::battle_chrome::ReadoutField::Mp);
        (base, hp, mp, hp_figures, mp_figures)
    };

    // The member whose readout takes the full-width bar, if any. Retail's two
    // party surfaces are **mutually exclusive**: while the bar owns the
    // screen the whole roster cluster is parked off-screen, so a frame shows
    // one or the other and never both.
    let message_bar = frame.message_bar.filter(|m| !m.is_empty());
    // The message bar is queued behind the readout bar on the same seat and
    // rises over it from below (`FUN_801D8DE8(0x5B, 0)`'s glide): its frame
    // covers the readout row by row, so retail films of Glare and Steal show
    // the top of the plate until the frame has climbed past it. The readout's
    // numbers ride the text layer, which draws over every sprite, so the port
    // cuts what the frame hides out of it, and drops the readout once the
    // frame has reached the plate's top.
    let message_rect = message_bar.map(|_| {
        crate::battle_hud_chrome::banner_frame_at(
            (BAR_NAME.0, BAR_NAME.1 + frame.message_bar_dy),
            BAR_INTERIOR_W,
            crate::battle_hud_chrome::BANNER_INTERIOR_H,
        )
    });
    let message_frame_top = message_rect.map(|r| r.1);
    let message_frame = message_rect.map(|(x, y, w, h)| {
        (
            origin.0 + x * scale,
            origin.1 + y * scale,
            w * scale,
            h * scale,
        )
    });
    let bar_hides_readout = message_frame_top.is_some_and(|top| top <= BAR_Y + frame.bar_dy);
    let bar_member = frame
        .active_slot
        .filter(|_| !bar_hides_readout)
        .and_then(|a| live_party.iter().find(|(i, _)| *i == a as usize).copied());

    // Rows a host-drawn box claims this frame, skin included, and the row
    // test each party surface runs against them ([`BattleHudFrame::host_box`]).
    let host_box_rows = frame
        .host_box
        .map(|(_, y, _, h)| (y - HOST_BOX_SKIN, y + h + HOST_BOX_SKIN));
    let box_covers = |top: i32, height: i32| {
        host_box_rows.is_some_and(|(box_top, box_bot)| box_top < top + height && box_bot > top)
    };
    let bar_covered = box_covers(BAR_Y, PLATE_H);
    // The box's drawn frame in surface pixels: what it hides of a surface
    // drawn under it.
    let host_box_frame = frame.host_box.map(|(x, y, w, h)| {
        (
            origin.0 + (x - HOST_BOX_SKIN) * scale,
            origin.1 + (y - HOST_BOX_SKIN) * scale,
            (w + 2 * HOST_BOX_SKIN) * scale,
            (h + 2 * HOST_BOX_SKIN) * scale,
        )
    });

    // ---- Surface 1: the resting roster panels ----
    //
    // One 102x48 panel per live member at the packet-pinned seats, carrying
    // name + LV on the top cell, then an HP row and an MP row. Retail parks
    // the whole cluster at `y = 230` (under its 228-line display window)
    // while the bar or a command-entry session owns the frame; the engine
    // stage is 240 lines, so `y = 230` would still be visible here and the
    // port omits the draws instead.
    //
    // A host box over the panels does not park them. Retail keeps the
    // cluster's text actors on the list and the box, a later node, paints
    // over them: `v0_1_battle_command_menu` holds the panel at `(114, 168)`
    // under the waiting explainer, its name row showing above the box's
    // frame. The hosts composite every glyph over every sprite, so the
    // panels are cut to what the box leaves visible instead of layered.
    let seats = panel_seats(live_party.len().min(3));
    let (panel_text_from, panel_sprites_from) = (text.len(), sprites.len());
    // The panels and the bar are one seat's two tenants, except while a
    // sub-draw step swaps them: step 1 sinks the panels as it raises the
    // bar, a window's step raises them as the bar sinks, and both are on
    // screen for the glide (the panels' offset is non-zero exactly then, and
    // the ring's plate slides beside them).
    let swapping = frame.ap_plate_dx != 0 || frame.panels_dy != 0;
    if !frame.panels_parked && (bar_member.is_none() || swapping) {
        for (ordinal, (i, slot)) in live_party.iter().take(3).enumerate() {
            let px = seats[ordinal];
            // The open glide ([`BattleHudFrame::panels_dy`]) moves the whole
            // panel, content and all.
            let py = PANEL_Y + frame.panels_dy;
            let (base, hp_tint, mp_tint, hp_figures, mp_figures) =
                tints(slot, crate::battle_chrome::ReadoutSurface::Panel);
            let panel_from = (text.len(), sprites.len());
            panel_plate(&mut text, &mut sprites, (px, py, PANEL_W, PANEL_H));

            // The name pen is retail's per-party-size anchor
            // (`FUN_801D84C0` via `battle_party_panel::panel_anchors`),
            // which lands `+5` inside the panel seat ([`PANEL_NAME`]).
            stage_text(
                &mut text,
                font,
                slot.name,
                party_panel_stage_x(live_party.len().min(3), ordinal),
                py + PANEL_NAME.1,
                base,
            );
            // `FUN_8002C2E4` draws exactly **one** element per slot, and its
            // ladder is exclusive: the no-ailment arm is the base marker plus
            // the level, and any set bit (or zero HP) replaces both with a
            // single ailment sprite. Retail seats that element on the panel's
            // top cell, so the level and the ailment share one seat here too.
            //
            // The badge is retail's own 48x16 word cell off the system-UI
            // sheet, seated at the ladder caller's `pen + (0x33, -4)`
            // ([`battle_hud_chrome::STATUS_BADGE_PANEL_SEAT`]). Without the
            // cell (an atlas built from a slice that could not reach the
            // row-511 extension palettes) it degrades to the engine's
            // labelled tag on the level seat.
            //
            // Terra's panel draws no element at all: its frame style is her
            // id plus `0x32`, `0x36` (`FUN_801D84C0`), and the frame emitter
            // `FUN_8002C69C` calls `FUN_8002C2E4` only for styles `0x33..=0x35`
            // (`0x8002C70C..0x8002C764`) - Vahn, Noa and Gala.
            if slot.hidden_readout {
            } else if slot.status_sprite != 0 {
                match frame
                    .badges
                    .and_then(|b| b.status_badge(slot.status_sprite))
                {
                    Some(src) => stage_sprite(
                        &mut sprites,
                        src,
                        px + STATUS_BADGE_PANEL_SEAT.0,
                        py + STATUS_BADGE_PANEL_SEAT.1,
                    ),
                    // The fallback tag stands in for that 48x16 cell, so it
                    // belongs on the **badge's** seat, centred in the cell -
                    // not on the `LV` label seat the level would have used.
                    // The two are 8 px apart on x and 6 on y, which is what a
                    // host with no badge atlas (the browser play page) shows
                    // as a downed member's tag sitting off its own plate.
                    None => {
                        let label = status_element_label(slot.status_sprite);
                        let w = font.layout_ascii(label).advance_x as i32;
                        stage_text(
                            &mut text,
                            font,
                            label,
                            px + STATUS_BADGE_PANEL_SEAT.0 + (STATUS_BADGE_SIZE.0 - w) / 2,
                            py + STATUS_BADGE_PANEL_SEAT.1 + STATUS_BADGE_TAG_DY,
                            status_element_color(slot.status_sprite),
                        );
                    }
                }
            } else if slot.level > 0 {
                label(
                    &mut sprites,
                    &mut text,
                    2,
                    px + PANEL_LV_LABEL.0,
                    py + PANEL_LV_LABEL.1,
                );
                numerals(
                    &mut sprites,
                    &mut text,
                    u32::from(slot.level),
                    (px + PANEL_LV_DIGITS_RIGHT, 9),
                    py + PANEL_LV_DIGIT_Y,
                    base,
                );
            }

            label(
                &mut sprites,
                &mut text,
                0,
                px + PANEL_HP_LABEL.0,
                py + PANEL_HP_LABEL.1,
            );
            // Each row's `/` goes down ahead of its figures: the separator is
            // a sprite of the panel's chain, the figures are number records
            // drawn over it, so a figure that overruns its field (a wrapped
            // MP) covers the slash, which shows only through the digits'
            // transparent texels (`party_basic_attack_vs_gobu_gobu`'s Horn
            // film, arm `0xB`).
            separator(
                &mut sprites,
                &mut text,
                px + PANEL_HP_SEPARATOR.0,
                py + PANEL_HP_SEPARATOR.1,
                hp_tint,
            );
            if slot.hidden_readout {
                for right in [PANEL_CUR_RIGHT, PANEL_MAX_RIGHT] {
                    question_cells(
                        &mut text,
                        HIDDEN_HP_CELLS,
                        px + right,
                        py + PANEL_HP_DIGIT_Y,
                        hp_figures,
                    );
                }
            } else {
                numerals(
                    &mut sprites,
                    &mut text,
                    u32::from(slot.hp),
                    (px + PANEL_CUR_RIGHT, HP_FIELD_CELLS),
                    py + PANEL_HP_DIGIT_Y,
                    hp_figures,
                );
            }
            if !slot.hidden_readout {
                numerals(
                    &mut sprites,
                    &mut text,
                    u32::from(slot.hp_max),
                    (px + PANEL_MAX_RIGHT, HP_FIELD_CELLS),
                    py + PANEL_HP_DIGIT_Y,
                    hp_figures,
                );
            }

            // The MP pair is drawn for every party member, a zero ceiling
            // included: retail's MP tint (`FUN_80046A20`, `0x80046B74`) reads
            // `+0x152` with no zero test, so a seat Lapis Wave emptied shows
            // `0/0` in the danger colour rather than losing the field.
            if slot.is_party || slot.mp_max > 0 {
                label(
                    &mut sprites,
                    &mut text,
                    1,
                    px + PANEL_MP_LABEL.0,
                    py + PANEL_MP_LABEL.1,
                );
                separator(
                    &mut sprites,
                    &mut text,
                    px + PANEL_MP_SEPARATOR.0,
                    py + PANEL_MP_SEPARATOR.1,
                    mp_tint,
                );
                if slot.hidden_readout {
                    for right in [PANEL_CUR_RIGHT, PANEL_MAX_RIGHT] {
                        question_cells(
                            &mut text,
                            HIDDEN_MP_CELLS,
                            px + right,
                            py + PANEL_MP_DIGIT_Y,
                            mp_figures,
                        );
                    }
                } else {
                    numerals(
                        &mut sprites,
                        &mut text,
                        u32::from(slot.mp),
                        (px + PANEL_CUR_RIGHT, MP_FIELD_CELLS),
                        py + PANEL_MP_DIGIT_Y,
                        mp_figures,
                    );
                    numerals(
                        &mut sprites,
                        &mut text,
                        u32::from(slot.mp_max),
                        (px + PANEL_MAX_RIGHT, MP_FIELD_CELLS),
                        py + PANEL_MP_DIGIT_Y,
                        mp_figures,
                    );
                }
            }

            pieces.push(HudPiece::since(
                PANEL_RECORDS[ordinal],
                panel_from,
                text.len(),
                sprites.len(),
            ));
            popup_anchor[*i] = (
                origin.0 + (px + PANEL_W / 2) * scale,
                origin.1 + (py - 16) * scale,
            );
        }
    }
    if let Some(hole) = host_box_frame {
        cut_draws_under(&mut text, panel_text_from, hole, scale);
        cut_draws_under(&mut sprites, panel_sprites_from, hole, scale);
        // The cut moves the lists' indices, so the panels go on as one piece.
        // It is by the box in front alone, where the builder seats it: another
        // box up beside it, or a layout, still has to find them under a plate.
        pieces.clear();
        pieces.push(HudPiece {
            covers: false,
            ..HudPiece::since(
                PANEL_RECORDS[0],
                (panel_text_from, panel_sprites_from),
                text.len(),
                sprites.len(),
            )
        });
    }

    // ---- Surface 2: the active-actor bar ----
    //
    // The full-width plate the acting party member's readout takes over: name
    // at the left, then the HP label with a right-aligned current and a
    // right-aligned maximum either side of the `/`, then the same pair for
    // MP. Retail draws **no gauge bar** here - the packet run carries no bar
    // primitive in either readout, and neither reference frame shows one.
    if let Some((i, slot)) = bar_member.filter(|_| !bar_covered) {
        let (base, hp_tint, mp_tint, hp_figures, mp_figures) =
            tints(slot, crate::battle_chrome::ReadoutSurface::Bar);
        // The raise glide ([`BattleHudFrame::bar_dy`]) moves the whole plate.
        let dy = frame.bar_dy;
        let (text_from, sprites_from) = (text.len(), sprites.len());
        plate_run(
            &mut text,
            &mut sprites,
            BAR_X,
            BAR_Y + dy,
            BAR_INTERIOR_W,
            false,
        );
        stage_text(
            &mut text,
            font,
            slot.name,
            BAR_NAME.0,
            BAR_NAME.1 + dy,
            base,
        );
        label(
            &mut sprites,
            &mut text,
            0,
            BAR_HP_LABEL.0,
            BAR_HP_LABEL.1 + dy,
        );
        separator(
            &mut sprites,
            &mut text,
            BAR_HP_SEPARATOR.0,
            BAR_HP_SEPARATOR.1 + dy,
            hp_tint,
        );
        if slot.hidden_readout {
            for right in [BAR_HP_CUR_RIGHT, BAR_HP_MAX_RIGHT] {
                question_cells(
                    &mut text,
                    HIDDEN_HP_CELLS,
                    right,
                    BAR_DIGIT_Y + dy,
                    hp_figures,
                );
            }
        } else {
            numerals(
                &mut sprites,
                &mut text,
                u32::from(slot.hp),
                (BAR_HP_CUR_RIGHT, HP_FIELD_CELLS),
                BAR_DIGIT_Y + dy,
                hp_figures,
            );
            numerals(
                &mut sprites,
                &mut text,
                u32::from(slot.hp_max),
                (BAR_HP_MAX_RIGHT, HP_FIELD_CELLS),
                BAR_DIGIT_Y + dy,
                hp_figures,
            );
        }
        if slot.is_party || slot.mp_max > 0 {
            label(
                &mut sprites,
                &mut text,
                1,
                BAR_MP_LABEL.0,
                BAR_MP_LABEL.1 + dy,
            );
            separator(
                &mut sprites,
                &mut text,
                BAR_MP_SEPARATOR.0,
                BAR_MP_SEPARATOR.1 + dy,
                mp_tint,
            );
            if slot.hidden_readout {
                for right in [BAR_MP_CUR_RIGHT, BAR_MP_MAX_RIGHT] {
                    question_cells(
                        &mut text,
                        HIDDEN_MP_CELLS,
                        right,
                        BAR_DIGIT_Y + dy,
                        mp_figures,
                    );
                }
            } else {
                numerals(
                    &mut sprites,
                    &mut text,
                    u32::from(slot.mp),
                    (BAR_MP_CUR_RIGHT, MP_FIELD_CELLS),
                    BAR_DIGIT_Y + dy,
                    mp_figures,
                );
                numerals(
                    &mut sprites,
                    &mut text,
                    u32::from(slot.mp_max),
                    (BAR_MP_MAX_RIGHT, MP_FIELD_CELLS),
                    BAR_DIGIT_Y + dy,
                    mp_figures,
                );
            }
        }
        if let Some(hole) = message_frame {
            cut_draws_under(&mut text, text_from, hole, scale);
            cut_draws_under(&mut sprites, sprites_from, hole, scale);
        }
        pieces.push(HudPiece::since(
            0x07,
            (text_from, sprites_from),
            text.len(),
            sprites.len(),
        ));
        // The bar drops out under the roster panels rising in: joined with
        // them, it fell apart into three and followed each to its side.
        glides.push(crate::ui_layout::Glide::held(
            [BAR_X, BAR_Y, BAR_INTERIOR_W + 2 * PLATE_CAP_W, PLATE_H],
            crate::ui_layout::glide_members(
                text[text_from..].iter().chain(&sprites[sprites_from..]),
            ),
        ));
        popup_anchor[i] = (
            origin.0 + BAR_HP_LABEL.0 * scale,
            origin.1 + (BAR_Y + dy - 26) * scale,
        );
    }

    // ---- The top-left seat: banner over plaque ----
    //
    // Retail's message banner and the actor-name plaque share content pen
    // `(16, 12)`, and retail queues the banner over the plaque: a plaque on
    // its closing glide still shows under the frame's lower edge. The text
    // layer draws over every sprite, so the plaque's ink is cut by the frame.
    // The host can also claim the seat outright (`plaque_seat_taken`) for a
    // box it draws itself.
    let banner = frame.banner.filter(|m| !m.is_empty());
    let banner_frame = banner.filter(|_| frame.chrome.is_some()).map(|m| {
        let (w, h) = message_banner_content(font, m, frame.banner_box_w);
        let (x, y, w, h) =
            crate::battle_hud_chrome::banner_frame_at(crate::battle_hud_chrome::BANNER_PEN, w, h);
        (
            origin.0 + x * scale,
            origin.1 + (y + frame.banner_dy) * scale,
            w * scale,
            h * scale,
        )
    });
    // The trail's plates (`Begin | Vahn | ..`) are no closing glide: they go
    // once the banner's frame, rows `8..36` at rest, reaches their text.
    let plaque_clear = banner.is_none()
        || (banner_frame.is_some() && !frame.begin_tab)
        || frame.banner_dy <= -BANNER_CLEARS_PLAQUE_DY;
    if plaque_clear
        && let Some(name) = frame.plaque
        && !name.is_empty()
        && !frame.plaque_seat_taken
    {
        // Retail's top-left plaque names the actor the frame belongs to -
        // the party member on his turn, the monster through its attack - on
        // a carved gold plate whose interior is sized to the measured name.
        // Its live seat is `(8, 8)` and its parked seat `(8, -24)`: the
        // plaque slides in from above over the action seed's raise glide
        // (`frame.plaque_dy`).
        //
        // An actor that carries an element wears its badge in front of the
        // name, and the interior grows by the badge plus a 5-px gap - the
        // second half of `battle_chrome::name_plaque`'s pinned law.
        let name_w = font.layout_ascii(name).advance_x as i32;
        let badge = frame
            .plaque_badge
            .and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
        let lead = if badge.is_some() {
            PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
        } else {
            0
        };
        // From the ring on, the round prompt's `Begin` chip has become a
        // breadcrumb tab on the plaque's own seat (record 1 glides
        // `(104, 88)` to `(16, 14)` and takes the gold class), and the
        // plaque drops in beside it (record 26 at `(68, 14)`) - two gold
        // plates, `Begin | Vahn`, the trail the item window continues.
        let plaque_x = if frame.begin_tab {
            // The tab walks in from the prompt's `Begin` seat as the ring
            // opens (`frame.begin_tab_offset`).
            let (tab_dx, tab_dy) = frame.begin_tab_offset;
            let tab_glide = begin_tab_glide(frame);
            let from = (text.len(), sprites.len());
            plate_run(
                &mut text,
                &mut sprites,
                BEGIN_TAB_X + tab_dx,
                BEGIN_TAB_Y + tab_dy,
                BEGIN_TAB_INTERIOR_W,
                true,
            );
            stage_text(
                &mut text,
                font,
                frame.tab_words.map_or(BEGIN_TAB_LABEL, |w| w.0),
                BEGIN_TAB_X + tab_dx + PLATE_CAP_W,
                BEGIN_TAB_Y + tab_dy + PLAQUE_CONTENT_DY,
                ink,
            );
            pieces.push(HudPiece::since(0x01, from, text.len(), sprites.len()));
            glides.extend(tab_glide.map(|g| g.of(&text[from.0..], &sprites[from.1..])));
            PLAQUE_BEHIND_TAB_X
        } else {
            PLAQUE_X
        };
        // The action plaque glides in from its parked seat above the top
        // edge, and so does the ring's (record `0x1A`) as the ring opens;
        // every later command-entry step snaps it, and the host's
        // `plaque_dy` is `0` there.
        let plaque_y = PLAQUE_Y + frame.plaque_dy;
        let plaque_from = (text.len(), sprites.len());
        plate_run(
            &mut text,
            &mut sprites,
            plaque_x,
            plaque_y,
            lead + name_w,
            true,
        );
        let content_x = plaque_x + PLATE_CAP_W;
        let content_y = plaque_y + PLAQUE_CONTENT_DY;
        if let Some(src) = badge {
            stage_sprite(&mut sprites, src, content_x, content_y);
        }
        stage_text(&mut text, font, name, content_x + lead, content_y, ink);
        if let Some(hole) = banner_frame.filter(|_| !frame.banner_run_line) {
            // The plate goes with its name: a wide layout stands the plaque at
            // the view's edge, clear of the frame, where it showed bare.
            cut_draws_under(&mut text, plaque_from.0, hole, scale);
            cut_draws_under(&mut sprites, plaque_from.1, hole, scale);
        }
        pieces.push(HudPiece::since(
            0x1A,
            plaque_from,
            text.len(),
            sprites.len(),
        ));
        // The chosen arm's chip rests at `width(name) + 0x54`: content
        // `0x54 - 0x44 = 16` px past the plaque's own content run, i.e. its
        // plate starts where the plaque's right cap ends.
        if frame.begin_tab
            && let Some(label) = frame.third_tab.filter(|l| !l.is_empty())
        {
            let tab_x = content_x + lead + name_w + PLATE_CAP_W;
            // On its step's glide the chip comes from the arm's seat: the
            // stepper's `from + (to - from) * elapsed / total` toward the
            // tab's rest, the record's row `14` standing for the plate's.
            let (dx, dy) = match frame.third_tab_glide {
                Some(((fx, fy), e, t)) if e < t && t > 0 => {
                    let (e, t) = (i32::from(e), i32::from(t));
                    // The glide runs in record coordinates: the record's
                    // pen sits one cap right of the plate's left edge.
                    let rest = (tab_x + PLATE_CAP_W, THIRD_TAB_RECORD_Y);
                    (
                        fx + (rest.0 - fx) * e / t - rest.0,
                        fy + (rest.1 - fy) * e / t - rest.1,
                    )
                }
                _ => (0, 0),
            };
            // The tab the step sends off the top, on the trail's seat.
            // A target step's name plates (records `0x3B` / `0x3C`) take the
            // label's measure as their width (`sh v0,0x5a6(s0)` /
            // `0x58e(s0)` at `0x801D4198`); the arm's tab and its copies
            // (`0x0C..0x0E`, `0x32` / `0x33`) keep the record's `0x30`.
            let interior = |label_w: i32, measured: bool| {
                if measured {
                    label_w
                } else {
                    THIRD_TAB_INTERIOR_W.max(label_w)
                }
            };
            if let Some((out, out_dy)) = frame.third_tab_outgoing.filter(|(l, _)| !l.is_empty()) {
                let out_w = font.layout_ascii(out).advance_x as i32;
                let from = (text.len(), sprites.len());
                plate_run(
                    &mut text,
                    &mut sprites,
                    tab_x,
                    PLAQUE_Y + out_dy,
                    interior(out_w, !frame.third_tab_measured),
                    true,
                );
                stage_text(
                    &mut text,
                    font,
                    out,
                    tab_x + PLATE_CAP_W,
                    PLAQUE_Y + out_dy + PLAQUE_CONTENT_DY,
                    ink,
                );
                pieces.push(HudPiece::since(0x3C, from, text.len(), sprites.len()));
            }
            let label_w = font.layout_ascii(label).advance_x as i32;
            let plate_w = interior(label_w, frame.third_tab_measured) + 2 * PLATE_CAP_W;
            let (text_from, sprites_from) = (text.len(), sprites.len());
            plate_run(
                &mut text,
                &mut sprites,
                tab_x + dx,
                PLAQUE_Y + dy,
                interior(label_w, frame.third_tab_measured),
                true,
            );
            stage_text(
                &mut text,
                font,
                label,
                tab_x + dx + PLATE_CAP_W,
                PLAQUE_Y + dy + PLAQUE_CONTENT_DY,
                ink,
            );
            pieces.push(HudPiece::since(
                if frame.third_tab_measured { 0x3B } else { 0x0C },
                (text_from, sprites_from),
                text.len(),
                sprites.len(),
            ));
            if let Some(((fx, fy), _, _)) = frame.third_tab_glide
                && (dx, dy) != (0, 0)
            {
                // The record's pen is one cap right of the plate's edge.
                let from = (fx - PLATE_CAP_W, PLAQUE_Y + fy - THIRD_TAB_RECORD_Y);
                glides.push(crate::ui_layout::Glide {
                    drawn: [tab_x + dx, PLAQUE_Y + dy, plate_w, PLATE_H],
                    from: [from.0, from.1, plate_w, PLATE_H],
                    to: [tab_x, PLAQUE_Y, plate_w, PLATE_H],
                    members: crate::ui_layout::glide_members(
                        text[text_from..].iter().chain(&sprites[sprites_from..]),
                    ),
                    side: None,
                });
            }
        }
    }
    if let Some(message) = banner {
        let from = (text.len(), sprites.len());
        let banner_origin = (origin.0, origin.1 + frame.banner_dy * scale);
        // The class-0 nine-slice over its marbled fill, on the record's fixed
        // content box (`battle_hud_chrome::BANNER_BOX_W`).
        let content = message_banner_content(font, message, frame.banner_box_w);
        if let Some(rects) = frame.chrome {
            sprites.extend(message_banner_chrome_draws_for(
                rects,
                content,
                banner_origin,
                scale as u32,
            ));
        }
        let mut rows = message_banner_text_draws_for(font, message);
        scale_stage_text_draws(&mut rows, banner_origin, scale as u32);
        text.extend(rows);
        let record = if frame.banner_run_line { 0x43 } else { 0x59 };
        pieces.push(HudPiece::since(record, from, text.len(), sprites.len()));
        glides.push(
            crate::battle_hud_chrome::message_banner_glide(content, frame.banner_dy)
                .of(&text[from.0..], &sprites[from.1..]),
        );
    } else if frame.begin_tab && !frame.plaque_seat_taken {
        // The commit-confirm screen `0x6E`: the tab stays on its seat and
        // the plaque has gone back up behind the top edge, so the tab
        // stands alone (`party_basic_attack_vs_gobu_gobu`). The flee confirm
        // `0x32` stands `Run` on the same seat at the same width (record 4).
        let (tab_dx, tab_dy) = frame.begin_tab_offset;
        let tab_glide = begin_tab_glide(frame);
        let from = (text.len(), sprites.len());
        plate_run(
            &mut text,
            &mut sprites,
            BEGIN_TAB_X + tab_dx,
            BEGIN_TAB_Y + tab_dy,
            BEGIN_TAB_INTERIOR_W,
            true,
        );
        stage_text(
            &mut text,
            font,
            match (frame.run_tab, frame.tab_words) {
                (true, Some(w)) => w.1,
                (false, Some(w)) => w.0,
                (true, None) => RUN_TAB_LABEL,
                (false, None) => BEGIN_TAB_LABEL,
            },
            BEGIN_TAB_X + tab_dx + PLATE_CAP_W,
            BEGIN_TAB_Y + tab_dy + PLAQUE_CONTENT_DY,
            ink,
        );
        pieces.push(HudPiece::since(
            if frame.run_tab { 0x04 } else { 0x01 },
            from,
            text.len(),
            sprites.len(),
        ));
        glides.extend(tab_glide.map(|g| g.of(&text[from.0..], &sprites[from.1..])));
    }

    // ---- The move-name label ----
    //
    // Placement records 76 / 77: `y = 150`, `w = 0`, and both seats' x
    // written to `0xA0 - width / 2` before the open (`FUN_8004C650` for an
    // art, the `0x28` / `0x3C` arms for a spell / item), so the label is
    // centred and does not glide. Plain glyphs, no plate - the display
    // list carries the run and nothing around it.
    if let Some(name) = frame.move_name.filter(|n| !n.is_empty()) {
        // A spell name's element plate counts in the width it centres on.
        let layout = font.layout(&crate::battle_hud_chrome::banner_line_bytes(name));
        let lead = name
            .chars()
            .next()
            .and_then(|c| u8::try_from(u32::from(c)).ok())
            .unwrap_or(name.as_bytes()[0]);
        let centred = i32::from(crate::battle_name_banner::banner_x(
            layout.advance_x as i32,
            lead,
            0,
        ));
        // A module line's pen is its module's: centred on its own constant
        // (`0xA6` / `0xAC` for ten spell names) or typed in, as the Point
        // Card's label is.
        let x = match (frame.move_name_module_line, &frame.move_name_pen) {
            (_, crate::battle_name_banner::LabelPen::At(x)) => *x,
            (_, crate::battle_name_banner::LabelPen::MeasuredAs(s)) => {
                let other = font.layout(&crate::battle_hud_chrome::banner_line_bytes(s));
                i32::from(crate::battle_name_banner::banner_x(
                    other.advance_x as i32,
                    0,
                    0,
                ))
            }
            (false, _) => centred,
            (true, crate::battle_name_banner::LabelPen::Centred(c)) => {
                centred + c - crate::battle_name_banner::BANNER_CENTER_X
            }
        };
        // A module's own line (`FUN_8003541C(.., 0x96, ..)`) puts its pen on
        // the row it is given, two rows under the label's.
        let y = if frame.move_name_module_line {
            MOVE_NAME_Y + 2 + frame.move_name_module_dy
        } else {
            MOVE_NAME_Y
        };
        let mut rows = text_draws_for(&layout, (x, y), ink);
        scale_stage_text_draws(&mut rows, origin, scale as u32);
        text.extend(rows);
    }

    // ---- The target plaque ----
    //
    // Placement record 81: the monster a party member's action is aimed
    // at, on the blue plate class, its `x` written so the right cap ends
    // at 312, rising to the bar's row; the name payload carries the
    // element-badge escape in front of the name, so the interior follows
    // the same badge law as the top-left plaque.
    //
    // Retail queues the plaque ahead of the message bar, so a bar that has
    // risen over it hides it; one still gliding up from below leaves it in
    // view (`zeto_call_wave_mid_cast`: the plaque on its row, the bar's top
    // edge under it). The plaque is cut under the frame as the readout is,
    // and dropped once the frame has reached its top.
    let plaque_hidden_by_bar =
        message_frame_top.is_some_and(|top| top <= BAR_Y + frame.target_plaque_dy);
    let (plaque_text_from, plaque_sprites_from) = (text.len(), sprites.len());
    if let Some((name, badge_index)) = frame
        .target_plaque
        .filter(|(n, _)| !n.is_empty() && !plaque_hidden_by_bar)
    {
        let name_w = font.layout_ascii(name).advance_x as i32;
        let badge = badge_index.and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
        let lead = if badge.is_some() {
            PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
        } else {
            0
        };
        let interior = lead + name_w;
        let plate_x = TARGET_PLAQUE_RIGHT - (interior + 2 * PLATE_CAP_W);
        // Rising from below the bottom edge while its raise glide runs.
        let plate_y = BAR_Y + frame.target_plaque_dy;
        plate_run(&mut text, &mut sprites, plate_x, plate_y, interior, false);
        let content_x = plate_x + PLATE_CAP_W;
        let content_y = plate_y + PLAQUE_CONTENT_DY;
        if let Some(src) = badge {
            stage_sprite(&mut sprites, src, content_x, content_y);
        }
        stage_text(&mut text, font, name, content_x + lead, content_y, ink);
        if let Some(hole) = message_frame {
            cut_draws_under(&mut text, plaque_text_from, hole, scale);
            cut_draws_under(&mut sprites, plaque_sprites_from, hole, scale);
        }
        pieces.push(HudPiece::since(
            0x51,
            (plaque_text_from, plaque_sprites_from),
            text.len(),
            sprites.len(),
        ));
    }

    // ---- The value window's name plates ----
    //
    // Records `0x60..=0x63`, on the blue class like the target plaque, their
    // fixed content width `0x3C` from the record, one per row of a cast
    // aimed at the whole monster row (`FUN_801E805C`'s flag pass).
    for (name, badge_index, x, dy) in frame.multi_plates {
        let from = (text.len(), sprites.len());
        let badge = badge_index.and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
        let lead = if badge.is_some() {
            PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
        } else {
            0
        };
        let plate_y = BAR_Y + *dy;
        plate_run(
            &mut text,
            &mut sprites,
            *x - PLATE_CAP_W,
            plate_y,
            0x3C,
            false,
        );
        let content_y = plate_y + PLAQUE_CONTENT_DY;
        if let Some(src) = badge {
            stage_sprite(&mut sprites, src, *x, content_y);
        }
        stage_text(&mut text, font, name, *x + lead, content_y, ink);
        // The four plates' keys run `9..=12`, apart from each other always.
        pieces.push(HudPiece::since(0x60, from, text.len(), sprites.len()));
    }

    // ---- The target-select plaque ----
    //
    // Placement record `0x29`: `FUN_801D5854`'s target-cursor arm measures
    // the target's name payload (the element badge escape included) and
    // writes the content box's rest seat (`0x801D5B4C..0x801D5BAC`); the
    // plate is the blue class (kind pair `0x0101`), pen `(x, y - 2)`, plate
    // `(x - 8, y - 6)` like every content-box record. It slides in from
    // `max(rest + 0x80, 0x148)` while record `0x2A`, the name the cursor
    // left, slides from its own rest seat out to its disc seat `x = 328`.
    if let Some((name, badge_index)) = frame.target_select.filter(|(n, _)| !n.is_empty()) {
        use crate::battle_chrome as chrome;
        use crate::ui_layout::{Glide, SideSlide, glide_members};
        let glide = frame.target_select_glide.filter(|(e, t)| e < t);
        let seat = |from: i32, to: i32| match glide {
            Some((e, t)) => from + (to - from) * i32::from(e) / i32::from(t.max(1)),
            None => to,
        };
        let mut plaque = |text: &mut Vec<TextDraw>,
                          sprites: &mut Vec<SpriteDraw>,
                          name: &str,
                          badge_index: Option<u8>,
                          incoming: bool| {
            // The whole-side word stands for a preset record; the disc's own
            // record replaces its text, seats and width.
            let own = chrome::target_select_whole_side(name).and_then(|k| frame.whole_side[k]);
            let (usa_width, usa_seat) = (
                chrome::target_select_preset_width(name),
                chrome::target_select_preset_seat(name),
            );
            let name = own.map_or(name, |l| l.text.as_str());
            let name_w = font.layout_ascii(name).advance_x as i32;
            let badge = badge_index.and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
            let lead = if badge.is_some() {
                PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
            } else {
                0
            };
            let interior = own
                .map(|l| i32::from(l.width))
                .or(usa_width)
                .unwrap_or(lead + name_w);
            // A whole-side label adopts its preset record's seats
            // (`FUN_801D57E8`); an actor's name is measured and seated.
            let preset = own.map(|l| (l.rest.0, l.rest.1, l.start_x)).or(usa_seat);
            let (rest, y, start) = match preset {
                Some((rest, y, start)) => (rest, y, start),
                None => {
                    let rest = chrome::target_select_plaque_x(interior as u16);
                    (
                        rest,
                        chrome::TARGET_SELECT_Y,
                        chrome::target_select_slide_start(rest),
                    )
                }
            };
            let x = if incoming && frame.target_select_leaving {
                seat(i32::from(rest), i32::from(start))
            } else if incoming {
                seat(i32::from(start), i32::from(rest))
            } else {
                seat(i32::from(rest), i32::from(chrome::TARGET_SELECT_OUT_X))
            };
            let y = i32::from(y);
            let (text_from, sprites_from) = (text.len(), sprites.len());
            plate_run(text, sprites, x - PLATE_CAP_W, y - 6, interior, false);
            if let Some(src) = badge {
                stage_sprite(sprites, src, x, y - 2);
            }
            stage_text(text, font, name, x + lead, y - 2, ink);
            pieces.push(HudPiece::since(
                if incoming { 0x29 } else { 0x2A },
                (text_from, sprites_from),
                text.len(),
                sprites.len(),
            ));
            let (rest, off) = (
                i32::from(rest),
                i32::from(if incoming {
                    start
                } else {
                    chrome::TARGET_SELECT_OUT_X
                }) - i32::from(rest),
            );
            let left = rest - PLATE_CAP_W;
            let width = interior + 2 * PLATE_CAP_W;
            if let Some(side) = SideSlide::new([left, left + width], x - rest, off) {
                glides.push(Glide::sliding(
                    [left, y - 6, width, PLATE_H],
                    glide_members(text[text_from..].iter().chain(&sprites[sprites_from..])),
                    Some(side),
                ));
            }
        };
        if glide.is_some()
            && let Some((out_name, out_badge)) =
                frame.target_select_outgoing.filter(|(n, _)| !n.is_empty())
        {
            plaque(&mut text, &mut sprites, out_name, out_badge, false);
        }
        plaque(&mut text, &mut sprites, name, badge_index, true);
    }

    // ---- The commit log ----
    //
    // Placement records `0x2B + 3n`: each committed member's name, command
    // and target, landed by the commit arms of `FUN_801D388C` and laid out
    // by the shared kernel. Every element is a content box on the gold
    // plate class (kind `2`): pen `(x, y - 2)`, plate `(x - 8, y - 6)`.
    // An element whose content is empty (Spirit's target) draws nothing.
    if !frame.commit_log.is_empty() {
        use crate::ui_layout::{Glide, SideSlide, glide_members};
        use legaia_engine_battle_vm::battle_commit_log as log;
        let width = |t: &str| font.layout_ascii(t).advance_x as u16;
        let commits: Vec<log::LogCommit> =
            frame.commit_log.iter().map(|r| r.commit(width)).collect();
        for (n, (row, elements)) in frame
            .commit_log
            .iter()
            .zip(log::commit_log_layout(&commits))
            .enumerate()
        {
            let content = [row.name.as_str(), row.command.as_str(), row.target_text()];
            // The row's plates slide as one.
            let mut plates = Vec::new();
            for (k, (el, content)) in elements.iter().zip(content).enumerate() {
                if content.is_empty() {
                    continue;
                }
                let (x, y) = (
                    i32::from(el.x) + i32::from(row.slide_x),
                    i32::from(el.y) + i32::from(row.slide_y[k]),
                );
                let (text_from, sprites_from) = (text.len(), sprites.len());
                plate_run(
                    &mut text,
                    &mut sprites,
                    x - PLATE_CAP_W,
                    y - 6,
                    i32::from(el.width),
                    true,
                );
                // The target column's name escape: badge at the pen, the name
                // `20 + 5` right of it (`TARGET_BADGE_LEAD`).
                let badge = (k == 2)
                    .then_some(row.target_badge)
                    .flatten()
                    .and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
                let lead = match badge {
                    Some(src) => {
                        stage_sprite(&mut sprites, src, x, y - 2);
                        PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
                    }
                    None => 0,
                };
                stage_text(&mut text, font, content, x + lead, y - 2, READOUT_NORMAL);
                pieces.push(HudPiece::since(
                    0x2B + (3 * n + k) as u8,
                    (text_from, sprites_from),
                    text.len(),
                    sprites.len(),
                ));
                let rest = [
                    i32::from(el.x) - PLATE_CAP_W,
                    y - 6,
                    i32::from(el.width) + 2 * PLATE_CAP_W,
                    PLATE_H,
                ];
                plates.push((
                    rest,
                    glide_members(text[text_from..].iter().chain(&sprites[sprites_from..])),
                ));
            }
            let left = plates.iter().map(|(r, _)| r[0]).min().unwrap_or(0);
            let right = plates.iter().map(|(r, _)| r[0] + r[2]).max().unwrap_or(0);
            let side = SideSlide::new(
                [left, right],
                i32::from(row.slide_x),
                i32::from(log::EXIT_DX),
            );
            if side.is_some() {
                glides.extend(
                    plates
                        .into_iter()
                        .map(|(rest, members)| Glide::sliding(rest, members, side)),
                );
            }
        }
    }

    // ---- The battle-intro enemy-name banner ----
    //
    // One label per monster group, laid out by retail's composer and each
    // spawned on the message banner's class-0 frame (kind 3) at pen
    // `(x, 48)` over the same marbled fill. Frame origin is the pen less
    // `(8, 8)`, so `Moldy Worm` on `(86, 48)` frames `(78, 40)..(159, 67)`.
    //
    // The label is the group's display name, escape and all, so an escaped
    // name prints its element badge at the pen and the name `20 + 5` right
    // of it, inside a frame measured over both - the plaque's badge law.
    for (label, x, badge) in frame.intro_names.iter().filter(|(l, _, _)| !l.is_empty()) {
        let pen = (*x, BATTLE_INTRO_NAME_Y);
        let badge = badge.and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
        let lead = if badge.is_some() {
            PLAQUE_BADGE_W + PLAQUE_BADGE_GAP
        } else {
            0
        };
        let w = lead + font.layout_ascii(label).advance_x as i32;
        if let Some(rects) = frame.chrome {
            sprites.extend(crate::battle_hud_chrome::class0_frame_draws_at(
                rects,
                pen,
                (w, crate::battle_hud_chrome::BANNER_INTERIOR_H),
                origin,
                scale as u32,
            ));
        }
        if let Some(src) = badge {
            stage_sprite(&mut sprites, src, pen.0, pen.1);
        }
        stage_text(
            &mut text,
            font,
            label,
            pen.0 + lead,
            pen.1,
            crate::MENU_TEXT_WHITE,
        );
    }

    // ---- The battle-stage module's boss-name banner ----
    //
    // `FUN_8003541C(0, 0, name, x, y, 0, 0, 0)`: a text actor with no frame
    // rect, centred on the screen by its caller.
    if let Some((label, x, y)) = frame.stage_banner.filter(|(l, _, _)| !l.is_empty()) {
        stage_text(&mut text, font, label, x, y, crate::MENU_TEXT_WHITE);
    }

    // ---- The message bar ----
    //
    // Placement record 91: the active-actor bar's seat and content box
    // (`(16, 194)`, 288 wide), but a **framed window**, not a plate run. The
    // record's node kind `+0x10` is `13` where the bar's (record 7) is `0`,
    // and its frame style `+0x0E` is `0x44` - widget record `0x44`, the
    // class-0 frame the top message banner and the tutorial prompts wear
    // (`FUN_8002C69C` indexes the widget table by that byte, `0x8002C798`).
    // `player_steal_skeleton_banner` shows it: the blue marble fill inside
    // the gold border over `(8, 184)..(312, 212)`, the pen's 8-px inflation.
    // A host without the system-UI atlas keeps the plate run.
    //
    // `FUN_801D8DE8(0x5B, 0)` spawns it at seat A and glides it up to seat B
    // (`frame.message_bar_dy`).
    if let Some(message) = message_bar.filter(|_| !bar_covered) {
        let dy = frame.message_bar_dy;
        let from = (text.len(), sprites.len());
        let pen = (BAR_NAME.0, BAR_NAME.1 + dy);
        match frame.chrome {
            Some(rects) => sprites.extend(crate::battle_hud_chrome::class0_frame_draws_at(
                rects,
                pen,
                (BAR_INTERIOR_W, crate::battle_hud_chrome::BANNER_INTERIOR_H),
                origin,
                scale as u32,
            )),
            None => plate_run(
                &mut text,
                &mut sprites,
                BAR_X,
                BAR_Y + dy,
                BAR_INTERIOR_W,
                false,
            ),
        }
        // The bar's text can carry a `0xCE` button escape (PROT 0954's stop
        // prompt), parked at `U+E000 + byte`, and the steal captions carry
        // their accented glyphs as Latin-1 characters: hand the font the
        // bytes back so each draws its own glyph.
        let bytes: Vec<u8> = message
            .chars()
            .map(|c| match c as u32 {
                u @ 0..=0xFF => u as u8,
                u @ 0xE000..=0xE0FF => (u - 0xE000) as u8,
                _ => b'?',
            })
            .collect();
        // A composed line leads with its subject's display name, escape and
        // all: the badge at the pen, the line `20 + 5` right of it.
        let badge = frame
            .message_bar_badge
            .and_then(|i| frame.badges.and_then(|b| b.element_badge(i)));
        let pen = match badge {
            Some(src) => {
                stage_sprite(&mut sprites, src, pen.0, pen.1);
                (pen.0 + PLAQUE_BADGE_W + PLAQUE_BADGE_GAP, pen.1)
            }
            None => pen,
        };
        let mut draws = text_draws_for(&font.layout(&bytes), pen, ink);
        scale_stage_text_draws(&mut draws, origin, scale as u32);
        text.extend(draws);
        pieces.push(HudPiece::since(0x5B, from, text.len(), sprites.len()));
    }

    // ---- The ring's AP plate ----
    //
    // Placement record 82 slides in to `(208, 174)` with the ring and
    // reads the acting member's Spirit gauge; it is the status screen's
    // own AP-gauge widget, so it samples the same atlas pieces the arts
    // input's copy does.
    if let (Some(value), Some(rects)) = (frame.ap_plate_value, frame.chrome) {
        let from = sprites.len();
        sprites.extend(crate::arts_input::ap_plate_draws(
            &crate::arts_input::ApPlateRects {
                cap: rects.gauge_cap,
                trough: rects.gauge_trough,
                fill: rects.gauge_fill,
                box_: rects.gauge_box,
                digits: rects.gauge_digits,
                tip: rects.gauge_tip,
                full_mark: rects.gauge_100,
                short: rects.gauge_short,
            },
            value,
            // The slide in with the ring ([`BattleHudFrame::ap_plate_dx`])
            // moves the whole plate.
            (origin.0 + frame.ap_plate_dx * scale, origin.1),
            scale as u32,
        ));
        pieces.push(HudPiece::since(
            0x52,
            (text.len(), from),
            text.len(),
            sprites.len(),
        ));
        glides.extend(crate::arts_input::ap_plate_glide(
            &sprites[from..],
            frame.ap_plate_dx,
        ));
    }

    // ---- Diagnostic rows (LEGAIA_DIAG_HUD) ----
    //
    // The engine's debug readout: compact per-slot rows at `pen` in raw
    // surface pixels - monster HP numerals + thin gauge bars (retail draws
    // no monster gauge at all), K.O. tags, the selected status element, and
    // a per-party LV / AP tail (the base-marker + level element retail only
    // shows on the input panel).
    if frame.diag {
        for (i, slot) in frame.slots.iter().enumerate() {
            if slot.name.is_empty() {
                continue;
            }
            let row_y = pen.1 + i as i32 * LINE_H;
            let base = if !slot.alive {
                dim
            } else if slot.is_party {
                white
            } else {
                monster
            };

            let name_layout = font.layout_ascii(slot.name);
            text.extend(text_draws_for(&name_layout, (pen.0, row_y), base));

            let hp_color = if !slot.alive {
                dim
            } else {
                tint(
                    hp_bar_color_index(slot.hp, slot.hp_max, slot.status_sprite != 0),
                    base,
                )
            };
            let hp_layout = font.layout_ascii(&format!("{}/{}", slot.hp, slot.hp_max));
            text.extend(text_draws_for(&hp_layout, (pen.0 + HP_X, row_y), hp_color));

            // Thin HP bar under the numerals: fill colour = the retail gauge
            // index (`FUN_80046A20`) through `gauge_fill_color`; the dead arm
            // (index 2) greys the whole track, not just the fill.
            if let Some(src) = frame.solid_src {
                let frac = if slot.hp_max == 0 {
                    0.0
                } else {
                    (slot.hp as f32 / slot.hp_max as f32).clamp(0.0, 1.0)
                };
                let track = if slot.hp_fill == 2 {
                    gauge_fill_color(2)
                } else {
                    bar_back
                };
                text.push(TextDraw {
                    dst: (pen.0 + HP_X, row_y + 12, MBAR_W as u32, MBAR_H as u32),
                    src,
                    color: track,
                });
                let w = (MBAR_W as f32 * frac).round() as i32;
                let w = if slot.hp > 0 { w.max(1) } else { w };
                if w > 0 {
                    text.push(TextDraw {
                        dst: (pen.0 + HP_X, row_y + 12, w as u32, MBAR_H as u32),
                        src,
                        color: gauge_fill_color(slot.hp_fill),
                    });
                }
                // MP twin for slots that carry a ceiling.
                if slot.mp_max > 0 {
                    let mfrac = (slot.mp as f32 / slot.mp_max as f32).clamp(0.0, 1.0);
                    let mtrack = if slot.mp_fill == 2 {
                        gauge_fill_color(2)
                    } else {
                        bar_back
                    };
                    text.push(TextDraw {
                        dst: (
                            pen.0 + HP_X + MBAR_W + 4,
                            row_y + 12,
                            (MBAR_W / 2) as u32,
                            MBAR_H as u32,
                        ),
                        src,
                        color: mtrack,
                    });
                    let mw = ((MBAR_W / 2) as f32 * mfrac).round() as i32;
                    if mw > 0 {
                        text.push(TextDraw {
                            dst: (
                                pen.0 + HP_X + MBAR_W + 4,
                                row_y + 12,
                                mw as u32,
                                MBAR_H as u32,
                            ),
                            src,
                            color: gauge_fill_color(slot.mp_fill),
                        });
                    }
                }
            }

            if !slot.alive {
                let ko_layout = font.layout_ascii("K.O.");
                text.extend(text_draws_for(&ko_layout, (pen.0 + KO_X, row_y), red));
            }

            // The single retail-selected status element, as a letter tag.
            if slot.status_sprite != 0 {
                let layout = font.layout_ascii(status_element_label(slot.status_sprite));
                text.extend(text_draws_for(
                    &layout,
                    (pen.0 + STATUS_X, row_y),
                    status_element_color(slot.status_sprite),
                ));
            }

            // Party tail: the base-marker level (`FUN_8002C2E4`'s no-ailment
            // arm) + the AP gauge state.
            if slot.is_party {
                let mut tail = String::new();
                if slot.level > 0 {
                    tail.push_str(&format!("LV{}", slot.level));
                }
                if slot.ap_max > 0 {
                    if !tail.is_empty() {
                        tail.push(' ');
                    }
                    tail.push_str(&format!("AP{}/{}", slot.ap_filled, slot.ap_max));
                }
                if !tail.is_empty() {
                    let layout = font.layout_ascii(&tail);
                    text.extend(text_draws_for(&layout, (pen.0 + DIAG_TAIL_X, row_y), base));
                }
            }
        }
    }

    let log_x = pen.0;
    let log_y = pen.1 + frame.slots.len() as i32 * LINE_H + 4;
    for (i, line) in frame.log.iter().enumerate() {
        let layout = font.layout_ascii(line.text);
        text.extend(text_draws_for(
            &layout,
            (log_x, log_y + i as i32 * LINE_H),
            line.color,
        ));
    }

    // ---- Popups: the diagnostic seat only ----
    //
    // Retail's landed-hit numeral is not a HUD widget. It is a run of 24x24
    // cells off the battle effect atlas, thrown over the **struck actor** and
    // rising to a fixed screen row - laid out by
    // `engine-battle-vm::battle_value_readout::value_cells` and drawn by the host,
    // which is the only layer that knows where the actor projects. Anchoring a
    // number to a party panel (or, for a monster, to the diagnostic pen in the
    // top-left corner) put every damage figure somewhere retail never draws
    // one, so that pass is now the diagnostic readout's and nothing else's.
    for popup in frame.popups.iter().filter(|_| frame.diag) {
        if (popup.slot as usize) >= frame.slots.len() {
            continue;
        }
        let (ax, ay) = popup_anchor[popup.slot as usize];
        let popup_color = match (popup.is_heal, popup.is_crit) {
            (true, _) => apply_alpha(green, popup.alpha),
            (_, true) => apply_alpha(yellow, popup.alpha),
            _ => apply_alpha(cyan, popup.alpha),
        };
        let s = if let Some(letter) = popup.status_letter {
            format!("[{}]", letter as char)
        } else if popup.is_heal {
            format!("+{}", popup.amount)
        } else {
            format!("-{}", popup.amount)
        };
        let layout = font.layout_ascii(&s);
        text.extend(text_draws_for(&layout, (ax, ay), popup_color));
    }

    name_pieces(&mut glides, &pieces, &text, &sprites, origin, scale);
    BattleHudDraws {
        text,
        sprites,
        glides,
        pieces,
    }
}

/// The breadcrumb trail's records: the `Begin` and `Run` tabs, the acting
/// member's plaque, the arm's tab, a target step's name plates.
const TRAIL_RECORDS: [u8; 6] = [0x01, 0x04, 0x0C, 0x1A, 0x3B, 0x3C];

/// Name every piece of the HUD to the UI layout, the ones on a glide of
/// their own aside: a plate's caps and body abut, and hold together from the
/// draws only where its label covers every joint. The piece is placed by the
/// seat its record rests on, so it keeps its rule while it slides, and a box
/// that cuts it short does not change its rule either.
fn name_pieces(
    glides: &mut Vec<crate::ui_layout::Glide>,
    pieces: &crate::hud_stack::HudPieces,
    text: &[TextDraw],
    sprites: &[SpriteDraw],
    origin: (i32, i32),
    scale: i32,
) {
    use crate::ui_layout::{Glide, glide_members};
    for p in pieces.iter() {
        let draws = || {
            text[p.text.0 as usize..p.text.1 as usize]
                .iter()
                .chain(&sprites[p.sprites.0 as usize..p.sprites.1 as usize])
                .filter(|d| d.dst.2 > 0 && d.dst.3 > 0)
        };
        let members = glide_members(draws());
        let Some(first) = members.first() else {
            continue;
        };
        if glides.iter().any(|g| g.members.contains(first)) {
            continue;
        }
        let edge = |v: i32, o: i32| (v - o).div_euclid(scale);
        let x0 = draws().map(|d| edge(d.dst.0, origin.0)).min().unwrap_or(0);
        let y0 = draws().map(|d| edge(d.dst.1, origin.1)).min().unwrap_or(0);
        let far = |f: fn(&TextDraw) -> i32, o: i32| {
            draws().map(|d| edge(f(d) - 1, o) + 1).max().unwrap_or(0)
        };
        let x1 = far(|d| d.dst.0 + d.dst.2 as i32, origin.0);
        let y1 = far(|d| d.dst.1 + d.dst.3 as i32, origin.1);
        let seat = if TRAIL_RECORDS.contains(&p.record) {
            [PLAQUE_X, PLAQUE_Y, 2 * PLATE_CAP_W, PLATE_H]
        } else if PANEL_RECORDS.contains(&p.record) {
            let (_, _, w, h) = crate::battle_chrome::PANEL_BG;
            [
                x0,
                i32::from(crate::battle_chrome::PANEL_Y),
                i32::from(w),
                i32::from(h),
            ]
        } else {
            [x0, y0, x1 - x0, y1 - y0]
        };
        glides.push(Glide::held(seat, members));
    }
}

/// The three roster panels' placement records.
const PANEL_RECORDS: [u8; 3] = [0x06, 0x4E, 0x4F];

/// The `Begin` / `Run` tab's walk from the round prompt up to its trail
/// seat, for the UI layout: the prompt is the HUD's centre, the trail its
/// top-left corner.
fn begin_tab_glide(frame: &BattleHudFrame<'_>) -> Option<crate::ui_layout::Glide> {
    let (dx, dy) = frame.begin_tab_offset;
    let (fx, fy) = frame.begin_tab_from;
    if (dx, dy) == (0, 0) || (fx, fy) == (0, 0) {
        return None;
    }
    let rect = |ox: i32, oy: i32| {
        [
            BEGIN_TAB_X + ox,
            BEGIN_TAB_Y + oy,
            BEGIN_TAB_INTERIOR_W + 2 * PLATE_CAP_W,
            PLATE_H,
        ]
    };
    Some(crate::ui_layout::Glide {
        drawn: rect(dx, dy),
        from: rect(fx, fy),
        to: rect(0, 0),
        members: Vec::new(),
        side: None,
    })
}

/// Cut the draws from index `from` on down to what the opaque rect `hole`
/// (surface pixels) leaves visible: a draw inside it goes, one crossing an
/// edge is split into the pieces outside. `scale` is surface pixels per
/// stage pixel - a draw's `src` is in stage texels - so a cut stays on a
/// texel boundary.
fn cut_draws_under(draws: &mut Vec<TextDraw>, from: usize, hole: (i32, i32, i32, i32), scale: i32) {
    let (hx0, hy0) = (hole.0, hole.1);
    let (hx1, hy1) = (hole.0 + hole.2, hole.1 + hole.3);
    let tail = draws.split_off(from.min(draws.len()));
    for d in tail {
        let (x0, y0) = (d.dst.0, d.dst.1);
        let (x1, y1) = (x0 + d.dst.2 as i32, y0 + d.dst.3 as i32);
        if x1 <= hx0 || x0 >= hx1 || y1 <= hy0 || y0 >= hy1 {
            draws.push(d);
            continue;
        }
        // The piece of the draw covering surface rect `(px0, py0)..(px1, py1)`.
        // A stretched draw (a solid-texel rect) keeps its source whole.
        let texel_mapped = d.dst.2 == d.src.2 * scale as u32 && d.dst.3 == d.src.3 * scale as u32;
        let piece = |px0: i32, py0: i32, px1: i32, py1: i32| {
            (px1 > px0 && py1 > py0).then(|| TextDraw {
                dst: (px0, py0, (px1 - px0) as u32, (py1 - py0) as u32),
                src: if texel_mapped {
                    (
                        d.src.0 + ((px0 - x0) / scale) as u32,
                        d.src.1 + ((py0 - y0) / scale) as u32,
                        ((px1 - px0) / scale) as u32,
                        ((py1 - py0) / scale) as u32,
                    )
                } else {
                    d.src
                },
                color: d.color,
            })
        };
        // Above and below span the draw's width; left and right fill the
        // rows between them.
        let (my0, my1) = (y0.max(hy0), y1.min(hy1));
        draws.extend(
            [
                piece(x0, y0, x1, hy0.min(y1)),
                piece(x0, hy1.max(y0), x1, y1),
                piece(x0, my0, hx0.min(x1), my1),
                piece(hx1.max(x0), my0, x1, my1),
            ]
            .into_iter()
            .flatten(),
        );
    }
}
