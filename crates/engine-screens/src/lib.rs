//! The shop / prize-exchange / inn / banner **screens** both play hosts draw,
//! composed once.
//!
//! `engine-ui` holds the renderer-agnostic builders and deliberately does not
//! link `engine-core`; `engine-core` holds the state and the retail kernels
//! and draws nothing. Something has to project the one into the other, and
//! that projection used to live twice - once in the native window
//! (`engine-shell/src/window/`) and once on the browser play page
//! (`web-play/src/play_shop.rs`), line for line. This crate is that
//! projection: [`ScreenInputs`] in, [`ShopOverlayFrame`] out.
//!
//! What stays with a host: assembling [`ScreenInputs`] from its own holders,
//! the stage-to-surface scale of the stage texts, its layer order, and its
//! upload (wgpu on the native window, JSON on the page).
//!
//! Every text this crate returns is in the retail 320x240 **stage**; every
//! sprite is in surface pixels for the `surface_w x surface_h` the caller
//! passed.

use legaia_engine_core::world::World;
use legaia_engine_menu_runtime::menu_runtime::MenuRuntime;
use legaia_engine_ui::{SaveMenuAtlasRects, SpriteDraw, TextDraw};
use legaia_game_tables::menu_windows::MenuWindowTable;

mod banners;
pub mod battle_command;
pub mod battle_fx;
// --- lane B ---
pub mod battle_value_readout;
// --- end lane B ---
mod battle_item;
pub mod cast_pace_hint;
pub mod dev_menu;
pub mod expansion_modes;
pub mod field_frame;
pub mod field_messages;
pub mod load_window;
pub mod run_rules;
pub mod view_frame;
// --- lane B ---
pub mod field_occlusion;
pub mod world_map_labels;
// --- end lane B ---
mod fishing;
mod inventory_use;
pub mod minigame_hud;
mod panel;
mod prize;
pub mod screen_layers;
mod shop;
pub mod title_screens;

pub use banners::banner_stage_draws;
pub use battle_item::{
    battle_item_window_slide, battle_spell_window_slide, with_battle_item_frame,
    with_battle_item_frame_at, with_battle_spell_frame, with_battle_spell_frame_at,
};
pub use fishing::{
    FishingVenueScreen, VenueChrome, fishing_banner_frame, fishing_hud_items,
    fishing_line_screen_prims, fishing_venue_screen, venue_chrome_sprites,
};
pub use inventory_use::inventory_use_session_draws;
pub use panel::{FallbackPanel, fallback_panel_draws, panel_frame_rect};
pub use prize::{
    baka_pause_draws, baka_pause_element, prize_window_draws, submode_panel_draws,
    submode_panel_elements,
};
pub use shop::{
    ShopWindowDraws, gold_shop_screen, recipient_window_draws, sell_detail_window_draws,
    shop_staged_item, shop_vendor_name, shop_window_draws,
};

/// Stage pen of the field shop / inn panel (`shop_draws_for`'s `pen`), and
/// the anchor its plain-text stand-in lines share.
pub const SHOP_PEN: (i32, i32) = (8, 140);
/// Stage pen of the chrome-less post-battle level-up banner
/// (`level_up_draws_for`).
pub const LEVEL_UP_PEN: (i32, i32) = (8, 60);
/// Stage pen of the chrome-less Seru-capture banner
/// (`capture_banner_draws_for`).
pub const CAPTURE_PEN: (i32, i32) = (8, 40);

/// Vendor-name plate (`0x21`): the record-sourced title tab.
pub const WIN_VENDOR_PLATE: usize = 33;
/// Purse (`0x20`): the party-gold counter.
pub const WIN_PURSE: usize = 32;
/// Item info (`0x22`): name + owned count + description.
pub const WIN_ITEM_INFO: usize = 34;
/// Buy quantity (`0x23`): held count, prompt, qty x unit = total.
pub const WIN_BUY_QUANTITY: usize = 35;
/// Equip-target recipient list (`0x24`).
pub const WIN_EQUIP_TARGET: usize = 36;
/// Sell quantity (`0x25`): quantity, held count, halved total.
pub const WIN_SELL_QUANTITY: usize = 37;
/// Item detail / sell (`0x27`): name, description, sell price, passive lines.
pub const WIN_SELL_DETAIL: usize = 39;
/// Point Card toast (`0x1F`, `FUN_801DCE20`): heading, 8-digit bank, unit
/// label, cursor. Both openers hand the widget VM a script whose whole body
/// is `[open 0x1F]` + terminator, so the beat is the only gate.
pub const WIN_POINT_CARD: usize = 31;

/// Renderer VA of window 35 (`FUN_801D5510`). Its port
/// (`engine_core::shop::shop_buy_quantity_panel`) returns pens rather than a
/// draw list, so no `MenuWindowPainter` names it and `painter_at` does not
/// resolve the id; it is checked against the descriptor's own renderer word
/// instead - the same authority-over-id rule `painter_at` applies.
pub const RENDERER_BUY_QUANTITY: u32 = 0x801D_5510;
/// Renderer VA of window 39 (`FUN_801D5AE8`), the pens-only sibling of
/// window 35 (`engine_core::shop::shop_sell_detail_panel`).
pub const RENDERER_SELL_DETAIL: u32 = 0x801D_5AE8;

/// Everything the screens read, borrowed from whichever host holds it.
#[derive(Clone, Copy)]
pub struct ScreenInputs<'a> {
    /// The live scene world: purse, bag, text tables, shop catalog.
    pub world: &'a World,
    /// The menu runtime that owns the shop / prize / inn sessions.
    pub menu: &'a MenuRuntime,
    pub font: &'a legaia_font::Font,
    /// The menu overlay's disc-parsed window table. The retail descriptor
    /// windows draw at its rects or not at all.
    pub table: Option<&'a MenuWindowTable>,
    /// The system-UI chrome atlas rects. Without them frames are skipped and
    /// cursors / pictograms fall back to ASCII glyphs.
    pub chrome: Option<&'a SaveMenuAtlasRects>,
    /// The boot executable's spell / Seru name table (the seru-trade rows).
    pub seru_names: Option<&'a legaia_game_tables::spell_names::SpellNameTable>,
    /// The pieces of the submode panel window that is up
    /// (`SceneHost::submode_panel_lines`, which needs the scene's PROT index).
    pub submode_panel: &'a [legaia_engine_field::submode_panel::PanelLine],
    /// The UI layout places the shop's windows this frame
    /// (`legaia_engine_ui::ui_layout::places_windows` for the shop group):
    /// a gold-shop window then draws whole while any of it is on the stage
    /// (`pause_menu::clip_to_stage_by_window`), as the pause menu's do.
    pub clip_by_window: bool,
}

/// One frame of the shop-family overlay group.
#[derive(Debug, Clone, Default)]
pub struct ShopOverlayFrame {
    /// Stage-pixel texts: the fallback panel, the shop's retail windows, the
    /// prize exchange, the submode panels. The host scales them to the surface.
    pub stage_texts: Vec<TextDraw>,
    /// Surface-pixel sprites: the panel frame, then the gold shop's and the
    /// prize exchange's frames and atlas markers.
    pub sprites: Vec<SpriteDraw>,
    /// Stage-pixel level-up / Seru-capture banner rows (outside battle).
    pub banner_texts: Vec<TextDraw>,
    /// The gold shop's, the prize counter's and the submode panels' windows on screen, for the UI
    /// layout (`legaia_engine_ui::ui_layout::apply_windows`); empty without
    /// one.
    pub windows: Vec<legaia_engine_ui::ui_layout::WindowElement>,
    /// How those windows overlap, for after the layout has placed them
    /// (`shop_screen::ShopStacking::place`).
    pub stacking: legaia_engine_ui::shop_screen::ShopStacking,
}

impl ShopOverlayFrame {
    /// Nothing to draw this frame.
    pub fn is_empty(&self) -> bool {
        self.stage_texts.is_empty() && self.sprites.is_empty() && self.banner_texts.is_empty()
    }
}

/// The shop-family overlay for one frame - built once, so a host's text and
/// sprite passes read the same composition.
///
/// The gold shop's retail screen wins whenever a gold-shop phase is up;
/// otherwise the fallback panel (seru trade, inn, the `[label]` stand-in)
/// draws, with the retail windows around it and its gold frame sized off the
/// panel alone. The prize exchange and the submode panels draw beside either.
pub fn shop_overlay_frame(
    inputs: &ScreenInputs<'_>,
    surface_w: u32,
    surface_h: u32,
) -> ShopOverlayFrame {
    let mut frame = ShopOverlayFrame::default();
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(surface_w, surface_h);
    match gold_shop_screen(inputs, surface_w, surface_h) {
        Some(screen) => {
            frame.stage_texts.extend(screen.texts);
            frame.sprites.extend(screen.sprites);
            frame.stacking = screen.stacking;
            frame.windows = shop::gold_shop_windows(inputs);
        }
        None => {
            let fallback = fallback_panel_draws(inputs, surface_w, surface_h);
            if let (Some(rects), Some(rect)) = (inputs.chrome, panel_frame_rect(&fallback.panel)) {
                frame
                    .sprites
                    .extend(legaia_engine_ui::menu_window_chrome_draws_for(
                        rects, rect, origin, scale,
                    ));
            }
            frame.stage_texts.extend(fallback.panel);
            frame.stage_texts.extend(fallback.windows.texts);
            frame.sprites.extend(fallback.windows.sprites);
        }
    }
    let prize = prize_window_draws(inputs, surface_w, surface_h);
    frame.stage_texts.extend(prize.texts);
    frame.sprites.extend(prize.sprites);
    frame.windows.extend(shop::prize_windows(inputs));
    let panel = submode_panel_draws(inputs, surface_w, surface_h);
    frame.stage_texts.extend(panel.texts);
    frame.sprites.extend(panel.sprites);
    frame.windows.extend(submode_panel_elements(inputs.world));
    let baka = baka_pause_draws(inputs, surface_w, surface_h);
    frame.stage_texts.extend(baka.texts);
    frame.sprites.extend(baka.sprites);
    frame.windows.extend(baka_pause_element(inputs.world));
    frame.banner_texts = banner_stage_draws(inputs);
    // Nothing past the game area: a parked or sliding shop window would show
    // in a wide surface's margins (the pause menu clips the same). Where the
    // UI layout moves the windows into the wide frame, a window is kept whole
    // while any of it is on the stage: trimmed at the stage, a window sliding
    // in from the side showed the trimmed part as a cutout once the layout
    // had moved it out past the stage's edge. The shop names each draw's
    // window: told by place, the border of the column leaving was the parked
    // picker's on the frame it lay under it, and went with the picker.
    if inputs.clip_by_window && !frame.windows.is_empty() {
        let rects = legaia_engine_ui::pause_menu::MenuRects::default();
        let [text_owners, sprite_owners] = frame.stacking.owner_homes();
        legaia_engine_ui::pause_menu::clip_to_stage_by_window(
            &mut frame.stage_texts,
            (0, 0),
            1,
            &rects,
            &frame.windows,
            &text_owners,
        );
        legaia_engine_ui::pause_menu::clip_to_stage_by_window(
            &mut frame.sprites,
            origin,
            scale,
            &rects,
            &frame.windows,
            &sprite_owners,
        );
    } else {
        legaia_engine_ui::pause_menu::clip_to_stage(&mut frame.stage_texts, (0, 0), 1);
        legaia_engine_ui::pause_menu::clip_to_stage(&mut frame.sprites, origin, scale);
    }
    frame
}

/// Display label for item `id` off the disc item table
/// (`MenuState::item_label`, which spells the nameless-id fallback).
pub fn shop_item_label(world: &World, id: u8) -> String {
    world.menu.item_label(id)
}

/// The description line window 34 draws.
///
/// `FUN_801D4A80` routes an **accessory** (item record kind byte `2`) through
/// the passive table instead of the item's own description word; a passive
/// index at the `>= 0x40` sentinel falls through to the description
/// (`beq v0,zero,0x801D4BD8` at `0x801D4B8C`).
/// `MenuTextTables::item_passive_text` resolves the same chain
/// (`legaia_game_tables::accessory_passive`, which applies the sentinel bound), so a
/// `Some` there is the accessory arm and a `None` is the item arm. With the
/// executable's detail tables installed, window 34 draws through
/// `shop::item_detail_draws` instead, which adds the equipment arm.
pub fn shop_item_description(world: &World, id: u8) -> String {
    let Some(text) = world.menu.text.as_ref() else {
        return String::new();
    };
    if let Some((_, desc)) = text.item_passive_text(id) {
        return desc;
    }
    text.item_desc(id).unwrap_or_default().to_string()
}

#[cfg(test)]
mod tests;

// --- lane L6 ---
pub mod battle_screens;
pub mod dialog_screens;
pub mod field_screens;
pub mod pause_screens;
// --- end lane L6 ---
