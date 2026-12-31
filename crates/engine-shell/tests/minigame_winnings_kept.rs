//! Disc-gated: **what a minigame pays reaches the party and its save.**
//!
//! Each game is entered from its own place in the world, won, and left by its
//! own ending; the game is then saved to a memory-card block and loaded into
//! a new world. A game started from a key or a list pays the same, and leaves
//! the story flags the venue's scripts read as they were.
//!
//! Skip-passes without `LEGAIA_DISC_BIN` (CLAUDE.md convention).

use legaia_engine_core::world::World;
use legaia_engine_minigames::baka_cabinet::ST_CHOICE;
use legaia_engine_minigames::baka_fighter::{BakaFight, FighterConfig};
use legaia_engine_minigames::muscle_dome::{COURSE_UNLOCK_FLAGS, LegReport};
use legaia_engine_minigames::slot_machine::SlotPhase;
use legaia_engine_mode::minigame_entry::MinigameSubId;
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_save_state::WorldSaveState;
use legaia_engine_shell::window::HeadlessPlayWindow;
use legaia_engine_system::input::PadButton;
use legaia_save::SaveFile;
use std::path::PathBuf;

const BANK: u32 = 500;
/// The clerk of the arena, a Baka Fighter cabinet and a slot machine in
/// `koin1`, partition 1.
const CLERK: u8 = 9;
const DUEL: u8 = 52;
const SLOTS: u8 = 55;

/// The party's coins and fishing points after a save is written into a card
/// block and read back into a new world.
fn after_a_reload(world: &mut World) -> (u32, i32) {
    let mut block = vec![0u8; legaia_save::card::BLOCK_SIZE];
    world
        .save_full()
        .write_into_retail_sc_block(&mut block)
        .expect("write the card block");
    let back = SaveFile::from_retail_sc_block(&block, legaia_save::RETAIL_SC_PARTY_RECORDS)
        .expect("read the card block");
    let mut fresh = World::default();
    fresh.load_full(back);
    (fresh.minigames.casino_coins, fresh.minigames.fishing_points)
}

fn window(scene: &str) -> Option<HeadlessPlayWindow> {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset (disc-gated convention)");
        return None;
    };
    let mut w = HeadlessPlayWindow::open(&disc, scene).unwrap();
    for t in 0..3000 {
        w.display_frame(0, 1);
        let world = &w.session().host.world;
        if t > 90 && world.field_vm.helper_contexts.is_empty() && !world.cutscene_timeline_active()
        {
            break;
        }
    }
    let world = &mut w.session_mut().host.world;
    world.minigames.casino_coins = BANK;
    world.toggles.use_vm_dialogue = true;
    Some(w)
}

/// Tap `b` until `done`, at most `ticks`.
fn tap(
    w: &mut HeadlessPlayWindow,
    b: PadButton,
    ticks: u32,
    what: &str,
    done: impl Fn(&World) -> bool,
) {
    for t in 0..ticks {
        w.display_frame(if t % 30 < 3 { b.mask() } else { 0 }, 1);
        if done(&w.session().host.world) {
            return;
        }
    }
    panic!("never happened: {what}");
}

fn idle(w: &mut HeadlessPlayWindow, ticks: u32) {
    for _ in 0..ticks {
        w.display_frame(0, 1);
    }
}

#[test]
fn the_slot_machine_pays_the_bank_when_it_is_left() {
    let Some(mut w) = window("koin1") else { return };
    w.session_mut().host.world.trigger_field_interact(0, SLOTS);
    tap(&mut w, PadButton::Cross, 4000, "the slot machine", |w| {
        w.mode == SceneMode::SlotMachine
    });
    // Forty spins: every one is charged, some pay.
    for _ in 0..40 {
        tap(&mut w, PadButton::Cross, 4000, "a spin", |w| {
            w.minigames
                .slot_machine
                .as_ref()
                .is_some_and(|m| m.phase() == SlotPhase::Stopping)
        });
        for b in [PadButton::Square, PadButton::Cross, PadButton::Circle] {
            w.display_frame(b.mask(), 1);
            idle(&mut w, 20);
        }
        tap(&mut w, PadButton::Cross, 6000, "the payout's end", |w| {
            w.minigames
                .slot_machine
                .as_ref()
                .is_some_and(|m| m.phase() != SlotPhase::Stopping && m.phase() != SlotPhase::Payout)
        });
    }
    let m = &w.session().host.world.minigames;
    let left = m.slot_machine.as_ref().unwrap().balance() as u32;
    assert_eq!(m.casino_coins, BANK, "the bank waits for the way out");
    assert_ne!(left, BANK);
    tap(&mut w, PadButton::Start, 200, "the way out", |w| {
        w.mode == SceneMode::Field
    });
    idle(&mut w, 300);
    let world = &mut w.session_mut().host.world;
    assert_eq!(world.minigames.casino_coins, left);
    assert_eq!(after_a_reload(world).0, left);
}

#[test]
fn a_contest_won_from_the_counter_pays_its_tally() {
    let Some(mut w) = window("koin1") else { return };
    let world = &mut w.session_mut().host.world;
    let slot = usize::from(world.player_actor_slot.unwrap());
    let ms = &mut world.actors[slot].move_state;
    (ms.world_x, ms.world_z) = (2774, 6618);
    world.seat_player_facing_npc(CLERK);
    let open = |w: &World| {
        w.mode == SceneMode::MuscleDome
            && w.minigames.muscle_dome.is_some()
            && !w.minigames.muscle_hub_between_legs
    };
    tap(&mut w, PadButton::Cross, 4000, "the arena", open);
    let fee = BANK - w.session().host.world.minigames.casino_coins;
    assert_eq!(fee, 100);
    win_the_contest(&mut w);
    let world = &mut w.session_mut().host.world;
    let tally = world.minigames.muscle_settlement.as_ref().unwrap().score as u32;
    assert!(tally > 0);
    assert_eq!(world.minigames.casino_coins, BANK - fee + tally);
    assert_eq!(after_a_reload(world).0, BANK - fee + tally);
}

/// Win every leg until the contest settles.
fn win_the_contest(w: &mut HeadlessPlayWindow) {
    for _ in 0..13 {
        w.session_mut()
            .host
            .world
            .seat_decided_muscle_leg(LegReport {
                survived: true,
                outcome: 0,
                turns_taken: 1,
            });
        for t in 0..6000 {
            w.display_frame(
                if t % 30 < 3 {
                    PadButton::Cross.mask()
                } else {
                    0
                },
                1,
            );
            let m = &w.session().host.world.minigames;
            if m.muscle_settlement.is_some() {
                return;
            }
            if m.muscle_dome.is_some() && !m.muscle_hub_between_legs {
                break;
            }
        }
    }
    panic!("the contest never settled");
}

/// One duel won at the cabinet, then PAY OUT: the pot is in the bank.
#[test]
fn a_duel_won_at_the_cabinet_pays_its_pot() {
    const PRIZE: u32 = 100;
    let Some(mut w) = window("koin1") else { return };
    w.session_mut().host.world.trigger_field_interact(0, DUEL);
    tap(&mut w, PadButton::Cross, 4000, "the duel", |w| {
        w.mode == SceneMode::BakaFighter
    });
    let start = w.session().host.world.minigames.casino_coins;
    assert_eq!(start, BANK - 1, "one coin at the cabinet");
    // The cabinet's visit goes on with a foe one blow beats.
    let fighter = |roster_id, power, gold_reward| FighterConfig {
        roster_id,
        damage_mod: 0,
        def_tiers: [0; 3],
        crit_chance: 0,
        atk_tiers: [0; 3],
        attack_power: [0, power, power, power, power],
        gold_reward,
        ai_pattern: Vec::new(),
    };
    w.session_mut().host.world.minigames.baka_fighter = Some(BakaFight::new(
        fighter(0, 4000, 0),
        fighter(3, 0, PRIZE),
        0xBAA5EED,
    ));
    let duel = |w: &World| {
        w.minigames
            .baka_fighter
            .as_ref()
            .map(|f| (f.match_over(), f.cabinet().state()))
    };
    let throws = [PadButton::Square, PadButton::Circle, PadButton::Cross];
    for i in 0..60_000 {
        match duel(&w.session().host.world) {
            Some((true, _)) => break,
            _ => w.display_frame(
                if i % 2 == 0 {
                    throws[i / 2 % 3].mask()
                } else {
                    0
                },
                1,
            ),
        };
    }
    for _ in 0..6000 {
        if duel(&w.session().host.world).is_none_or(|d| d.1 == ST_CHOICE) {
            break;
        }
        w.display_frame(0, 1);
    }
    assert_eq!(w.session().host.world.minigames.winnings, PRIZE);
    idle(&mut w, 30);
    w.display_frame(PadButton::Right.mask(), 1);
    idle(&mut w, 5);
    tap(&mut w, PadButton::Cross, 600, "the way out", |w| {
        w.mode == SceneMode::Field
    });
    let world = &mut w.session_mut().host.world;
    assert_eq!(world.minigames.casino_coins, start + PRIZE);
    assert_eq!(after_a_reload(world).0, start + PRIZE);
}

/// A game started from a list pays like the door's, and the venue's story
/// flags come back as they were: `0x509` left up played the scene after a
/// contest at the next visit to `koin1`.
#[test]
fn a_contest_from_the_list_pays_and_leaves_the_story_alone() {
    let Some(mut w) = window("town01") else {
        return;
    };
    let flags = |w: &World| {
        [0x509u16, 0x50A, 0x35]
            .into_iter()
            .chain(COURSE_UNLOCK_FLAGS.map(|f| f.0))
            .map(|f| w.system_flag_test(f))
            .collect::<Vec<_>>()
    };
    let before = flags(&w.session().host.world);
    w.session_mut().host.world.choose_host_muscle_course(1);
    w.session_mut()
        .host
        .world
        .request_host_minigame_warp(MinigameSubId::MuscleDome.sub_id());
    for _ in 0..600 {
        w.display_frame(0, 1);
        if w.session().host.world.minigames.muscle_dome.is_some() {
            break;
        }
    }
    win_the_contest(&mut w);
    let world = &mut w.session_mut().host.world;
    let tally = world.minigames.muscle_settlement.as_ref().unwrap().score as u32;
    assert_eq!(world.minigames.casino_coins, BANK + tally);
    assert_eq!(after_a_reload(world).0, BANK + tally);
    // The exit raises the party-survived word itself (`0x800260AC`).
    let after = flags(world);
    assert_eq!(after[..2], before[..2]);
    assert_eq!(after[3..], before[3..]);
}

/// Points fished at the pond stay with the player who leaves it.
#[test]
fn points_fished_are_kept() {
    let Some(mut w) = window("town01") else {
        return;
    };
    let world = &mut w.session_mut().host.world;
    world.minigames.fishing_points = 40;
    world.request_host_minigame_warp(MinigameSubId::Fishing.sub_id());
    tap(&mut w, PadButton::L2, 600, "the pond", |w| {
        w.minigames.fishing.is_some()
    });
    let pond = w.session_mut().host.world.minigames.fishing.as_mut();
    let record = &mut pond.unwrap().record;
    assert_eq!(record.points, 40);
    record.points += 250;
    tap(&mut w, PadButton::Start, 200, "the way out", |w| {
        w.mode == SceneMode::Field
    });
    let world = &mut w.session_mut().host.world;
    assert_eq!(world.minigames.fishing_points, 290);
    assert_eq!(after_a_reload(world).1, 290);
}

/// A second game, picked while a slot machine is up, is refused: it took the
/// player away from a machine that was never cashed out. The machine's own
/// row still leaves it.
#[test]
fn a_game_picked_over_the_slots_keeps_the_machines_coins() {
    let Some(mut w) = window("town01") else {
        return;
    };
    w.tools_press("Slot machine").expect("the row");
    idle(&mut w, 60);
    let payouts = legaia_minigame_formats::slot_payout::SlotPayoutTable {
        payouts: [2; legaia_minigame_formats::slot_payout::SLOT_SYMBOL_COUNT],
    };
    w.session_mut().host.world.minigames.slot_machine = Some(
        legaia_engine_minigames::slot_machine::SlotMachine::new(payouts, 1, 800),
    );
    for row in ["Fishing", "Dance", "Dance how-to", "Muscle Dome"] {
        let note = w.tools_press(row).expect("the row");
        assert_eq!(note.as_deref(), Some("Leave this game first."), "{row}");
        idle(&mut w, 10);
        assert_eq!(w.session().host.world.mode, SceneMode::SlotMachine);
    }
    w.tools_press("Slot machine").expect("the row");
    idle(&mut w, 100);
    let world = &w.session().host.world;
    assert_eq!(world.mode, SceneMode::Field);
    assert_eq!(world.minigames.casino_coins, 800);
}

/// No game starts over a scripted scene: the script keeps the pad, so the
/// player could not leave it.
#[test]
fn no_game_starts_over_a_cutscene() {
    let Some(disc) = std::env::var_os("LEGAIA_DISC_BIN").map(PathBuf::from) else {
        return;
    };
    let mut w = HeadlessPlayWindow::open(&disc, "opdeene").unwrap();
    idle(&mut w, 120);
    assert!(w.session().host.world.cutscene_timeline_active());
    let note = w.tools_press("Slot machine").expect("the row");
    assert_eq!(note.as_deref(), Some("Wait for the scene to finish first."));
    idle(&mut w, 60);
    assert_eq!(w.session().host.world.mode, SceneMode::Field);
}

/// A file written during a game started from the list holds the story flags
/// the player had, not the ones the game borrowed, and the pond's points.
#[test]
fn a_save_during_a_listed_game_holds_the_players_own_flags_and_points() {
    let Some(mut w) = window("town01") else {
        return;
    };
    w.tools_press("Muscle Dome").expect("the row");
    idle(&mut w, 60);
    let reload = |w: &mut HeadlessPlayWindow| {
        let mut fresh = World::default();
        fresh.load_full(w.session_mut().host.world.save_full());
        fresh
    };
    assert!(w.session().host.world.system_flag_test(0x509));
    let saved = reload(&mut w);
    assert!(!saved.system_flag_test(0x509));
    assert!(!saved.system_flag_test(COURSE_UNLOCK_FLAGS[0].0));

    let mut w = window("town01").unwrap();
    w.tools_press("Fishing").expect("the row");
    idle(&mut w, 60);
    let world = &mut w.session_mut().host.world;
    world.minigames.fishing.as_mut().unwrap().record.points = 250;
    assert_eq!(reload(&mut w).minigames.fishing_points, 250);
}
