//! The roster readout's figures take the ink of the number records the
//! readout spawner registers (`FUN_801D8DE8`,
//! `legaia_engine_ui::battle_chrome::readout_records_inked`), through the
//! whole host chain both play hosts share: a live `World` folded by
//! `sync_battle_hud_rows`, projected by `battle_hud_slot_views` and drawn by
//! `battle_hud_frame_draws`.
//!
//! A shown readout's records sit in the gauge cells the frame driver re-inks
//! every frame (`FUN_80046A20`), so they follow the gauge tier - a status bit
//! turns them to tier `3`. A hidden readout's (Terra, character id `4`) never
//! reach a cell, so its `?` cells keep the spawn ink `7` while the gauge
//! beside them reads the dead tier.

use legaia_engine_battle::battle_hud_state::BattleHud;
use legaia_engine_battle_hud::{TERRA_ROSTER_SLOT, sync_battle_hud_rows};
use legaia_engine_core::world::{Actor, World};
use legaia_engine_screens::battle_screens::{BattleScreenInputs, battle_hud_frame_draws};
use legaia_engine_ui::TextDraw;

/// Noa on seat 0, Terra on seat 1 (`terra_party_battle`'s present list),
/// both at full figures, Terra's displayed HP `terra_hp` and Noa's raw
/// status word `noa_status`.
fn world(terra_hp: u16, noa_status: u16) -> World {
    let mut w = World::new();
    while w.actors.len() < 4 {
        w.actors.push(Actor::default());
    }
    w.load_party(legaia_save::Party::zeroed(4));
    w.party.active_party = vec![1, TERRA_ROSTER_SLOT as u8];
    w.party.party_count = 2;
    // The round prompt: the roster panels are up and the bar is down.
    w.mode = legaia_engine_mode::mode::SceneMode::Battle;
    w.battle.command = Some(
        legaia_engine_battle_menus::battle_input::BattleCommandSession::new_round_open(0, 0, false),
    );
    for a in &mut w.actors[..2] {
        a.battle.hp = 400;
        a.battle.max_hp = 400;
        a.battle.mp = 40;
        a.battle.mp_max = 40;
        a.battle.liveness = 1;
    }
    w.actors[1].battle.hp_display = Some(terra_hp);
    w.actors[0].battle.field_flags = noa_status;
    w
}

fn text_draws(w: &World) -> Vec<TextDraw> {
    let mut hud = BattleHud::new();
    sync_battle_hud_rows(&mut hud, w);
    let font = legaia_font::synthetic_for_tests();
    battle_hud_frame_draws(
        &BattleScreenInputs {
            world: w,
            hud: &hud,
            font: &font,
            chrome: None,
            badges: None,
            solid_src: None,
        },
        640,
        480,
    )
    .text
}

/// Terra's gauge reads the dead tier at `0` displayed HP, and it reaches the
/// plate's `/` separators - but her `?` cells stay in the spawn ink: the
/// two frames differ in exactly the two separators.
#[test]
fn a_hidden_readout_keeps_its_spawn_ink_whatever_the_gauge_reads() {
    let full = text_draws(&world(400, 0));
    let dead = text_draws(&world(0, 0));
    assert!(!full.is_empty(), "the roster panels drew nothing");
    assert_eq!(full.len(), dead.len());
    let changed: Vec<(&TextDraw, &TextDraw)> = full
        .iter()
        .zip(&dead)
        .filter(|(a, b)| a.color != b.color)
        .collect();
    for (a, b) in &full.iter().zip(&dead).collect::<Vec<_>>() {
        assert_eq!((a.dst, a.src), (b.dst, b.src), "the panel layout moved");
    }
    assert_eq!(
        changed.len(),
        2,
        "only Terra's two `/` separators follow her gauge: {changed:?}"
    );
    for (_, d) in changed {
        assert_eq!(d.color, legaia_engine_ui::gauge_fill_color(2));
    }
}

/// Noa's shown records follow her gauge: any bit of her status word turns
/// her figures (and the separators beside them) to tier `3`.
#[test]
fn a_shown_readout_takes_the_gauge_reink() {
    let status_ink = legaia_engine_ui::gauge_fill_color(3);
    let calm = text_draws(&world(400, 0));
    let ailing = text_draws(&world(400, 0x0001));
    assert!(!calm.iter().any(|d| d.color == status_ink));
    let inked = ailing.iter().filter(|d| d.color == status_ink).count();
    // `400` / `400` / `40` / `40` and two separators.
    assert!(
        inked >= 3 + 3 + 2 + 2 + 2,
        "{inked} draws in the status ink"
    );
}
