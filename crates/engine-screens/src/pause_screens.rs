//! The pause menu's screens projected once: the live `engine-core` /
//! `engine-menus` sessions turned into the plain view structs the shared
//! composition ([`legaia_engine_ui::pause_menu`]) takes.
//!
//! The composition (which windows a screen frames, which painter draws its
//! title tab, the modal order, the stage scale) was already shared; the
//! projection in front of it lived twice - in the native window's
//! `menu_draws.rs` and the browser play page's `play_menu/` - line for line.
//! A host now builds its [`PauseMenuCtx`] and calls one entry per screen.

use legaia_engine_core::world::World;
use legaia_engine_expansion::journal::{JournalSession, JournalView};
use legaia_engine_menu_runtime::field_menu_dispatch::{
    self, ArtsEditorPhaseTag, FieldMenuSubsession,
};
use legaia_engine_menus::equip_session::EquipState;
use legaia_engine_menus::equipment::DiscEquipInfo;
use legaia_engine_menus::field_menu::FieldMenuSession;
use legaia_engine_menus::list_frame::ListView;
use legaia_engine_menus::pause_screens as ps;
use legaia_engine_menus::spell_menu::{SpellMenuPhase, SpellMenuSession};
use legaia_engine_ui as ui;
use legaia_engine_ui::pause_menu::{
    EquipComposeInput, GenericContent, ItemsScreenView, KeyRebindView, MagicScreenView,
    OptionsScreenView, PauseMenuCtx, PauseMenuDraws, PauseScreen, SpecialConfirmView,
    StatusScreenView, TopLevelView, equip_screen_compose, pause_screen_draws,
};
use legaia_game_tables::menu_pool::MenuLabel;

/// Heading the list-reorder page prints. Retail's page carries the record
/// screen's own chrome, which the port does not draw yet; the label names the
/// page so the screen is not an unheaded list.
pub const LIST_ORDER_TITLE: &str = "ORDER";

/// Windows 6 and 5 - the pair the pause menu draws when the op-`0x49` entry
/// context's kind byte is `0x0D`. Empty when neither is up, which is what
/// lets the caller fall through to the root list.
///
/// Retail opens the menu on sub-screen `4` for that kind and routes the root
/// picker's cancel to sub-screen `3` (`FUN_801DC6B4` `0x801dc8d0..0x801dc8e4`;
/// `FUN_801D6B20` `0x801d6cf8..0x801d6d18`), and each of those sub-screens
/// hands the widget VM a one-command open script - `[open window 6]` and
/// `[open window 5]`. Both are content-only draws off the disc-parsed rect,
/// and both take their text from the overlay's own string pool via
/// [`legaia_engine_menus::pause_screens::ContextLockedLabels`], so no label is
/// invented here.
pub fn context_locked_screen_draws(
    ctx: &PauseMenuCtx<'_>,
    root: &FieldMenuSession,
    world: &World,
) -> PauseMenuDraws {
    let labels = &world.menu.context_labels;
    if root.notice_is_up() {
        let lines: Vec<&str> = labels.notice_lines.iter().map(String::as_str).collect();
        return pause_screen_draws(ctx, PauseScreen::ContextNotice { lines: &lines });
    }
    if let Some(cursor_row) = root.ready_confirm_cursor() {
        return pause_screen_draws(
            ctx,
            PauseScreen::ContextReady {
                headings: [
                    labels.ready_headings[0].as_str(),
                    labels.ready_headings[1].as_str(),
                ],
                choices: [labels.choices[0].as_str(), labels.choices[1].as_str()],
                // The painter's flag word is the shared cursor word
                // `FUN_801D688C` maintains: the low 12 bits are the selected
                // row and the `0x1000` bit inverts the marker. Sub-screen 3
                // keeps the plain, non-editing form.
                cursor: u32::from(cursor_row),
            },
        );
    }
    PauseMenuDraws::default()
}

/// Top-level pause menu: the command list, the money / play-time box and the
/// party overview panel, plus the save-refusal notice when a refused commit
/// landed the player back here (`refusal` = the notice's message).
///
/// Money, cursor and per-row ink come off the shared session's view. The play
/// time is the world's live counter: the box's draw reads `0x80084570` on
/// every frame (`FUN_801D0148`, `lw v1,0x430(s4)` at `0x801D0204` with `s4 =
/// 0x80084140`), and the counter runs while the menu is open, so the clock
/// ticks on the open menu.
///
/// A menu the player backed out of draws nothing either: the exit opens no
/// window, and the ones the root had up slide off through the carry
/// (`pause_menu::PauseScreenCarry`).
///
/// A menu suspended on a row with no sub-session up yet draws nothing: the
/// only way there is a script's menu press that opens a screen directly (a
/// save point's `49 01`, entry context kind `1`), and retail never opens the
/// root's windows on that path - the session actor goes straight to the save
/// screen's state (`FUN_801ED308` with `+0x50 = 0x30`, the PCSX-Redux log in
/// `engine-core/tests/save_point_menu_press_disc.rs`). Drawing the root
/// there stood its windows on their parks below the screen, a strip of the
/// menu for the ticks before the hosts built the save screen.
pub fn field_menu_root_draws(
    ctx: &PauseMenuCtx<'_>,
    root: &FieldMenuSession,
    world: &World,
    refusal: Option<&str>,
) -> PauseMenuDraws {
    if matches!(
        root.phase(),
        legaia_engine_menus::field_menu::FieldMenuPhase::Suspended { .. }
            | legaia_engine_menus::field_menu::FieldMenuPhase::Done(_)
    ) {
        return PauseMenuDraws::default();
    }
    let view = root.view();
    // The root rows are the overlay pool's strings (`FUN_801CFD68` loads
    // `0x801CE9D0` and its six siblings); the engine's names stand in only
    // without the overlay.
    let rows: Vec<ui::FieldMenuRowView<'_>> = view
        .rows
        .iter()
        .enumerate()
        .map(|(i, r)| ui::FieldMenuRowView {
            label: match MenuLabel::ROOT_ROWS.get(i) {
                Some(&l) if view.rows.len() == MenuLabel::ROOT_ROWS.len() => ctx.label(l, r.label),
                _ => r.label,
            },
            enabled: r.enabled,
        })
        .collect();
    let snaps = field_menu_dispatch::status_snapshots(world);
    let party: Vec<ui::FieldMenuPartyView<'_>> = snaps
        .iter()
        .map(|s| ui::FieldMenuPartyView {
            name: &s.name,
            level: s.level,
            hp: s.hp,
            hp_max: s.hp_max,
            mp: s.mp,
            mp_max: s.mp_max,
            ap: s.ap as u16,
            // Record `+0x12E`: non-zero re-inks the HP number gold
            // (`FUN_800349EC`'s ailment arm).
            status: s.status_flags,
        })
        .collect();
    let party_ap: Vec<u16> = snaps.iter().map(|s| s.ap as u16).collect();
    let mut out = pause_screen_draws(
        ctx,
        PauseScreen::TopLevel(TopLevelView {
            rows: &rows,
            cursor: view.cursor,
            cursor_static: false,
            // The bob is added over the marked hands (`bob_pause_hands`).
            hand_bob: Default::default(),
            money: view.money,
            play_time_seconds: world.clock.play_time_seconds,
            coins: world
                .system_flag_test(legaia_engine_menus::field_menu::SYSTEM_FLAG_CASINO_COIN_ROW)
                .then_some(world.minigames.casino_coins),
            party: &party,
            party_ap: &party_ap,
        }),
    );
    // The port's lines under the windows ride no window of their own, so
    // they wait for the root's: drawn while it slides in, they lay over the
    // windows of the screen still leaving.
    use legaia_game_tables::menu_windows::window_ids;
    let home = ctx.rects.home_rect(window_ids::TOP_COMMAND_LIST);
    let settled = ctx
        .rects
        .live_origin(window_ids::TOP_COMMAND_LIST)
        .is_none_or(|at| at == (home.0, home.1));
    if settled && world.expansion.is_active() {
        out.texts
            .extend(journal_hint_draws(ctx, world.cards_available()));
    }
    // The run's rules (difficulty, New Game+, seed ...), under retail rules
    // nothing.
    if settled {
        out.texts.extend(crate::run_rules::run_summary_draws(
            ctx.font, world, ctx.origin, ctx.scale,
        ));
    }
    if let Some(message) = refusal {
        // The notice's box covers the root's rows and party lines under it;
        // every host draws text after sprites, so those go first.
        if ctx.chrome.is_some() {
            ui::occlude_text_under_frames(
                &mut out.texts,
                &[ui::save_refusal_frame()],
                ctx.origin,
                ctx.scale,
            );
        }
        out.extend(save_refusal_draws(ctx, message));
    }
    let requested = field_menu_dispatch::pause_screen_requested(world, None);
    bob_pause_hands(out, (!requested).then_some(world))
}

/// The **save-refusal notice**: the messagebox that says a commit did not
/// happen (`SaveScreenFlow::refuse`). The sub-screen has closed by the time it
/// draws, which is why it rides over the menu root.
pub fn save_refusal_draws(ctx: &PauseMenuCtx<'_>, message: &str) -> PauseMenuDraws {
    PauseMenuDraws {
        sprites: ctx
            .chrome
            .map(|rects| ui::save_refusal_panel_draws_for(rects, ctx.origin, ctx.scale))
            .unwrap_or_default(),
        texts: ui::save_refusal_text_draws_for(ctx.font, message, ctx.origin, ctx.scale),
        ..Default::default()
    }
}

/// The draw lists for an active field-menu sub-session.
///
/// `world` is the scene behind the menu (`None` only on a host with no scene
/// up, where the screens that need the roster draw their stand-ins or
/// nothing); `equip_info` is the menu runtime's disc equipment table.
///
/// The Save sub-session draws nothing here: its screen is the **save-select**
/// surface, which a host also reaches from the boot Continue -> Load path and
/// composes through `save_select_overlay_draws` there.
pub fn field_menu_sub_draws(
    ctx: &PauseMenuCtx<'_>,
    sub: &FieldMenuSubsession,
    world: Option<&World>,
    equip_info: Option<&DiscEquipInfo>,
) -> PauseMenuDraws {
    let draws = match sub {
        FieldMenuSubsession::ListOrder(s) => list_order_draws(ctx, s),
        FieldMenuSubsession::Status(s) => status_draws(ctx, s),
        FieldMenuSubsession::Config(s) => options_draws(ctx, s),
        FieldMenuSubsession::Save(_) => PauseMenuDraws::default(),
        FieldMenuSubsession::Spells(s) => magic_draws(ctx, s, world),
        FieldMenuSubsession::Items(s) => items_draws(ctx, s, world),
        FieldMenuSubsession::Equip {
            session, char_slot, ..
        } => equip_draws(ctx, session, *char_slot, world, equip_info),
        FieldMenuSubsession::Arts(s) => match world {
            Some(w) => arts_editor_draws(ctx, s, w),
            None => PauseMenuDraws::default(),
        },
        FieldMenuSubsession::Journal { session, view } => journal_draws(ctx, session, view),
    };
    let bob = world.filter(|w| !field_menu_dispatch::pause_screen_requested(w, Some(sub)));
    // The slot browse's window slides out with its hand held: the candidate
    // list's phase 0 stores `0x1000` over the slot word (`0x801D9C14`'s
    // `DAT_801E46C0` store).
    let slots = match sub {
        FieldMenuSubsession::Equip { session, .. }
            if matches!(session.state(), EquipState::SlotPicker { .. })
                && !session.slot_cursor_hidden() =>
        {
            let mut left = draws.clone();
            left.without_second_pass();
            if let Some(h) = left.hands.last_mut() {
                h.mode = 0;
            }
            Some(left)
        }
        _ => None,
    };
    let mut draws = bob_pause_hands(draws, bob);
    let own_leaving = draws.leaving.take().map(|l| *l);
    draws.cancelled = draws.cancelled.map(|c| Box::new(bob_pause_hands(*c, None)));
    // The Status page and the Options row live in the word `DAT_801E46C0`,
    // which the root list's phase 0 stores `0x1000` over (`0x801D6B6C`): their
    // windows slide out on page 0, and on row 0 with the hand held. So does
    // the Items command window.
    let leaving = match sub {
        FieldMenuSubsession::Status(s) => {
            // A held word's pager triangles stand still.
            let mut left = status_page_draws(ctx, s, 0);
            for h in left.hands.iter_mut().filter(|h| h.kind != 0) {
                h.mode = 0;
            }
            Some(left)
        }
        FieldMenuSubsession::Config(s) if s.key_rebind().is_none() => {
            Some(options_view_draws(ctx, s, true))
        }
        FieldMenuSubsession::Items(s) if s.focus == ps::PauseItemsFocus::Command => {
            let list = ListView {
                live: false,
                ..field_menu_dispatch::items_list_view(world, s)
            };
            Some(items_list_draws(ctx, s, world, list, ItemsLeft::ForRoot))
        }
        // A pick holds the list's hand where it stands (`_DAT_8007BB94 = 2`),
        // and its window slides out for the target's.
        FieldMenuSubsession::Items(s) if s.focus == ps::PauseItemsFocus::List => {
            Some(with_list_hand_held(items_draws(ctx, s, world)))
        }
        FieldMenuSubsession::Spells(s)
            if matches!(s.phase(), SpellMenuPhase::SpellSelect { .. }) =>
        {
            Some(with_list_hand_held(magic_draws(ctx, s, world)))
        }
        FieldMenuSubsession::Equip { .. } => slots.or(own_leaving),
        _ => None,
    };
    draws.leaving = leaving.map(|l| Box::new(bob_pause_hands(l, None)));
    draws
}

/// `draws` with its list's hand - the last a list screen calls - in mode `0`.
fn with_list_hand_held(mut draws: PauseMenuDraws) -> PauseMenuDraws {
    if let Some(h) = draws.hands.iter_mut().rfind(|h| h.kind == 0) {
        h.mode = 0;
    }
    draws
}

/// The expansion pack's Journal (an engine extension), inside the generic
/// sub-window frame: one page of the [`JournalView`] the session opened on.
pub fn journal_draws(
    ctx: &PauseMenuCtx<'_>,
    session: &JournalSession,
    view: &JournalView,
) -> PauseMenuDraws {
    use legaia_engine_expansion::journal::JournalPage;
    use legaia_engine_expansion::quest::QuestStatus;
    struct Row {
        title: String,
        tag: String,
        done: bool,
        detail: String,
        objectives: Vec<(String, u32, u32)>,
        reward: String,
    }
    let rows: Vec<Row> = match session.page {
        JournalPage::Quests => view
            .quests
            .iter()
            .map(|q| Row {
                title: q.title.clone(),
                tag: match (q.status, q.completions) {
                    (QuestStatus::Active, _) => "Active".into(),
                    (QuestStatus::Completed, n) if n > 1 => format!("Done x{n}"),
                    (QuestStatus::Completed, _) => "Done".into(),
                },
                done: q.status == QuestStatus::Completed,
                detail: q.description.clone(),
                objectives: q
                    .objectives
                    .iter()
                    .map(|o| (o.text.clone(), o.progress, o.target))
                    .collect(),
                reward: q.rewards.clone(),
            })
            .collect(),
        JournalPage::Challenges => view
            .challenges
            .iter()
            .map(|c| Row {
                title: c.title.clone(),
                tag: match (c.armed, c.best) {
                    (true, _) => "Armed".into(),
                    (false, Some(best)) => format!("Best {best}"),
                    (false, None) => "Not cleared".into(),
                },
                done: c.best.is_some(),
                detail: if c.clears > 0 {
                    format!("{} (cleared {}x)", c.description, c.clears)
                } else {
                    c.description.clone()
                },
                objectives: Vec::new(),
                reward: String::new(),
            })
            .collect(),
        JournalPage::Cards => (view.has_cards)
            .then(|| Row {
                title: "Card menu".into(),
                tag: format!("{} owned", view.cards_owned),
                done: false,
                detail: format!(
                    "Binder, boosters, sell and deck. {} new, {} booster(s) unopened.",
                    view.cards_unseen, view.boosters
                ),
                objectives: Vec::new(),
                reward: String::new(),
            })
            .into_iter()
            .collect(),
        JournalPage::Travel => view
            .maps
            .iter()
            .map(|m| Row {
                title: m.name.clone(),
                tag: String::new(),
                done: false,
                detail: m.map_id.clone(),
                objectives: Vec::new(),
                reward: String::new(),
            })
            .collect(),
        JournalPage::Items if view.items.is_empty() && view.has_items => vec![Row {
            title: "Pack items".into(),
            tag: "none yet".into(),
            done: false,
            detail: "Items and gear from this pack's shops, bosses and quests.".into(),
            objectives: Vec::new(),
            reward: String::new(),
        }],
        JournalPage::Items => view
            .items
            .iter()
            .map(|i| Row {
                title: i.name.clone(),
                tag: if i.worn > 0 {
                    format!("x{} E{}", i.held, i.worn)
                } else {
                    format!("x{}", i.held)
                },
                done: i.worn > 0,
                detail: format!("{}. {}", i.kind, i.description),
                objectives: Vec::new(),
                reward: String::new(),
            })
            .collect(),
        JournalPage::Arts => view
            .arts
            .iter()
            .map(|a| Row {
                title: a.title.clone(),
                tag: a.tag.clone(),
                done: a.spell,
                detail: a.detail.clone(),
                objectives: Vec::new(),
                reward: String::new(),
            })
            .collect(),
    };
    let objectives: Vec<Vec<ui::JournalObjectiveView<'_>>> = rows
        .iter()
        .map(|r| {
            r.objectives
                .iter()
                .map(|(text, progress, target)| ui::JournalObjectiveView {
                    text,
                    progress: *progress,
                    target: *target,
                })
                .collect()
        })
        .collect();
    let row_views: Vec<ui::JournalRowView<'_>> = rows
        .iter()
        .zip(&objectives)
        .map(|(r, o)| ui::JournalRowView {
            title: &r.title,
            tag: &r.tag,
            done: r.done,
            detail: &r.detail,
            objectives: o,
            reward: &r.reward,
        })
        .collect();
    let tabs: Vec<&str> = JournalPage::ALL.iter().map(|p| p.label()).collect();
    let heading = format!("JOURNAL - {} {}", view.pack_name, view.pack_version);
    let (empty, footer) = match session.page {
        JournalPage::Quests => (
            "No quest has started yet.",
            "Left/Right: page   Circle: back",
        ),
        JournalPage::Challenges => (
            "This pack has no challenges.",
            "Cross: arm for the next battle   Circle: back",
        ),
        JournalPage::Cards => (
            "This pack has no trading cards.",
            "Cross: open the card menu   Circle: back",
        ),
        JournalPage::Travel if view.maps_total == 0 => {
            ("This pack has no maps.", "Left/Right: page   Circle: back")
        }
        JournalPage::Travel if view.maps.is_empty() => (
            "Maps you visit are listed here to travel back to.",
            "Left/Right: page   Circle: back",
        ),
        JournalPage::Travel => ("", "Cross: travel there   Circle: back"),
        JournalPage::Items => (
            "This pack has no items.",
            "Cross: open the item screen   Circle: back",
        ),
        JournalPage::Arts if view.has_arts => (
            "No pack art or spell is known yet.",
            "Left/Right: page   Circle: back",
        ),
        JournalPage::Arts => (
            "This pack has no arts or spells.",
            "Left/Right: page   Circle: back",
        ),
    };
    let args = ui::JournalDrawArgs {
        heading: &heading,
        tabs: &tabs,
        tab: JournalPage::ALL
            .iter()
            .position(|p| *p == session.page)
            .unwrap_or(0),
        cards_unseen: view.cards_unseen,
        rows: &row_views,
        cursor: session.cursor,
        empty,
        footer,
    };
    let draws = ui::journal_draws_for(ctx.font, &args, ui::JOURNAL_PEN);
    pause_screen_draws(ctx, PauseScreen::Generic(GenericContent::Prebuilt(draws)))
}

/// The root list's hint line while an expansion pack is active: Select
/// opens the Journal (whose Cards page opens the card menu when the pack has
/// cards). Stage pixels, under the money / play-time box.
pub fn journal_hint_draws(ctx: &PauseMenuCtx<'_>, cards: bool) -> Vec<ui::TextDraw> {
    let hint = if cards {
        "Select: Journal / Cards"
    } else {
        "Select: Journal"
    };
    let mut texts = ui::text_draws_for(
        &ctx.font
            .layout_ascii(&legaia_engine_ui::prompt_words::prompt_words(hint)),
        JOURNAL_HINT_PEN,
        [0.8, 0.8, 0.8, 1.0],
    );
    ui::scale_stage_text_draws(&mut texts, ctx.origin, ctx.scale);
    texts
}

/// Where [`journal_hint_draws`] writes, in stage pixels.
pub const JOURNAL_HINT_PEN: (i32, i32) = (24, 212);

/// The record screen's list page, opened over the Magic screen's spell rows
/// (Square).
pub fn list_order_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &legaia_engine_menus::list_order::ListOrderSession,
) -> PauseMenuDraws {
    let rows: Vec<ui::ListOrderRowView<'_>> = s
        .rows()
        .iter()
        .enumerate()
        .map(|(i, r)| ui::ListOrderRowView {
            label: r.label.as_str(),
            latched: s.latched() == Some(i),
        })
        .collect();
    pause_screen_draws(
        ctx,
        PauseScreen::Generic(GenericContent::ListOrder(ui::ListOrderDrawArgs {
            title: LIST_ORDER_TITLE,
            rows: &rows,
            cursor: s.cursor(),
            scroll_top: s.scroll_top(),
            page_rows: legaia_engine_menus::list_order::LIST_ORDER_PAGE_ROWS,
            reorderable: s.reorderable(),
        })),
    )
}

/// Status sub-screen: the main panel + the three satellite windows + the
/// Status tab, with the LV/HP/MP + AP-gauge + element icon sprites.
pub fn status_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &legaia_engine_menus::status_screen::StatusScreenSession,
) -> PauseMenuDraws {
    status_page_draws(ctx, s, s.page())
}

fn status_page_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &legaia_engine_menus::status_screen::StatusScreenSession,
    page: u8,
) -> PauseMenuDraws {
    let Some(snap) = s.current() else {
        return PauseMenuDraws::default();
    };
    // The stat cells are the overlay pool's (`0x801CE9A0..`, bare 4-byte
    // cells in ATK / UDF / LDF / SPD / INT / AGL order).
    const STAT_CELLS: [MenuLabel; 6] = [
        MenuLabel::Atk,
        MenuLabel::Udf,
        MenuLabel::Ldf,
        MenuLabel::Spd,
        MenuLabel::Int,
        MenuLabel::Agl,
    ];
    let stat_rows: Vec<ui::StatusStatRow<'_>> = snap
        .stats
        .iter()
        .zip(snap.stat_labels.iter())
        .enumerate()
        .map(|(i, ((live, growth), l))| ui::StatusStatRow {
            label: match STAT_CELLS.get(i) {
                Some(&cell) => ctx.label(cell, l),
                None => l,
            },
            value: *live as u32,
            growth: *growth as u32,
        })
        .collect();
    let equip_rows: Vec<(&str, &str)> = snap
        .equip
        .iter()
        .map(|e| (e.label, e.item_name.as_str()))
        .collect();
    let seru_name = match snap.slot {
        0 => ctx.label(MenuLabel::Meta, "Meta"),
        1 => ctx.label(MenuLabel::Terra, "Terra"),
        _ => ctx.label(MenuLabel::Ozma, "Ozma"),
    };
    let seru = snap.seru_level.map(|level| (seru_name, level));
    let list = s.list().map(|l| ui::StatusListView {
        cursor: l.cursor(),
        scroll: l.scroll_top(),
        latched: l.latched(),
    });
    let skills: Vec<ui::StatusSkillRowView<'_>> = snap
        .skills
        .iter()
        .map(|r| ui::StatusSkillRowView {
            item_name: &r.item_name,
            effect_name: &r.effect_name,
            description: &r.description,
        })
        .collect();
    let spells: Vec<ui::StatusSpellRowView<'_>> = snap
        .spells
        .iter()
        .map(|r| ui::StatusSpellRowView {
            name: &r.name,
            icon: r.icon,
            level: r.level,
            mp_cost: r.mp_cost,
            description: &r.description,
        })
        .collect();
    let moves: Vec<ui::StatusMoveRowView<'_>> = snap
        .moves
        .iter()
        .map(|r| ui::StatusMoveRowView {
            name_bytes: &r.name_bytes,
            ap: r.ap,
            glyphs: &r.glyphs,
            description: &r.description,
        })
        .collect();
    let panel = ui::StatusPanelView {
        seru,
        page,
        skills: &skills,
        spells: &spells,
        moves: &moves,
        list,
        scroll: 0,
        name: &snap.name,
        level: snap.level,
        xp: snap.xp,
        xp_to_next: snap.xp_to_next,
        hp: snap.hp,
        hp_max: snap.hp_max,

        hp_base: snap.hp_base,
        mp: snap.mp,
        mp_max: snap.mp_max,

        mp_base: snap.mp_base,
        ap: snap.ap,
        ap_max: snap.ap_max,
        stat_rows: &stat_rows,
        equip_rows: &equip_rows,
        status: snap.status_flags,
    };
    let names: Vec<&str> = s.snapshots().iter().map(|m| m.name.as_str()).collect();
    let satellite = ui::StatusSatelliteView {
        party_names: &names,
        cursor: s.cursor() as usize,
        name: &snap.name,
        level: snap.level,
        page,
        seru,
    };
    let window_row = |row: usize, scroll: usize| {
        (row >= scroll && row < scroll + legaia_engine_menus::list_order::LIST_ORDER_PAGE_ROWS)
            .then(|| row - scroll)
    };
    let icon_page = ui::StatusIconPage {
        page,
        seru: seru.is_some(),
        equip_rows: snap.equip.len(),
        skills: snap.skills.len(),
        hand_row: list.and_then(|l| window_row(l.cursor, l.scroll)),
        latched_row: list.and_then(|l| l.latched.and_then(|r| window_row(r, l.scroll))),
        stacked: ctx.rects.table().is_some_and(|t| t.labels.status_stacked()),
    };
    pause_screen_draws(
        ctx,
        PauseScreen::Status(StatusScreenView {
            panel: &panel,
            icon_page,
            satellite: &satellite,
            ap: snap.ap as u16,
            // ATR icon by roster character id (slot) of the highlighted
            // member; the icon set is Vahn / Noa / Gala in character order.
            atr_char: snap.slot as usize,
        }),
    )
}

/// The options value popup's per-open content rect: x / w off window 47's
/// descriptor, y / h stamped from the hovered row of the main window. While
/// the popup is on the window list it stands where the walker has it.
pub fn options_popup_rect(
    ctx: &PauseMenuCtx<'_>,
    popup: &legaia_engine_menus::options::OptionsPopup,
) -> (i32, i32, i32, i32) {
    use legaia_game_tables::menu_windows::window_ids;
    let (px, _, pw, _) = ctx.rects.home_rect(window_ids::OPTIONS_POPUP);
    let (_, sy, _, _) = ctx.rects.home_rect(window_ids::OPTIONS_MAIN);
    let (hx, hy, w, h) = legaia_engine_menus::options::options_popup_content_rect(
        sy,
        px,
        pw,
        popup.row,
        popup.choices.len(),
    );
    let (x, y) = ctx
        .rects
        .live_origin(window_ids::OPTIONS_POPUP)
        .unwrap_or((hx, hy));
    (x, y, w, h)
}

/// The Options screen's row / value text off the menu overlay's pool
/// (`FUN_801DCEF0` and the popup `FUN_801D2B44` draw these VAs, the rows and
/// values carrying no `@`), keyed by the engine's own name for the setting,
/// which stands in without the overlay. A name with no pool cell keeps the
/// engine's text - the Battle Command's second value, whose retail form is
/// the controller-button escape `0xCE 0x00` before " button", is one.
fn options_pool_text<'s>(ctx: &PauseMenuCtx<'s>, fallback: &'s str) -> &'s str {
    let label = match fallback {
        "Battle Camera" => MenuLabel::BattleCamera,
        "Battle Select Attack" => MenuLabel::BattleSelectAttack,
        "Battle Command" => MenuLabel::BattleCommand,
        "Field Move" => MenuLabel::FieldMove,
        "Field HP Display" => MenuLabel::FieldHpDisplay,
        "Sound" => MenuLabel::Sound,
        "Dual Shock" => MenuLabel::DualShock,
        "  Battles" => MenuLabel::Battles,
        "  Events" => MenuLabel::Events,
        "  Encounters" => MenuLabel::Encounters,
        "Close" => MenuLabel::Close,
        "Normal" => MenuLabel::Normal,
        "Far" => MenuLabel::Far,
        "Select" => MenuLabel::SelectMode,
        "Automatic" => MenuLabel::Automatic,
        "Command" => MenuLabel::CommandMode,
        "Directional Buttons" => MenuLabel::DirectionalButtons,
        "Walk" => MenuLabel::Walk,
        "Run" => MenuLabel::Run,
        "Immediate" => MenuLabel::Immediate,
        "Gradual" => MenuLabel::Gradual,
        "Display Off" => MenuLabel::DisplayOff,
        "Stereo" => MenuLabel::Stereo,
        "Monaural" => MenuLabel::Monaural,
        "Vibration On" => MenuLabel::VibrationOn,
        "Vibration Off" => MenuLabel::VibrationOff,
        _ => return fallback,
    };
    ctx.label(label, fallback)
}

/// Options sub-screen: the settings rows + value popup + the hand cursor, with
/// the options window frame + tab. The screen's model is the engine's
/// (`OptionsSession::screen_model`); this only borrows it into the renderer's
/// views and places the popup.
pub fn options_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &legaia_engine_menus::options::OptionsSession,
) -> PauseMenuDraws {
    options_view_draws(ctx, s, false)
}

fn options_view_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &legaia_engine_menus::options::OptionsSession,
    leaving: bool,
) -> PauseMenuDraws {
    let mut m = s.screen_model();
    if leaving {
        (m.cursor, m.row_y_off, m.popup) = (0, 0, None);
    }
    let window = legaia_game_tables::menu_windows::window_ids::OPTIONS_POPUP;
    let left = !leaving && m.popup.is_none() && ctx.rects.live_origin(window).is_some();
    if left {
        m.popup = s.left_popup().cloned();
    }
    let row_views: Vec<ui::OptionsRowView<'_>> = m
        .rows
        .iter()
        .map(|r| ui::OptionsRowView {
            label: options_pool_text(ctx, r.label),
            value: r.value.map(|v| options_pool_text(ctx, v)),
            teal: r.teal,
            advance: r.advance,
        })
        .collect();
    let popup_choices: Vec<&str> = m
        .popup
        .as_ref()
        .map(|p| {
            p.choices
                .iter()
                .map(|c| options_pool_text(ctx, c))
                .collect()
        })
        .unwrap_or_default();
    let popup = m.popup.map(|p| ui::OptionsPopupDraw {
        rect: options_popup_rect(ctx, &p),
        choices: &popup_choices,
        cursor: p.cursor,
        left,
    });
    let rebind_pairs: Vec<(&str, &str, &str)> = m
        .rebind
        .iter()
        .flat_map(|k| k.rows.iter())
        .map(|(b, k, p)| (b.as_str(), k.as_str(), p.as_str()))
        .collect();
    let rebind = m.rebind.as_ref().map(|k| KeyRebindView {
        rows: &rebind_pairs,
        cursor: k.cursor,
        awaiting: k.awaiting,
    });
    pause_screen_draws(
        ctx,
        PauseScreen::Options(OptionsScreenView {
            rows: &row_views,
            cursor: m.cursor,
            popup,
            row_y_off: m.row_y_off,
            rebind,
            leaving,
        }),
    )
}

/// The retail **Magic** screen: caster window (id 19), spell-list page (id
/// 18), spell info window (id 20) and the "Magic" title tab (id 1), fed from
/// the engine-core view model. During target-select the generic overlay
/// stands in (the retail target-pick window layout is unpinned).
pub fn magic_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &SpellMenuSession,
    world: Option<&World>,
) -> PauseMenuDraws {
    let list = field_menu_dispatch::spells_list_view(world, s);
    let mut out = magic_list_draws(ctx, s, world, list);
    match s.phase() {
        // A cancel parks the list (`_DAT_8007BB94 = 4` in `FUN_801D9110`'s
        // state-`3` arm).
        SpellMenuPhase::SpellSelect { .. } => {
            let parked = ListView {
                live: false,
                ..list
            };
            out.cancelled = Some(Box::new(magic_list_draws(ctx, s, world, parked)));
        }
        SpellMenuPhase::CharSelect { .. } => out.list_parent = true,
        _ => {}
    }
    out
}

fn magic_list_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &SpellMenuSession,
    world: Option<&World>,
    list: ListView,
) -> PauseMenuDraws {
    // A widened list window (a widescreen layout with room) shows the
    // kernel's pages side by side; one column is retail's page.
    let cols = ctx.rects.list_columns();
    let mut model = ps::magic_screen_model_staged(
        s,
        world.and_then(|w| w.menu.text.as_ref()),
        ps::LIST_PAGE_ROWS * usize::from(cols),
        list.staged,
    );
    // A parked list draws its rows white (mode `4`).
    if !list.live {
        model
            .page_row_inks
            .fill(legaia_engine_menus::menu_list_rows::LIST_INK_NORMAL);
    }
    let panel = model
        .target_select
        .then(|| {
            world.map(|w| {
                legaia_engine_world_views::pause_screens::spell_target_panel_view_model(s, w)
            })
        })
        .flatten()
        .filter(|m| !m.members.is_empty());
    if !model.target_select || panel.is_some() {
        let casters: Vec<ui::PauseMagicCaster<'_>> = model
            .casters
            .iter()
            .map(|(name, level, mp, mp_max)| ui::PauseMagicCaster {
                name,
                level: *level as u16,
                mp: *mp,
                mp_max: *mp_max,
            })
            .collect();
        let rows: Vec<ui::PauseMagicRow<'_>> = model
            .page_rows
            .iter()
            .enumerate()
            .map(|(i, (name, ra_seru, icon))| ui::PauseMagicRow {
                name,
                ra_seru: *ra_seru,
                icon: *icon,
                ink: model.page_row_inks.get(i).copied(),
            })
            .collect();
        let info = model.info.as_ref().map(|i| ui::PauseMagicInfo {
            name: &i.name,
            icon: i.icon,
            ra_seru: i.ra_seru,
            level: i.level,
            desc: &i.desc,
            mp_cost: i.mp_cost,
        });
        let view = ui::PauseMagicView {
            arrows_blink: list_arrows_blink(world),
            list_live: list.live,
            casters: &casters,
            // Window 14 takes the list's place under a target flow.
            rows: if panel.is_some() { &[] } else { &rows },
            page: if panel.is_some() { 0 } else { model.page },
            pages: if panel.is_some() { 0 } else { model.pages },
            phase: if model.focus_list {
                ui::PauseMagicPhase::List
            } else {
                ui::PauseMagicPhase::Caster
            },
            caster_cursor: model.caster_cursor,
            list_cursor: model.list_cursor_on_page,
            columns: cols,
            info,
            // LV / MP tags + hand cursor come from the UI-icon atlas when it
            // is resident.
            label_icons: ctx.chrome_present(),
            text_cursor: !ctx.chrome_present(),
        };
        if let Some(panel) = panel.as_ref() {
            // Both target flows draw window 14 in the list's place, with the
            // caster and info windows behind (`menu_magic_target_kor_retail`,
            // `menu_magic_group_kor_retail`).
            let members = target_panel_members(panel);
            let panel_view = ui::TargetPanelView {
                members: &members,
                mode: ui::TargetPanelMode::from_preview_word(panel.mode),
                cursor: target_panel_cursor(panel),
                label_icons: ctx.chrome_present(),
                text_cursor: !ctx.chrome_present(),
            };
            return pause_screen_draws(
                ctx,
                PauseScreen::MagicTarget {
                    panel: &panel_view,
                    magic: &view,
                    casters: model.casters.len(),
                },
            );
        }
        return pause_screen_draws(
            ctx,
            PauseScreen::Magic(MagicScreenView {
                view: &view,
                casters: model.casters.len(),
            }),
        );
    }
    // Generic spell-menu overlay - no roster to fill the panel with.
    let names: Vec<&str> = s.party().iter().map(|c| c.name.as_str()).collect();
    let hp: Vec<(u16, u16)> = s.party().iter().map(|c| (c.hp, c.hp)).collect();
    let mp: Vec<(u16, u16)> = s.party().iter().map(|c| (c.mp, c.mp)).collect();
    let spell_rows = s.current_spell_rows();
    let spell_views: Vec<ui::SpellRowView<'_>> = spell_rows
        .iter()
        .map(|sr| ui::SpellRowView {
            name: sr.name.as_str(),
            mp_cost: sr.mp_cost,
            admissible: sr.admissible,
        })
        .collect();
    let target_views: Vec<ui::SpellTargetView<'_>> = s
        .targets()
        .iter()
        .map(|t| ui::SpellTargetView {
            name: t.name.as_str(),
            hp: t.hp,
            hp_max: t.hp_max,
            alive: t.alive(),
        })
        .collect();
    let (selected_caster, selected_spell, phase, cursor) = match s.phase() {
        SpellMenuPhase::CharSelect { cursor } => (None, None, 0u8, *cursor),
        SpellMenuPhase::SpellSelect { caster, cursor } => (Some(*caster), None, 1u8, *cursor),
        SpellMenuPhase::TargetSelect {
            caster,
            spell_id,
            cursor,
        } => (Some(*caster), Some(*spell_id), 2u8, *cursor),
        // Retail sub-screen `0x10`, the no-pick group flow: it draws no
        // target rows at all, so the screen is the spell list with the
        // confirmed spell staged in the info window - phase `1`, not `2`.
        SpellMenuPhase::GroupConfirm {
            caster,
            spell_id,
            cursor,
        } => (Some(*caster), Some(*spell_id), 1u8, *cursor),
        SpellMenuPhase::Done(_) => return PauseMenuDraws::default(),
    };
    let args = ui::SpellMenuDrawArgs {
        party_names: &names,
        party_hp: &hp,
        party_mp: &mp,
        selected_caster,
        spells: &spell_views,
        selected_spell,
        targets: &target_views,
        selected_target: None,
        cursor,
        phase,
    };
    pause_screen_draws(ctx, PauseScreen::Generic(GenericContent::SpellMenu(args)))
}

/// Map the engine-core window-14 target-panel model onto the engine-ui rows.
pub fn target_panel_members(model: &ps::TargetPanelModel) -> Vec<ui::TargetPanelMember<'_>> {
    model
        .members
        .iter()
        .map(|m| ui::TargetPanelMember {
            name: m.name.as_str(),
            level: m.level,
            hp: m.hp,
            mp: m.mp,
            hp_max: m.hp_max,
            mp_max: m.mp_max,
            base_hp_max: m.base_hp_max,
            base_mp_max: m.base_mp_max,
            stat_eff: m.stat_eff,
            stat_base: m.stat_base,
            status: m.status,
        })
        .collect()
}

/// Hand-cursor decode of the target panel, shared by its text + sprite
/// builders: all-party picks put the hand on every row (retail cursor bit
/// `0x2000`), otherwise it sits on one row.
pub fn target_panel_cursor(model: &ps::TargetPanelModel) -> ui::TargetPanelCursor {
    if model.all_targets {
        ui::TargetPanelCursor::All { pressed: false }
    } else {
        ui::TargetPanelCursor::Single {
            row: model.cursor_row,
            pressed: false,
        }
    }
}

/// The retail **Items** screen: command window (id 13), item-list page (id
/// 15), item info window (id 17, plus its extra widget box) and the "Items"
/// title tab (id 0). During target-select retail swaps the item list for
/// window 14, the party target panel (`FUN_801D0520`); the generic inventory
/// overlay only stands in when that panel has no roster to draw.
pub fn items_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &ps::PauseItemsSession,
    world: Option<&World>,
) -> PauseMenuDraws {
    let list = field_menu_dispatch::items_list_view(world, s);
    let mut out = items_list_draws(ctx, s, world, list, ItemsLeft::No);
    let still = ListView {
        live: false,
        ..list
    };
    // The two handlers store different states over a cancel: the Use list
    // stands still (`_DAT_8007BB94 = 0`, `FUN_801D7E50`), the Throw Out list
    // is parked (`4`, `FUN_801D8734`).
    let parked = match s.focus {
        ps::PauseItemsFocus::List if !s.target_select() => Some(ItemsLeft::No),
        ps::PauseItemsFocus::ThrowOutList => Some(ItemsLeft::Parked),
        _ => None,
    };
    out.cancelled = parked.map(|parked| Box::new(items_list_draws(ctx, s, world, still, parked)));
    out.list_parent = s.focus == ps::PauseItemsFocus::Command;
    out
}

/// How a press that leaves the Items screen changes what it draws.
#[derive(Clone, Copy, PartialEq, Eq)]
enum ItemsLeft {
    No,
    /// The list is parked: white rows and no hand.
    Parked,
    /// The root list is back: the command word reads row 0.
    ForRoot,
}

/// [`items_draws`] with its list in the state `list`.
fn items_list_draws(
    ctx: &PauseMenuCtx<'_>,
    s: &ps::PauseItemsSession,
    world: Option<&World>,
    list: ListView,
    left: ItemsLeft,
) -> PauseMenuDraws {
    let cols = ctx.rects.list_columns();
    let mut model =
        ps::items_screen_model_staged(s, ps::LIST_PAGE_ROWS * usize::from(cols), list.staged);
    if left == ItemsLeft::ForRoot {
        model.command_cursor = 0;
    }
    if left == ItemsLeft::Parked {
        model
            .page_row_inks
            .fill(legaia_engine_menus::menu_list_rows::LIST_INK_NORMAL);
        model.focus_list = false;
    }
    if model.target_select {
        if let Some(panel) = world
            .and_then(|w| legaia_engine_world_views::pause_screens::target_panel_view_model(s, w))
            .filter(|m| !m.members.is_empty())
        {
            let members = target_panel_members(&panel);
            let view = ui::TargetPanelView {
                members: &members,
                mode: ui::TargetPanelMode::from_preview_word(panel.mode),
                cursor: target_panel_cursor(&panel),
                // The LV / HP / MP tags come from the UI atlas whenever the
                // sprite pass runs; without it the ASCII stand-ins carry the
                // layout.
                label_icons: ctx.chrome_present(),
                text_cursor: !ctx.chrome_present(),
            };
            // The command window and the info window stay up behind it; only
            // the list leaves (`menu_items_target_kor_retail`).
            let stats = item_detail_stats(model.info.as_ref().and_then(|i| i.detail.as_ref()));
            let info = model.info.as_ref().map(|i| ui::PauseItemInfo {
                name: &i.name,
                count: i.count,
                desc: &i.desc,
                passive: i.passive.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
                detail: i.detail.as_ref().map(|d| ui::PauseItemDetail {
                    text: &d.text,
                    stats: &stats,
                }),
                scope: i.scope_icon,
            });
            let items = ui::PauseItemsView {
                arrows_blink: false,
                list_live: true,
                rows: &[],
                page: 0,
                pages: 0,
                phase: ui::PauseItemsPhase::Command,
                command_cursor: model.command_cursor,
                list_cursor: 0,
                columns: 1,
                bag_empty: false,
                info,
                text_cursor: !ctx.chrome_present(),
            };
            return pause_screen_draws(
                ctx,
                PauseScreen::ItemsTarget {
                    panel: &view,
                    items: &items,
                },
            );
        }
        return pause_screen_draws(
            ctx,
            PauseScreen::Generic(GenericContent::Prebuilt(
                crate::inventory_use_session_draws(ctx.font, &s.inner),
            )),
        );
    }
    let rows: Vec<ui::PauseItemsRow<'_>> = model
        .page_rows
        .iter()
        .enumerate()
        .map(|(i, (name, count))| ui::PauseItemsRow {
            name,
            count: model.show_counts.then_some(*count),
            ink: model.page_row_inks.get(i).copied(),
        })
        .collect();
    // Window 17's panel prints the description through the item-detail
    // printer `FUN_800337B0` (`jal` at `0x801D0FB8`): equipment gets its slot
    // template and stat line there, as on the Equip screen's window 24.
    let stats = item_detail_stats(model.info.as_ref().and_then(|i| i.detail.as_ref()));
    let info = model.info.as_ref().map(|i| ui::PauseItemInfo {
        name: &i.name,
        count: i.count,
        desc: &i.desc,
        passive: i.passive.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
        detail: i.detail.as_ref().map(|d| ui::PauseItemDetail {
            text: &d.text,
            stats: &stats,
        }),
        scope: i.scope_icon,
    });
    let view = ui::PauseItemsView {
        arrows_blink: list_arrows_blink(world),
        list_live: list.live,
        rows: &rows,
        page: model.page,
        pages: model.pages,
        phase: if model.focus_list {
            ui::PauseItemsPhase::List
        } else {
            ui::PauseItemsPhase::Command
        },
        command_cursor: model.command_cursor,
        list_cursor: model.list_cursor_on_page,
        columns: cols,
        bag_empty: model.bag_empty,
        info,
        text_cursor: !ctx.chrome_present(),
    };
    // The window's labels are the menu overlay's own (`FUN_801D1B20` loads
    // them out of its pool); none drawn without the overlay installed.
    let throw_labels = world.map(|w| &w.menu.throw_confirm_labels);
    let throw = model
        .throw_confirm
        .as_ref()
        .map(|c| ui::PauseThrowConfirmView {
            name: &c.name,
            count: c.count,
            cursor: c.cursor,
            text_cursor: !ctx.chrome_present(),
            prompt: throw_labels.map_or(["", ""], |l| [l.prompt[0].as_str(), l.prompt[1].as_str()]),
            choices: throw_labels
                .map_or(["", ""], |l| [l.choices[0].as_str(), l.choices[1].as_str()]),
        });
    // The routes' own prompt lines, out of the menu overlay's string pool
    // (`FUN_801D1DAC` / `FUN_801D1F10`), with the Incense line's `0xC2`
    // item-name token spliced from the disc item table. Without the
    // overlay installed the window draws no prompt text, but keeps the
    // route's row count (one line for window 10, two for window 12), which
    // is what places the window and its Yes / No rows.
    let special_owned: Vec<String> = match model.special_confirm.as_ref() {
        Some(sc) => {
            let mut lines = world
                .map(|w| {
                    w.menu.use_route_prompts.lines(sc.route, |token, op| {
                        matches!(token, 0xC2 | 0xC4)
                            .then(|| field_menu_dispatch::item_display_text(w, op).name)
                    })
                })
                .unwrap_or_default();
            let rows = if matches!(sc.route, ps::UseRoute::Incense) {
                2
            } else {
                1
            };
            lines.resize(rows, String::new());
            lines
        }
        None => Vec::new(),
    };
    let special_lines: Vec<&str> = special_owned.iter().map(String::as_str).collect();
    pause_screen_draws(
        ctx,
        PauseScreen::Items(ItemsScreenView {
            view: &view,
            // The shared info panel's Point Card arm: retail branches on the
            // staged id being `0xFE` and prints the live bank instead of the
            // passive lines (`FUN_801D0F1C` at `0x801d0fd0`).
            point_card: model
                .info
                .as_ref()
                .filter(|i| i.is_point_card)
                .map(|_| world.map_or(0, |w| w.minigames.point_card.max(0) as u32)),
            throw_confirm: throw.as_ref(),
            // The destination list's open script `0x801E4CC4` closes the tab
            // (`menu_door_wind_map03_retail`).
            hide_tab: s
                .special_use()
                .is_some_and(|sp| sp.phase == ps::SpecialUsePhase::PickDestination),
            special_confirm: model.special_confirm.as_ref().map(|sc| SpecialConfirmView {
                lines: &special_lines,
                cursor: sc.cursor,
            }),
        }),
    )
}

/// The equip screen in the retail multi-window layout: party window (id 21),
/// item-list window (id 23), main window (id 22) and the "Equip" tab (id 2),
/// plus the slot pictogram column and hand cursors. The projection - slot
/// labels, the candidate list, the stat compare against
/// `compute_battle_stats` - is the shared `engine-menus` model.
pub fn equip_draws(
    ctx: &PauseMenuCtx<'_>,
    session: &legaia_engine_menus::equip_session::EquipSession,
    char_slot: u8,
    world: Option<&World>,
    equip_info: Option<&DiscEquipInfo>,
) -> PauseMenuDraws {
    let names = world.map(|w| w.party.roster_names()).unwrap_or_default();
    // Item ids resolve through the world's own disc text tables, the same
    // resolver the Items screen's rows use - without it the screen spells
    // every candidate as a raw id.
    let text = |id: u8| {
        world
            .map(|w| field_menu_dispatch::item_display_text(w, id))
            .unwrap_or_default()
    };
    // Window 25's panel needs what the session does not carry: the record
    // (HP / MP maxima) and the two disc tables the compare category is looked
    // up in.
    let record = world.and_then(|w| w.party.roster.members.get(char_slot as usize));
    let compare = record.map(|r| ps::EquipCompareCtx {
        record: r,
        equip_info,
        item_effects: world.and_then(|w| w.tables.item_effects.as_ref()),
        passives: world.map(|w| &w.tables.accessory_passives),
    });
    let list = field_menu_dispatch::equip_list_view(world, session);
    let mut model = ps::equip_screen_model_staged(
        session,
        char_slot,
        &names,
        &world.map(|w| w.present_party_list()).unwrap_or_default(),
        Some(&text),
        compare,
        list.staged,
    );
    // The slot browse draws the worn item and the Best Equipment preview once
    // its windows have come to rest.
    if !list.live && model.phase == ps::EquipScreenPhase::SlotPicker {
        model.browse_info = None;
        model.stat_compare.clear();
        model.best_changes.clear();
    }
    // A slot an expansion pack's gear fills reads empty on the record (its
    // byte stays `0`); the row names the pack item instead.
    if let Some(w) = world {
        let order = legaia_engine_menus::equip_session::browse_slot_order(session.goods_slots());
        for (row, &slot) in model.slot_items.iter_mut().zip(order.iter()) {
            if row.is_empty() {
                let index = legaia_engine_menus::equip_session::record_byte_for_engine_slot(
                    slot, char_slot,
                );
                if let Some(n) = w.pack_worn_item_name(char_slot, index as u8) {
                    *row = n;
                }
            }
        }
    }
    let stats = item_detail_stats(model.info.as_ref().and_then(|i| i.detail.as_ref()));
    let browse_stats =
        item_detail_stats(model.browse_info.as_ref().and_then(|i| i.detail.as_ref()));
    let mut input = equip_compose_input(&model, !ctx.chrome_present());
    input.arrows_blink = list_arrows_blink(world);
    input.list_live = list.live;
    if let (Some(info), Some(d)) = (
        input.browse_info.as_mut(),
        model.browse_info.as_ref().and_then(|i| i.detail.as_ref()),
    ) {
        info.detail = Some(ui::PauseItemDetail {
            text: &d.text,
            stats: &browse_stats,
        });
    }
    if let (Some(info), Some(d)) = (
        input.info.as_mut(),
        model.info.as_ref().and_then(|i| i.detail.as_ref()),
    ) {
        info.detail = Some(ui::PauseItemDetail {
            text: &d.text,
            stats: &stats,
        });
    }
    let mut out = equip_screen_compose(ctx, &input);
    if model.phase == ps::EquipScreenPhase::SlotPicker {
        out.list_parent = true;
        if session.slot_cursor_hidden() {
            // Left for the root list, whose phase 0 stores `0x1000` over the
            // slot word too: the rows slide out with a held hand on row 0.
            input.slot_cursor = Some(0x1000);
            let mut left = equip_screen_compose(ctx, &input);
            // The party list's own hand goes on as it was.
            if let (Some(l), Some(o)) = (left.hands.first_mut(), out.hands.first()) {
                l.mode = o.mode;
            }
            out.leaving = Some(Box::new(left));
        } else {
            // The slot browse's cancel arm empties the item list ahead of the
            // window walk (`DAT_801E48A8 = 0` in `FUN_801D99F0`), and the
            // frame that requests another screen has no second pass.
            input.candidate_names = &[];
            input.candidate_icons = &[];
            let mut left = equip_screen_compose(ctx, &input);
            left.without_second_pass();
            out.cancelled = Some(Box::new(left));
        }
    } else {
        // Both a cancel and a pick park the candidate list
        // (`_DAT_8007BB94 = 4` in `FUN_801D9C14`): white rows, no hand.
        input.list_live = false;
        out.cancelled = Some(Box::new(equip_screen_compose(ctx, &input)));
    }
    out
}

/// The detail printer's stat line as the info panel draws it.
fn item_detail_stats(detail: Option<&ps::ItemDetailText>) -> Vec<ui::PauseDetailStat> {
    detail.map_or_else(Vec::new, |d| {
        d.stats
            .iter()
            .map(|(label, label_dx, value_dx, value)| ui::PauseDetailStat {
                label: label.clone(),
                label_dx: *label_dx,
                value_dx: *value_dx,
                value: *value,
            })
            .collect()
    })
}

/// The atlas cell of the page mark a held notice (window 7 when `spell`, 8
/// when `art`) draws this frame
/// ([`ui::pause_menu::add_notice_sprites`]).
pub fn notice_mark_cell(
    world: &World,
    rects: &ui::pause_menu::MenuRects,
    spell: bool,
    art: bool,
) -> (u32, u32, u32, u32) {
    let frame = ui::pause_menu::held_notice(spell, art).map_or(0, |id| {
        let (x, y) = ui::pause_menu::notice_mark_pos(rects, id);
        world.pause_page_mark(x, y)
    });
    page_mark_cell(frame)
}

/// The atlas cell of the page mark's `frame`.
pub fn page_mark_cell(frame: u8) -> (u32, u32, u32, u32) {
    legaia_engine_menus::save_menu_atlas::ATLAS_RECT_ADVANCE_ICON[usize::from(frame) & 1]
}

/// Add this frame's idle bob to the hands a pause screen drew. Every hand in
/// the menu overlay is kind `0` of the cursor primitive `FUN_8002B994`
/// (`clear a0` ahead of each call in PROT 0899), the Status pager's
/// triangles kinds `2` / `3`, and the screen marked each with the mode its
/// call passes (`PauseMenuDraws::hands`). A mode-`1` call bobs off its
/// kind's timer, which starts over when the kind is called somewhere new
/// (`World::pause_cursor_bob`, stepped with the frame's calls at their stage
/// positions, in call order); a mode-`4` call bobs off the play clock
/// `0x80084570`. The offset table is `0x80073D78`, four vsyncs an entry,
/// mirrored in X for kind `3`.
///
/// Last, each marked sprite is drawn as the texels the primitive's 15-texel
/// quad shows (`PauseMenuDraws::cursor_prim_texels`), with or without a
/// world.
pub fn bob_pause_hands(mut draws: PauseMenuDraws, world: Option<&World>) -> PauseMenuDraws {
    if let Some(w) = world {
        bob_marked_cursors(&mut draws, w);
    }
    draws.cursor_prim_texels();
    draws
}

/// The bobs the hands of the screen a press left take while a carry still
/// draws it (`pause_menu::PauseScreenCarry::set_bobs`), `pending` on the
/// frame of the press.
pub fn carried_bobs(world: &World, pending: bool) -> ui::pause_menu::CarriedBobs {
    let (stayed, moved) = world.pause_cursor_carried(pending);
    let counter = world.play_vsync_counter();
    ui::pause_menu::CarriedBobs {
        stayed,
        moved,
        clocked: std::array::from_fn(|kind| {
            let p = legaia_engine_dialog::cursor_sprite::clocked_pose(kind, counter);
            (p.dx, p.dy)
        }),
    }
}

fn bob_marked_cursors(draws: &mut PauseMenuDraws, w: &World) {
    use legaia_engine_dialog::cursor_sprite::{HandCall, clocked_pose};
    let calls: Vec<(usize, HandCall)> = draws
        .hands
        .iter()
        .map(|h| {
            (
                h.kind,
                HandCall {
                    x: h.x as i16,
                    y: h.y as i16,
                    mode: h.mode,
                },
            )
        })
        .collect();
    if calls.is_empty() {
        return;
    }
    let counter = w.play_vsync_counter();
    let clocked = |kind: usize| {
        let p = clocked_pose(kind, counter);
        (p.dx, p.dy)
    };
    let animated = w.pause_cursor_bob(&calls);
    draws.bob_marks(|h| match h.mode {
        1 => animated
            .get(h.kind)
            .copied()
            .flatten()
            .unwrap_or_else(|| clocked(h.kind)),
        4 => clocked(h.kind),
        _ => (0, 0),
    });
}

/// [`bob_pause_hands`] over painter marks still in stage pixels: the shop's
/// windows hand their hands back as `PainterSprite`s (`sprite` `0` the hand,
/// `variant` the mode its call passes), drawn after this moves them.
/// `before` are the frame's other kind-`0` calls, made ahead of the marks'
/// (the shop's picker and list hands), stepped with them; the answer is the
/// bob a mode-`1` call takes this frame.
pub fn bob_painter_hands(
    groups: &mut [&mut Vec<ui::menu::window_painters::PainterSprite>],
    before: &[legaia_engine_dialog::cursor_sprite::HandCall],
    world: &World,
) -> (i32, i32) {
    let calls: Vec<legaia_engine_dialog::cursor_sprite::HandCall> = before
        .iter()
        .copied()
        .chain(
            groups
                .iter()
                .flat_map(|g| g.iter())
                .filter(|m| m.sprite == 0)
                .map(|m| legaia_engine_dialog::cursor_sprite::HandCall {
                    x: m.x as i16,
                    y: m.y as i16,
                    mode: m.variant,
                }),
        )
        .collect();
    if calls.is_empty() {
        return (0, 0);
    }
    let p = legaia_engine_dialog::cursor_sprite::clocked_pose(
        legaia_engine_dialog::cursor_sprite::KIND_HAND,
        world.play_vsync_counter(),
    );
    let clocked = (p.dx, p.dy);
    let animated = world.pause_hand_bob(&calls).unwrap_or(clocked);
    for m in groups.iter_mut().flat_map(|g| g.iter_mut()) {
        if m.sprite != 0 {
            continue;
        }
        let (dx, dy) = match m.variant {
            1 => animated,
            4 => clocked,
            _ => (0, 0),
        };
        m.x += dx;
        m.y += dy;
    }
    animated
}

/// The kind-4 kernel's blink gate on the frame word retail reads
/// (`0x80084570 & 0x18`), the play clock's vsync counter.
pub(crate) fn list_arrows_blink(world: Option<&World>) -> bool {
    world.is_none_or(|w| ui::shop_screen::page_arrows_blink_on(w.play_vsync_counter()))
}

/// Borrow the shared Equip screen model into the shared `engine-ui` compose
/// input. The phase tag has to cross from `engine-menus`' enum to
/// `engine-ui`'s, and `engine-ui` deliberately does not depend on the engine.
pub fn equip_compose_input(m: &ps::EquipScreenModel, text_cursor: bool) -> EquipComposeInput<'_> {
    use ps::EquipScreenPhase as Tag;
    EquipComposeInput {
        party_names: &m.party_names,
        slot_labels: &m.slot_labels,
        slot_items: &m.slot_items,
        candidate_names: &m.candidate_names,
        candidate_icons: &m.candidate_icons,
        stat_compare: &m.stat_compare,
        best_changes: &m.best_changes,
        phase: match m.phase {
            Tag::SlotPicker => ui::EquipDrawPhase::SlotPicker,
            Tag::ItemPicker => ui::EquipDrawPhase::ItemPicker,
        },
        cursor: m.cursor,
        active_slot: m.active_slot,
        char_slot: m.party_row as usize,
        slot_cursor: m.slot_cursor,
        hand_bob: Default::default(),
        pictogram_rows: m.pictogram_rows,
        text_cursor,
        arrows_blink: true,
        list_live: true,
        info: m.info.as_ref().map(|i| ui::pause_menu::EquipInfoInput {
            name: i.name.as_str(),
            count: i.count,
            desc: i.desc.as_str(),
            passive: i.passive.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
            detail: None,
            scope: i.scope_icon,
        }),
        browse_info: m
            .browse_info
            .as_ref()
            .map(|i| ui::pause_menu::EquipInfoInput {
                name: i.name.as_str(),
                count: i.count,
                desc: i.desc.as_str(),
                passive: i.passive.as_ref().map(|(a, b)| (a.as_str(), b.as_str())),
                detail: None,
                scope: i.scope_icon,
            }),
        compare: m.compare.as_ref().map(equip_compare_input),
    }
}

/// Borrow the shared Equip **compare** model into `engine-ui`'s input.
pub fn equip_compare_input(c: &ps::EquipCompareModel) -> ui::pause_menu::EquipCompareInput<'_> {
    ui::pause_menu::EquipCompareInput {
        name: c.name.as_str(),
        current: ui::EquipStatBlock::from_words(&c.current),
        candidate: ui::EquipStatBlock::from_words(&c.candidate),
        hp_max: c.hp_max,
        mp_max: c.mp_max,
        slot_row: c.slot_row,
        staged_id: c.staged_id,
        staged_category: c.staged_category,
        equipped_id: c.equipped_id,
        equipped_category: c.equipped_category,
    }
}

/// The Tactical Arts chain editor, inside the generic sub-window frame. The
/// projection out of the live `ChainEditor` (character name, the
/// pretty-printed sequences, the phase tag, the "+ New" room check) is
/// `field_menu_dispatch::arts_editor_view`.
pub fn arts_editor_draws(
    ctx: &PauseMenuCtx<'_>,
    editor: &legaia_engine_battle::tactical_arts_editor::ChainEditor,
    world: &World,
) -> PauseMenuDraws {
    let view = field_menu_dispatch::arts_editor_view(editor, world);
    let saved_rows: Vec<ui::ArtsChainRow<'_>> = view
        .saved
        .iter()
        .map(|(name, pretty)| ui::ArtsChainRow {
            name,
            pretty_sequence: pretty,
        })
        .collect();
    let pack_rows: Vec<ui::ArtsChainRow<'_>> = view
        .pack_arts
        .iter()
        .map(|(name, line)| ui::ArtsChainRow {
            name,
            pretty_sequence: line,
        })
        .collect();
    let args = ui::ArtsEditorDrawArgs {
        character_name: &view.character_name,
        phase: match view.phase {
            ArtsEditorPhaseTag::Browsing => ui::ArtsEditorPhase::Browsing,
            ArtsEditorPhaseTag::Editing => ui::ArtsEditorPhase::Editing,
            ArtsEditorPhaseTag::Naming => ui::ArtsEditorPhase::Naming,
        },
        saved: &saved_rows,
        browse_cursor: view.browse_cursor,
        editing_pretty: &view.editing_pretty,
        editing_len: view.editing_len,
        min_len: view.min_len,
        max_len: view.max_len,
        naming_name: &view.naming_name,
        can_add_new: view.can_add_new,
        pack_arts: &pack_rows,
    };
    pause_screen_draws(ctx, PauseScreen::Generic(GenericContent::Arts(args)))
}

/// The save-select screen, both halves: the engine's overlay sequence
/// (`SaveScreenFlow::overlay_model`) borrowed into `engine-ui`'s view and
/// composed by `save_select_overlay_draws`. Serves the boot Continue -> Load
/// screen and the pause menu's Load / Save rows alike. The text half draws
/// with or without the system-UI atlas; the sprite half needs it. `None`
/// when the flow has no overlay for the session.
///
/// `location_tab` is the current place name for a screen the game opened
/// (the pause menu's Load / Save rows), `None` on the title's Continue
/// screen - retail draws it beside the header tab only off the title.
/// `side` is the room the widescreen UI layout has past the stage
/// (`SaveSelectOverlayView::side`), `0` where it does not place the screen.
/// `text` is the disc's wording of the screen (`World::menu`'s `save_text`).
#[allow(clippy::too_many_arguments)]
pub fn save_select_overlay_draws(
    flow: &legaia_engine_menus::save_screen::SaveScreenFlow,
    s: &legaia_engine_menus::save_select::SaveSelectSession,
    font: &legaia_font::Font,
    chrome: Option<&ui::SaveMenuAtlasRects>,
    origin: (i32, i32),
    scale: u32,
    location_tab: Option<&str>,
    side: i32,
    text: &legaia_game_tables::save_text::SaveScreenText,
) -> Option<ui::SaveSelectOverlayDraws> {
    let (old_filename, time) = (text.get("Old Filename"), text.get("Time "));
    let m = flow.overlay_model(s)?;
    let rows: Vec<ui::SaveSelectRow<'_>> = s
        .slots()
        .iter()
        .map(|slot| ui::SaveSelectRow {
            label: &slot.label,
            present: slot.present,
            party_lv: slot.party_lv,
            play_time_seconds: slot.play_time_seconds,
            money: slot.money,
            location: &slot.location,
        })
        .collect();
    let cells: Vec<ui::SlotGridCell> = m
        .preview
        .iter()
        .flat_map(|p| p.cells.iter())
        .map(|c| ui::SlotGridCell {
            present: c.present,
            icon_tile: c.icon_tile,
            foreign: c.foreign,
        })
        .collect();
    let members = m
        .preview
        .as_ref()
        .and_then(|p| p.info)
        .map(|b| b.panel_members())
        .unwrap_or_default();
    let member_views: Vec<ui::SlotInfoMember<'_>> = members
        .iter()
        .map(|mb| ui::SlotInfoMember {
            id: mb.id,
            name: &mb.name,
            level: mb.level,
            hp: mb.hp,
            mp: mb.mp,
        })
        .collect();
    let preview = m.preview.as_ref().map(|p| ui::SaveSelectPreviewView {
        cells: &cells,
        cell: p.cell,
        info: p.info.map(|b| ui::SlotInfoView {
            slot_no: b.slot.saturating_add(1),
            location: &b.location,
            location_valid: b.location_valid,
            old_filename: b.old_filename,
            play_time: b.play_time_hms(),
            members: &member_views,
            labels: [&old_filename, &time],
        }),
        caption: p.caption,
        caption_icon: p.caption_icon,
        cell_lit: p.cell_lit,
        panel_y_offset: p.panel_y_offset,
        grid_t: p.grid_t,
    });
    let view = ui::SaveSelectOverlayView {
        text: Some(text),
        side,
        title: m.title,
        rows: &rows,
        cursor: m.cursor,
        single_pill: m.single_pill,
        pills: &m.pills,
        pill_cursor: m.pill_cursor,
        pill_shade: m.pill_shade,
        slide_t: m.slide_t,
        info_t: m.info_t,
        now_checking: m.now_checking,
        now_checking_t: m.now_checking_t,
        banner: m.banner.map(|b| ui::CardBannerView {
            lines: b.lines,
            note: b.note,
            line_y: b.line_y,
            work: b.work,
            slide_t: b.slide_t,
            x_t: b.x_t,
            progress_t: b.progress_t,
            fade_t: b.fade_t,
        }),
        preview,
        confirm: m.confirm,
        confirm_t: m.confirm_t,
        location_tab,
    };
    Some(ui::save_select_overlay_draws(
        font, chrome, &view, origin, scale,
    ))
}
