//! The battle item window's frame: the borrow glue between the engine's
//! item-window model and the shared `engine-ui` builder.

use legaia_engine_menus::inventory_use::BattleItemMenuModel;
use legaia_engine_ui::battle_item_ui as bii;

/// Borrow a battle-item-window model (`legaia_engine_battle_hud::battle_item_menu_model`) as the
/// shared builder's frame, handing it to `f`. The frame borrows row views
/// built here, so this is continuation-shaped. Both play hosts draw the item
/// window through it; each used to carry its own copy.
pub fn with_battle_item_frame<R>(
    model: &BattleItemMenuModel,
    f: impl FnOnce(&bii::BattleItemMenuFrame<'_>) -> R,
) -> R {
    with_battle_item_frame_at(model, Default::default(), f)
}

/// [`with_battle_item_frame`] with the windows where their sub-draw step's
/// glide stands ([`battle_item_window_slide`]).
pub fn with_battle_item_frame_at<R>(
    model: &BattleItemMenuModel,
    slide: bii::WindowSlide,
    f: impl FnOnce(&bii::BattleItemMenuFrame<'_>) -> R,
) -> R {
    let rows: Vec<bii::BattleItemRowView<'_>> = model
        .view
        .rows
        .iter()
        .map(|r| bii::BattleItemRowView {
            name: &r.name,
            count: r.count,
            admissible: r.admissible,
        })
        .collect();
    let target_rows: Vec<bii::BattleItemTargetView<'_>> = model
        .targets
        .as_ref()
        .map(|(rows, _)| {
            rows.iter()
                .map(|t| bii::BattleItemTargetView {
                    name: &t.name,
                    hp: t.hp,
                    hp_max: t.hp_max,
                    mp: t.mp,
                    mp_max: t.mp_max,
                    alive: t.alive,
                })
                .collect()
        })
        .unwrap_or_default();
    let frame = bii::BattleItemMenuFrame {
        slide,
        rows: &rows,
        cursor: model.view.cursor_row,
        description: model.description.as_deref(),
        actor_name: &model.actor_name,
        targets: model
            .targets
            .as_ref()
            .map(|(_, cursor)| (target_rows.as_slice(), *cursor)),
    };
    f(&frame)
}

/// Borrow a battle Magic window model (`legaia_engine_battle_hud::battle_spell_menu_model`) as
/// the shared builder's frame - the spell window's twin of
/// [`with_battle_item_frame`].
pub fn with_battle_spell_frame<R>(
    model: &legaia_engine_battle::battle_magic::BattleSpellMenuModel,
    f: impl FnOnce(&bii::BattleSpellMenuFrame<'_>) -> R,
) -> R {
    with_battle_spell_frame_at(model, Default::default(), f)
}

/// [`with_battle_spell_frame`] with the windows and tabs where their step's
/// glide stands ([`battle_spell_window_slide`]).
pub fn with_battle_spell_frame_at<R>(
    model: &legaia_engine_battle::battle_magic::BattleSpellMenuModel,
    slide: bii::WindowSlide,
    f: impl FnOnce(&bii::BattleSpellMenuFrame<'_>) -> R,
) -> R {
    let rows: Vec<bii::BattleSpellRowView<'_>> = model
        .rows
        .iter()
        .enumerate()
        .map(|(i, (name, admissible, ra_seru))| bii::BattleSpellRowView {
            name,
            admissible: *admissible,
            ra_seru: *ra_seru,
            icon: model.icons.get(i).copied().flatten(),
        })
        .collect();
    let description: Vec<&str> = model.description.iter().map(String::as_str).collect();
    let frame = bii::BattleSpellMenuFrame {
        slide,
        rows: &rows,
        cursor: model.cursor,
        description: &description,
        level_mp: model.level_mp,
        tab_labels: std::array::from_fn(|i| {
            model
                .tab_labels
                .as_ref()
                .map_or(bii::SPELL_TAB_LABELS[i], |l| l[i].as_str())
        }),
    };
    f(&frame)
}

/// The item window's two windows on their step's glide: records `0x16`
/// (the list) and `0x17` (the description) slide in as the window opens or
/// a target step hands back (steps 5, `0x13`, `0x17`, `0x1E`), and out
/// under the target steps (`0x12`, `0x16`, `0x1D`) and the cancel back to
/// the ring (step 6).
pub fn battle_item_window_slide(world: &legaia_engine_core::world::World) -> bii::WindowSlide {
    use legaia_engine_battle_hud::{surface_record_leaving, surface_record_offset};
    let at = |r| surface_record_offset(world, r).unwrap_or((0, 0));
    bii::WindowSlide {
        list: at(0x16),
        desc: at(0x17),
        tabs: [(0, 0); 2],
        leaving: surface_record_leaving(world, 0x16),
    }
}

/// The magic window's windows and tabs on their step's glide: records
/// `0x18` / `0x19` (list, description) and `0x64` / `0x1F` (the `Lv` / `MP`
/// tabs) come in as the window opens or a target step hands back (steps 7,
/// `0x1A`, `0x1C`), and leave under the target steps (`0x19`, `0x1B`,
/// `0x1F`) and the cancel back to the ring (step 8).
pub fn battle_spell_window_slide(world: &legaia_engine_core::world::World) -> bii::WindowSlide {
    use legaia_engine_battle_hud::{surface_record_leaving, surface_record_offset};
    let at = |r| surface_record_offset(world, r).unwrap_or((0, 0));
    bii::WindowSlide {
        list: at(0x18),
        desc: at(0x19),
        tabs: [at(0x64), at(0x1F)],
        leaving: surface_record_leaving(world, 0x18),
    }
}
