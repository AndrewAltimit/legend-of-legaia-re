//! The gold shop's **retail descriptor windows** and the screen around them.
//!
//! Retail's shop is not one panel: the open script the window-script runner
//! `FUN_801D6628` interprets slides in separate windows, and each one's
//! content comes from the routine its descriptor names (see
//! `docs/subsystems/shop.md`):
//!
//! | Id | Renderer | Content fed to it |
//! |---|---|---|
//! | 33 (`0x21`) | `FUN_801DCF14` | the vendor plate - the scene MAN shop record's trailing name |
//! | 32 (`0x20`) | `FUN_801DCF84` | the purse - `World::party.money` (retail `_DAT_8008459C`) |
//! | 34 (`0x22`) | `FUN_801D4A80` | the hovered item's name / owned count / description |
//! | 35 (`0x23`) | `FUN_801D5510` | the buy quantity, held count, unit price and running total |
//! | 36 (`0x24`) | `FUN_801D56FC` | the equipment-buy recipient list |
//! | 37 (`0x25`) | `FUN_801D5944` | the sell quantity, held count and halved gold total |
//! | 39 (`0x27`) | `FUN_801D5AE8` | the sell list's detail panel - name, description, halved price, passive lines |
//! | 31 (`0x1F`) | `FUN_801DCE20` | the Point Card toast after a buy commit |
//!
//! The Buy / Sell / Quit picker (id 42, `FUN_801D4868`), the lists (40 / 38)
//! and the party compare (41) are `engine-ui::shop_screen`'s.
//!
//! Windows 34 and 39 are alternatives, not siblings: `FUN_801D5AE8` is the
//! sell-family renderer and prints the same name/description head at an
//! overlapping rect, so 34 draws for the buy list and 39 for the sell list.
//!
//! Each window resolves through [`ui::painter_at`], so an id whose descriptor
//! names a different renderer is skipped rather than mis-drawn. Windows 35
//! and 39 are ported as pens-returning kernels rather than draw-list
//! builders, so they are filtered on the descriptor's own `renderer_va`
//! ([`RENDERER_BUY_QUANTITY`], [`RENDERER_SELL_DETAIL`]) instead.
//!
//! REF: FUN_801d5de0
//! REF: FUN_801d4868

use crate::{
    RENDERER_BUY_QUANTITY, RENDERER_SELL_DETAIL, ScreenInputs, WIN_BUY_QUANTITY, WIN_EQUIP_TARGET,
    WIN_ITEM_INFO, WIN_POINT_CARD, WIN_PURSE, WIN_SELL_DETAIL, WIN_SELL_QUANTITY, WIN_VENDOR_PLATE,
    shop_item_description, shop_item_label,
};
use legaia_engine_core::world::World;
use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
use legaia_engine_menus::menu::MenuState;
use legaia_engine_menus::shop::ShopSession;
use legaia_engine_ui::menu::window_painters::{
    BuyQuantityLabels, PainterPictogram, PainterRect, PainterSprite, amount_prompt_draws_for,
    buy_quantity_draws_for, counter_panel_draws_for, item_description_draws_for,
    record_title_tab_draws_for, sell_quantity_draws_for,
};
use legaia_engine_ui::{self as ui, TextDraw, shop_screen as ss};
use legaia_game_tables::menu_windows::MenuWindowTable;

/// The per-window painters' output for one shop frame: their texts in stage
/// pixels, plus the sprite requests [`ss::shop_marker_draws`] resolves
/// against the chrome atlas. The Point Card toast is kept apart because it
/// draws over every other window, text included.
#[derive(Default)]
pub struct ShopWindowDraws {
    pub texts: Vec<TextDraw>,
    pub marks: Vec<PainterSprite>,
    pub pictograms: Vec<PainterPictogram>,
    pub toast_texts: Vec<TextDraw>,
    pub toast_marks: Vec<PainterSprite>,
    pub toast_frame: Option<PainterRect>,
}

/// The live shop's vendor name.
///
/// Retail's window 33 reads it out of the armed op-`0x49` record:
/// `_DAT_8007B450` points at the opcode's **sub-op byte**, and `FUN_801DCF14`
/// starts the string at `record + record[2] + 3`. With the shop record's
/// payload `[count][count x id][name\0]`, `record[2]` is `count`, so the
/// string lands one past the last item id - the trailing ASCII name
/// `legaia_scene_formats::shop_stock` decodes.
///
/// `ShopSession` keeps the priced stock but not that name, so the name is
/// recovered by matching the session's stock against the scene's decoded
/// shops (`World::shops.scene_shops`); a scene with one merchant resolves on
/// the first entry.
///
/// REF: FUN_801DCF14
pub fn shop_vendor_name<'w>(world: &'w World, shop: &ShopSession) -> Option<&'w str> {
    let shops = &world.shops.scene_shops;
    shops
        .iter()
        .find(|s| {
            s.inventory.items.len() == shop.inventory.items.len()
                && s.inventory
                    .items
                    .iter()
                    .zip(shop.inventory.items.iter())
                    .all(|(a, b)| a.item_id == b.item_id)
        })
        .or_else(|| shops.first().filter(|_| shops.len() == 1))
        .map(|s| s.name.as_str())
        .filter(|n| !n.is_empty())
}

/// The names the menu string primitive's escapes resolve against
/// (`FUN_80036888`): `0xC1 n` is character `n`'s record name (`+0x2A7`),
/// `0xC2 n` / `0xC4 n` item `n`'s name.
pub fn menu_name_escape(world: &World) -> impl Fn(u8, u8) -> Option<String> + '_ {
    move |esc, op| match esc {
        0xC1 => world
            .party
            .roster
            .members
            .get(usize::from(op))
            .map(|r| r.name())
            .filter(|n| !n.is_empty()),
        0xC2 | 0xC4 => Some(shop_item_label(world, op)),
        _ => None,
    }
}

/// The detail line window 34 prints under the item's name, at `pen` (the
/// window's `WX + 8, WY + 0xE`).
///
/// An accessory with a passive prints the passive's description
/// (`FUN_801D4A80`'s kind-`2` arm, `0x801D4B6C..0x801D4BC4`); everything
/// else goes through the item-detail printer `FUN_800337B0`
/// ([`legaia_engine_menus::shop::item_detail_line`]): the description - or,
/// for undescribed equipment, its slot template - with its icon and name
/// escapes, then equipment's stat line one row down.
pub fn item_detail_draws(inputs: &ScreenInputs<'_>, pen: (i32, i32), id: u8) -> Vec<TextDraw> {
    let text = inputs.world.menu.text.as_ref();
    let passive = text.and_then(|t| t.item_passive_text(id)).is_some();
    detail_line_draws(inputs, pen, id, passive)
}

/// The item-detail printer `FUN_800337B0` at `pen`; `plain` prints the
/// description word alone, as a build without the printer's tables does.
fn detail_line_draws(
    inputs: &ScreenInputs<'_>,
    pen: (i32, i32),
    id: u8,
    plain: bool,
) -> Vec<TextDraw> {
    use legaia_engine_menus::shop::{DETAIL_STAT_DY, expand_name_escapes_bytes, item_detail_line};
    let world = inputs.world;
    let font = inputs.font;
    let mut out = Vec::new();
    let text = world.menu.text.as_ref();
    let Some(tables) = text.and_then(|t| t.item_detail.as_ref()).filter(|_| !plain) else {
        let desc = shop_item_description(world, id);
        if !desc.is_empty() {
            out.extend(
                legaia_engine_ui::menu::window_painters::broken_text_draws_for(
                    font,
                    &desc,
                    pen,
                    ui::MENU_TEXT_WHITE,
                ),
            );
        }
        return out;
    };
    let line = item_detail_line(tables, id);
    let bytes = expand_name_escapes_bytes(&line.text, menu_name_escape(world));
    out.extend(ui::text_draws_for(
        &font.layout(&bytes),
        pen,
        ui::MENU_TEXT_WHITE,
    ));
    let y = pen.1 + DETAIL_STAT_DY;
    for st in &line.stats {
        let label = tables.stat_labels.get(st.label).map_or("", String::as_str);
        out.extend(ui::text_draws_for(
            &font.layout_ascii(label),
            (pen.0 + st.label_dx, y),
            ui::MENU_TEXT_WHITE,
        ));
        out.extend(ss::shop_digit_field_draws(
            font,
            u32::from(st.value),
            (pen.0 + st.value_dx, y),
            3,
            ui::MENU_TEXT_WHITE,
        ));
    }
    out
}

/// The item retail's staged-id word `DAT_801E46B0` would hold: the hovered
/// row while a list has focus, the pending item once a quantity / confirm
/// phase owns the flow. `None` is the "not positive" case every painter in
/// this family draws nothing for - hence `Option`, not a default of id 0.
pub fn shop_staged_item(
    world: &World,
    shop: &ShopSession,
    state: Option<MenuState>,
    cursor: usize,
) -> Option<u8> {
    match state {
        Some(MenuState::ShopBuy) => shop.inventory.items.get(cursor).map(|i| i.item_id),
        Some(MenuState::ShopSell) => MenuRuntime::sell_list_rows(world).get(cursor).map(|r| r.id),
        Some(MenuState::ShopQuantity) | Some(MenuState::ShopConfirm) => shop.pending_item_id,
        _ => None,
    }
    .filter(|id| *id != 0)
}

/// The shop's retail descriptor windows for the current phase, in stage
/// pixels. Empty when the menu overlay's window table did not parse: these
/// windows exist only at their disc-parsed rects.
pub fn shop_window_draws(
    inputs: &ScreenInputs<'_>,
    shop: &ShopSession,
    state: Option<MenuState>,
    staged: Option<u8>,
) -> ShopWindowDraws {
    let mut draws = ShopWindowDraws::default();
    let Some(table) = inputs.table else {
        return draws;
    };
    let world = inputs.world;
    let font = inputs.font;
    let menu = inputs.menu;
    let bag = MenuRuntime::inventory_items(world);
    let out = &mut draws.texts;
    let marks = &mut draws.marks;
    let pics = &mut draws.pictograms;

    // Window 33 - the vendor plate.
    if let (Some(name), Some((d, _))) = (
        shop_vendor_name(world, shop),
        ui::painter_at(
            table,
            WIN_VENDOR_PLATE,
            ui::MenuWindowPainter::RecordTitleTab,
        ),
    ) {
        out.extend(record_title_tab_draws_for(font, ui::painter_rect(d), name));
    }

    // Window 32 - the purse. The pictogram id + which total the digits print
    // both come out of the dispatch, because retail's two counter renderers
    // differ in exactly those two literals.
    let purse = table.window(WIN_PURSE);
    if let (Some(d), Some(ui::MenuWindowPainter::Counter { pictogram, source })) =
        (purse, purse.and_then(ui::painter_for))
    {
        let value = match source {
            ui::CounterSource::PartyGold => world.party.money.max(0) as u64,
            ui::CounterSource::CasinoCoins => world.minigames.casino_coins as u64,
        };
        let (digits, pic) = counter_panel_draws_for(font, ui::painter_rect(d), pictogram, value);
        out.extend(digits);
        pics.push(pic);
    }

    // Window 34 - the hovered item's info panel; the sell family (list or
    // its quantity stepper) shows window 39 in its place.
    let selling_list = matches!(state, Some(MenuState::ShopSell))
        || menu.quantity_view().is_some_and(|v| !v.buying);
    if !selling_list
        && let Some((d, _)) =
            ui::painter_at(table, WIN_ITEM_INFO, ui::MenuWindowPainter::ItemDescription)
    {
        let id = staged.unwrap_or(0);
        let owned = bag
            .iter()
            .find(|(i, _)| *i == id)
            .map(|(_, q)| *q)
            .unwrap_or(0);
        let rect = ui::painter_rect(d);
        out.extend(item_description_draws_for(
            font,
            rect,
            staged.is_some(),
            &shop_item_label(world, id),
            owned,
            "",
        ));
        if staged.is_some() {
            out.extend(item_detail_draws(inputs, (rect.x + 8, rect.y + 0xE), id));
        }
    }
    if selling_list {
        let (text, pic) = sell_detail_window_draws(inputs, table, staged);
        out.extend(text);
        pics.extend(pic);
    }

    // Windows 37 / 35 - the two quantity steppers. Retail runs the quantity
    // screen as one number moving in place over a parked list, so both arms
    // read the live `QuantityPicker` (`MenuRuntime::quantity_view`) rather
    // than a list cursor.
    let quantity = menu.quantity_shown();
    if let Some(view) = quantity.filter(|v| !v.buying)
        && let Some((d, _)) = ui::painter_at(
            table,
            WIN_SELL_QUANTITY,
            ui::MenuWindowPainter::SellQuantity,
        )
    {
        let (text, pic, cur) = sell_quantity_draws_for(
            font,
            ui::painter_rect(d),
            true,
            &world.menu.shop_labels.sell_prompt.plain(),
            u32::from(view.quantity),
            u32::from(view.max),
            u32::from(view.price),
        );
        out.extend(text);
        pics.extend(pic);
        marks.extend(cur);
    }
    if let Some(view) = quantity.filter(|v| v.buying)
        && let Some(d) = table
            .window(WIN_BUY_QUANTITY)
            .filter(|d| d.renderer_va == RENDERER_BUY_QUANTITY)
    {
        let held = bag
            .iter()
            .find(|(i, _)| *i == view.item_id)
            .map(|(_, q)| u32::from(*q));
        let l = &world.menu.shop_labels;
        let (have_head, have_tail, none_held, prompt) = (
            l.have_head.plain(),
            l.have_tail.plain(),
            l.none_held.plain(),
            l.buy_prompt.plain(),
        );
        let (text, pic, cur) = buy_quantity_draws_for(
            font,
            ui::painter_rect(d),
            BuyQuantityLabels {
                have_head: &have_head,
                have_tail: &have_tail,
                none_held: &none_held,
                prompt: &prompt,
            },
            held,
            u32::from(view.quantity),
            u32::from(view.max),
            u32::from(view.price),
        );
        out.extend(text);
        pics.extend(pic);
        marks.extend(cur);
    }

    // Window 31 - the Point Card toast. Retail's buy commit hands the widget
    // VM a one-command script (`0x801E4EDC` from the quantity commit,
    // `0x801E4EA8` from the recipient picker; both decode to `[open 0x1F]` +
    // terminator) and then stalls for a press, so this draws exactly while
    // `MenuRuntime` reports the beat.
    if menu.shop_window_up(WIN_POINT_CARD)
        && let Some((d, _)) =
            ui::painter_at(table, WIN_POINT_CARD, ui::MenuWindowPainter::AmountPrompt)
    {
        let rect = ui::painter_rect(d);
        let labels = &world.menu.shop_labels;
        let (text, cur) = amount_prompt_draws_for(
            font,
            rect,
            &labels.point_card_heading.text(menu_name_escape(world)),
            world.minigames.point_card.max(0) as u64,
            &labels.point_card_unit.plain(),
        );
        draws.toast_texts.extend(text);
        draws.toast_marks.push(cur);
        draws.toast_frame = Some(rect);
    }
    draws
}

/// The atlas cell of the page mark the Point Card window ends on (kind `1`
/// of the cursor primitive), stepped where it stands.
pub(crate) fn toast_page_mark(
    world: &World,
    marks: &[PainterSprite],
) -> Option<(u32, u32, u32, u32)> {
    let m = marks.iter().find(|m| m.sprite == 1)?;
    Some(crate::pause_screens::page_mark_cell(
        world.pause_page_mark(m.x, m.y),
    ))
}

/// Window 39 - the **item detail / sell panel** (`FUN_801D5AE8`): the
/// hovered item's name and description, its halved sell price (or the
/// "cannot sell" line), and the accessory-passive name + description rows.
/// It replaces window 34 while the sell list has focus.
///
/// The pens are the shared kernel's
/// ([`legaia_engine_menus::shop::shop_sell_detail_panel`]). The passive chain
/// is the renderer's own (`0x801D5C5C..0x801D5CC8`): the item record's `+0`
/// class byte picks which table the `+1` subtype indexes - equipment records'
/// `+5`, everything else the item-effect record's `+3`. The equipment arm
/// reads through [`legaia_engine_menus::equipment::DiscEquipInfo::row_passive_index`]
/// off `MenuRuntime::equip_info`, which is row-keyed exactly as the
/// renderer's `0x80074F68 + subtype*8` is.
///
/// Returns the texts and the currency pictogram beside the price.
pub fn sell_detail_window_draws(
    inputs: &ScreenInputs<'_>,
    table: &MenuWindowTable,
    staged: Option<u8>,
) -> (Vec<TextDraw>, Option<PainterPictogram>) {
    use legaia_engine_menus::shop::PASSIVE_NONE;
    let mut out = Vec::new();
    let Some(d) = table
        .window(WIN_SELL_DETAIL)
        .filter(|d| d.renderer_va == RENDERER_SELL_DETAIL)
    else {
        return (out, None);
    };
    // Retail leaves only the shade box when nothing is staged; the shop
    // screen frames that box, so no text renders.
    let Some(id) = staged else {
        return (out, None);
    };
    let world = inputs.world;
    let rect = ui::painter_rect(d);
    let price = world
        .shops
        .item_shop_data
        .as_ref()
        .map(|t| t.price(id))
        .unwrap_or(0);
    let passive = world.tables.item_effects.as_ref().and_then(|effects| {
        legaia_engine_menus::shop::item_passive_index(
            effects.kind(id),
            effects.subtype(id),
            |sub| {
                inputs
                    .menu
                    .equip_info
                    .as_ref()
                    .map(|i| i.row_passive_index(sub))
                    .unwrap_or(PASSIVE_NONE)
            },
            |sub| {
                effects
                    .descriptor(sub)
                    .map(|e| e.marker)
                    .unwrap_or(PASSIVE_NONE + 1)
            },
        )
    });
    let panel = legaia_engine_menus::shop::shop_sell_detail_panel(
        (rect.x as i16, rect.y as i16),
        i32::from(id),
        price,
        passive,
    );
    let font = inputs.font;
    let text = |out: &mut Vec<TextDraw>, s: &str, pen: (i16, i16), ink: [f32; 4]| {
        out.extend(ui::text_draws_for(
            &font.layout_ascii(s),
            (i32::from(pen.0), i32::from(pen.1)),
            ink,
        ));
    };
    text(
        &mut out,
        &shop_item_label(world, id),
        panel.name_pen,
        ui::MENU_TEXT_GOLD,
    );
    // Retail hands the description words to the line-breaking printer
    // (`FUN_800337B0` / `FUN_8003CD00` -> `FUN_80036888`), so a `|` puts the
    // rest on the next row.
    let broken = |out: &mut Vec<TextDraw>, s: &str, pen: (i16, i16), ink: [f32; 4]| {
        out.extend(
            legaia_engine_ui::menu::window_painters::broken_text_draws_for(
                font,
                s,
                (i32::from(pen.0), i32::from(pen.1)),
                ink,
            ),
        );
    };
    // The description goes through the detail printer whatever the item is:
    // the passive has its own box below, and equipment prints who it fits
    // and its best stat.
    let (dx, dy) = panel.desc_pen;
    out.extend(detail_line_draws(
        inputs,
        (i32::from(dx), i32::from(dy)),
        id,
        false,
    ));
    match panel.sell {
        Some(row) => {
            text(
                &mut out,
                &world.menu.shop_labels.price.plain(),
                row.label_pen,
                ui::MENU_TEXT_TEAL,
            );
            // A 5-digit field at `WX + 0x64`, right-packed.
            out.extend(ss::shop_digit_field_draws(
                font,
                u32::from(row.price),
                (i32::from(row.value_pen.0), i32::from(row.value_pen.1)),
                ss::SELL_DETAIL_PRICE_CELLS,
                ui::MENU_TEXT_WHITE,
            ));
        }
        None => text(
            &mut out,
            &world.menu.shop_labels.cannot_sell.plain(),
            panel.cannot_sell_pen,
            ui::MENU_TEXT_ORANGE,
        ),
    }
    if let Some((name, line)) = panel
        .passive
        .and(world.menu.text.as_ref())
        .and_then(|t| t.item_passive_text(id))
    {
        text(&mut out, &name, panel.passive_name_pen, ui::MENU_TEXT_GREEN);
        broken(&mut out, &line, panel.passive_desc_pen, ui::MENU_TEXT_WHITE);
    }
    let pic = panel.sell.map(|row| PainterPictogram {
        id: ui::COUNTER_PICTOGRAM_GOLD,
        x: i32::from(row.icon_pen.0),
        y: i32::from(row.icon_pen.1),
    });
    (out, pic)
}

/// Window 36 (`0x24`, `FUN_801D56FC`) of the **equipment-buy recipient
/// flow** (menu-overlay sub-screen `0x1C`, `FUN_801DB380`): the bag row plus
/// one row per member, greyed by the character mask, drawn while
/// `MenuRuntime::recipient_session` owns the pad. Retail's picker script
/// `0x801E4E84` opens window 36 and nothing else; window 41, the party
/// compare beside it, belongs to the whole buy flow's window set and draws
/// through [`ss::shop_screen_draws`].
///
/// Returns the texts and the hand request, which the shop screen resolves to
/// a sprite.
pub fn recipient_window_draws(inputs: &ScreenInputs<'_>) -> (Vec<TextDraw>, Vec<PainterSprite>) {
    let Some(session) = inputs.menu.recipient_shown() else {
        return (Vec::new(), Vec::new());
    };
    let Some(table) = inputs.table else {
        return (Vec::new(), Vec::new());
    };
    let members = legaia_engine_world_views::shop::party_compare_members(
        inputs.world,
        inputs.menu.equip_info.as_ref(),
        session.item_id,
    );
    // The picker's rows are the present party in party-list order, and so
    // is the compare model; each row prints its character's own string
    // (`FUN_801D56FC` picks it by character id, none for id 3).
    let labels = &inputs.world.menu.shop_labels;
    let row_labels: Vec<String> = members
        .iter()
        .map(|m| {
            u8::try_from(m.member)
                .ok()
                .and_then(|ch| labels.recipient_row(ch))
                .map(|l| l.text(menu_name_escape(inputs.world)))
                .unwrap_or_default()
        })
        .collect();
    let rows: Vec<ui::RecipientMemberView<'_>> = members
        .iter()
        .zip(row_labels.iter())
        .take(session.can_equip.len())
        .enumerate()
        .map(|(i, (m, row_label))| ui::RecipientMemberView {
            name: m.name.as_str(),
            row_label: row_label.as_str(),
            equippable: session.can_equip.get(i).copied().unwrap_or(false),
            already_equipped: m.already_equipped,
            current: Default::default(),
            candidate: Default::default(),
            hp_max: 0,
            mp_max: 0,
        })
        .collect();
    let rects = ui::RecipientWindowRects {
        target_list: ui::painter_at(
            table,
            WIN_EQUIP_TARGET,
            ui::MenuWindowPainter::EquipTargetList,
        )
        .map(|(d, _)| ui::painter_rect(d)),
        party_compare: None,
    };
    let heading = labels.bag_row.plain();
    let view = ui::RecipientPickerView {
        heading: &heading,
        compare_labels: Default::default(),
        cursor: session.cursor,
        members: &rows,
        staged_category: ui::CATEGORY_DEFAULT,
    };
    ui::recipient_picker_draws_for(inputs.font, rects, &view)
}

/// The whole gold-shop screen for one frame, or `None` when no gold-shop
/// screen is up (inn, seru trade, the exit beat): the frames of the phase's
/// window set, the picker / list / party column (`engine-ui::shop_screen`),
/// then every per-window painter above, the painters' hand and pictogram
/// requests resolved to atlas sprites.
///
/// Each sliding shop window's offset from its home rect this frame, stage
/// pixels: where the window walker has it
/// (`legaia_engine_menus::shop::shop_window_origin`) off its descriptor's
/// home and park edge. A window with no descriptor stays home.
pub fn shop_slide_offsets(
    table: Option<&legaia_game_tables::menu_windows::MenuWindowTable>,
    motion: &[(usize, u8, bool)],
    list_stashed: bool,
) -> Vec<(usize, (i32, i32))> {
    motion
        .iter()
        .map(|&(id, p, leaving)| {
            let off = table.and_then(|t| t.window(id)).map_or((0, 0), |w| {
                let desc = legaia_engine_menus::menu_widget::WidgetDescriptor::from_window(w);
                let (x, y) = legaia_engine_menus::shop::shop_window_origin(
                    &desc,
                    p,
                    leaving,
                    (list_stashed && id == ss::WIN_SHOP_BUY_LIST)
                        .then_some(legaia_engine_menus::shop::SHOP_LIST_STASH_X),
                );
                (x - i32::from(w.x), y - i32::from(w.y))
            });
            (id, off)
        })
        .collect()
}

/// The gold shop's windows on screen this frame as UI layout elements: each
/// window of the phase's set (or still sliding out) at its slide's origin
/// and its descriptor home, frame border included. The Point Card toast is
/// left out: it overlaps the list at home and would weld the list to the
/// centre; its draws join as an element of their own when it is up.
pub fn gold_shop_windows(inputs: &ScreenInputs<'_>) -> Vec<ui::ui_layout::WindowElement> {
    let menu = inputs.menu;
    let mut ids: Vec<usize> = menu.shop_slides().iter().map(|(id, _)| *id).collect();
    if ids.is_empty()
        && let Some(phase) = menu.shop_screen_phase()
    {
        ids = legaia_engine_menus::shop::shop_screen_windows(phase, false);
    }
    // The Point Card toast (window 31) draws over the screen while a buy
    // commit holds it: a window of its own, over both columns.
    let toast = menu.point_card_toast().is_some();
    if toast && !ids.contains(&WIN_POINT_CARD) {
        ids.push(WIN_POINT_CARD);
    }
    let offsets = shop_slide_offsets(
        inputs.table,
        &menu.shop_slide_motion(),
        menu.shop_list_stashed(),
    );
    let rects = ui::pause_menu::MenuRects::new(inputs.table);
    ids.into_iter()
        .map(|id| {
            let off = offsets
                .iter()
                .find(|(i, _)| *i == id)
                .map_or((0, 0), |(_, o)| *o);
            slid_window(&rects, id, off, id == WIN_POINT_CARD)
        })
        .collect()
}

/// The prize counter's windows on screen this frame, as
/// [`gold_shop_windows`]: the plaque and the coin box on the left, the list
/// on the right, and the purchase confirm over them.
pub fn prize_windows(inputs: &ScreenInputs<'_>) -> Vec<ui::ui_layout::WindowElement> {
    let menu = inputs.menu;
    if menu.prize_session.is_none() || menu.shop_curtain().is_some() {
        return Vec::new();
    }
    let rects = ui::pause_menu::MenuRects::new(inputs.table);
    shop_slide_offsets(inputs.table, &menu.prize_slide_motion(), false)
        .into_iter()
        .map(|(id, off)| {
            let confirm = id == ui::prize_exchange::WIN_CONFIRM;
            slid_window(&rects, id, off, confirm)
        })
        .collect()
}

/// Window `id` as a UI layout element, `(dx, dy)` off its home.
fn slid_window(
    rects: &ui::pause_menu::MenuRects<'_>,
    id: usize,
    (dx, dy): (i32, i32),
    modal: bool,
) -> ui::ui_layout::WindowElement {
    let (x, y, w, h) = rects.frame_rect(id);
    ui::ui_layout::WindowElement {
        side: (dy == 0)
            .then(|| ui::ui_layout::SideSlide::parked([x, x + w], dx))
            .flatten(),
        drawn: [x + dx, y + dy, w, h],
        home: [x, y, w, h],
        role: if modal {
            ui::ui_layout::WindowRole::Modal
        } else {
            Default::default()
        },
        reach: None,
    }
}

/// Texts are stage pixels; sprites are surface pixels for
/// `surface_w x surface_h`.
pub fn gold_shop_screen(
    inputs: &ScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> Option<ss::ShopScreenDraws> {
    use legaia_engine_menus::shop::ShopScreenPhase as P;
    let menu = inputs.menu;
    let state = MenuState::from_byte(menu.ctx_state());
    // The exit beat (`ShopExit`, retail's sub-screen 0 `FUN_801DD12C`) is
    // the root screen's windows sliding out under the close-all script
    // `0x801E4A78` - left only from the root picker, so its content is the
    // root's. Nothing else draws on it: retail prints no closing line.
    let exiting = state == Some(MenuState::ShopExit);
    let phase = match menu.shop_screen_phase() {
        Some(p) => p,
        None if exiting => P::Root,
        None => return None,
    };
    // The field is still fading to black: no window is up yet.
    if menu.shop_curtain().is_some() {
        return Some(Default::default());
    }
    let shop = menu.shop_session.as_ref()?;
    let world = inputs.world;
    let cursor = menu.cursor() as usize;
    // What the list shows between its windows opening and the hand resting on
    // a row is the runtime's (`MenuRuntime::step_shop_list`).
    let list_live = menu.shop_list_live() && !exiting;
    let staged = menu.shop_staged();
    // The windows on screen this frame with their slide progress
    // (`ShopSlides`, stepped by the menu tick): the phase's set plus any
    // window still sliding out. The toast's frame is laid last by hand below,
    // after the markers of the windows it covers.
    let mut slides = menu.shop_slides();
    if slides.is_empty() {
        if exiting {
            // Every window has left.
            return Some(Default::default());
        }
        slides = legaia_engine_menus::shop::shop_screen_windows(phase, false)
            .into_iter()
            .map(|id| (id, legaia_engine_menus::shop::SHOP_SLIDE_FRAMES))
            .collect();
    }
    let windows: Vec<usize> = slides
        .iter()
        .map(|(id, _)| *id)
        .filter(|&id| id != ss::WIN_SHOP_POINT_CARD)
        .collect();
    let (origin, scale) = ui::pause_menu::stage_transform(surface_w, surface_h);
    let mut ctx = ss::ShopScreenCtx {
        hand_bob: (0, 0),
        font: inputs.font,
        rects: ui::pause_menu::MenuRects::new(inputs.table),
        chrome: inputs.chrome,
        origin,
        scale,
    };
    let bag = MenuRuntime::inventory_items(world);
    let held_of = |id: u8| -> i16 {
        bag.iter()
            .find(|(i, _)| *i == id)
            .map(|(_, q)| *q as i16)
            .unwrap_or(0)
    };

    // Window 42 - the picker, with the hand only while it has the pad.
    let picker_rows = legaia_engine_menus::shop_cues::shop_root_labels(
        &world.menu.shop_labels,
        world.seru_trade_enabled(),
        !bag.is_empty(),
    );
    let picker = ss::ShopPickerView {
        rows: &picker_rows,
        // The picker's own dispatcher (`FUN_801DAFD4`) no longer runs once
        // the exit sub-screen has the pad; the hand leaves with the input.
        cursor: (windows.contains(&ss::WIN_SHOP_PICKER) && !exiting)
            .then_some(if phase == P::Root { cursor } else { 0 }),
    };

    // Window 40 / 38 - the list for this phase.
    let gold = world.party.money;
    let (labels, values, inks, kind, list_cursor, browsing): (
        Vec<String>,
        Vec<u32>,
        Vec<u8>,
        _,
        usize,
        bool,
    ) = match phase {
        P::SellList | P::SellQuantity => {
            let rows = MenuRuntime::sell_list_rows(world);
            (
                rows.iter().map(|r| shop_item_label(world, r.id)).collect(),
                rows.iter().map(|r| u32::from(r.count)).collect(),
                rows.iter()
                    .map(|r| {
                        if r.dim {
                            ui::SHOP_INK_GREY
                        } else {
                            ui::SHOP_INK_NORMAL
                        }
                    })
                    .collect(),
                ss::ShopListKind::Sell,
                // Under the sell stepper the list keeps its page and row
                // (`MenuRuntime::shop_list_cursor`); the menu cursor reads 0.
                usize::from(menu.shop_list_cursor()),
                // The hand stands still in mode 0, and is off a parked list.
                !menu.shop_list_white(),
            )
        }
        _ => {
            let parked = menu.shop_list_white();
            let items = &shop.inventory.items;
            (
                items
                    .iter()
                    .map(|i| shop_item_label(world, i.item_id))
                    .collect(),
                items.iter().map(|i| i.price).collect(),
                items
                    .iter()
                    .enumerate()
                    .map(|(row, i)| {
                        legaia_engine_menus::shop::shop_buy_row_ink(
                            row < shop.inventory.featured_rows,
                            held_of(i.item_id),
                            gold,
                            i.price as i32,
                            parked,
                        )
                    })
                    .collect(),
                ss::ShopListKind::Buy,
                if phase == P::Root {
                    usize::from(menu.shop_buy_row())
                } else {
                    usize::from(menu.shop_list_cursor())
                },
                // The buy list (content `0x0B`) keeps a still hand only on the
                // frame a stepper takes the pad, before it slides.
                list_live
                    || (matches!(phase, P::BuyQuantity | P::BuyRecipient)
                        && slides.contains(&(
                            ss::WIN_SHOP_BUY_LIST,
                            legaia_engine_menus::shop::SHOP_SLIDE_FRAMES,
                        ))),
            )
        }
    };
    let rows: Vec<ss::ShopListRow<'_>> = labels
        .iter()
        .zip(values.iter().zip(inks.iter()))
        .map(|(l, (v, i))| ss::ShopListRow {
            label: l.as_str(),
            value: *v,
            ink: *i,
        })
        .collect();
    // The page triangles: only while the list itself has the pad, and
    // through the kernel's blink gate.
    let arrows = list_live && crate::pause_screens::list_arrows_blink(Some(world));
    let list = ss::ShopListView {
        kind,
        rows: &rows,
        cursor: list_cursor,
        browsing,
        arrows,
    };

    // Window 41 - the party column for the staged item.
    let members = staged
        .map(|id| {
            legaia_engine_world_views::shop::party_compare_members(
                world,
                menu.equip_info.as_ref(),
                id,
            )
        })
        .unwrap_or_default();
    let party: Vec<ss::ShopCompareMember<'_>> = members
        .iter()
        .map(|m| ss::ShopCompareMember {
            name: m.name.as_str(),
            already_equipped: m.already_equipped,
            equippable: m.equippable,
            current: m.current,
            candidate: m.candidate,
        })
        .collect();

    let l = &world.menu.shop_labels;
    let (equipped, cannot_equip) = (l.equipped.plain(), l.cannot_equip.plain());
    let stats = l.stat_labels.clone().map(|s| s.plain());
    // The per-window painters (vendor plate, purse, item info, the quantity
    // steppers, the sell detail, the recipient list, the toast).
    let mut win = shop_window_draws(inputs, shop, state, staged);
    let (recip_text, recip_marks) = recipient_window_draws(inputs);
    // On a press frame the phase has moved on and its windows have not been
    // opened yet: what a painter puts in one of those waits for it. Drawn
    // there, the sell list's item line stood on the bare screen for a frame.
    let holds = |ids: &[usize], x: i32, y: i32| {
        ids.iter().any(|&id| {
            let (wx, wy, ww, wh) = ctx.rects.frame_rect(id);
            (wx..wx + ww).contains(&x) && (wy..wy + wh).contains(&y)
        })
    };
    let coming: Vec<usize> = legaia_engine_menus::shop::shop_screen_windows(phase, false)
        .into_iter()
        .filter(|id| !windows.contains(id))
        .collect();
    let early = |x: i32, y: i32| holds(&coming, x, y) && !holds(&windows, x, y);
    win.texts
        .retain(|t| !early(t.dst.0 + t.dst.2 as i32 / 2, t.dst.1 + t.dst.3 as i32 / 2));
    // Every shop hand is kind `0` of `FUN_8002B994`: the picker's and the
    // list's in mode `1` while their window has the pad (the cursor word's
    // `0x1000` bit clear), the painters' in the mode each call passes. One
    // timer steps over the frame's calls, so a moved hand starts its bob
    // over and a standing one runs on.
    let offsets = shop_slide_offsets(
        inputs.table,
        &menu.shop_slide_motion(),
        menu.shop_list_stashed(),
    );
    let off = |id: usize| {
        offsets
            .iter()
            .find(|(w, _)| *w == id)
            .map_or((0, 0), |(_, o)| *o)
    };
    let picker_mode = u8::from(phase == P::Root && !exiting && !menu.shop_leaving());
    let list_mode = u8::from(list_live);
    let before: Vec<legaia_engine_dialog::cursor_sprite::HandCall> = [
        ss::shop_picker_hand_call(&ctx, &picker).map(|c| (c, picker_mode, ss::WIN_SHOP_PICKER)),
        ss::shop_list_hand_call(&ctx, &list).map(|c| (c, list_mode, list.kind.window())),
    ]
    .into_iter()
    .flatten()
    .map(|((x, y), mode, window)| {
        let (dx, dy) = off(window);
        legaia_engine_dialog::cursor_sprite::HandCall {
            x: (x + dx) as i16,
            y: (y + dy) as i16,
            mode,
        }
    })
    .collect();
    // A hand on a sliding window stands somewhere new every frame, so its
    // calls are keyed on where the window has it.
    let stepper = menu
        .quantity_shown()
        .map_or((0, 0), |q| off(if q.buying { 35 } else { 37 }));
    let recipient = off(WIN_EQUIP_TARGET);
    let toast = off(ss::WIN_SHOP_POINT_CARD);
    let mut recip_marks = recip_marks;
    let shift = |marks: &mut [PainterSprite], (dx, dy): (i32, i32)| {
        for m in marks {
            m.x += dx;
            m.y += dy;
        }
    };
    shift(&mut win.marks, stepper);
    shift(&mut recip_marks, recipient);
    shift(&mut win.toast_marks, toast);
    let toast_mark = win
        .toast_frame
        .and_then(|_| toast_page_mark(world, &win.toast_marks));
    let animated = crate::pause_screens::bob_painter_hands(
        &mut [&mut win.marks, &mut recip_marks, &mut win.toast_marks],
        &before,
        world,
    );
    shift(&mut win.marks, (-stepper.0, -stepper.1));
    shift(&mut recip_marks, (-recipient.0, -recipient.1));
    shift(&mut win.toast_marks, (-toast.0, -toast.1));
    // The picker and list hands draw through `hand` with one bob: only one
    // of them is up on a frame, and a still picker takes none.
    ctx.hand_bob = if before.iter().any(|c| c.mode == 1) {
        animated
    } else {
        (0, 0)
    };
    let view = ss::ShopScreenView {
        windows: &windows,
        picker: Some(picker),
        list: Some(list),
        party: &party,
        compare_labels: ss::ShopCompareLabels {
            equipped: &equipped,
            cannot_equip: &cannot_equip,
            stats: [&stats[0], &stats[1], &stats[2]],
        },
    };
    let mut groups = ss::shop_screen_groups(&ctx, &view);

    let marks = ss::shop_marker_draws(&ctx, &win.marks, &win.pictograms, None);
    groups.push((
        None,
        ss::ShopScreenDraws {
            texts: std::mem::take(&mut win.texts),
            sprites: Vec::new(),
            ..Default::default()
        },
    ));
    groups.push((None, marks));
    let mut recipient = ss::shop_marker_draws(&ctx, &recip_marks, &[], None);
    recipient.texts.extend(recip_text);
    groups.push((Some(WIN_EQUIP_TARGET), recipient));
    // Every window's draws ride its open / close slide, stacked lower id on
    // top.
    let stacked: Vec<_> = offsets
        .iter()
        .copied()
        .filter(|(id, _)| *id != ss::WIN_SHOP_POINT_CARD)
        .collect();
    let mut out = ss::apply_shop_slides(&ctx, &stacked, groups, inputs.clip_by_window);
    // The Point Card toast draws over everything: its frame after every
    // other window's sprites, its text after every other window's text, and
    // no text it covers.
    if let Some(r) = win.toast_frame {
        let (dx, dy) = toast;
        out.cut_texts_under((r.x - 8 + dx, r.y - 8 + dy, r.w + 16, r.h + 16));
        let mut sprites = ss::shop_window_frames(&ctx, &[ss::WIN_SHOP_POINT_CARD]);
        let mut texts = win.toast_texts;
        let t = ss::shop_marker_draws(&ctx, &win.toast_marks, &[], toast_mark);
        texts.extend(t.texts);
        sprites.extend(t.sprites);
        let s = ctx.scale.max(1) as i32;
        for d in &mut texts {
            d.dst.0 += dx;
            d.dst.1 += dy;
        }
        for d in &mut sprites {
            d.dst.0 += dx * s;
            d.dst.1 += dy * s;
        }
        out.texts.extend(texts);
        out.sprites.extend(sprites);
    }
    Some(out)
}
