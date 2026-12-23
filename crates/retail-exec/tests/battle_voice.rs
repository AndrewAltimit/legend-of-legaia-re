//! The battle XA seek-ahead pass `FUN_8004DA00` against
//! `legaia_engine_battle_vm::battle_voice::battle_voice_step`: random gates,
//! seats, action classes and spell ids over the shipped spell table, the
//! drive seek `FUN_8003EAE4` hooked to record the clip and the passive sweep
//! the pass ends on stubbed. Compared: the clip sought (or none), the latch
//! `_DAT_8007BDB0` and the drive-state word the seek clears.

use crate::common::{Rng, scus_cpu};
use legaia_engine_battle_vm::battle_voice::{
    BattleVoiceAction, BattleVoiceCtx, BattleVoiceStep, BattleVoiceTables, battle_voice_step,
};
use psx_retail_exec::{A1, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const PASS: u32 = 0x8004_DA00;
const SEEK: u32 = 0x8003_EAE4;
const SWEEP: u32 = 0x8004_CE2C;
const CD_BUSY: u32 = 0x8007_BC20;
const STREAM_GATE: u32 = 0x8007_BD71;
const LATCH: u32 = 0x8007_BDB0;
const CTX_PTR: u32 = 0x8007_BD24;
const ACTORS: u32 = 0x801C_9370;
const CTX: u32 = 0x8010_0000;
const ACTOR: u32 = 0x8010_1000;

#[test]
fn the_battle_voice_seek_matches_retail() {
    differential!(scus(PASS));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    let sought = Rc::new(RefCell::new(None));
    let s = sought.clone();
    cpu.hook(SEEK, move |r, _| *s.borrow_mut() = Some(r.r[A1]));
    cpu.hook(SWEEP, |_, _| {});
    cpu.mem.wr32(CTX_PTR, CTX);
    let spell_class: Vec<u8> = (0..256u32)
        .map(|id| cpu.mem.rd8(0x8007_54C8 + id * 12))
        .collect();
    let mut rng = Rng(0x564F_4943);
    let mut seen = [0usize; 3];
    for case in 0..20_000 {
        let pick = |rng: &mut Rng, rare: u32| rng.below(rare) == 0;
        let cd_busy = pick(&mut rng, 10);
        let gate = if pick(&mut rng, 10) {
            rng.next() as u8
        } else {
            0xFF
        };
        let latch = if pick(&mut rng, 4) {
            rng.below(0x30) as i32
        } else {
            -1
        };
        let ctx = BattleVoiceCtx {
            suppress: if pick(&mut rng, 10) {
                1 + rng.below(255) as u8
            } else {
                0
            },
            side_band_stage: if pick(&mut rng, 10) {
                1 + rng.below(255) as u8
            } else {
                0
            },
            phase: if pick(&mut rng, 10) {
                0x5A
            } else {
                rng.next() as u8
            },
            seat: rng.below(8) as u8,
        };
        let action = BattleVoiceAction {
            class: rng.below(7) as u8,
            id: rng.next() as u8,
        };
        let party_order: Vec<u8> = (0..3).map(|_| 1 + rng.below(4) as u8).collect();
        let monster_index: Vec<u8> = (0..8).map(|_| rng.next() as u8).collect();
        let monster_clips: Vec<u8> = (0..256).map(|_| rng.next() as u8).collect();

        cpu.mem.wr32(CD_BUSY, u32::from(cd_busy));
        cpu.mem.wr8(STREAM_GATE, gate);
        cpu.mem.wr32(LATCH, latch as u32);
        cpu.mem.wr8(CTX + 0x26B, ctx.suppress);
        cpu.mem.wr8(CTX + 0x276, ctx.side_band_stage);
        cpu.mem.wr8(CTX + 7, ctx.phase);
        cpu.mem.wr8(CTX + 0x274, ctx.seat);
        for i in 0..8 {
            cpu.mem.wr32(ACTORS + 4 * i, ACTOR);
        }
        cpu.mem.wr8(ACTOR + 0x1DE, action.class);
        cpu.mem.wr8(ACTOR + 0x1DF, action.id);
        cpu.mem.load(0x8007_BD09, &monster_index);
        cpu.mem.load(0x8007_BD10, &party_order);
        cpu.mem.load(0x8007_87AF, &monster_clips);
        // The party order sits right past the monster indices: seats 7.. read it.
        let monster_index: Vec<u8> = cpu.mem.read(0x8007_BD09, 8);
        *sought.borrow_mut() = None;

        assert_eq!(cpu.call(PASS, &[]), Stop::Returned);
        let port = battle_voice_step(
            cd_busy,
            gate,
            latch,
            ctx,
            action,
            BattleVoiceTables {
                party_order: &party_order,
                monster_index: &monster_index,
                monster_clips: &monster_clips,
                spell_class: &spell_class,
            },
        );
        let at =
            format!("case {case}: {ctx:?} {action:?} busy {cd_busy} gate {gate:#x} latch {latch}");
        let got_latch = cpu.mem.rd32(LATCH) as i32;
        match port {
            BattleVoiceStep::Arm { clip } => {
                assert_eq!(*sought.borrow(), Some(u32::from(clip)), "{at}");
                assert_eq!(got_latch, i32::from(clip), "{at}");
                assert_eq!(
                    cpu.mem.rd32(CD_BUSY),
                    0,
                    "{at}: the seek clears the drive word"
                );
                seen[0] += 1;
            }
            BattleVoiceStep::ClearLatch => {
                assert_eq!(*sought.borrow(), None, "{at}");
                assert_eq!(got_latch, -1, "{at}");
                seen[1] += 1;
            }
            BattleVoiceStep::Hold => {
                assert_eq!(*sought.borrow(), None, "{at}");
                assert_eq!(got_latch, latch, "{at}");
                seen[2] += 1;
            }
        }
    }
    assert!(seen.iter().all(|&n| n > 1000), "{seen:?}");
}

/// The world's wiring of the pass (`World::tick_voice_seek_selector`) against
/// `FUN_8004DA00` run on the RAM that world stands for: the acting seat
/// `ctx[+0x274]` (the parked pick, else the acting actor), a party seat's
/// category `+0x1DE` / id `+0x1DF` as its commit stamps them (a pending
/// round-flow command, a delegated Rage seat's Attack, or the dispatched
/// actor's own bytes; `0` for the AI companion ahead of her seed pass), its 1-based party slot `0x8007BD10`, a monster seat's
/// formation cell `0x8007BD09` over the disc's `0x800787AF` table, the drive
/// word `0x8007BC20` (a clip still reading), the battle-end byte, the
/// side-band stage and the action state. Compared: the clip sought and the
/// latch left.
#[test]
fn the_world_selector_seeks_what_retail_does() {
    use legaia_engine_battle_loop::round_flow::PendingPartyAction as P;
    use legaia_engine_core::world::World;
    differential!(scus(PASS));
    let (Some(mut cpu), Some(scus)) = (scus_cpu(), crate::common::scus()) else {
        return;
    };
    let sought = Rc::new(RefCell::new(None));
    let s = sought.clone();
    cpu.hook(SEEK, move |r, _| *s.borrow_mut() = Some(r.r[A1]));
    cpu.hook(SWEEP, |_, _| {});
    cpu.mem.wr32(CTX_PTR, CTX);
    let scus: std::sync::Arc<[u8]> = scus.into();
    let mut rng = Rng(0x5345_454B);
    let mut seen = [0usize; 3];
    for case in 0..4000 {
        let pick = |rng: &mut Rng, rare: u32| rng.below(rare) == 0;
        let mut w = World::new();
        w.tables.scus = Some(scus.clone());
        let party = 1 + rng.below(3) as u8;
        let monsters = 1 + rng.below(5) as u8;
        w.party.party_count = party;
        w.party.active_party = (0..3).map(|_| rng.below(4) as u8).collect();
        while w.actors.len() < usize::from(party + monsters) {
            w.actors.push(Default::default());
        }
        for (i, a) in w.actors.iter_mut().enumerate() {
            a.battle.action_category = rng.below(7) as u8;
            a.battle.params[0] = rng.next() as u8;
            a.battle_monster_id = (i >= usize::from(party)).then(|| rng.below(0x100) as u16);
        }
        for p in 0..usize::from(party) {
            w.battle.round_flow.pending[p] = match rng.below(9) {
                0 => Some(P::Attack { target: 3 }),
                1 => Some(P::Spell {
                    spell_id: rng.next() as u8,
                    target_row: legaia_engine_battle::target_picker::CursorRow::Enemy,
                    target_slot: 3,
                }),
                2 => Some(P::Item {
                    item_id: rng.next() as u8,
                    used_slots: Vec::new(),
                }),
                3 => Some(P::Spirit),
                4 => Some(P::Run),
                5 => Some(P::StandBy),
                _ => None,
            };
        }
        w.battle_ctx.delegated_seats = if pick(&mut rng, 6) {
            rng.next() as u8 & 7
        } else {
            0
        };
        let seat = rng.below(u32::from(party + monsters)) as u8;
        w.battle_ctx.active_actor = seat;
        w.battle_ctx.menu_open = if pick(&mut rng, 8) { 1 } else { 0 };
        w.battle_ctx.action_state = if pick(&mut rng, 8) {
            0x5A
        } else {
            rng.next() as u8
        };
        w.audio.battle_xa_busy_frames = if pick(&mut rng, 8) { 3 } else { 0 };
        let latch = if pick(&mut rng, 4) {
            rng.below(0x20) as i32
        } else {
            -1
        };
        w.battle.voice_seek_latch = latch;

        // The RAM that world stands for.
        let retail_seat = if seat < party {
            seat
        } else {
            3 + (seat - party)
        };
        let (class, id) = if seat < party {
            if w.battle_ctx.delegated_seats & (1 << seat) != 0 {
                (3, 0)
            } else if w.party.active_party[usize::from(seat)] == 3
                && w.battle_ctx.action_state < 0xC
            {
                // The AI companion's action is rolled by the seed pass `0x0C`
                // (`jal 0x801EED1C` at `0x801E2C7C`).
                (0, 0)
            } else {
                match &w.battle.round_flow.pending[usize::from(seat)] {
                    Some(P::Attack { .. } | P::Art { .. }) => (3, 0),
                    Some(P::Spell { spell_id, .. }) => (2, *spell_id),
                    Some(P::Item { item_id, .. }) => (1, *item_id),
                    Some(P::Spirit) => (4, 0),
                    Some(P::Run) => (5, 0),
                    Some(P::StandBy) => (0, 0),
                    None => {
                        let a = &w.actors[usize::from(seat)];
                        (a.battle.action_category, a.battle.params[0])
                    }
                }
            }
        } else {
            (0, 0)
        };
        cpu.mem
            .wr32(CD_BUSY, u32::from(w.audio.battle_xa_busy_frames != 0));
        cpu.mem.wr8(STREAM_GATE, 0xFF);
        cpu.mem.wr32(LATCH, latch as u32);
        cpu.mem.wr8(CTX + 0x26B, 0);
        cpu.mem.wr8(CTX + 0x276, w.battle_ctx.menu_open);
        cpu.mem.wr8(CTX + 7, w.battle_ctx.action_state);
        cpu.mem.wr8(CTX + 0x274, retail_seat);
        for i in 0..8 {
            cpu.mem.wr32(ACTORS + 4 * i, ACTOR);
        }
        cpu.mem.wr8(ACTOR + 0x1DE, class);
        cpu.mem.wr8(ACTOR + 0x1DF, id);
        let mut cells = [0u8; 8];
        let mut order = [0u8; 3];
        for e in 0..party + monsters {
            if e < party {
                let slot = w
                    .party
                    .active_party
                    .get(usize::from(e))
                    .copied()
                    .unwrap_or(e);
                order[usize::from(e)] = slot + 1;
            } else if let Some(m) = w.actors[usize::from(e)].battle_monster_id {
                cells[usize::from(3 + e - party)] = m as u8;
            }
        }
        cpu.mem.load(0x8007_BD09, &cells);
        cpu.mem.load(0x8007_BD10, &order);
        *sought.borrow_mut() = None;
        assert_eq!(cpu.call(PASS, &[]), Stop::Returned);

        let port = w.drive_voice_seek_selector();
        let at = format!("case {case}: seat {seat} of {party}+{monsters} class {class} id {id:#x}");
        assert_eq!(
            port.map(u32::from),
            *sought.borrow(),
            "{at}: the clip sought"
        );
        assert_eq!(
            w.battle.voice_seek_latch,
            cpu.mem.rd32(LATCH) as i32,
            "{at}: the latch"
        );
        seen[match (port, w.battle.voice_seek_latch) {
            (Some(_), _) => 0,
            (None, -1) => 1,
            _ => 2,
        }] += 1;
    }
    assert!(seen.iter().all(|&n| n > 200), "{seen:?}");
}
