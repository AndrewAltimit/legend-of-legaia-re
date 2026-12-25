//! Library-level oracle over the **shared pause-menu composition**.
//!
//! Before the composition was hoisted into this crate, the only code that
//! assembled a pause-menu draw list lived in a binary's private module
//! (`engine-shell`'s `window/menu_draws.rs`) and in the browser play page.
//! A `tests/` target cannot import a binary's modules, so no library test
//! could enter a single pause-menu draw builder no matter how long a pad
//! ladder ran - the gap was structural, not a matter of replay reach.
//!
//! This test is what that hoist buys: every pause screen composed here, in
//! process, with no disc, no GPU and no host. It runs each screen twice -
//! with the chrome atlas absent and present - because the two passes are
//! different code (the sprite half only exists in the second, and several
//! panels swap an ASCII stand-in for a sprite between them).
//!
//! What it asserts is *reachability plus non-vacuity*: each screen produces
//! draws, the painter-gated screens produce them only with a descriptor
//! table, and the two behaviours the hosts used to disagree about - the
//! title-tab painter and the modal sprite order - come out the same way
//! whichever host asks. It is not a pixel oracle; the per-panel geometry is
//! pinned by the builders' own unit tests, and the disc table it falls back
//! from by `legaia-game-tables`' disc-gated `menu_windows_real` - which asserts the
//! same rects against its own literal list rather than against
//! [`MENU_WINDOW_FALLBACK`], so the two are separate pins of one set of
//! numbers.

use legaia_engine_ui::menu::window_dispatch as dispatch;
use legaia_engine_ui::pause_menu::{
    EquipComposeInput, GenericContent, ItemsScreenView, MENU_WINDOW_FALLBACK, MagicScreenView,
    MenuRects, OptionsScreenView, PauseMenuCtx, PauseMenuDraws, PauseScreen, SpecialConfirmView,
    StatusScreenView, TopLevelView, art_learned_notice_draws, equip_screen_compose,
    menu_notice_chrome, occlude_under_menu_notices, pause_screen_draws, spell_level_notice_draws,
    stage_transform,
};
use legaia_engine_ui::{
    ArtsChainRow, ArtsEditorDrawArgs, ArtsEditorPhase, EquipDrawPhase, FieldMenuPartyView,
    FieldMenuRowView, InventoryItemRow, InventoryUseDrawArgs, OptionsPopupDraw, OptionsRowView,
    PauseItemInfo, PauseItemsPhase, PauseItemsRow, PauseItemsView, PauseMagicCaster,
    PauseMagicPhase, PauseMagicRow, PauseMagicView, PauseThrowConfirmView, SaveMenuAtlasRects,
    SpellMenuDrawArgs, SpellRowView, StatusPanelView, StatusSatelliteView, StatusStatRow,
    TargetPanelCursor, TargetPanelMember, TargetPanelMode, TargetPanelView,
};
use legaia_game_tables::menu_windows::{MenuWindowDescriptor, MenuWindowTable, window_ids};

/// A 960x720 window is what `play-window` opens; the browser play page runs
/// the same stage maths off its canvas size.
const SURFACE: (u32, u32) = (960, 720);

/// A descriptor table carrying exactly the windows this test drives, at the
/// pinned fallback rects and with each window's **retail renderer VA** - the
/// word the painter dispatch keys on. Synthesising it rather than parsing a
/// disc is the point: the dispatch is a property of the VA, so a table built
/// from the documented VAs exercises the same resolution path a real disc
/// takes, with no Sony bytes anywhere near the test.
fn synthetic_table() -> MenuWindowTable {
    let mut windows: Vec<MenuWindowDescriptor> = (0..52)
        .map(|_| MenuWindowDescriptor {
            content_id: 0,
            park_edge: 0,
            kind: 3,
            x: 0,
            y: 0,
            w: 1,
            h: 1,
            renderer_va: 0,
        })
        .collect();
    for (id, (x, y, w, h)) in MENU_WINDOW_FALLBACK {
        if let Some(d) = windows.get_mut(id) {
            d.x = x as i16;
            d.y = y as i16;
            d.w = w as i16;
            d.h = h as i16;
        }
    }
    let renderers: [(usize, u32); 11] = [
        // ...and window 25, the active character's stat compare.
        (
            legaia_engine_ui::pause_menu::WIN_EQUIP_COMPARE,
            dispatch::RENDERER_ACTIVE_STAT_COMPARE,
        ),
        (window_ids::TAB_ITEMS, dispatch::RENDERER_TAB_ITEMS),
        (window_ids::TAB_MAGIC, dispatch::RENDERER_TAB_MAGIC),
        (window_ids::TAB_EQUIP, dispatch::RENDERER_TAB_EQUIP),
        (window_ids::TAB_STATUS, dispatch::RENDERER_TAB_STATUS),
        (window_ids::TAB_OPTIONS, dispatch::RENDERER_TAB_OPTIONS),
        (7, dispatch::RENDERER_CHAR_PROMPT),
        (8, dispatch::RENDERER_NOTIFY_PROMPT),
        (6, dispatch::RENDERER_LABEL_LIST),
        (5, dispatch::RENDERER_TWO_LINE_CHOICE_PANEL),
        // The Equip screen's candidate step adds window 24 - the shared
        // item-info panel plus its count delta.
        (
            legaia_engine_ui::pause_menu::WIN_EQUIP_ITEM_INFO,
            dispatch::RENDERER_COUNT_PANEL,
        ),
    ];
    for (id, va) in renderers {
        if let Some(d) = windows.get_mut(id) {
            d.renderer_va = va;
        }
    }
    MenuWindowTable {
        windows,
        ..Default::default()
    }
}

/// The chrome atlas' band rects. The real one is baked from the disc's
/// system-UI TIMs; every band here is a distinct non-empty source rect, which
/// is all the sprite emitters read.
fn chrome_rects() -> SaveMenuAtlasRects {
    let mut n = 0u32;
    let mut band = || {
        n += 1;
        (n * 8, 0, 8, 8)
    };
    SaveMenuAtlasRects {
        class0_dark: None,
        panel_tl: band(),
        panel_tr: band(),
        panel_bl: band(),
        panel_br: band(),
        panel_top: band(),
        panel_bot: band(),
        panel_left: band(),
        panel_right: band(),
        slot1: band(),
        slot2: band(),
        cursor: band(),
        panel_interior: band(),
        panel_filigree: band(),
        label_lv: band(),
        label_hp: band(),
        label_mp: band(),
        icon_money: band(),
        label_time: band(),
        label_coin: band(),
        label_max_hp: band(),
        label_max_mp: band(),
        gauge_cap: band(),
        gauge_trough: band(),
        gauge_short: 0,
        gauge_box: band(),
        gauge_tip: band(),
        gauge_digits: band(),
        gauge_100: band(),
        gauge_fill: band(),
        dialog_fill: band(),
        icon_weapon: band(),
        icon_helmet: band(),
        icon_armor: band(),
        icon_boot: band(),
        icon_goods: band(),
        icon_worn: band(),
        pager_left: band(),
        pager_right: band(),
        tab_cap_l: band(),
        tab_body: band(),
        tab_cap_r: band(),
        atr_icons: [band(), band(), band()],
        load_empty_frame: None,
        load_used_frame: None,
        save_icons: std::array::from_fn(|t| (t < 3).then_some(band())),
        battle: None,
    }
}

/// Host-side inputs for one composition pass.
struct Fixture {
    font: legaia_font::Font,
    table: MenuWindowTable,
    chrome: Option<SaveMenuAtlasRects>,
}

impl Fixture {
    fn new(chrome: bool) -> Self {
        Fixture {
            font: legaia_font::Font::placeholder(),
            table: synthetic_table(),
            chrome: chrome.then(chrome_rects),
        }
    }

    fn ctx(&self) -> PauseMenuCtx<'_> {
        let (origin, scale) = stage_transform(SURFACE.0, SURFACE.1);
        PauseMenuCtx {
            font: &self.font,
            rects: MenuRects::new(Some(&self.table)),
            chrome: self.chrome.as_ref(),
            origin,
            scale,
        }
    }

    /// The same context with **no** descriptor table - a PROT.DAT-only load,
    /// or a disc whose menu overlay failed to parse.
    fn ctx_tableless(&self) -> PauseMenuCtx<'_> {
        let (origin, scale) = stage_transform(SURFACE.0, SURFACE.1);
        PauseMenuCtx {
            font: &self.font,
            rects: MenuRects::new(None),
            chrome: self.chrome.as_ref(),
            origin,
            scale,
        }
    }
}

// --- per-screen drivers -----------------------------------------------------
//
// Each takes the context and composes one screen, exactly as a host would.

fn compose_top_level(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let rows = [
        FieldMenuRowView {
            label: "Items",
            enabled: true,
        },
        FieldMenuRowView {
            label: "Magic",
            enabled: true,
        },
        // The greyed row: retail walks it and refuses at the confirm.
        FieldMenuRowView {
            label: "Save",
            enabled: false,
        },
    ];
    let party = [FieldMenuPartyView {
        name: "Vahn",
        level: 5,
        hp: 60,
        hp_max: 80,
        mp: 10,
        mp_max: 12,
        ap: 40,
        status: 0,
    }];
    pause_screen_draws(
        ctx,
        PauseScreen::TopLevel(TopLevelView {
            cursor_static: false,
            hand_bob: Default::default(),
            rows: &rows,
            cursor: 1,
            money: 1234,
            play_time_seconds: 3671,
            coins: None,
            party: &party,
            party_ap: &[40],
        }),
    )
}

fn compose_status(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let stat_rows = [
        StatusStatRow {
            label: "ATK",
            value: 30,
            growth: 2,
        },
        StatusStatRow {
            label: "UDF",
            value: 18,
            growth: 1,
        },
    ];
    let equip_rows = [("Weapon", "Sword"), ("Armor", "Vest")];
    let panel = StatusPanelView {
        seru: None,
        page: 0,
        skills: &[],
        spells: &[],
        moves: &[],
        list: None,
        scroll: 0,
        name: "Vahn",
        level: 5,
        xp: 400,
        xp_to_next: 120,
        hp: 60,
        hp_max: 80,

        hp_base: 80,
        mp: 10,
        mp_max: 12,

        mp_base: 12,
        ap: 40,
        ap_max: 100,
        stat_rows: &stat_rows,
        equip_rows: &equip_rows,
        status: 0,
    };
    let names = ["Vahn", "Noa"];
    let satellite = StatusSatelliteView {
        page: 0,
        seru: None,
        party_names: &names,
        cursor: 0,
        name: "Vahn",
        level: 5,
    };
    pause_screen_draws(
        ctx,
        PauseScreen::Status(StatusScreenView {
            panel: &panel,
            icon_page: Default::default(),
            satellite: &satellite,
            ap: 40,
            atr_char: 0,
        }),
    )
}

fn compose_options(ctx: &PauseMenuCtx<'_>, popup: bool) -> PauseMenuDraws {
    let rows = [
        OptionsRowView {
            label: "Sound",
            value: Some("Stereo"),
            teal: false,
            advance: 14,
        },
        OptionsRowView {
            label: "Message",
            value: Some("Normal"),
            teal: true,
            advance: 14,
        },
    ];
    let choices = ["Stereo", "Monaural"];
    pause_screen_draws(
        ctx,
        PauseScreen::Options(OptionsScreenView {
            rows: &rows,
            cursor: 1,
            popup: popup.then_some(OptionsPopupDraw {
                rect: (170, 132, 128, 36),
                choices: &choices,
                cursor: 0,
                left: false,
            }),
            row_y_off: 14,
            rebind: None,
            leaving: false,
        }),
    )
}

fn compose_items(ctx: &PauseMenuCtx<'_>, modal: ItemsModal) -> PauseMenuDraws {
    let rows = [
        PauseItemsRow {
            name: "Healing Leaf",
            count: Some(3),
            ink: None,
        },
        PauseItemsRow {
            name: "Point Card",
            count: Some(1),
            ink: None,
        },
    ];
    let view = PauseItemsView {
        arrows_blink: true,
        list_live: true,
        rows: &rows,
        page: 1,
        pages: 6,
        phase: PauseItemsPhase::List,
        command_cursor: 0,
        list_cursor: 1,
        columns: 1,
        bag_empty: false,
        info: Some(PauseItemInfo {
            detail: None,
            scope: None,
            name: "Point Card",
            count: 1,
            desc: "Casino points.",
            passive: None,
        }),
        text_cursor: ctx.chrome.is_none(),
    };
    let throw = PauseThrowConfirmView {
        name: "Healing Leaf",
        count: 3,
        cursor: 1,
        text_cursor: ctx.chrome.is_none(),
        prompt: ["About", "Drop?"],
        choices: ["Y", "N"],
    };
    let two_line = ["Incense", "Use it?"];
    let one_line = ["Use Door of Light?"];
    pause_screen_draws(
        ctx,
        PauseScreen::Items(ItemsScreenView {
            view: &view,
            point_card: Some(4200),
            throw_confirm: matches!(modal, ItemsModal::Throw).then_some(&throw),
            hide_tab: false,
            special_confirm: match modal {
                ItemsModal::SpecialOneLine => Some(SpecialConfirmView {
                    lines: &one_line,
                    cursor: 0,
                }),
                ItemsModal::SpecialTwoLine => Some(SpecialConfirmView {
                    lines: &two_line,
                    cursor: 1,
                }),
                _ => None,
            },
        }),
    )
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum ItemsModal {
    None,
    Throw,
    SpecialOneLine,
    SpecialTwoLine,
}

fn compose_items_target(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let members = [TargetPanelMember {
        name: "Vahn",
        level: 5,
        hp: 60,
        mp: 10,
        hp_max: 80,
        mp_max: 12,
        base_hp_max: 80,
        base_mp_max: 12,
        stat_eff: [30, 18, 16, 12, 9],
        stat_base: [30, 18, 16, 12, 9],
        status: 0,
    }];
    let view = TargetPanelView {
        members: &members,
        mode: TargetPanelMode::from_preview_word(0),
        cursor: TargetPanelCursor::Single {
            row: 0,
            pressed: false,
        },
        label_icons: ctx.chrome.is_some(),
        text_cursor: ctx.chrome.is_none(),
    };
    pause_screen_draws(
        ctx,
        PauseScreen::ItemsTarget {
            panel: &view,
            items: &PauseItemsView {
                arrows_blink: false,
                list_live: true,
                rows: &[],
                page: 0,
                pages: 0,
                phase: PauseItemsPhase::Command,
                command_cursor: 0,
                list_cursor: 0,
                columns: 1,
                bag_empty: false,
                info: None,
                text_cursor: false,
            },
        },
    )
}

fn compose_magic(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let casters = [PauseMagicCaster {
        name: "Vahn",
        level: 5,
        mp: 10,
        mp_max: 12,
    }];
    let rows = [PauseMagicRow {
        name: "Meta",
        ra_seru: true,
        icon: Some(0x1D),
        ink: None,
    }];
    let view = PauseMagicView {
        arrows_blink: true,
        list_live: true,
        casters: &casters,
        rows: &rows,
        page: 1,
        pages: 2,
        phase: PauseMagicPhase::List,
        caster_cursor: 0,
        list_cursor: 0,
        columns: 1,
        info: None,
        label_icons: ctx.chrome.is_some(),
        text_cursor: ctx.chrome.is_none(),
    };
    pause_screen_draws(
        ctx,
        PauseScreen::Magic(MagicScreenView {
            view: &view,
            casters: 1,
        }),
    )
}

fn compose_equip(ctx: &PauseMenuCtx<'_>, phase: EquipDrawPhase) -> PauseMenuDraws {
    compose_equip_with(ctx, phase, None, false)
}

/// [`compose_equip`] with the slot browse's worn-item panel, and with the
/// compare panel on an HP / MP category (a staged accessory on a Goods row).
fn compose_equip_with(
    ctx: &PauseMenuCtx<'_>,
    phase: EquipDrawPhase,
    browse_info: Option<legaia_engine_ui::pause_menu::EquipInfoInput<'_>>,
    hp_mp_compare: bool,
) -> PauseMenuDraws {
    let party_names = ["Vahn".to_string(), "Noa".to_string()];
    let slot_labels: Vec<String> = ["Weapon", "Head", "Armor", "Boots", "Goods"]
        .iter()
        .map(|s| s.to_string())
        .collect();
    let slot_items: Vec<String> = vec![
        "Sword".into(),
        String::new(),
        "Vest".into(),
        "".into(),
        "".into(),
    ];
    let candidate_names: Vec<String> = vec!["Item 21".into(), "Item 22".into()];
    let stat_compare = [("ATK", 30u16, 34u16), ("UDF", 18, 18), ("LDF", 16, 15)];
    equip_screen_compose(
        ctx,
        &EquipComposeInput {
            party_names: &party_names,
            slot_labels: &slot_labels,
            slot_items: &slot_items,
            candidate_names: &candidate_names,
            candidate_icons: &[0x24, 0x24],
            arrows_blink: true,
            list_live: true,
            stat_compare: &stat_compare,
            best_changes: &[],
            phase,
            cursor: 1,
            active_slot: 0,
            char_slot: 0,
            slot_cursor: matches!(phase, EquipDrawPhase::SlotPicker).then_some(1),
            hand_bob: Default::default(),
            pictogram_rows: 5,
            text_cursor: ctx.chrome.is_none(),
            // The candidate step opens window 24's shared item-info panel;
            // the slot browse step does not.
            info: (!matches!(phase, EquipDrawPhase::SlotPicker)).then_some(
                legaia_engine_ui::pause_menu::EquipInfoInput {
                    detail: None,
                    scope: None,
                    name: "Item 21",
                    count: 2,
                    desc: "A sturdy vest.",
                    passive: None,
                },
            ),
            browse_info,
            // Window 25 rides the same step as window 24 - retail's open
            // script names the pair.
            compare: (!matches!(phase, EquipDrawPhase::SlotPicker)).then_some(
                legaia_engine_ui::pause_menu::EquipCompareInput {
                    name: "Vahn",
                    current: legaia_engine_ui::EquipStatBlock::from_words(&[
                        100, 20, 33, 30, 18, 16, 12, 9,
                    ]),
                    candidate: legaia_engine_ui::EquipStatBlock::from_words(&[
                        100, 20, 33, 34, 18, 15, 12, 9,
                    ]),
                    hp_max: 100,
                    mp_max: 20,
                    slot_row: if hp_mp_compare { 4 } else { 0 },
                    staged_id: 0x21,
                    // A category under 6 is the HP / MP pair.
                    staged_category: if hp_mp_compare { 0 } else { 0x40 },
                    equipped_id: 0x11,
                    equipped_category: 0x40,
                },
            ),
        },
    )
}

fn compose_arts(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let saved = [ArtsChainRow {
        name: "Double Punch",
        pretty_sequence: "^ ^",
    }];
    pause_screen_draws(
        ctx,
        PauseScreen::Generic(GenericContent::Arts(ArtsEditorDrawArgs {
            character_name: "Vahn",
            phase: ArtsEditorPhase::Browsing,
            saved: &saved,
            browse_cursor: 0,
            editing_pretty: "",
            editing_len: 0,
            min_len: 2,
            max_len: 9,
            naming_name: "",
            can_add_new: true,
            pack_arts: &[],
        })),
    )
}

fn compose_spell_target(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let names = ["Vahn"];
    let spells = [SpellRowView {
        name: "Meta",
        mp_cost: 4,
        admissible: true,
    }];
    pause_screen_draws(
        ctx,
        PauseScreen::Generic(GenericContent::SpellMenu(SpellMenuDrawArgs {
            party_names: &names,
            party_hp: &[(60, 80)],
            party_mp: &[(10, 12)],
            selected_caster: Some(0),
            spells: &spells,
            selected_spell: None,
            targets: &[],
            selected_target: None,
            cursor: 0,
            phase: 1,
        })),
    )
}

fn compose_inventory_standin(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let items = [InventoryItemRow {
        name: "Healing Leaf",
        count: 3,
        admissible: true,
    }];
    let content = legaia_engine_ui::inventory_use_draws_for(
        ctx.font,
        InventoryUseDrawArgs {
            items: &items,
            targets: &[],
            in_battle: false,
            cursor: 0,
            phase: 0,
            selected_item_name: Some("Healing Leaf"),
        },
        (16, 32),
    );
    pause_screen_draws(ctx, PauseScreen::Generic(GenericContent::Prebuilt(content)))
}

fn compose_context_notice(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    let lines = ["Ready?", "Party is set."];
    pause_screen_draws(ctx, PauseScreen::ContextNotice { lines: &lines })
}

fn compose_context_ready(ctx: &PauseMenuCtx<'_>) -> PauseMenuDraws {
    pause_screen_draws(
        ctx,
        PauseScreen::ContextReady {
            headings: ["Begin the", "battle?"],
            choices: ["Yes", "No"],
            cursor: 1,
        },
    )
}

// --- the oracle -------------------------------------------------------------

/// Every pause screen composes, on both chrome passes.
///
/// The `sprites` half is the one that only exists with the atlas resident,
/// so the two passes are asserted differently: without chrome every screen
/// must still produce text and must produce **no** sprites (the frames come
/// off the atlas), and with chrome every screen that frames a window must
/// produce sprites too.
#[test]
fn every_pause_screen_composes_on_both_chrome_passes() {
    for chrome in [false, true] {
        let fx = Fixture::new(chrome);
        let ctx = fx.ctx();
        let framed: Vec<(&str, PauseMenuDraws)> = vec![
            ("top level", compose_top_level(&ctx)),
            ("status", compose_status(&ctx)),
            ("options", compose_options(&ctx, false)),
            ("options + popup", compose_options(&ctx, true)),
            ("items", compose_items(&ctx, ItemsModal::None)),
            ("items + throw", compose_items(&ctx, ItemsModal::Throw)),
            (
                "items + use confirm (1 line)",
                compose_items(&ctx, ItemsModal::SpecialOneLine),
            ),
            (
                "items + use confirm (2 line)",
                compose_items(&ctx, ItemsModal::SpecialTwoLine),
            ),
            ("items target panel", compose_items_target(&ctx)),
            ("magic", compose_magic(&ctx)),
            (
                "equip: slot picker",
                compose_equip(&ctx, EquipDrawPhase::SlotPicker),
            ),
            (
                "equip: item picker",
                compose_equip(&ctx, EquipDrawPhase::ItemPicker),
            ),
            ("arts editor", compose_arts(&ctx)),
            ("spell target select", compose_spell_target(&ctx)),
            ("inventory stand-in", compose_inventory_standin(&ctx)),
        ];
        for (name, d) in &framed {
            assert!(
                !d.texts.is_empty(),
                "{name}: composed no glyphs (chrome = {chrome})"
            );
            assert_eq!(
                d.sprites.is_empty(),
                !chrome,
                "{name}: the sprite half must exist exactly when the chrome atlas does"
            );
        }
        // The two kind-0x0D screens are content-only - retail's open script
        // closes every window before opening theirs, so they frame nothing.
        for (name, d) in [
            ("context notice", compose_context_notice(&ctx)),
            ("context ready", compose_context_ready(&ctx)),
        ] {
            assert!(!d.texts.is_empty(), "{name}: composed no glyphs");
            assert!(d.sprites.is_empty(), "{name}: draws no window chrome");
        }
        assert!(
            !spell_level_notice_draws(&ctx, b"Meta reached Lv2!").is_empty(),
            "window 7 notice composed nothing (chrome = {chrome})"
        );
    }
}

/// The painter-gated windows draw **only** with a real descriptor table.
///
/// The painter is resolved from the descriptor's `renderer_va`, which no
/// pinned fallback can invent, so these three windows are silent on a
/// PROT.DAT-only load. That is the behaviour both hosts documented; before
/// the hoist each enforced it in its own copy of the code.
#[test]
fn painter_gated_windows_need_the_descriptor_table() {
    let fx = Fixture::new(true);
    let bare = fx.ctx_tableless();
    assert!(compose_context_notice(&bare).texts.is_empty());
    assert!(compose_context_ready(&bare).texts.is_empty());
    assert!(spell_level_notice_draws(&bare, b"Meta reached Lv2!").is_empty());
    // With the table they all draw - otherwise the assertions above would
    // pass against a composition that is simply broken.
    let full = fx.ctx();
    assert!(!compose_context_notice(&full).texts.is_empty());
    assert!(!compose_context_ready(&full).texts.is_empty());
    assert!(!spell_level_notice_draws(&full, b"Meta reached Lv2!").is_empty());
}

/// A screen that is not painter-gated still composes without a table - it
/// falls back to the pinned rects rather than going blank.
#[test]
fn the_pinned_fallback_carries_a_screen_with_no_descriptor_table() {
    let fx = Fixture::new(true);
    let bare = fx.ctx_tableless();
    for (name, d) in [
        ("status", compose_status(&bare)),
        ("items", compose_items(&bare, ItemsModal::None)),
        ("magic", compose_magic(&bare)),
    ] {
        assert!(!d.texts.is_empty(), "{name}: went blank without a table");
        assert!(!d.sprites.is_empty(), "{name}: framed nothing");
    }
}

/// The four modal ids resolve to their own pinned rects, not to the
/// near-fullscreen stand-in.
///
/// Both hosts used to guard this with `if pen == (0, 0) { fallback }`, and
/// the guard never fired: an id missing from the fallback table resolves to
/// `MENU_SUBWINDOW_CONTENT`, whose origin is `(18, 18)`. So a disc-less run
/// drew the throw-out prompt, both Use confirms and the party target panel
/// at the wrong origin on **both** hosts, identically and invisibly.
#[test]
fn the_modal_windows_have_their_own_pinned_rects() {
    let rects = MenuRects::new(None);
    assert_eq!(rects.rect(9), legaia_engine_ui::ITEMS_THROW_CONFIRM_RECT);
    assert_eq!(
        rects.rect(10),
        legaia_engine_ui::ITEMS_USE_CONFIRM_1LINE_RECT
    );
    assert_eq!(
        rects.rect(12),
        legaia_engine_ui::ITEMS_USE_CONFIRM_2LINE_RECT
    );
    assert_eq!(rects.rect(14), legaia_engine_ui::TARGET_PANEL_RECT);
    assert_ne!(
        rects.rect(14),
        legaia_engine_ui::pause_menu::MENU_SUBWINDOW_CONTENT,
        "the target panel must not land on the generic stand-in rect"
    );
}

/// A sub-screen's title tab goes through the descriptor **painter** when the
/// table names one, and through the pinned label otherwise.
///
/// This is the drift the hoist closed: the native window resolved the tab
/// through `painter_at` while the browser page called `tab_label_draws`
/// unconditionally, so a table whose tab renderer moved (a modded disc) put
/// the label in two different places depending on which host was running.
/// Both now ask the same question.
#[test]
fn the_title_tab_follows_the_descriptor_painter() {
    let fx = Fixture::new(false);
    // Move the Status tab's content rect while leaving its renderer in
    // place: the painter hangs off the descriptor's rect, so the tab has to
    // move with it.
    let mut moved = synthetic_table();
    moved.windows[window_ids::TAB_STATUS].x = 120;
    moved.windows[window_ids::TAB_STATUS].y = 90;
    let (origin, scale) = stage_transform(SURFACE.0, SURFACE.1);
    let ctx_moved = PauseMenuCtx {
        font: &fx.font,
        rects: MenuRects::new(Some(&moved)),
        chrome: None,
        origin,
        scale,
    };
    let base = compose_status(&fx.ctx());
    let shifted = compose_status(&ctx_moved);
    assert_eq!(
        base.texts.len(),
        shifted.texts.len(),
        "moving one window must not change how many glyphs the screen draws"
    );
    assert_ne!(
        base.texts.last().map(|d| d.dst),
        shifted.texts.last().map(|d| d.dst),
        "the tab label must track its descriptor rect"
    );

    // With the renderer cleared the descriptor is no longer a title tab, so
    // the composition falls back to the pinned label pen.
    let mut renderer_less = synthetic_table();
    renderer_less.windows[window_ids::TAB_STATUS].renderer_va = 0;
    renderer_less.windows[window_ids::TAB_STATUS].x = 120;
    renderer_less.windows[window_ids::TAB_STATUS].y = 90;
    let ctx_bare = PauseMenuCtx {
        font: &fx.font,
        rects: MenuRects::new(Some(&renderer_less)),
        chrome: None,
        origin,
        scale,
    };
    let fallback = compose_status(&ctx_bare);
    assert!(!fallback.texts.is_empty(), "the tab still draws its label");
}

/// The stage transform is the one both hosts use, and it centres the
/// 320x240 stage at an integer scale.
#[test]
fn the_stage_transform_centres_at_an_integer_scale() {
    let (origin, scale) = stage_transform(960, 720);
    assert_eq!(scale, 3);
    assert_eq!(origin, (0, 0));
    // A surface smaller than the stage clamps to 1x rather than to 0.
    let (_, small) = stage_transform(100, 100);
    assert_eq!(small, 1);
    // A large window takes the largest integer scale that fits, so the
    // stage fills it: a 960x720 window on a 2x HiDPI desktop is 1920x1440,
    // the stage at 6x with no border. (A 4x cap drew it in the central
    // 1280x960.)
    let (origin, hidpi) = stage_transform(1920, 1440);
    assert_eq!((origin, hidpi), ((0, 0), 6));
    let (origin, wide) = stage_transform(2560, 1440);
    assert_eq!((origin, wide), ((320, 0), 6));
    let (_, big) = stage_transform(4096, 4096);
    assert_eq!(big, 12);
    // The fit never draws past the surface.
    for (w, h) in [(1366, 768), (3840, 2160), (5120, 2880), (100_000, 100_000)] {
        let ((x0, y0), s) = stage_transform(w, h);
        assert!(x0 >= 0 && y0 >= 0, "{w}x{h}");
        assert!(320 * s <= w && 240 * s <= h, "{w}x{h} at {s}x");
    }
}

/// Every draw the composition emits lands inside the surface it was given.
///
/// A cheap whole-screen invariant: a builder that reads the wrong pen, or a
/// scale applied twice, walks off the surface long before it looks wrong in
/// any other assertion.
#[test]
fn composed_draws_stay_on_the_surface() {
    let fx = Fixture::new(true);
    let ctx = fx.ctx();
    let screens = [
        compose_top_level(&ctx),
        compose_status(&ctx),
        compose_options(&ctx, true),
        compose_items(&ctx, ItemsModal::Throw),
        compose_items_target(&ctx),
        compose_magic(&ctx),
        compose_equip(&ctx, EquipDrawPhase::ItemPicker),
    ];
    for d in &screens {
        for q in d.texts.iter().chain(d.sprites.iter()) {
            assert!(
                q.dst.0 >= -64
                    && q.dst.1 >= -64
                    && q.dst.0 < SURFACE.0 as i32 + 64
                    && q.dst.1 < SURFACE.1 as i32 + 64,
                "draw at {:?} is off the {SURFACE:?} surface",
                q.dst
            );
        }
    }
}

/// The slot browse's worn-item panel reaches the screen: its name is drawn at
/// `(+0x94, +0xC)` off window 22's pen and its two shade boxes are framed,
/// and neither is there without it or in the candidate step.
#[test]
fn the_slot_browse_draws_the_worn_items_panel() {
    let fx = Fixture::new(true);
    let ctx = fx.ctx();
    let info = legaia_engine_ui::pause_menu::EquipInfoInput {
        detail: None,
        scope: None,
        name: "Zq",
        count: 0,
        desc: "",
        passive: None,
    };
    let plain = compose_equip(&ctx, EquipDrawPhase::SlotPicker);
    let with = compose_equip_with(&ctx, EquipDrawPhase::SlotPicker, Some(info), false);
    let pen = ctx
        .rects
        .pen(legaia_game_tables::menu_windows::window_ids::EQUIP_MAIN);
    let (_, boxes) = legaia_engine_ui::equip_browse_info_draws(
        &fx.font,
        pen,
        &legaia_engine_ui::PauseItemInfo {
            name: "Zq",
            count: 0,
            desc: "",
            passive: None,
            detail: None,
            scope: None,
        },
        legaia_engine_ui::EquipMainLayout::RETAIL,
    );
    assert_eq!((boxes[0].0, boxes[0].1), (pen.0 + 0x94, pen.1 + 0xC));
    assert_eq!(boxes[1].1 - boxes[0].1, 0x38);
    // The name's first glyph sits on the panel's pen, scaled to the surface.
    let at = (
        ctx.origin.0 + boxes[0].0 * ctx.scale as i32,
        ctx.origin.1 + boxes[0].1 * ctx.scale as i32,
    );
    let on_pen = |d: &PauseMenuDraws| d.texts.iter().filter(|t| (t.dst.0, t.dst.1) == at).count();
    assert_eq!(on_pen(&plain), 0);
    assert_eq!(on_pen(&with), 1, "the worn item's name on the panel's pen");
    assert_eq!(
        with.texts.len(),
        plain.texts.len() + 2,
        "two glyphs of name"
    );
    let frame = fx_frame_len(&ctx, boxes[0]);
    assert_eq!(
        with.sprites.len(),
        plain.sprites.len() + 2 * frame,
        "two shade boxes"
    );
    // The candidate step has no such panel, whatever the host hands over.
    let picker = compose_equip(&ctx, EquipDrawPhase::ItemPicker);
    let picker_with = compose_equip_with(&ctx, EquipDrawPhase::ItemPicker, Some(info), false);
    assert_eq!(picker.texts.len(), picker_with.texts.len());
    assert_eq!(picker.sprites.len(), picker_with.sprites.len());
}

/// Sprites one framed box costs on this fixture's chrome.
fn fx_frame_len(ctx: &PauseMenuCtx<'_>, content: (i32, i32, i32, i32)) -> usize {
    legaia_engine_ui::menu_window_chrome_draws_for(
        ctx.chrome.expect("chrome"),
        (content.0 - 8, content.1 - 8, content.2 + 16, content.3 + 16),
        ctx.origin,
        ctx.scale,
    )
    .len()
}

/// The compare panel's HP / MP rows draw their icon pairs: a `MAX` tag and
/// the HP or MP label per row, four sprites the ATK / UDF / LDF rows do not
/// have.
#[test]
fn the_compare_panels_hp_mp_rows_draw_their_icons() {
    let fx = Fixture::new(true);
    let ctx = fx.ctx();
    let stats = compose_equip_with(&ctx, EquipDrawPhase::ItemPicker, None, false);
    let hp_mp = compose_equip_with(&ctx, EquipDrawPhase::ItemPicker, None, true);
    assert_eq!(hp_mp.sprites.len(), stats.sprites.len() + 4);
    // And the builder itself, by id: each of the four rects once.
    let tag = |n: u32| (n, 0, 1, 1);
    let rects = SaveMenuAtlasRects {
        label_max_hp: tag(0x64),
        label_max_mp: tag(0x65),
        label_hp: tag(0x3F),
        label_mp: tag(0x40),
        ..chrome_rects()
    };
    let fields: Vec<legaia_engine_ui::ComparePanelField> = [0x64u8, 0x3F, 0x65, 0x40, 0x99]
        .into_iter()
        .enumerate()
        .map(|(i, id)| legaia_engine_ui::ComparePanelField::Icon {
            x: 10 * i as i32,
            y: 7,
            id,
        })
        .collect();
    let got: Vec<(u32, i32, i32)> =
        legaia_engine_ui::compare_panel_icon_sprites(&rects, &fields, (0, 0), 1)
            .iter()
            .map(|s| (s.src.0, s.dst.0, s.dst.1))
            .collect();
    assert_eq!(
        got,
        vec![(0x64, 0, 7), (0x3F, 10, 7), (0x65, 20, 7), (0x40, 30, 7)],
        "an id with no rect draws nothing"
    );
}

/// The Equip party window's hand follows the character word: it bobs while
/// the character picker reads the pad (the browse form with the slot hand
/// hidden) and stands still once the slot browse has taken it, where the
/// main window's hand bobs instead (`0x801D9948..0x801D9958`, `0x801D9A4C`).
#[test]
fn the_equip_party_hand_bobs_only_in_the_character_picker() {
    let fx = Fixture::new(true);
    let ctx = fx.ctx();
    let bob = legaia_engine_ui::menu::window_painters::HandBob {
        animated: (3, 0),
        clocked: (5, 0),
    };
    let hands = |slot_cursor: Option<u16>| -> Vec<(i32, i32)> {
        let party_names = ["Vahn".to_string(), "Noa".to_string()];
        equip_screen_compose(
            &ctx,
            &EquipComposeInput {
                party_names: &party_names,
                slot_labels: &[],
                slot_items: &[],
                candidate_names: &[],
                candidate_icons: &[],
                arrows_blink: true,
                list_live: true,
                stat_compare: &[],
                best_changes: &[],
                phase: EquipDrawPhase::SlotPicker,
                cursor: 0,
                active_slot: 0,
                char_slot: 1,
                slot_cursor,
                hand_bob: bob,
                pictogram_rows: 7,
                text_cursor: false,
                info: None,
                browse_info: None,
                compare: None,
            },
        )
        .sprites
        .iter()
        .filter(|d| d.src == fx.chrome.as_ref().unwrap().cursor)
        .map(|d| (d.dst.0, d.dst.1))
        .collect()
    };
    let ids = legaia_game_tables::menu_windows::window_ids::EQUIP_PARTY;
    let (px, py) = ctx.rects.pen(ids);
    let stage = |x: i32, y: i32| {
        (
            ctx.origin.0 + x * ctx.scale as i32,
            ctx.origin.1 + y * ctx.scale as i32,
        )
    };
    // The character picker: one hand, on the party row, on mode 1's bob.
    assert_eq!(hands(None), vec![stage(px - 0xC + 3, py + 0xE)]);
    // The slot browse: the party hand at rest, the main window's bobbing.
    let browse = hands(Some(2));
    assert_eq!(browse.len(), 2);
    assert_eq!(browse[0], stage(px - 0xC, py + 0xE));
    let (mx, my) = ctx
        .rects
        .pen(legaia_game_tables::menu_windows::window_ids::EQUIP_MAIN);
    assert_eq!(browse[1], stage(mx + 3, my + 2 * 0xE));
}

/// Windows 7 and 8 are framed, not bare text over the screen below: the
/// notice chrome draws a frame for each notice the runtime holds, gated on
/// the same descriptor painter as the notice's text (the owner's report of
/// a Wind Book's "learned" line printing with no window behind it).
#[test]
fn the_menu_notices_are_framed() {
    let fx = Fixture::new(true);
    let full = fx.ctx();
    assert!(menu_notice_chrome(&full, false, false).is_empty());
    let spell = menu_notice_chrome(&full, true, false);
    let art = menu_notice_chrome(&full, false, true);
    assert!(!spell.is_empty(), "window 7 is framed");
    assert!(!art.is_empty(), "window 8 is framed");
    assert!(
        !art_learned_notice_draws(&full, &[b"Noa learned".to_vec()]).is_empty(),
        "and window 8's text draws over it"
    );
    assert_eq!(
        menu_notice_chrome(&full, true, true).len(),
        spell.len() + art.len()
    );
    // No frame where the text cannot draw.
    assert!(menu_notice_chrome(&fx.ctx_tableless(), true, true).is_empty());
}

/// Issue #618: the screen under a notice keeps its text out of the notice's
/// window. Every host draws sprites before text, so without the cull the
/// Items list printed straight through window 8's frame; a glyph whose
/// centre lies inside the frame goes, one outside stays, and nothing is
/// culled while no notice is held.
#[test]
fn a_notice_window_covers_the_text_under_it() {
    let fx = Fixture::new(true);
    let ctx = fx.ctx();
    let (x, y, w, h) = MenuRects::new(Some(&fx.table)).frame_rect(8);
    let s = ctx.scale as i32;
    let at = |sx: i32, sy: i32| legaia_engine_ui::TextDraw {
        dst: (
            ctx.origin.0 + sx * s,
            ctx.origin.1 + sy * s,
            s as u32,
            s as u32,
        ),
        src: (0, 0, 1, 1),
        color: [1.0; 4],
    };
    let inside = at(x + w / 2, y + h / 2);
    let outside = at(x + w + 4, y + h + 4);
    let mut texts = vec![inside, outside];
    occlude_under_menu_notices(&ctx, false, false, &mut texts);
    assert_eq!(texts.len(), 2, "no notice held: nothing is covered");
    occlude_under_menu_notices(&ctx, false, true, &mut texts);
    assert_eq!(texts.len(), 1, "window 8 covers the glyph under it");
    assert_eq!(texts[0].dst, outside.dst, "and keeps the one outside");
    let mut texts = vec![inside];
    occlude_under_menu_notices(&fx.ctx_tableless(), true, true, &mut texts);
    assert_eq!(texts.len(), 1, "no frame draws, so nothing is hidden");
}

/// Each pause screen marks its hands with the mode its call passes: in the
/// Items list phase the command list stands still and the item list
/// animates; a confirm over them takes the pad. Only the animated hand moves
/// under `bob_hands`, by the bob times the stage scale.
#[test]
fn the_items_hands_carry_their_modes() {
    let f = Fixture::new(true);
    let ctx = f.ctx();
    let modes = |d: &PauseMenuDraws| d.hands.iter().map(|h| h.mode).collect::<Vec<_>>();
    let list = compose_items(&ctx, ItemsModal::None);
    assert_eq!(modes(&list), vec![0, 1]);
    let throw = compose_items(&ctx, ItemsModal::Throw);
    // The throw confirm closes the command window.
    assert_eq!(modes(&throw), vec![0, 1]);
    // Window 9 is framed, and its text stays inside the frame.
    let (x, y, w, h) = legaia_engine_ui::ITEMS_THROW_CONFIRM_RECT;
    let k = ctx.scale as i32;
    let corner = (ctx.origin.0 + (x - 8) * k, ctx.origin.1 + (y - 8) * k);
    assert!(
        throw.sprites.iter().any(|q| (q.dst.0, q.dst.1) == corner),
        "the confirm's frame"
    );
    let right = ctx.origin.0 + (x + w + 8) * k;
    let list_left = ctx.origin.0 + (174 - 8) * k;
    for q in throw
        .texts
        .iter()
        .filter(|q| q.dst.1 < ctx.origin.1 + (y + h + 8) * k)
    {
        let end = q.dst.0 + q.dst.2 as i32;
        assert!(
            end <= right || q.dst.0 >= list_left,
            "{:?} runs out of it",
            q.dst
        );
    }

    let mut bobbed = list.clone();
    bobbed.bob_hands((2, 0), (-1, 0));
    let k = ctx.scale as i32;
    for h in &list.hands {
        let (a, b) = (list.sprites[h.sprite].dst, bobbed.sprites[h.sprite].dst);
        let dx = if h.mode == 1 { 2 * k } else { 0 };
        assert_eq!((b.0 - a.0, b.1 - a.1), (dx, 0), "{h:?}");
    }
    // A merged draw list keeps its marks on their sprites.
    let mut merged = compose_top_level(&ctx);
    let before = merged.sprites.len();
    merged.extend(list.clone());
    assert!(
        merged
            .hands
            .iter()
            .any(|h| h.sprite == before + list.hands[1].sprite)
    );
}
