//! Fleeing a battle through the pad - the ladder for the action SM's run band
//! (`RunBegin`/`RunWait`/`RunEscape`, retail `FUN_801E295C` states
//! `0x64..0x66`) and the retail escape roll (`FUN_801E791C`,
//! `battle_formulas::escape_roll`).
//!
//! Retail reaches Run from the round-open `Begin | Run` prompt: Right at state
//! `0x1E` opens the flee confirm `0x32`, and Left there takes it. The live loop's
//! `Resolution::RunAway` arm rolls `World::roll_battle_escape` and arms
//! category 5; the SM's `0x64` arm floors every downed party member's
//! liveness at 1 on a successful roll (the mechanism behind "escape restores
//! a Stoned member"), `0x65` routes success to the `0x66` teardown and
//! failure back to the Done band (the action is consumed, the battle goes
//! on).
//!
//! Both arms are driven here: an assured escape (the latched pre-emptive
//! formation advantage `ctx+0x291 == 2`, which sets `roll_p = roll_e` so the
//! compare cannot fail) and a failed roll (party score floored to the
//! minimum, deterministic under the fixed RNG seed).
//!
//! Disc-free: synthetic party + the vanilla monster/formation tables. Runs in
//! CI unconditionally.

use legaia_engine_battle::monster_catalog::{vanilla_formation_table, vanilla_monster_catalog};
use legaia_engine_battle_vm::battle_action::ActionState;
use legaia_engine_battle_vm::status_effects::StatusKind;
use legaia_engine_core::world::{Actor, World};
use legaia_engine_mode::mode::SceneMode;
use legaia_engine_system::input::{InputState, PadButton};

fn build_world() -> World {
    let mut w = World::new();
    while w.actors.len() < 8 {
        w.actors.push(Actor::default());
    }
    w.party.party_count = 3;
    // The zeroed records seed HP 0 / no seat, so they go in FIRST: retail's
    // member walk (`FUN_801DB81C`) hands no ring to a member with no HP.
    w.load_party(legaia_save::Party::zeroed(3));
    for i in 0..3 {
        w.actors[i].active = true;
        w.actors[i].battle.hp = 100;
        w.actors[i].battle.max_hp = 100;
        w.actors[i].battle.liveness = 1;
        w.battle.set_battle_attack(i as u8, 60);
    }
    w.set_formation_table(vanilla_formation_table(), vanilla_monster_catalog());

    w.player_actor_slot = Some(0);
    w.actors[0].move_state.world_x = 300;
    w.actors[0].move_state.world_z = 300;
    w.actors[0].move_state.field_72 = 4096;
    w.locomotion.camera_azimuth = 0;

    use legaia_engine_battle::encounter::{
        EncounterEntry, EncounterSession, EncounterTable, EncounterTracker,
    };
    let mut table = EncounterTable::new("flee_ladder_test");
    table.set_trigger_rate(0xFF);
    table.push(EncounterEntry::new(1, 1));
    let mut session = EncounterSession::new(EncounterTracker::new(table));
    session.transition_frames = 2;
    session.grace_frames = 2;
    w.set_encounter_session(Some(session));

    w.mode = SceneMode::Field;
    w.toggles.live_gameplay_loop = true;
    w.battle.player_driven = true;
    w
}

fn enter_battle(w: &mut World) {
    let up = InputState::mask_of([PadButton::Up]);
    for _ in 0..6000 {
        w.set_pad(up);
        let _ = w.tick();
        if w.mode == SceneMode::Battle {
            return;
        }
    }
    panic!("no encounter triggered in 6000 field ticks");
}

/// Wait for the party command session (the round prompt) to open.
fn wait_for_prompt(w: &mut World) {
    for _ in 0..0x100 {
        if w.battle.command.is_some() {
            return;
        }
        w.set_pad(0);
        let _ = w.tick();
    }
    panic!("no command session opened");
}

fn press(w: &mut World, b: PadButton, trace: &mut Vec<u8>) {
    // The menu SM reads no pad while the prompt's glide is in flight
    // (`BattleState::battle_command_pad_held`): wait it out, as a player does.
    for _ in 0..64 {
        if !w.battle.battle_command_pad_held() {
            break;
        }
        w.set_pad(0);
        let _ = w.tick();
    }
    w.set_pad(InputState::mask_of([b]));
    let _ = w.tick();
    trace.push(w.battle_ctx.action_state);
    w.set_pad(0);
    let _ = w.tick();
    trace.push(w.battle_ctx.action_state);
}

fn idle_ticks(w: &mut World, n: usize, trace: &mut Vec<u8>) {
    for _ in 0..n {
        w.set_pad(0);
        let _ = w.tick();
        trace.push(w.battle_ctx.action_state);
    }
}

#[test]
fn assured_escape_runs_the_run_band_and_leaves_the_battle() {
    let mut w = build_world();
    assert_eq!(w.party.record_tally.battles, 0);
    enter_battle(&mut w);
    // The battle setup counts the fight (`FUN_80055B6C`, `0x80055BAC..
    // 0x80055BDC`): the records screen's "No. of Battles".
    assert_eq!(w.party.record_tally.battles, 1, "the encounter is counted");
    wait_for_prompt(&mut w);

    // The latched pre-emptive advantage (`ctx+0x291 == 2`): retail's
    // `FUN_801E791C` reads it at `0x801E7AD8` and sets `roll_p = roll_e`, so
    // the escape compare cannot fail. (The battle-open `Begin` latch cleared
    // the live `+0x290` byte already; this writes the latched copy the roll
    // reads.)
    w.set_battle_formation_latched(
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::Preemptive,
    );

    // A downed member and a petrified member: the `0x64` success arm floors
    // the downed liveness at 1 and the Escaped teardown clears Stone
    // (`cure_stone_on_escape`).
    w.actors[2].battle.hp = 0;
    w.actors[2].battle.liveness = 0;
    w.battle
        .status_effects
        .apply_with_duration(1, StatusKind::Stone, 255);
    // Synthetic outcome-line pieces: the disc's live in PROT 0898 and are
    // never carried.
    w.tables.escape_text = Some(legaia_engine_battle_vm::battle_party_panel::EscapeText {
        team_tail: "+TEAM".into(),
        team_head: String::new(),
        escaped: "+ESCAPED".into(),
        failed: "+FAILED".into(),
        monster_fled: "+FLED".into(),
    });
    w.party.roster.members[0].set_name("Lead");
    let xp_before = w.party.roster.members[0].raw.to_vec();

    // Round prompt: Right opens the flee confirm (`0x1E` -> `0x32`), Left takes it.
    let mut trace: Vec<u8> = Vec::new();
    press(&mut w, PadButton::Right, &mut trace);
    press(&mut w, PadButton::Left, &mut trace);
    // Run band: RunBegin (0x3C-frame banner) -> RunWait -> RunEscape.
    let mut escaped_line = None;
    for _ in 0..0x100 {
        w.set_pad(0);
        let _ = w.tick();
        trace.push(w.battle_ctx.action_state);
        if escaped_line.is_none() {
            escaped_line = w.battle.message_banner.as_ref().map(|b| b.text.clone());
        }
    }
    assert_eq!(
        escaped_line.as_deref(),
        Some("Lead+TEAM+ESCAPED"),
        "record 0x43 shows the escaped line"
    );

    for state in [
        ActionState::Begin,
        ActionState::RunBegin,
        ActionState::RunWait,
        ActionState::RunEscape,
    ] {
        assert!(
            trace.contains(&state.as_byte()),
            "run band never reached {state:?}; trace = {trace:02X?}"
        );
    }
    assert_eq!(
        w.mode,
        SceneMode::Field,
        "a successful escape returns to the field"
    );
    // The teardown writes the party's live HP / MP / SP back into the record
    // (`+0x104..0x110`, the triplet every battle exit syncs) - mask it; the
    // XP + level fields and everything else must be untouched.
    let masked = |raw: &[u8]| {
        let mut v = raw.to_vec();
        v[0x104..0x110].fill(0);
        v
    };
    assert_eq!(
        masked(&w.party.roster.members[0].raw),
        masked(&xp_before),
        "fleeing grants no loot / XP (no victory record write)"
    );
    assert_eq!(
        w.actors[2].battle.liveness, 1,
        "the 0x64 success arm floors a downed member's liveness at 1"
    );
    assert!(
        w.battle.status_effects.statuses(1).is_empty(),
        "the Escaped teardown cures Stone (cure_stone_on_escape)"
    );
    // The roll's success arm counts the flee (`0x801E7B54..0x801E7B68`):
    // the records screen's "No. of Escapes". The fight stays counted once.
    assert_eq!(
        (w.party.record_tally.battles, w.party.record_tally.escapes),
        (1, 1)
    );
}

#[test]
fn failed_escape_consumes_the_turn_and_the_battle_goes_on() {
    let mut w = build_world();
    enter_battle(&mut w);
    wait_for_prompt(&mut w);

    // Force the roll's shape: party SPD 0 at full HP gives a party score of 0
    // (floored to 1), so `roll_p = rand % 1 = 0`; the enemy score is large,
    // so `roll_e = rand % score` is non-zero under this fixed seed and
    // `roll_p < roll_e` fails the escape. Deterministic: the world RNG is
    // seeded, and the roll consumes exactly two draws.
    for i in 0..3 {
        w.battle.speed[i] = 0;
        w.actors[i].battle.hp = w.actors[i].battle.max_hp;
    }
    let monster_slot = w.party.party_count as usize;
    w.battle.speed[monster_slot] = 20000;
    w.rng_state = 0xDEAD_BEEF;
    // No pre-emptive strike off the entry roll, live or latched: that one
    // cannot fail.
    w.set_battle_formation(legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None);
    w.set_battle_formation_latched(
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None,
    );

    let mut trace: Vec<u8> = Vec::new();
    press(&mut w, PadButton::Right, &mut trace);
    press(&mut w, PadButton::Left, &mut trace);
    idle_ticks(&mut w, 0x200, &mut trace);

    // The band ran its failure shape: RunBegin -> RunWait -> Done band, no
    // RunEscape, and the encounter is still live.
    assert!(
        trace.contains(&ActionState::RunBegin.as_byte()),
        "run band never armed; trace = {trace:02X?}"
    );
    assert!(
        !trace.contains(&ActionState::RunEscape.as_byte()),
        "the failed roll must not reach RunEscape"
    );
    assert!(
        trace.contains(&ActionState::DoneCleanup.as_byte()),
        "a failed run is consumed through the Done band; trace = {trace:02X?}"
    );
    assert_eq!(
        w.mode,
        SceneMode::Battle,
        "a failed escape leaves the party in the battle"
    );
    assert_eq!(
        w.party.record_tally.escapes, 0,
        "a failed roll is no escape on the records"
    );
}

/// The failed run's message skip reads the pad pump's 32-vsync held window
/// with the press (`_DAT_8007B874 | _DAT_8007B938`, `0x801E5978..0x801E5990`):
/// a button held through the band cuts the message once the window fills,
/// where an idle pad waits it out. Driven through `World::set_pad`, the pump
/// both play hosts feed.
#[test]
fn a_button_held_through_a_failed_run_cuts_its_message() {
    fn run_wait_ticks(hold: u16) -> usize {
        let mut w = build_world();
        enter_battle(&mut w);
        wait_for_prompt(&mut w);
        for i in 0..3 {
            w.battle.speed[i] = 0;
            w.actors[i].battle.hp = w.actors[i].battle.max_hp;
        }
        let monster_slot = w.party.party_count as usize;
        w.battle.speed[monster_slot] = 20000;
        w.rng_state = 0xDEAD_BEEF;
        // No pre-emptive strike off the entry roll, live or latched: that one
        // cannot fail.
        w.set_battle_formation(legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None);
        w.set_battle_formation_latched(
            legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None,
        );
        let mut trace: Vec<u8> = Vec::new();
        press(&mut w, PadButton::Right, &mut trace);
        press(&mut w, PadButton::Left, &mut trace);
        for _ in 0..0x200 {
            w.set_pad(hold);
            let _ = w.tick();
            trace.push(w.battle_ctx.action_state);
        }
        assert!(
            trace.contains(&ActionState::DoneCleanup.as_byte()),
            "the failed run reached the Done band; trace = {trace:02X?}"
        );
        trace
            .iter()
            .filter(|&&s| s == ActionState::RunWait.as_byte())
            .count()
    }
    let idle = run_wait_ticks(0);
    let held = run_wait_ticks(InputState::mask_of([PadButton::Square]));
    assert!(idle > 0, "the band waited in RunWait");
    assert!(
        held < idle,
        "a held button cuts the failed run's message ({held} vs {idle} ticks)"
    );
}

/// One Run is one roll for the whole party. Retail's `0x64` arm, after the
/// roll, walks the party seats (`i < ctx[+0]`, `0x801E5810..0x801E58A4`) and
/// takes every other living member still holding a turn this round
/// (`+0x16C != 0`, `+0x14C != 0`, not the AI companion `DAT_8007BD10[i] == 4`)
/// out of it: the turn cursor `ctx[+0x1A]` steps past it and its initiative key
/// is zeroed. A failed run therefore spends the party's round: the monsters
/// still act, and the next round opens on the prompt. Without the walk each
/// member dispatched its own Run and re-rolled after the monsters' turns - a
/// failed run that "escaped later".
#[test]
fn a_failed_run_spends_the_whole_partys_round_on_one_roll() {
    let mut w = build_world();
    enter_battle(&mut w);
    wait_for_prompt(&mut w);
    for i in 0..3 {
        w.battle.speed[i] = 0;
        w.actors[i].battle.hp = w.actors[i].battle.max_hp;
    }
    let monster_slot = w.party.party_count as usize;
    w.battle.speed[monster_slot] = 20000;
    w.rng_state = 0xDEAD_BEEF;
    w.set_battle_formation(legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None);
    w.set_battle_formation_latched(
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::None,
    );
    // Synthetic pieces: the disc's live in PROT 0898 and are never carried.
    w.tables.escape_text = Some(legaia_engine_battle_vm::battle_party_panel::EscapeText {
        team_tail: "+TEAM".into(),
        team_head: String::new(),
        escaped: "+ESCAPED".into(),
        failed: "+FAILED".into(),
        monster_fled: "+FLED".into(),
    });
    w.party.roster.members[0].set_name("Lead");
    let mut trace: Vec<u8> = Vec::new();
    press(&mut w, PadButton::Right, &mut trace);
    press(&mut w, PadButton::Left, &mut trace);
    // Play the round out until the next round's prompt opens.
    let mut reopened = false;
    let mut lines: Vec<String> = Vec::new();
    for _ in 0..0x1000 {
        w.set_pad(0);
        let _ = w.tick();
        trace.push(w.battle_ctx.action_state);
        if let Some(b) = &w.battle.message_banner
            && lines.last() != Some(&b.text)
        {
            lines.push(b.text.clone());
        }
        if w.battle.command.is_some() {
            reopened = true;
            break;
        }
    }
    assert!(
        reopened,
        "the next round's prompt opens; trace = {trace:02X?}"
    );
    assert_eq!(w.mode, SceneMode::Battle);
    let run_bands = trace
        .windows(2)
        .filter(|p| p[0] != p[1] && p[1] == ActionState::RunBegin.as_byte())
        .count();
    assert_eq!(
        run_bands, 1,
        "one Run band (one roll) per committed Run; trace = {trace:02X?}"
    );
    // Record `0x43` showed the could-not-escape line (the roster arm: the
    // lead's team), and the Done band's teardown took it down again.
    assert_eq!(lines, vec!["Lead+TEAM+FAILED".to_string()]);
    assert!(
        w.battle.message_banner.is_none(),
        "the line is gone by the next prompt"
    );
}

/// A granted flee pulls the camera's eye in on every battle pass from the
/// roll to the battle's end (`0x800840C0 -= 32 * step`: the run band's
/// `0x64` / `0x65` / `0x66` arms and the sequencer's escape arm), so once
/// the escape shot has landed the eye-Z falls by that much a pass, twice on
/// the teardown's pass.
#[test]
fn a_granted_flee_pulls_the_eye_in_to_the_end() {
    let mut w = build_world();
    enter_battle(&mut w);
    wait_for_prompt(&mut w);
    w.set_battle_formation_latched(
        legaia_engine_battle_vm::battle_formulas::FormationAdvantage::Preemptive,
    );
    let mut trace = Vec::new();
    press(&mut w, PadButton::Right, &mut trace);
    press(&mut w, PadButton::Left, &mut trace);
    let mut rows = Vec::new();
    for _ in 0..0x200 {
        if w.mode != SceneMode::Battle {
            break;
        }
        w.set_pad(0);
        let _ = w.tick();
        if let Some(c) = w.battle.camera.as_ref() {
            rows.push((
                w.battle_ctx.action_state,
                c.pose().tr[2] as i32,
                c.frame_step(),
                w.battle.victory.is_some(),
            ));
        }
    }
    assert_eq!(w.mode, SceneMode::Field);
    // One row a pass: the camera steps once a battle frame.
    rows.dedup();
    // The roll is `0x64`'s (`jal 0x801E791C` at `0x801E57C8`): its pass snaps
    // the eye to `0x2000`, pulls it and walks it one step toward `0`.
    let roll = rows
        .iter()
        .position(|r| r.0 == ActionState::RunWait.as_byte())
        .expect("the band reaches its wait");
    let step = i32::from(rows[roll].2);
    let walk = (0x2000 * step + 0x2F) / 0x30;
    assert!(
        (rows[roll].1 - (0x2000 - 32 * step - walk)).abs() <= 1,
        "{:?}",
        &rows[roll.saturating_sub(2)..roll + 2]
    );
    let landed = rows
        .iter()
        .position(|r| r.0 == ActionState::RunWait.as_byte() && r.1 == 0)
        .expect("the shot lands on its 0 under the wait");
    let tail = &rows[landed..];
    let mut teardown = 0;
    for pair in tail.windows(2) {
        let (a, b) = (pair[0], pair[1]);
        if a.1 == 0 && b.1 == 0 {
            continue; // the yaw still walks: the walk holds TR.z on its endpoint
        }
        let pull = 32 * i32::from(b.2);
        // The teardown's own pass: the SM's pull and the sequencer's.
        let want = if !a.3 && b.3 { 2 * pull } else { pull };
        teardown += u32::from(!a.3 && b.3);
        assert_eq!(a.1 - b.1, want, "{a:?} -> {b:?}");
    }
    assert_eq!(teardown, 1, "{tail:?}");
}

/// A monster that runs leaves under its own line on record `0x43`, its
/// display name and the takedown's sentence, up from `0x68` to the pass that
/// leaves the hold `0x6A` (`0x801E7900`, `0x801E5BCC`).
#[test]
fn a_fleeing_monster_leaves_under_its_own_line() {
    let mut w = build_world();
    enter_battle(&mut w);
    wait_for_prompt(&mut w);
    // Synthetic pieces: the disc's live in PROT 0898 and are never carried.
    w.tables.escape_text = Some(legaia_engine_battle_vm::battle_party_panel::EscapeText {
        monster_fled: "+FLED".into(),
        ..Default::default()
    });
    let slot = w.party.party_count;
    let name = w.battle_monster_name(slot, usize::from(slot));
    // The film harness's seam for a monster's run.
    w.battle.inflight_category = 5;
    w.battle.forced_monster_cast = Some((slot, 0));
    w.battle.forced_monster_cast_at_prompt = true;
    let (mut raised_in, mut closing_in, mut line) = (None, None, None);
    for _ in 0..0x400 {
        w.set_pad(0);
        let _ = w.tick();
        if let Some(b) = &w.battle.message_banner {
            raised_in.get_or_insert(w.battle_ctx.action_state);
            line.get_or_insert_with(|| b.text.clone());
            if b.leaving() {
                closing_in.get_or_insert(w.battle_ctx.action_state);
            }
        }
        if closing_in.is_some() {
            break;
        }
    }
    assert_eq!(line, Some(format!("{name}+FLED")));
    assert_eq!(raised_in, Some(ActionState::CaptureWait.as_byte()));
    assert_eq!(closing_in, Some(ActionState::CaptureEnd.as_byte()));
    assert_eq!(w.actors[usize::from(slot)].battle.liveness, 0);
}
