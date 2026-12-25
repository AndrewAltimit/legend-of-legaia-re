//! The casino's prize exchange (menu-overlay windows 43 / 44 / 45 / 46), and
//! the field overlay's op-`0x49` panel windows: the coin counter, the floor
//! picker and the code lock.

use crate::{ScreenInputs, shop_item_label};
use legaia_engine_core::world::World;
use legaia_engine_field::submode_panel::PanelSprite;
use legaia_engine_ui::{self as ui, prize_exchange as px, shop_screen as ss};

/// The casino **prize-exchange** windows while a
/// `legaia_engine_minigames::prize_exchange::PrizeExchangeSession` owns the pad -
/// the shared `engine-ui` composition, framed, with its hand / coin
/// pictogram resolved to atlas sprites (`shop_screen::prize_screen_draws`).
/// Texts in stage pixels, sprites in surface pixels. Empty without a session
/// or the window table, and while the field is still fading out.
pub fn prize_window_draws(
    inputs: &ScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> ss::ShopScreenDraws {
    let menu = inputs.menu;
    let (Some(session), Some(table)) = (menu.prize_session.as_ref(), inputs.table) else {
        return Default::default();
    };
    if menu.shop_curtain().is_some() {
        return Default::default();
    }
    let world = inputs.world;
    let slides = crate::shop::shop_slide_offsets(Some(table), &menu.prize_slide_motion(), false);
    let view = px::PrizeExchangeView {
        rows: session
            .rows()
            .map(|r| {
                let held = *world.party.inventory.get(&r.item_id).unwrap_or(&0);
                px::PrizeRow {
                    name: shop_item_label(world, r.item_id),
                    price: r.price,
                    held,
                    // FUN_801D5DE0's ink arm, over the coin bank.
                    ink: px::prize_row_ink(
                        i16::from(held),
                        r.gate as i16,
                        world.minigames.casino_coins as i32,
                        r.price as i32,
                    ),
                }
            })
            .collect(),
        cursor: session.cursor(),
        coins: world.minigames.casino_coins,
        browsing: !session.confirming(),
        confirm_cursor: slides
            .iter()
            .any(|(id, _)| *id == px::WIN_CONFIRM)
            .then(|| session.confirm_cursor()),
    };
    let mut windows = px::prize_exchange_draws_for(inputs.font, table, &view);
    // The list's hand and the confirm's are kind `0` of `FUN_8002B994` in the
    // mode their call passes (`FUN_801D5DE0`, `0x801D5E74..0x801D5E94`: mode
    // `1` on the browsed row), so an animated one rides the kind's idle bob.
    let mut hands: Vec<_> = windows.iter_mut().map(|w| &mut w.marks).collect();
    crate::pause_screens::bob_painter_hands(&mut hands, &[], world);
    let (origin, scale) = ui::pause_menu::stage_transform(surface_w, surface_h);
    let ctx = ss::ShopScreenCtx {
        hand_bob: (0, 0),
        font: inputs.font,
        rects: ui::pause_menu::MenuRects::new(Some(table)),
        chrome: inputs.chrome,
        origin,
        scale,
    };
    ss::prize_screen_draws(&ctx, windows, &slides)
}

/// The submode panel windows - the casino's coin counter, the warp pads'
/// floor picker and the code lock: each window's class-0 box
/// (`World::submode_panel_boxes`), then its pieces
/// (`SceneHost::submode_panel_lines`). Texts in stage pixels, sprites in
/// surface pixels. Without the chrome atlas the boxes are skipped and the
/// hand is the `>` every host falls back to.
pub fn submode_panel_draws(
    inputs: &ScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> ss::ShopScreenDraws {
    let mut out = ss::ShopScreenDraws::default();
    let (origin, scale) = ui::pause_menu::stage_transform(surface_w, surface_h);
    let font = inputs.font;
    if let Some(rects) = inputs.chrome {
        for content in inputs.world.submode_panel_boxes() {
            out.sprites
                .extend(ui::fishing::exchange::venue_panel_draws_for(
                    rects, content, origin, scale,
                ));
        }
    }
    let mut hands = Vec::new();
    for l in inputs.submode_panel {
        let at = (i32::from(l.x), i32::from(l.y));
        let ink = ui::records_ink(l.pen);
        match l.sprite {
            PanelSprite::None => {
                out.texts
                    .extend(ui::text_draws_for(&font.layout(&l.text), at, ink))
            }
            PanelSprite::Numeral => {
                for &d in &l.text {
                    out.texts
                        .extend(ui::numeral_cell_draws(font, char::from(d), at, ink));
                }
            }
            PanelSprite::Icon(code) => out.texts.extend(widget_draw(font, code, at)),
            PanelSprite::Hand => hands.push(ui::menu::window_painters::PainterSprite {
                x: at.0,
                y: at.1,
                sprite: 0,
                variant: 1,
            }),
        }
    }
    crate::pause_screens::bob_painter_hands(&mut [&mut hands], &[], inputs.world);
    for h in hands {
        match inputs.chrome {
            Some(rects) => {
                let hand =
                    ui::fishing::exchange::venue_hand_draw_for(rects, (h.x, h.y), origin, scale);
                let (body, edge) = ui::cursor_prim_texel_span(hand);
                out.sprites.push(body);
                out.sprites.extend(edge);
            }
            None => out.texts.extend(ui::text_draws_for(
                &font.layout(b">"),
                (h.x, h.y),
                ui::MENU_TEXT_WHITE,
            )),
        }
    }
    out
}

/// The Baka Fighter pause menu and its "How to Play" panel: the rows, the
/// pointing hand and the class-0 frame in the dialog style, as the cabinet's
/// arms `0xBF` / `0xC0` emit them. Texts in stage pixels, sprites in surface
/// pixels.
///
/// REF: FUN_801CF388 (`0x801D145C..0x801D1574`), FUN_801D6CBC, FUN_8002C69C
pub fn baka_pause_draws(
    inputs: &ScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> ss::ShopScreenDraws {
    let mut out = ss::ShopScreenDraws::default();
    let Some((frame, lines)) = baka_pause_panel(inputs.world) else {
        return out;
    };
    let (origin, scale) = ui::pause_menu::stage_transform(surface_w, surface_h);
    if let Some(rects) = inputs.chrome {
        let rect = (frame.x, frame.y, frame.w, frame.h);
        out.sprites
            .extend(ui::fishing::exchange::venue_panel_draws_for(
                rects, rect, origin, scale,
            ));
    }
    for l in &lines {
        match inputs.chrome {
            Some(rects) if l.hand => {
                // The widget emitter `FUN_8002C488` draws the hand's cell
                // whole, unlike the bobbing cursor primitive.
                out.sprites.push(ui::fishing::exchange::venue_hand_draw_for(
                    rects,
                    (l.x, l.y),
                    origin,
                    scale,
                ));
            }
            _ => out.texts.extend(ui::text_draws_for(
                &inputs.font.layout(&l.text),
                (l.x, l.y),
                ui::MENU_TEXT_WHITE,
            )),
        }
    }
    out
}

fn baka_pause_panel(
    world: &World,
) -> Option<(
    legaia_engine_minigames::baka_cabinet::PauseFrame,
    Vec<legaia_engine_minigames::baka_cabinet::PauseLine>,
)> {
    world.minigames.baka_fighter.as_ref()?.pause_panel()
}

/// [`baka_pause_draws`]' window for the UI layout: a modal box about the
/// stage's centre, as the submode panels' are.
pub fn baka_pause_element(world: &World) -> Option<ui::ui_layout::WindowElement> {
    let (f, _) = baka_pause_panel(world)?;
    let home = [f.x - 8, f.y - 8, f.w + 16, f.h + 16];
    Some(ui::ui_layout::WindowElement {
        drawn: home,
        home,
        role: ui::ui_layout::WindowRole::Modal,
        reach: None,
        side: None,
    })
}

/// The submode panels' windows as UI layout elements. Each stands over the
/// field about the stage's centre and belongs to no column, which is the
/// layout's modal window; one sliding in from the side comes from past the
/// picture's edge, as every other menu window does.
pub fn submode_panel_elements(world: &World) -> Vec<ui::ui_layout::WindowElement> {
    /// How far the border art stands past the content rect.
    const BORDER: i32 = 8;
    world
        .submode_panel_windows()
        .into_iter()
        .map(|w| {
            let ((x, y, cw, ch), (dx, dy)) = (w.home, w.offset);
            let home = [x - BORDER, y - BORDER, cw + 2 * BORDER, ch + 2 * BORDER];
            ui::ui_layout::WindowElement {
                drawn: [home[0] + dx, home[1] + dy, home[2], home[3]],
                home,
                role: ui::ui_layout::WindowRole::Modal,
                reach: None,
                side: (dy == 0)
                    .then(|| ui::ui_layout::SideSlide::parked([home[0], home[0] + home[2]], dx))
                    .flatten(),
            }
        })
        .collect()
}

/// The first button widget; Cross, Circle, Square and Triangle are the
/// string escapes `0xCE 00..=03`, whose sprites the font carries.
const BUTTON_WIDGETS: u8 = 0x37;

/// One system-UI widget (`FUN_8002C488(x, y, code)`) at stage pen `at`.
fn widget_draw(font: &legaia_font::Font, code: u8, at: (i32, i32)) -> Option<ui::TextDraw> {
    if let Some(op) = code.checked_sub(BUTTON_WIDGETS).filter(|&b| b < 4) {
        return font.escape_cell(op).map(|c| ui::TextDraw {
            dst: (at.0, at.1, c.w, c.h),
            src: (c.atlas_x, c.atlas_y, c.w, c.h),
            color: [1.0; 4],
        });
    }
    let cell = legaia_engine_menus::save_menu_atlas::menu_pictogram(code)?.cell;
    ui::sprite_cell_draw(font, cell, at, [1.0; 4])
}
