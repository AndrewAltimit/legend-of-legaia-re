//! The menu-overlay mods write inside their space-ledger rows; checked
//! here, beside the mods, since the ledger sits in a crate below them.

use legaia_disc_patch::space_ledger::{Image, MENU_OVERLAY, Owner, REGIONS};

/// The constants the menu-overlay mods write through sit inside their
/// ledger rows, so the ledger and the modules cannot drift apart.
#[test]
fn menu_overlay_mod_constants_are_ledger_rows() {
    use legaia_arts_patch::super_art_menu::{
        MENU_DESC_END_VA, MENU_DESC_VA, MENU_RUN_END_VA, MENU_RUN_VA,
    };
    use legaia_code_hooks::seru_overlay::{RUN_C_VA, TRADE_HANDLER_END};
    let within = |s: u32, e: u32| {
        REGIONS.iter().any(|r| {
            r.image == Image::Prot(MENU_OVERLAY)
                && matches!(r.owner, Owner::Mods(_))
                && r.start_va <= s
                && e <= r.end_va
        })
    };
    assert!(within(RUN_C_VA, TRADE_HANDLER_END));
    assert!(within(MENU_RUN_VA, MENU_RUN_END_VA));
    assert!(within(MENU_DESC_VA, MENU_DESC_END_VA));
}

/// Every code body a feature overwrites sits inside a ledger row its own
/// flag owns, so the ledger's overlap and dispatch checks
/// (`legaia_disc_patch::space_ledger`) cover what the modules write - and no
/// two features can claim the same body without the ledger refusing it.
#[test]
fn code_body_caves_are_ledger_rows_of_their_flag() {
    use legaia_code_hooks::{conkram_freeze_fix as ck, enemy_hp_bar as hp};
    use legaia_delilas_challenge::{custom_items as ci, dome};
    use legaia_delilas_party::delilas_effects as fx;
    use legaia_disc_patch::space_ledger::{BATTLE_OVERLAY, overlapping_dispatch};
    let scus = Image::Scus;
    let battle = Image::Prot(BATTLE_OVERLAY);
    let span = |va: u32, len: usize| (va, va + len as u32);
    let caves: &[(Image, (u32, u32), &str)] = &[
        (
            scus,
            span(ci::ELIXIR_ARM_VA, ci::ELIXIR_REGION_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::CONV1_VA, ci::CONV1_REGION_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::CONV2_VA, ci::CONV2_REGION_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::FURY_ARM_VA, ci::FURY_REGION_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::MPSKIP_VA, ci::MPSKIP_REGION_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::DISPLAY_TAIL_VA, ci::DISPLAY_TAIL_CAPACITY),
            "--custom-items",
        ),
        (
            scus,
            span(ci::GRANT_VA, ci::GRANT_REGION_CAPACITY),
            "--delilas-challenge",
        ),
        (
            scus,
            span(
                dome::AI_BLOCK_VA,
                ci::GRANT_VA as usize - dome::AI_BLOCK_VA as usize,
            ),
            "--delilas-challenge",
        ),
        (
            scus,
            span(
                dome::DISPLAY_ROUTINE_VA,
                (ci::DISPLAY_TAIL_VA - dome::DISPLAY_ROUTINE_VA) as usize,
            ),
            "--delilas-challenge",
        ),
        (
            scus,
            span(dome::GI_ARM_VA, dome::GI_ARM_CAPACITY),
            "--delilas-challenge",
        ),
        (
            scus,
            span(ck::QUIET_MALLOC_VA, ck::STOCK_THUNK.len() * 4),
            "--conkram-freeze-fix",
        ),
        (scus, (hp::FRAG_S_VA, hp::FRAG_S_END_VA), "--enemy-hp-bar"),
        (battle, (hp::FRAG_A_VA, hp::FRAG_A_END_VA), "--enemy-hp-bar"),
        (battle, (hp::FRAG_B_VA, hp::FRAG_B_END_VA), "--enemy-hp-bar"),
        (battle, (hp::FRAG_C_VA, hp::FRAG_C_END_VA), "--enemy-hp-bar"),
        (battle, span(fx::CAVE_VA, fx::CAVE_LEN), "--delilas-party"),
    ];
    for &(image, (s, e), flag) in caves {
        let row = REGIONS.iter().find(|r| {
            r.image == image
                && r.start_va <= s
                && e <= r.end_va
                && matches!(r.owner, Owner::Mods(flags) if flags.contains(&flag))
        });
        assert!(
            row.is_some(),
            "{flag} cave {s:#x}..{e:#x} has no ledger row of its own"
        );
        assert!(
            overlapping_dispatch(image, s, e).is_none(),
            "{flag} cave {s:#x}..{e:#x}"
        );
    }
    // The custom items' own layout check refuses the strike arm too.
    assert!(overlapping_dispatch(scus, ci::STRIKE_ARM_VA, ci::STRIKE_ARM_END_VA).is_some());
}
