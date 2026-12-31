//! The win arm's unspent-item refund (`FUN_8004E568`,
//! `0x8004F354..0x8004F38C`): the item window's commit takes the copy out of
//! the bag and the effect lands only at the member's turn, so a battle that
//! ends before that turn - the last monster fled or killed by an earlier
//! actor - hands the copy back.

use super::*;
use legaia_engine_battle::victory::VictoryPhase;
use legaia_engine_battle_loop::round_flow::PendingPartyAction;
use legaia_engine_battle_vm::battle_action::ActionCategory;
use legaia_engine_mode::mode::SceneMode;

const LEAF: u8 = 0x60;

/// A won battle with two party seats, each having committed one `LEAF`
/// (already taken out of a bag of four), and `setup` applied to the seats.
fn bag_after_win(setup: impl FnOnce(&mut World)) -> u8 {
    let mut world = World {
        party: legaia_engine_menus::party_state::PartyState {
            party_count: 2,
            ..Default::default()
        },
        ..World::default()
    };
    world.mode = SceneMode::Battle;
    world.party.inventory.add(LEAF, 2);
    for i in 0..2 {
        let b = &mut world.actors[i].battle;
        b.max_hp = 100;
        b.hp = 40;
        b.liveness = 1;
        b.init_key = 0;
        b.action_category = ActionCategory::Item.as_byte();
        world.battle.round_flow.pending[i] = Some(PendingPartyAction::Item {
            item_id: LEAF,
            used_slots: vec![i as u8],
        });
    }
    setup(&mut world);
    world.battle.end = Some(BattleEndCause::MonsterWipe);
    world.begin_battle_end_sequence();
    for _ in 0..World::VICTORY_LOAD_FRAMES {
        world.tick_battle_end_sequence();
    }
    let seq = world.battle.victory.expect("sequence armed");
    assert!(matches!(seq.phase, VictoryPhase::Results { .. }));
    world.party.inventory.get(&LEAF).copied().unwrap_or(0)
}

/// The load hold is three CD waits, so a drive that takes time to seek holds
/// it longer: `117` vsyncs under Mednafen where PCSX-Redux's takes `80`, at
/// two vsyncs a pass. The seek-ahead selector sends the head to the attacker's
/// voice file in between; a last pick with no voice file to fetch leaves it
/// behind the `0x51` band's read of the pose's slot, and saves the long seek.
#[test]
fn the_victory_load_hold_follows_the_drive() {
    use legaia_engine_battle_loop::frame_clock::CdTiming;
    let held = |timing: CdTiming, category: u8| {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        world.mode = SceneMode::Battle;
        world.toggles.battle_cd_timing = timing;
        world.actors[0].battle.max_hp = 100;
        world.actors[0].battle.hp = 40;
        world.actors[0].battle.liveness = 1;
        world.actors[0].battle.action_category = category;
        world.battle.end = Some(BattleEndCause::MonsterWipe);
        world.begin_battle_end_sequence();
        let mut ticks = 0u16;
        while matches!(
            world.battle.victory.map(|v| v.phase),
            Some(VictoryPhase::Loading { .. })
        ) {
            world.tick_battle_end_sequence();
            ticks += 1;
            assert!(ticks < 1000);
        }
        ticks
    };
    // This world runs a pass a vsync. The archive lands on the pass the
    // stream's length into the hold, phase 0 runs on the pass after it and
    // the two waits it starts run from there: one vsync under the measured
    // hold, which is two vsyncs a pass (the pick a pass of two later).
    for category in [3, 0] {
        assert_eq!(
            held(CdTiming::PcsxRedux, category),
            World::VICTORY_LOAD_FRAMES - 1
        );
    }
    assert_eq!(held(CdTiming::Mednafen, 3), 115);
    assert_eq!(held(CdTiming::Console, 3), 115);
    assert_eq!(held(CdTiming::Mednafen, 0), 97);
}

/// On PCSX-Redux's drive the hold's first wait is the voice clip's read, so
/// it follows the clip bank's sector count: the pick's pass, then the clip's
/// read (`13 + sectors * 2 / 5` vsyncs), then the second read's `33`, each
/// ending on a pass. On a seeking drive both waits take the drive's law, the
/// clips standing where the disc keeps the heroes' (`2_648` sectors in and
/// up, a long seek from the reward bank). Without the `monster.snd` table the
/// hold keeps its one measured span.
#[test]
fn the_victory_load_hold_follows_the_voice_clip_size() {
    use legaia_engine_battle_loop::frame_clock::CdTiming;
    let held = |sectors: Option<u16>, timing: CdTiming| {
        let mut world = World {
            party: legaia_engine_menus::party_state::PartyState {
                party_count: 1,
                ..Default::default()
            },
            ..World::default()
        };
        world.mode = SceneMode::Battle;
        world.toggles.battle_cd_timing = timing;
        world.actors[0].battle.max_hp = 100;
        world.actors[0].battle.hp = 100;
        world.actors[0].battle.liveness = 1;
        world.tables.victory_pose_table = Some([[0x12; 6]; 4]);
        // Every pose streams bank 2.
        world.tables.victory_voice_table = Some([[3; 8]; 4]);
        // Bank 2 spans `n` sectors: `[reserved][count][start_sector[4]]`.
        world.tables.monster_snd_index = sectors.map(|n: u16| {
            [0u32, 3, 0, 9, 2_700, 2_700 + u32::from(n)]
                .iter()
                .flat_map(|w| w.to_le_bytes())
                .collect::<std::sync::Arc<[u8]>>()
        });
        world.battle.end = Some(BattleEndCause::MonsterWipe);
        world.begin_battle_end_sequence();
        let mut ticks = 0u16;
        while matches!(
            world.battle.victory.map(|v| v.phase),
            Some(VictoryPhase::Loading { .. })
        ) {
            world.tick_battle_end_sequence();
            ticks += 1;
            assert!(ticks < 1000);
        }
        ticks
    };
    let flat = held(None, CdTiming::PcsxRedux);
    assert_eq!(flat, World::VICTORY_LOAD_FRAMES - 1);
    // A pass a vsync here: `15 + 33` for six sectors against the flat `50`.
    assert_eq!(held(Some(6), CdTiming::PcsxRedux), flat - 2);
    assert_eq!(held(Some(12), CdTiming::PcsxRedux), flat);
    assert_eq!(held(Some(13), CdTiming::PcsxRedux), flat + 1);
    assert_eq!(held(Some(21), CdTiming::PcsxRedux), flat + 4);
    // `25`, `28` and `31` vsyncs of clip and `42` of reward bank, against the
    // flat `73`.
    let flat = held(None, CdTiming::Mednafen);
    assert_eq!(held(Some(6), CdTiming::Mednafen), flat - 6);
    assert_eq!(held(Some(12), CdTiming::Mednafen), flat - 3);
    assert_eq!(held(Some(21), CdTiming::Mednafen), flat);
}

#[test]
fn an_item_whose_turn_never_came_goes_back_in_the_bag() {
    // Both turns taken (keys spent): nothing back.
    assert_eq!(bag_after_win(|_| {}), 2);
    // Seat 1's turn never came: its copy comes back.
    assert_eq!(bag_after_win(|w| w.actors[1].battle.init_key = 7), 3);
    // Both unspent.
    assert_eq!(
        bag_after_win(|w| {
            w.actors[0].battle.init_key = 9;
            w.actors[1].battle.init_key = 7;
        }),
        4
    );
}

#[test]
fn a_downed_or_non_item_seat_gets_nothing_back() {
    // Downed: the loop takes the HP floor (`0x8004F234`) instead.
    assert_eq!(
        bag_after_win(|w| {
            w.actors[1].battle.init_key = 7;
            w.actors[1].battle.hp = 0;
        }),
        2
    );
    // A non-item commit with an unspent key.
    assert_eq!(
        bag_after_win(|w| {
            w.actors[1].battle.init_key = 7;
            w.actors[1].battle.action_category = 0;
        }),
        2
    );
}
