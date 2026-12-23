use super::*;
use legaia_engine_field::submode_panel::PanelLine;
use legaia_engine_menus::menu::MenuState;
use legaia_engine_menus::shop_catalog::ShopItemData;
use legaia_game_tables::menu_windows::{MenuWindowDescriptor, MenuWindowTable};

fn table_with(id: usize, renderer_va: u32) -> MenuWindowTable {
    let blank = MenuWindowDescriptor {
        content_id: 0,
        park_edge: 0,
        kind: 3,
        x: 0,
        y: 0,
        w: 0,
        h: 0,
        renderer_va: 0,
    };
    let mut windows = vec![blank; 52];
    windows[id] = MenuWindowDescriptor {
        x: 100,
        y: 60,
        w: 0x90,
        h: 0x70,
        renderer_va,
        ..blank
    };
    MenuWindowTable {
        windows,
        ..Default::default()
    }
}

fn inputs<'a>(
    world: &'a World,
    menu: &'a MenuRuntime,
    font: &'a legaia_font::Font,
    table: Option<&'a MenuWindowTable>,
    chrome: Option<&'a SaveMenuAtlasRects>,
    submode_panel: &'a [PanelLine],
) -> ScreenInputs<'a> {
    ScreenInputs {
        world,
        menu,
        font,
        table,
        chrome,
        seru_names: None,
        submode_panel,
        clip_by_window: false,
    }
}

/// Chrome rects with non-zero 9-slice cells (the panel tiler divides by the
/// edge sizes).
fn chrome_rects() -> SaveMenuAtlasRects {
    let cell = (0, 0, 8, 8);
    SaveMenuAtlasRects {
        panel_tl: cell,
        panel_tr: cell,
        panel_bl: cell,
        panel_br: cell,
        panel_top: cell,
        panel_bot: cell,
        panel_left: cell,
        panel_right: cell,
        panel_interior: cell,
        cursor: cell,
        ..Default::default()
    }
}

fn has_ink(draws: &[TextDraw], ink: [f32; 4]) -> bool {
    draws.iter().any(|d| d.color == ink)
}

#[test]
fn sell_detail_draws_nothing_without_a_staged_item() {
    let world = World::new();
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let table = table_with(WIN_SELL_DETAIL, RENDERER_SELL_DETAIL);
    let i = inputs(&world, &menu, &font, Some(&table), None, &[]);
    let (texts, pic) = sell_detail_window_draws(&i, &table, None);
    assert!(texts.is_empty(), "retail leaves only the shade box");
    assert!(pic.is_none());
}

#[test]
fn sell_detail_prices_a_sellable_item() {
    let mut world = World::new();
    let mut prices = [0u16; 256];
    prices[5] = 200;
    world.shops.item_shop_data = Some(ShopItemData::from_prices(prices));
    // Synthetic labels: the real ones are the disc's.
    world.menu.shop_labels.price = legaia_engine_menus::shop::ShopLabel(b"p".to_vec());
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let table = table_with(WIN_SELL_DETAIL, RENDERER_SELL_DETAIL);
    let i = inputs(&world, &menu, &font, Some(&table), None, &[]);
    let (texts, pic) = sell_detail_window_draws(&i, &table, Some(5));
    let panel = legaia_engine_menus::shop::shop_sell_detail_panel((100, 60), 5, 200, None);
    let row = panel.sell.expect("a priced item has a price row");
    let pic = pic.expect("the currency pictogram rides the price row");
    assert_eq!(
        (pic.x, pic.y),
        (i32::from(row.icon_pen.0), i32::from(row.icon_pen.1))
    );
    assert_eq!(pic.id, legaia_engine_ui::COUNTER_PICTOGRAM_GOLD);
    assert!(has_ink(&texts, legaia_engine_ui::MENU_TEXT_GOLD), "name");
    assert!(
        has_ink(&texts, legaia_engine_ui::MENU_TEXT_TEAL),
        "price label"
    );
    assert!(
        !has_ink(&texts, legaia_engine_ui::MENU_TEXT_ORANGE),
        "no cannot-sell line"
    );
}

#[test]
fn sell_detail_marks_an_unpriced_item_unsellable() {
    let mut world = World::new();
    world.menu.shop_labels.cannot_sell = legaia_engine_menus::shop::ShopLabel(b"c".to_vec());
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let table = table_with(WIN_SELL_DETAIL, RENDERER_SELL_DETAIL);
    let i = inputs(&world, &menu, &font, Some(&table), None, &[]);
    let (texts, pic) = sell_detail_window_draws(&i, &table, Some(5));
    assert!(pic.is_none(), "no price row, no pictogram");
    assert!(
        has_ink(&texts, legaia_engine_ui::MENU_TEXT_ORANGE),
        "cannot-sell line"
    );
    assert!(
        !has_ink(&texts, legaia_engine_ui::MENU_TEXT_TEAL),
        "no price label"
    );
}

#[test]
fn sell_detail_skips_a_window_naming_another_renderer() {
    let world = World::new();
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let table = table_with(WIN_SELL_DETAIL, RENDERER_BUY_QUANTITY);
    let i = inputs(&world, &menu, &font, Some(&table), None, &[]);
    let (texts, pic) = sell_detail_window_draws(&i, &table, Some(5));
    assert!(texts.is_empty() && pic.is_none());
}

#[test]
fn panel_frame_is_sized_from_the_panel_alone() {
    let mut world = World::new();
    world.party.money = 120;
    let mut menu = MenuRuntime::new(std::env::temp_dir());
    // A screen nothing else renders: the panel is its `[label]` stand-in.
    menu.ctx.state = MenuState::ItemPickTarget.as_byte();
    let font = legaia_font::Font::placeholder();
    let chrome = chrome_rects();
    // A coin-counter line far above the panel: it joins the stage texts but
    // must not stretch the panel's frame.
    let coin = [PanelLine::text(b"COINS", (40, 12), 0)];
    let i = inputs(&world, &menu, &font, None, Some(&chrome), &coin);
    let (w, h) = (960, 720);
    let frame = shop_overlay_frame(&i, w, h);

    let panel = fallback_panel_draws(&i, w, h).panel;
    assert!(!panel.is_empty(), "the stand-in draws");
    let rect = panel_frame_rect(&panel).expect("a panel has a frame");
    let (origin, scale) = legaia_engine_ui::pause_menu::stage_transform(w, h);
    let expected = legaia_engine_ui::menu_window_chrome_draws_for(&chrome, rect, origin, scale);
    let got: Vec<_> = frame.sprites.iter().map(|s| s.dst).collect();
    let want: Vec<_> = expected.iter().map(|s| s.dst).collect();
    assert_eq!(got, want, "the frame is the panel's");
    // Sizing off everything in the group would have counted the coin row.
    assert_ne!(panel_frame_rect(&frame.stage_texts), Some(rect));
}

#[test]
fn no_panel_no_frame() {
    assert_eq!(panel_frame_rect(&[]), None);
    let world = World::new();
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let chrome = chrome_rects();
    let i = inputs(&world, &menu, &font, None, Some(&chrome), &[]);
    assert!(shop_overlay_frame(&i, 960, 720).is_empty());
}

/// A merchant's shop opened the way both hosts open one: armed on the
/// world, drained by `poll_field_overlay` (the opening tick's step).
fn merchant_shop() -> (World, MenuRuntime) {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    let mut world = World::new();
    world.shops.shop_armed = true;
    world.shops.shop_open = true;
    world.shops.pending_shop = Some(ShopSession::new(ShopInventory::new(
        0,
        vec![ShopItem {
            item_id: 0x40,
            price: 10,
        }],
    )));
    let mut menu = MenuRuntime::new(std::env::temp_dir());
    assert!(menu.poll_field_overlay(&mut world).is_some());
    (world, menu)
}

/// The shop's windows slide in **once**. The first frame after the field's
/// fade used to find no slide stepped yet, so the screen drew every window
/// at home, and the next frame started the slide from off screen - the open
/// played twice.
#[test]
fn shop_open_slides_in_once() {
    use legaia_engine_menus::shop::SHOP_SLIDE_FRAMES;
    let (mut world, mut menu) = merchant_shop();
    let font = legaia_font::Font::placeholder();
    let chrome = chrome_rects();
    let mut seen: Vec<u8> = Vec::new();
    for _ in 0..60 {
        menu.step_field_session(&mut world, 0);
        let i = inputs(&world, &menu, &font, None, Some(&chrome), &[]);
        let f = shop_overlay_frame(&i, 960, 720);
        assert!(f.sprites.len() < 4096 && f.stage_texts.len() < 4096);
        if menu.shop_fade_level().is_some() {
            assert!(f.is_empty(), "a window drew under the field fade");
            continue;
        }
        let slides = menu.shop_slides();
        assert!(
            !slides.is_empty(),
            "a shop frame past the fade with no slide state"
        );
        let plate = slides.iter().find(|(id, _)| *id == 33).map(|(_, p)| *p);
        seen.push(plate.expect("vendor plate on the root screen"));
    }
    let expected: Vec<u8> = (1..=SHOP_SLIDE_FRAMES).collect();
    assert_eq!(&seen[..expected.len()], &expected[..]);
    assert!(
        seen[expected.len()..]
            .iter()
            .all(|p| *p == SHOP_SLIDE_FRAMES)
    );
}

/// The party column (41) leaves the way the picker (42) comes in, so the
/// picker, still on its park, lies over the column's left border. Placed by
/// window, every draw shows while its own window is on the stage: told by
/// place, the border's pieces went with the parked picker for a frame.
#[test]
fn crossing_shop_windows_keep_their_own_draws() {
    use legaia_engine_system::input::PadButton;
    let (mut world, mut menu) = merchant_shop();
    let font = legaia_font::Font::placeholder();
    // The disc's border is four pixels thick.
    let (corner, across, down) = ((0, 0, 4, 4), (0, 0, 8, 4), (0, 0, 4, 8));
    let chrome = SaveMenuAtlasRects {
        panel_tl: corner,
        panel_tr: corner,
        panel_bl: corner,
        panel_br: corner,
        panel_top: across,
        panel_bot: across,
        panel_left: down,
        panel_right: down,
        ..chrome_rects()
    };
    let mut table = table_with(41, 0);
    for (id, x, y, w, h) in [(41, 14, 46, 108, 158), (42, 42, 46, 80, 38)] {
        table.windows[id] = MenuWindowDescriptor {
            // Off the stage's left side.
            park_edge: 2,
            x,
            y,
            w,
            h,
            ..table.windows[id]
        };
    }
    let (mut crossed, mut shown) = (0, 0);
    for t in 0..160 {
        let pad = match t {
            60 => PadButton::Cross.mask(),
            110 => PadButton::Circle.mask(),
            _ => 0,
        };
        menu.step_field_session(&mut world, pad);
        let mut i = inputs(&world, &menu, &font, Some(&table), Some(&chrome), &[]);
        i.clip_by_window = true;
        let f = shop_overlay_frame(&i, 1280, 720);
        let [_, owners] = f.stacking.owner_homes();
        let at = |id: usize| {
            let (x, y, w, h) =
                legaia_engine_ui::pause_menu::MenuRects::new(Some(&table)).frame_rect(id);
            f.windows.iter().find(|e| e.home == [x, y, w, h])
        };
        let on = |e: &legaia_engine_ui::ui_layout::WindowElement| {
            e.drawn[0] < 320 && e.drawn[0] + e.drawn[2] > 0
        };
        crossed += usize::from(
            at(41).is_some_and(|e| on(e) && e.drawn[0] < 0) && at(42).is_some_and(|e| !on(e)),
        );
        for (d, home) in f.sprites.iter().zip(&owners) {
            let Some(e) = home.and_then(|h| f.windows.iter().find(|e| e.home == h)) else {
                continue;
            };
            assert_eq!(d.dst.2 > 0, on(e), "frame {t}: {d:?} of {e:?}");
            shown += usize::from(d.dst.2 > 0);
        }
    }
    assert!(shown > 0 && crossed > 0, "shown {shown} crossed {crossed}");
}

/// Leaving the shop slides its windows back out and prints nothing: retail's
/// exit sub-screen (`FUN_801DD12C`) runs the close-all script and fades,
/// with no closing line. The port used to drop the windows at once and
/// print `[SHOP - DONE]` and then `[CLOSING]` over the black screen.
#[test]
fn shop_close_slides_out_with_no_closing_text() {
    use legaia_engine_menus::shop::SHOP_SLIDE_FRAMES;
    let (mut world, mut menu) = merchant_shop();
    let font = legaia_font::Font::placeholder();
    let chrome = chrome_rects();
    for _ in 0..40 {
        menu.step_field_session(&mut world, 0);
    }
    assert_eq!(menu.ctx_state(), MenuState::ShopMenu.as_byte());
    let triangle = legaia_engine_system::input::PadButton::Triangle.mask();
    menu.step_field_session(&mut world, triangle);
    assert_eq!(menu.ctx_state(), MenuState::ShopExit.as_byte());
    let mut out: Vec<u8> = Vec::new();
    let mut ticks = 0;
    while menu.is_open() {
        let i = inputs(&world, &menu, &font, None, Some(&chrome), &[]);
        let f = shop_overlay_frame(&i, 960, 720);
        assert!(
            fallback_panel_draws(&i, 960, 720).panel.is_empty(),
            "a closing line on state {:#x}",
            menu.ctx_state()
        );
        let slides = menu.shop_slides();
        if slides.is_empty() {
            assert!(f.is_empty(), "draws with every window gone");
        } else {
            out.push(slides.iter().map(|(_, p)| *p).max().unwrap_or(0));
        }
        menu.step_field_session(&mut world, 0);
        ticks += 1;
        assert!(ticks < 200, "the shop never closed");
    }
    // The press frame still shows the root at home (retail reaches the exit
    // sub-screen on the frame after the picker hands it the pad), then
    // every window steps back out to its park edge.
    let expected: Vec<u8> = (1..=SHOP_SLIDE_FRAMES).rev().collect();
    assert_eq!(out, expected, "the windows slide out in step");
    assert!(menu.shop_session.is_none());
    assert!(!world.shops.shop_open, "the merchant op resumes");
}

/// The disc's SCUS and menu overlay, or `None` (with a `[skip]` line) when
/// `LEGAIA_DISC_BIN` is unset - the CLAUDE.md gating.
fn disc_world() -> Option<World> {
    use legaia_engine_scene::vfs::Vfs;
    let Some(path) = std::env::var_os("LEGAIA_DISC_BIN").map(std::path::PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return None;
    };
    let host =
        legaia_engine_scene_host::scene_host::SceneHost::open_disc(&path).expect("open disc");
    let overlay = host
        .index
        .entry_bytes_extended(legaia_game_tables::menu_windows::MENU_OVERLAY_PROT_INDEX as u32)
        .expect("PROT 0899");
    let scus = legaia_engine_scene::vfs::DiscVfs::open(&path)
        .expect("disc vfs")
        .read("SCUS_942.54")
        .expect("SCUS_942.54");
    let mut world = World::new();
    world.install_menu_text(&scus);
    world.install_menu_overlay_tables(&overlay);
    let members = ["Ab", "Cd", "Ef"]
        .iter()
        .map(|n| {
            let mut r = legaia_save::CharacterRecord::zeroed();
            r.set_name(n);
            r
        })
        .collect();
    world.load_party(legaia_save::Party { members });
    Some(world)
}

/// Every shop label the windows print comes off the menu overlay, escapes
/// and all: the recipient rows are `[0xC1 id] ...` for ids `0..=2` and the
/// toast heading opens with item `0xFE`'s name token. The assertions are on
/// shape, not wording - the wording is the disc's.
#[test]
fn shop_labels_read_off_the_disc_overlay() {
    let Some(world) = disc_world() else { return };
    let l = &world.menu.shop_labels;
    assert!(l.is_installed());
    for label in [
        &l.picker[0],
        &l.picker[1],
        &l.picker[2],
        &l.equipped,
        &l.cannot_equip,
        &l.have_head,
        &l.have_tail,
        &l.none_held,
        &l.buy_prompt,
        &l.bag_row,
        &l.sell_prompt,
        &l.price,
        &l.cannot_sell,
        &l.point_card_unit,
    ] {
        assert!(!label.is_empty() && !label.0.contains(&0xC1));
    }
    // The stat labels are bare 4-byte cells with no `@` lead.
    assert!(l.stat_labels.iter().all(|s| s.plain().len() == 3));
    assert_ne!(l.equipped, l.cannot_equip);
    for (id, row) in l.recipient_rows.iter().enumerate() {
        assert_eq!(
            &row.0[..3],
            &[b'@', 0xC1, id as u8],
            "row {id} names its own character"
        );
        let text = row.text(crate::shop::menu_name_escape(&world));
        let name = ["Ab", "Cd", "Ef"][id];
        assert!(
            text.strip_prefix('@').is_some_and(|t| t.starts_with(name))
                && text.len() > name.len() + 1,
            "{text:?}"
        );
    }
    assert_eq!(&l.point_card_heading.0[..3], &[b'@', 0xC2, 0xFE]);
    let heading = l
        .point_card_heading
        .text(crate::shop::menu_name_escape(&world));
    assert!(
        heading
            .strip_prefix('@')
            .is_some_and(|h| h.starts_with(&shop_item_label(&world, 0xFE)))
    );
}

/// `FUN_800337B0` over the whole item table: every equipment id gets a stat
/// line of one (weapon) or two pairs whose labels are the disc's, an
/// undescribed piece prints its slot template with the character escape
/// patched to a real character, and window 34's draw list carries the stat
/// line one row under the text.
#[test]
fn equipment_detail_lines_come_off_the_disc() {
    use legaia_engine_menus::shop::{DETAIL_STAT_DY, item_detail_line};
    let Some(world) = disc_world() else { return };
    let t = world
        .menu
        .text
        .as_ref()
        .and_then(|t| t.item_detail.as_ref())
        .expect("item detail tables");
    assert!(t.templates[..4].iter().all(|s| s.contains(&0xC1)));
    assert!(t.templates[4..].iter().all(|s| !s.contains(&0xC1)));
    assert!(t.stat_labels.iter().all(|s| s.len() == 3));
    let mut templated = 0;
    for id in 0..=255u8 {
        if t.kind[usize::from(id)] != 1 {
            continue;
        }
        let line = item_detail_line(t, id);
        assert!(matches!(line.stats.len(), 1 | 2), "item {id:#x}");
        if t.desc[usize::from(id)].is_empty() {
            templated += 1;
            if let Some(p) = line.text.iter().position(|&b| b == 0xC1) {
                assert!(line.text[p + 1] <= 2, "item {id:#x} names a character");
            }
        }
    }
    assert!(templated > 0, "some equipment is undescribed");

    // One undescribed single-character weapon, drawn.
    let id = (0..=255u8)
        .find(|&id| {
            let i = usize::from(id);
            t.kind[i] == 1
                && t.desc[i].is_empty()
                && t.equip[i].is_some_and(|e| e[7] & 0x60 == 0x40 && e[6] & 7 != 7)
        })
        .expect("an undescribed weapon");
    let menu = MenuRuntime::new(std::env::temp_dir());
    let font = legaia_font::Font::placeholder();
    let i = inputs(&world, &menu, &font, None, None, &[]);
    let draws = crate::shop::item_detail_draws(&i, (100, 50), id);
    assert!(draws.iter().any(|d| d.dst.1 == 50), "the text row");
    assert!(
        draws.iter().any(|d| d.dst.1 == 50 + DETAIL_STAT_DY),
        "the stat row"
    );
}

/// Without the overlay the shop's label-bearing windows print no text of
/// their own: no invented captions stand in for the disc's.
#[test]
fn no_overlay_no_shop_labels() {
    let world = World::new();
    let l = &world.menu.shop_labels;
    assert!(!l.is_installed());
    assert!(l.bag_row.plain().is_empty() && l.cannot_equip.plain().is_empty());
}

/// Issue #645: under the sell quantity stepper, window 38 shows the page and
/// row the stack was confirmed on. Retail's stepper (`FUN_801DBD94` phase 0)
/// idles the kind-4 list without touching its scroll / selection, so the list
/// kernel goes on drawing the same page; the port drew page one with the hand
/// on row 0 (the menu VM's cursor reset) until the stepper closed. Both hosts
/// draw this composition.
#[test]
fn sell_list_holds_its_page_under_the_quantity_stepper() {
    use legaia_engine_menus::shop::{ShopInventory, ShopItem, ShopSession};
    use legaia_engine_system::input::PadButton;
    let Some(mut world) = disc_world() else {
        return;
    };
    // Fifteen stacks: window 38 pages eleven rows, so two pages.
    for id in 0x80..0x8F {
        world.party.inventory.insert(id, 3);
    }
    world.shops.shop_armed = true;
    world.shops.shop_open = true;
    world.shops.pending_shop = Some(ShopSession::new(ShopInventory::new(
        0,
        vec![ShopItem {
            item_id: 0x80,
            price: 10,
        }],
    )));
    let mut menu = MenuRuntime::new(std::env::temp_dir());
    assert!(menu.poll_field_overlay(&mut world).is_some());
    let font = legaia_font::Font::placeholder();
    let chrome = chrome_rects();
    let disc = std::env::var_os("LEGAIA_DISC_BIN").expect("disc_world checked it");
    let overlay =
        legaia_engine_scene_host::scene_host::SceneHost::open_disc(std::path::Path::new(&disc))
            .expect("open disc")
            .index
            .entry_bytes_extended(legaia_game_tables::menu_windows::MENU_OVERLAY_PROT_INDEX as u32)
            .expect("PROT 0899");
    let table = legaia_game_tables::menu_windows::parse(&overlay).expect("window table parses");
    let list = legaia_engine_ui::pause_menu::MenuRects::new(Some(&table)).rect(38);
    let settle = |menu: &mut MenuRuntime, world: &mut World, edge: u16| {
        menu.step_field_session(world, edge);
        for _ in 0..30 {
            menu.step_field_session(world, 0);
        }
    };
    // The list window's texts (PAGE header, rows), stage pixels.
    type Glyph = ((i32, i32, u32, u32), (u32, u32, u32, u32));
    let list_texts = |menu: &MenuRuntime, world: &World| -> Vec<Glyph> {
        let i = inputs(world, menu, &font, Some(&table), Some(&chrome), &[]);
        let draws = crate::shop::gold_shop_screen(&i, 320, 240).expect("a shop screen");
        draws
            .texts
            .into_iter()
            .filter(|d| {
                let (x, y) = (d.dst.0, d.dst.1);
                x >= list.0 && x < list.0 + list.2 && y >= list.1 && y < list.1 + list.3
            })
            .map(|d| (d.dst, d.src))
            .collect()
    };
    settle(&mut menu, &mut world, 0);
    settle(&mut menu, &mut world, PadButton::Down.mask());
    settle(&mut menu, &mut world, PadButton::Cross.mask());
    assert_eq!(menu.ctx_state(), MenuState::ShopSell.as_byte());
    settle(&mut menu, &mut world, PadButton::Right.mask());
    settle(&mut menu, &mut world, PadButton::Down.mask());
    settle(&mut menu, &mut world, PadButton::Down.mask());
    assert!(menu.cursor() >= 11, "the hand is on page two");
    let browsing = list_texts(&menu, &world);
    assert!(!browsing.is_empty(), "the sell list draws");
    settle(&mut menu, &mut world, PadButton::Cross.mask());
    assert!(menu.quantity_view().is_some(), "the sell stepper is up");
    // Every glyph of the confirmed page (its rows and the PAGE digit) is
    // still drawn. The stepper's own prompt may run into the list's rect
    // with the placeholder font's wide advance, so glyphs are only checked
    // one way.
    let stepper = list_texts(&menu, &world);
    let lost: Vec<_> = browsing.iter().filter(|g| !stepper.contains(g)).collect();
    assert!(
        lost.is_empty(),
        "the list under the stepper is the page it was confirmed on; lost {lost:?}"
    );
}

/// A submode panel's window comes in from past the picture's edge, keeps its
/// place about the stage's centre, and reports its slide to the UI layout
/// from its first frame: told nothing, the layout took a window for the 4:3
/// stage's and moved it sideways as its neighbour came into view.
#[test]
fn submode_panels_are_layout_windows_with_their_slide() {
    use legaia_engine_ui::ui_layout::WindowRole;
    let mut world = World::new();
    world.man_load_actor_reset();
    world.open_coin_counter();
    world.tick_submode_screen(1);
    let sliding = submode_panel_elements(&world);
    assert_eq!(sliding.len(), 1);
    assert_eq!(sliding[0].role, WindowRole::Modal);
    assert!(sliding[0].side.is_some(), "still on its way in");
    world.settle_submode_slide();
    let home = submode_panel_elements(&world);
    assert_eq!(home[0].drawn, home[0].home);
    assert!(home[0].side.is_none());
    assert_eq!(home[0].home, sliding[0].home);
}

/// The field readout stands beside a place-name plate: a text balloon is no
/// term of the suppress gate, nor of the rearm arm.
#[test]
fn a_text_balloon_leaves_the_field_readout_up() {
    use legaia_engine_world_views::world_map_panel_host::{
        field_hud_rearm_held, field_hud_suppressed,
    };
    let mut w = legaia_engine_core::world::World::new();
    w.mode = legaia_engine_mode::mode::SceneMode::Field;
    w.cutscene.text_balloon = Some(legaia_engine_dialog::text_balloon::TextBalloon::spawn(
        b"Ancient Wind Cave",
    ));
    assert!(!field_hud_suppressed(&w, false));
    assert!(!field_hud_rearm_held(&w));
}
