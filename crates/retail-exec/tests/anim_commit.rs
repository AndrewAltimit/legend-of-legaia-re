//! The battle anim commit `FUN_8004AD80` run from its entry for the
//! reaction and action entries of party and monster seats, every call out of
//! it stubbed, against the two kernels that port its commit-time arms:
//! `recommit_cue_cursor` (the cue cursor `+0x1F6`) and `commit_tag_ladder`
//! (the staged entry's tag rewrite, its `+0x56` bump, the next `+0x1DA` and
//! the `+0x1DC` flag write), with the commit's plain stores beside them (the
//! node's entry pointer and cursor, `+0x1D9`, `+0x21B`, `+0x176`).
//!
//! Kept off the paths the kernels do not cover: the monster death arm (its
//! own differential, `death_spoils`), the party art entries `>= 0x10`, and
//! the acting seat's tail (`ctx[+0x13]` names no seat).

use crate::common::{Rng, scus_cpu};
use legaia_engine_battle_loop::clip_ladder::{
    AnimFlagWrite, LadderInputs, commit_tag_ladder, recommit_cue_cursor,
};
use psx_retail_exec::Stop;

const COMMIT: u32 = 0x8004_AD80;
const COMMIT_END: u32 = 0x8004_C140;
const CTX_PTR: u32 = 0x8007_BD24;
const FIRST_MONSTER: u32 = 0x8007_BD0C;
const ACTORS: u32 = 0x801C_9370;
const PARTY_RECORDS: u32 = 0x801C_9360;
const MONSTER_TABLES: u32 = 0x801C_9348;
const CTX: u32 = 0x8012_0000;
const ACTOR: u32 = 0x8013_0000;
const NODE: u32 = 0x8014_0000;
const TABLE: u32 = 0x8014_1000;
const ENTRIES: u32 = 0x8015_0000;

#[test]
fn the_commit_seeds_the_cue_cursor_and_walks_the_ladder() {
    differential!(scus(COMMIT));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub_outside = Some((COMMIT, COMMIT_END));
    let mut rng = Rng(0x434F_4D4D);
    let (mut skipped, mut rewritten, mut staged) = (0, 0, 0);
    for round in 0..20000 {
        let seat = rng.below(8);
        let party = seat < 3;
        for o in (0..0x1000).step_by(4) {
            cpu.mem.wr32(CTX + o, 0);
        }
        cpu.mem.wr32(CTX_PTR, CTX);
        cpu.mem.wr8(CTX + 0x13, 0xFF);
        cpu.mem.wr8(CTX + 0x269, rng.below(2) as u8);
        let first_monster = [0xB3, 0xB5, 0x12, 0x40][rng.below(4) as usize];
        cpu.mem.wr8(FIRST_MONSTER, first_monster);
        for s in 0..8 {
            cpu.mem.wr32(ACTORS + 4 * s, ACTOR);
        }
        for o in (0..0x400).step_by(4) {
            cpu.mem.wr32(ACTOR + o, rng.next() & 0x00FF_00FF);
        }
        // The entries: sixteen of them, each a tag, a first cue, a loop byte.
        let count = if party { 0x10 } else { 0x20 };
        for k in 0..count {
            let e = ENTRIES + k * 0x100;
            for o in (0..0x100).step_by(4) {
                cpu.mem.wr32(e + o, 0);
            }
            cpu.mem.wr8(e, rng.below(10) as u8);
            cpu.mem.wr16(e + 0x56, rng.below(0xC8) as u16);
            cpu.mem.wr8(e + 0x84, rng.below(0x20) as u8);
            cpu.mem.wr8(e + 0x77, 0);
            cpu.mem.wr8(e + 0x87, 0);
            if party {
                cpu.mem.wr32(TABLE + 4 * k, e);
            } else {
                // A monster's record carries its entry pointers from `+0x4C`
                // (`lw v0,0x4c(v0)` after the index add, `0x8004BDCC`).
                cpu.mem.wr32(TABLE + 0x4C + 4 * k, e);
            }
        }
        if party {
            cpu.mem.wr32(PARTY_RECORDS + 4 * seat, TABLE);
        } else {
            cpu.mem.wr32(MONSTER_TABLES + 4 * (seat - 3), TABLE);
            cpu.mem.wr32(MONSTER_TABLES, TABLE);
        }
        let current = rng.below(count) as u8;
        let staged_entry = if rng.below(3) == 0 {
            current
        } else {
            rng.below(if party { 0x10 } else { count }) as u8
        };
        let map: [u8; 5] = std::array::from_fn(|_| {
            if rng.below(2) == 0 {
                staged_entry
            } else {
                rng.below(count) as u8
            }
        });
        let window = rng.below(2) != 0;
        let hp_zero = rng.below(3) == 0;
        let getup = rng.below(count) as u8;
        cpu.mem.wr8(ACTOR + 0x1D9, current);
        cpu.mem.wr8(ACTOR + 0x1DA, staged_entry);
        cpu.mem.wr8(ACTOR + 0x1DB, staged_entry);
        for (k, &m) in map.iter().enumerate() {
            cpu.mem.wr8(ACTOR + 0x1EF + k as u32, m);
        }
        cpu.mem.wr8(ACTOR + 0x1F7, u8::from(window));
        cpu.mem.wr16(
            ACTOR + 0x14C,
            if hp_zero {
                0
            } else {
                1 + rng.below(999) as u16
            },
        );
        cpu.mem.wr8(ACTOR + 0x1F2, getup);
        let flags = rng.next() as u8;
        cpu.mem.wr8(ACTOR + 0x1DC, flags);
        // The node: its seat and the entry it played, whose tag keeps the
        // monster death arm shut.
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(NODE + o, 0);
        }
        cpu.mem.wr16(NODE + 0x5A, seat as u16);
        let old = ENTRIES + 0x3F00;
        cpu.mem.wr8(old, 1);
        cpu.mem.wr32(NODE + 0x4C, old);
        cpu.mem.wr16(NODE + 0x68, 0x123);

        let new_entry = ENTRIES + u32::from(staged_entry) * 0x100;
        let tag = cpu.mem.rd8(new_entry);
        let first_cue = cpu.mem.rd16(new_entry + 0x56);
        let loop_byte = cpu.mem.rd8(new_entry + 0x84);

        assert_eq!(cpu.call(COMMIT, &[NODE]), Stop::Returned, "round {round}");

        let at =
            format!("round {round} seat {seat} entry {staged_entry:#x} tag {tag} hp0 {hp_zero}");
        let cursor = recommit_cue_cursor(map, current, staged_entry, window, party, first_cue);
        assert_eq!(cpu.mem.rd8(ACTOR + 0x1F6), cursor, "cue cursor, {at}");
        let w = commit_tag_ladder(LadderInputs {
            tag,
            hp_zero,
            party,
            first_monster,
            getup_entry: getup,
        });
        assert_eq!(cpu.mem.rd32(NODE + 0x4C), new_entry, "node entry, {at}");
        assert_eq!(cpu.mem.rd16(NODE + 0x68), 0, "node cursor, {at}");
        assert_eq!(cpu.mem.rd8(ACTOR + 0x1D9), staged_entry, "{at}");
        assert_eq!(cpu.mem.rd8(ACTOR + 0x21B), loop_byte, "{at}");
        assert_eq!(
            cpu.mem.rd16(ACTOR + 0x176),
            u16::from(loop_byte) << 4,
            "{at}"
        );
        assert_eq!(cpu.mem.rd8(new_entry), w.tag, "tag, {at}");
        assert_eq!(
            cpu.mem.rd16(new_entry + 0x56),
            first_cue + u16::from(w.bump_entry_56),
            "first cue, {at}"
        );
        assert_eq!(
            cpu.mem.rd8(ACTOR + 0x1DA),
            w.next.unwrap_or(staged_entry),
            "next entry, {at}"
        );
        let want_flags = match w.flags {
            AnimFlagWrite::Keep => flags,
            AnimFlagWrite::Clear => 0,
            AnimFlagWrite::Or(b) => flags | b,
        };
        assert_eq!(cpu.mem.rd8(ACTOR + 0x1DC), want_flags, "flags, {at}");
        skipped += usize::from(cursor == 1);
        rewritten += usize::from(w.tag != tag);
        staged += usize::from(w.next.is_some());
    }
    assert!(
        skipped > 500 && rewritten > 100 && staged > 1000,
        "skipped {skipped} rewritten {rewritten} staged {staged}"
    );
}

const SEATS: u32 = 0x8007_BD10;
const MARKS: u32 = 0x801F_6990;
const BANK: u32 = 0x8016_0000;
const SHOUT: u32 = 0x8004_C140;
const VOICE: u32 = 0x8004_FCC8;
const RAND: u32 = 0x8005_6798;

/// A party seat committing a staged id `>= 0x10`, from the commit's entry:
/// the install slot and the bank record it points at
/// (`anim_vm::resolve_staged_anim` over the art bank's layout), the
/// SpecialStarter's voices, banner stage and `rand()` draw
/// (`arts_voice_cue::starter_commit_voice_ids`), and whether the shout
/// selector is called and with what (`arts_voice_cue::shout_call_args`).
#[test]
fn the_commit_installs_a_party_art_as_retail_does() {
    use legaia_actor_formats::battle_char_assembly::{
        ART_ANIM_ID_BASE, ART_ENTRY_OFFSET, ART_RECORD_STRIDE,
    };
    use legaia_engine_battle::arts_voice_cue::{shout_call_args, starter_commit_voice_ids};
    use legaia_engine_vm::anim_vm::{StagedAnimTarget, resolve_staged_anim};
    use std::cell::{Cell, RefCell};
    use std::rc::Rc;

    differential!(scus(COMMIT));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub_outside = Some((COMMIT, COMMIT_END));
    let voices = Rc::new(RefCell::new(Vec::new()));
    let sink = voices.clone();
    cpu.hook(VOICE, move |r, _| sink.borrow_mut().push(r.r[4] as u16));
    let shouts = Rc::new(RefCell::new(Vec::new()));
    let sink = shouts.clone();
    cpu.hook(SHOUT, move |r, _| {
        sink.borrow_mut()
            .push((r.r[4] as u8, r.r[5] as u8, r.r[6] as u8))
    });
    let state = Rc::new(Cell::new(0u32));
    let stream = state.clone();
    cpu.hook(RAND, move |r, _| {
        let next = stream.get().wrapping_mul(0x41C6_4E6D).wrapping_add(0x3039);
        stream.set(next);
        r.r[2] = (next >> 16) & 0x7FFF;
    });
    let mut rng = Rng(0x4152_5453);
    let (mut starters, mut fanfares, mut shouted, mut banners) = (0, 0, 0, 0);
    for round in 0..30000 {
        let seat = rng.below(3);
        for o in (0..0x400).step_by(4) {
            cpu.mem.wr32(CTX + o, 0);
        }
        cpu.mem.wr32(CTX_PTR, CTX);
        let acting = if rng.below(5) == 0 { 0xFF } else { seat };
        cpu.mem.wr8(CTX + 0x13, acting as u8);
        let cursor = rng.below(6) as u8;
        cpu.mem.wr8(CTX + 0x15, cursor);
        let stage = [0u8, 0, 0, 1, 2, 3][rng.below(6) as usize];
        cpu.mem.wr8(CTX + 0x28B, stage);
        let seat_flag = rng.below(4) == 0;
        cpu.mem.wr8(CTX + 0x28D + seat, u8::from(seat_flag));
        let solo = rng.below(3) == 0;
        cpu.mem.wr8(CTX + 0x243, u8::from(solo));
        let mark = [0u32, 0, 0, 3, 0x0102][rng.below(5) as usize];
        for k in 0..8 {
            cpu.mem.wr32(MARKS - 4 + 4 * k, 0);
        }
        cpu.mem
            .wr32(MARKS + (u32::from(cursor).wrapping_sub(1)) * 4, mark);
        let ids: [u8; 3] = std::array::from_fn(|_| 1 + rng.below(4) as u8);
        for (i, id) in ids.iter().enumerate() {
            cpu.mem.wr8(SEATS + i as u32, *id);
        }
        for s in 0..8 {
            cpu.mem.wr32(ACTORS + 4 * s, ACTOR + 0x400 * s);
        }
        let actor = ACTOR + 0x400 * seat;
        for o in (0..0x400).step_by(4) {
            cpu.mem.wr32(actor + o, 0);
        }
        // The staged id: the SpecialStarter often, the rest of the bank's range.
        let q = if rng.below(3) == 0 {
            0x1A
        } else {
            ART_ANIM_ID_BASE + rng.below(0x30) as u8
        };
        let category = rng.below(5) as u8;
        cpu.mem.wr8(actor + 0x1DE, category);
        let mut queue = [0u8; 0x20];
        for b in queue.iter_mut() {
            *b = [0x19, 0x1C, 0x1D, 0x1E, 0x1F, 0x20, 0x01, 0x30][rng.below(8) as usize];
        }
        for (k, b) in queue.iter().enumerate() {
            cpu.mem.wr8(actor + 0x1DF + k as u32, *b);
        }
        cpu.mem.wr8(actor + 0x1D9, rng.below(0x10) as u8);
        cpu.mem.wr8(actor + 0x1DA, q);
        cpu.mem.wr8(actor + 0x1DB, q);
        cpu.mem.wr16(actor + 0x14C, 1 + rng.below(999) as u16);
        // The seat's action table, whose `+0x58` names the art bank.
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(TABLE + o, 0);
        }
        cpu.mem.wr32(TABLE + 0x58, BANK);
        cpu.mem.wr32(PARTY_RECORDS + 4 * seat, TABLE);
        for o in (0..0x3800).step_by(4) {
            cpu.mem.wr32(BANK + o, 0);
        }
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(NODE + o, 0);
        }
        cpu.mem.wr16(NODE + 0x5A, seat as u16);
        let old = ENTRIES + 0x3F00;
        cpu.mem.wr8(old, 1);
        cpu.mem.wr32(NODE + 0x4C, old);
        let seed = rng.next();
        state.set(seed);
        voices.borrow_mut().clear();
        shouts.borrow_mut().clear();

        assert_eq!(cpu.call(COMMIT, &[NODE]), Stop::Returned, "round {round}");

        let at = format!(
            "round {round} seat {seat} acting {acting} q {q:#x} cursor {cursor} stage {stage} \
             flag {seat_flag} mark {mark:#x} solo {solo} ids {ids:?}"
        );
        // The install.
        let StagedAnimTarget::ArtBank { record, slot } = resolve_staged_anim(q) else {
            panic!("{at}");
        };
        let entry =
            BANK + 4 + u32::from(record) * ART_RECORD_STRIDE as u32 + ART_ENTRY_OFFSET as u32;
        assert_eq!(cpu.mem.rd8(actor + 0x1D9), slot, "slot, {at}");
        assert_eq!(
            cpu.mem.rd32(TABLE + 4 * u32::from(slot)),
            entry,
            "entry, {at}"
        );
        assert_eq!(cpu.mem.rd32(NODE + 0x4C), entry, "node, {at}");
        // The SpecialStarter's voices and banner stage.
        if q == 0x1A {
            // The prologue's `+4` on the acting seat's live stage.
            let found = if stage != 0 && acting == seat {
                stage + 4
            } else {
                stage
            };
            let port_state = Cell::new(seed);
            let mut roll = || {
                let n = port_state
                    .get()
                    .wrapping_mul(0x41C6_4E6D)
                    .wrapping_add(0x3039);
                port_state.set(n);
                (n >> 16) & 0x7FFF
            };
            let char_id = cpu.mem.rd8(SEATS + (acting & 0xFF));
            let next = queue.get(usize::from(cursor)).copied().unwrap_or(0);
            let (ids_port, stage_port) =
                starter_commit_voice_ids(char_id, seat_flag, Some(mark), found, next, &mut roll);
            assert_eq!(*voices.borrow(), ids_port, "voices, {at}");
            assert_eq!(cpu.mem.rd8(CTX + 0x28B), stage_port, "stage, {at}");
            assert_eq!(state.get(), port_state.get(), "rand, {at}");
            starters += 1;
            fanfares += usize::from(state.get() != seed);
        } else {
            assert!(voices.borrow().is_empty(), "{at}");
        }
        banners += usize::from(q >= 0x1B);
        // The shout.
        let port = shout_call_args(&queue, cursor, category, u8::from(solo))
            .map(|(a, f)| (ids[seat as usize], a, f));
        assert_eq!(shouts.borrow().first().copied(), port, "shout, {at}");
        shouted += usize::from(port.is_some());
    }
    assert!(
        starters > 5000 && fanfares > 300 && shouted > 5000 && banners > 5000,
        "{starters} {fanfares} {shouted} {banners}"
    );
}

const RANGE: u32 = 0x8004_E2F0;
const BEARING: u32 = 0x8001_9B28;
const SIN_PTR: u32 = 0x8007_B81C;
const COS_PTR: u32 = 0x8007_B7F8;
const SINE_TABLE: u32 = 0x8007_0A2C;
/// The monsters' record for the snap: entry pointers from `+0x4C`, size
/// class `+0x1F` zero (the World's monsters carry no catalog row).
const MONSTER_RECORD: u32 = 0x8014_2000;

/// The range law `FUN_8004E2F0` over retail RAM, through the port's kernel
/// (`range_metric` has its own differential, `range_metric`).
fn retail_range(m: &mut psx_retail_exec::Memory, attacker: u32, target: u32) -> u16 {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    use legaia_engine_battle_vm::battle_action::motion::{
        PARTY_REACH_OFFSETS, RangeInputs, range_metric,
    };
    if attacker >= 8 || target >= 8 {
        return 1;
    }
    let a = m.rd32(ACTORS + 4 * attacker);
    let t = m.rd32(ACTORS + 4 * target);
    let size = |m: &mut psx_retail_exec::Memory, s: u32| {
        if s < 3 {
            0
        } else {
            let rec = m.rd32(MONSTER_TABLES + 4 * (s - 3));
            m.rd8(rec + 0x1F)
        }
    };
    let inputs = RangeInputs {
        attacker_party: attacker < 3,
        target_party: target < 3,
        attacker_reach: if attacker < 3 {
            PARTY_REACH_OFFSETS[usize::from(m.rd8(SEATS + attacker)) - 1]
        } else {
            0
        },
        attacker_size: size(m, attacker),
        target_size: size(m, target),
        attacker_pos: (m.rd16(a + 0x34) as i16, m.rd16(a + 0x38) as i16),
        target_ref: (m.rd16(t + 0x3C) as i16, m.rd16(t + 0x40) as i16),
    };
    let bearing = bearing_12bit_approx(
        inputs.target_ref.1,
        inputs.target_ref.0,
        inputs.attacker_pos.1,
        inputs.attacker_pos.0,
    );
    let angle = legaia_engine_battle_vm::battle_approach::approach_angle(bearing) as u16;
    let (sin, cos) = legaia_engine_system::trig::trig12(angle);
    range_metric(&inputs, sin, cos)
}

/// The commit's strike-loop reach snap (`0x8004BF7C..0x8004C118`) from its
/// entry, against `World::commit_reach_snap` through `BattleArmDrivers`: the
/// gate (state `0x1E`, the acting seat, as the World caller applies it), the
/// forward walk onto the reach's edge from out of range, the backward walk
/// out of it from in range, the facing each step stores and the live pair
/// it leaves. The range law and the bearing answer through the port's
/// kernels, each held to retail by its own differential.
#[test]
fn the_commit_snaps_the_striker_onto_its_reach_as_retail_does() {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    use legaia_engine_core::world::World;
    use legaia_engine_core::world::arm_drivers::BattleArmDrivers;
    use legaia_save::Party;

    differential!(scus(COMMIT));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub_outside = Some((COMMIT, COMMIT_END));
    cpu.hook(RANGE, |r, m| {
        r.r[2] = u32::from(retail_range(m, r.r[4], r.r[5]));
    });
    cpu.hook(BEARING, |r, _| {
        let [a0, a1, a2, a3] = [4, 5, 6, 7].map(|i| r.r[i] as i16);
        r.r[2] = u32::from(bearing_12bit_approx(a0, a1, a2, a3));
    });
    let clean = cpu.mem.clone();
    let mut rng = Rng(0x534E_4150);
    let (mut forward, mut back, mut gated) = (0, 0, 0);
    for round in 0..6000 {
        let slot = rng.below(5);
        let target = loop {
            let t = rng.below(5);
            if t != slot {
                break t;
            }
        };
        let state = if rng.below(5) == 0 { 0x1F } else { 0x1E };
        let acting = if rng.below(6) == 0 {
            (slot + 1) % 5
        } else {
            slot
        };
        let reach = [0x80i16, 0x200, 0x600][rng.below(3) as usize];
        let mut c = || (rng.below(2 * reach as u32) as i32 - i32::from(reach)) as i16;
        let live: Vec<(i16, i16)> = (0..5).map(|_| (c(), c())).collect();
        let seat: Vec<(i16, i16)> = (0..5).map(|_| (c(), c())).collect();
        let facing = rng.below(0x1000) as u16;

        cpu.mem = clean.clone();
        cpu.mem.wr32(CTX_PTR, CTX);
        cpu.mem.wr8(CTX + 7, state);
        cpu.mem.wr8(CTX + 0x13, acting as u8);
        cpu.mem.wr32(SIN_PTR, SINE_TABLE);
        cpu.mem.wr32(COS_PTR, SINE_TABLE + 0x800);
        for s in 0..3u32 {
            cpu.mem.wr8(SEATS + s, s as u8 + 1);
        }
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(TABLE + o, 0);
            cpu.mem.wr32(NODE + o, 0);
        }
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(MONSTER_RECORD + o, 0);
        }
        for k in 0..0x20 {
            cpu.mem.wr32(TABLE + 4 * k, ENTRIES);
            cpu.mem.wr32(MONSTER_RECORD + 0x4C + 4 * k, ENTRIES);
        }
        cpu.mem.wr8(ENTRIES, 1);
        for k in 0..5 {
            cpu.mem.wr32(MONSTER_TABLES + 4 * k, MONSTER_RECORD);
        }
        for s in 0..3 {
            cpu.mem.wr32(PARTY_RECORDS + 4 * s, TABLE);
        }
        for s in 0..8u32 {
            let a = ACTOR + s * 0x400;
            cpu.mem.wr32(ACTORS + 4 * s, a);
            for o in (0..0x400).step_by(4) {
                cpu.mem.wr32(a + o, 0);
            }
            if s < 5 {
                let (l, t) = (live[s as usize], seat[s as usize]);
                cpu.mem.wr16(a + 0x34, l.0 as u16);
                cpu.mem.wr16(a + 0x38, l.1 as u16);
                cpu.mem.wr16(a + 0x3C, t.0 as u16);
                cpu.mem.wr16(a + 0x40, t.1 as u16);
            }
        }
        let a = ACTOR + slot * 0x400;
        cpu.mem.wr16(a + 0x14C, 1);
        cpu.mem.wr16(a + 0x46, facing);
        cpu.mem.wr8(a + 0x1DD, target as u8);
        cpu.mem.wr8(a + 0x1DA, 1);
        cpu.mem.wr8(a + 0x1DB, 1);
        cpu.mem.wr16(NODE + 0x5A, slot as u16);
        cpu.mem.wr32(NODE + 0x4C, ENTRIES);
        assert_eq!(cpu.call(COMMIT, &[NODE]), Stop::Returned, "round {round}");
        let retail = (
            cpu.mem.rd16(a + 0x34) as i16,
            cpu.mem.rd16(a + 0x38) as i16,
            cpu.mem.rd16(a + 0x46),
        );

        let mut w = World::new();
        w.load_party(Party::zeroed(3));
        w.enter_battle(3, 2);
        w.party.party_count = 3;
        for s in 0..5 {
            let b = &mut w.actors[s];
            b.battle_monster_id = None;
            b.move_state.world_x = live[s].0;
            b.move_state.world_z = live[s].1;
            b.battle.seat = Some(seat[s]);
        }
        w.actors[slot as usize].battle.active_target = target as u8;
        w.actors[slot as usize].battle.facing_angle = facing;
        // The World caller's gate (`World::commit_staged_battle_anims`):
        // the acting seat, in the strike loop.
        let snaps = state == 0x1E && acting == slot;
        if snaps {
            w.reach_snap(slot as usize);
        }
        let b = &w.actors[slot as usize];
        let port = (
            b.move_state.world_x,
            b.move_state.world_z,
            b.battle.facing_angle,
        );
        let at = format!(
            "round {round}: slot {slot} target {target} state {state:#x} acting {acting} \
             live {live:?} seat {seat:?}"
        );
        assert_eq!(retail, port, "{at}");
        if !snaps {
            gated += 1;
        } else if retail_range_was_out(&live, &seat, slot, target) {
            forward += 1;
        } else {
            back += 1;
        }
    }
    assert!(
        forward > 500 && back > 500 && gated > 500,
        "{forward} {back} {gated}"
    );
}

/// Whether the snap started out of range - which way it walked - read off
/// the world the round seated.
fn retail_range_was_out(live: &[(i16, i16)], seat: &[(i16, i16)], slot: u32, target: u32) -> bool {
    let mut m = psx_retail_exec::Memory::default();
    for s in 0..5u32 {
        let a = ACTOR + s * 0x400;
        m.wr32(ACTORS + 4 * s, a);
        m.wr16(a + 0x34, live[s as usize].0 as u16);
        m.wr16(a + 0x38, live[s as usize].1 as u16);
        m.wr16(a + 0x3C, seat[s as usize].0 as u16);
        m.wr16(a + 0x40, seat[s as usize].1 as u16);
    }
    for k in 0..5 {
        m.wr32(MONSTER_TABLES + 4 * k, MONSTER_RECORD);
    }
    for s in 0..3u32 {
        m.wr8(SEATS + s, s as u8 + 1);
    }
    retail_range(&mut m, slot, target) != 0
}

const SUSTAIN_RELEASE: u32 = 0x8001_7910;
const WIDGET_DESTROY: u32 = 0x8003_19A8;
const ELEMENT_OPEN: u32 = 0x801D_8DE8;
const SOLO: u32 = 0x8004_E13C;
/// The element-`0x4C` label's text pointer (`sw v0,0x74c(a2)`, `a2 =
/// 0x80076C10`) and the spell-name table it reads (`0x800754C8 + id * 12`).
const LABEL_TEXT: u32 = 0x8007_735C;
const SPELL_NAMES: u32 = 0x8007_54C8;

/// A transition commit - the staged id differs from the latched one, the
/// outgoing clip from the incoming one - run from the commit's entry for a
/// party or a monster seat of a seated `World`, against
/// `World::drive_commit_staged_battle_anim`. Compared: the sustained-cue
/// teardown (`jal 0x80017910` when `+0x1DB != +0x1DA`), the latch `+0x1DB`,
/// the party art label's close and the monster move label's close and open
/// (widget `0x21`, element `0x4C` on the incoming entry's `+0x77` spell
/// name), the rate decay `+0x21D` (`8` kept, anything else `4`), the
/// committed and staged ids `+0x1D9` / `+0x1DA`, the solo byte `+0x87`
/// handed to `FUN_8004E13C` and the idle commit's fade re-raise `+0x21C`
/// (`0x8004B6A4..0x8004B6DC`: staged `0`, HP `0`, a Seru absorb staged).
/// Kept off the monster death arm (its own differential) and the tag
/// ladder's rows (the incoming entry's tag is never `2`, `4`, `5`, `7` or
/// `8`; the outgoing one may be `4`, which with a party seat or a live HP
/// skips the death arm). No acting seat (`ctx[+0x13] = 0xFF`).
#[test]
fn a_transition_commit_is_the_worlds() {
    use legaia_actor_formats::monster_archive::MonsterAnimation;
    use legaia_engine_battle_vm::battle_anim_rate::AnimRate;
    use legaia_engine_battle_vm::battle_slot::SeatMap;
    use legaia_engine_core::world::World;
    use legaia_engine_system::sound_state::SfxRingOp;
    use legaia_save::Party;
    use std::cell::RefCell;
    use std::rc::Rc;

    differential!(scus(COMMIT));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub_outside = Some((COMMIT, COMMIT_END));
    let calls = Rc::new(RefCell::new(Vec::<(u32, u32)>::new()));
    for va in [SUSTAIN_RELEASE, WIDGET_DESTROY, ELEMENT_OPEN, SOLO] {
        let sink = calls.clone();
        cpu.hook(va, move |r, _| sink.borrow_mut().push((va, r.r[4])));
    }
    let mut rng = Rng(0x5452_414E);
    let mut failures = Vec::new();
    let (mut released, mut closed, mut opened, mut kept8, mut solos, mut faded, mut recommits) =
        (0, 0, 0, 0, 0, 0, 0);
    for round in 0..20000 {
        let party = 1 + rng.below(3) as u8;
        let monsters = 1 + rng.below(4) as u8;
        let seats = SeatMap::new(party);
        let e = rng.below(u32::from(party + monsters)) as u8;
        let is_party = e < party;
        let r = u32::from(seats.retail(e).get());
        for o in (0..0x400).step_by(4) {
            cpu.mem.wr32(CTX + o, 0);
        }
        cpu.mem.wr32(CTX_PTR, CTX);
        cpu.mem.wr8(CTX + 0x13, 0xFF);
        let seru = u8::from(rng.below(2) == 0);
        cpu.mem.wr8(CTX + 0x269, seru);
        cpu.mem.wr8(FIRST_MONSTER, 0x12);
        for s in 0..8 {
            cpu.mem.wr32(ACTORS + 4 * s, ACTOR);
        }
        for o in (0..0x400).step_by(4) {
            cpu.mem.wr32(ACTOR + o, 0);
        }
        // Party files: entries 0..0x11 (slot 0x11 is the art slot the label
        // close names); the staged id stays a direct entry (< 0x10).
        let count: u32 = if is_party { 0x12 } else { 0x20 };
        let mut clips = Vec::new();
        let mut tags = Vec::new();
        let mut keys = Vec::new();
        for k in 0..count {
            let ent = ENTRIES + k * 0x100;
            for o in (0..0x100).step_by(4) {
                cpu.mem.wr32(ent + o, 0);
            }
            let tag = [0u8, 1, 3, 4, 6, 9][rng.below(6) as usize];
            let key = if is_party {
                0
            } else {
                [0u8, 0, 5, 0x20][rng.below(4) as usize]
            };
            let solo = [0u8, 0, 0, 1, 2][rng.below(5) as usize];
            let lp = rng.below(0x20) as u8;
            cpu.mem.wr8(ent, tag);
            cpu.mem.wr8(ent + 0x77, key);
            cpu.mem.wr8(ent + 0x84, lp);
            cpu.mem.wr8(ent + 0x87, solo);
            tags.push(tag);
            keys.push(key);
            if is_party {
                cpu.mem.wr32(TABLE + 4 * k, ent);
            } else {
                cpu.mem.wr32(TABLE + 0x4C + 4 * k, ent);
            }
        }
        let current = if is_party && rng.below(3) == 0 {
            0x11
        } else {
            rng.below(count) as u8
        };
        // A party seat re-committing its art slot `0x11` goes down the
        // bank arm (`+0x1DA >= 0x10`), which this test leaves alone.
        let staged = match rng.below(6) {
            0 if !(is_party && current >= 0x10) => current,
            1 => 0,
            _ => rng.below(if is_party { 0x10 } else { count }) as u8,
        };
        // The incoming entry stays off the tag ladder.
        if tags[usize::from(staged)] == 4 {
            tags[usize::from(staged)] = 3;
            cpu.mem.wr8(ENTRIES + u32::from(staged) * 0x100, 3);
        }
        let mut hp = if rng.below(3) == 0 {
            0
        } else {
            1 + rng.below(999) as u16
        };
        if !is_party && hp == 0 && tags[usize::from(current)] == 4 {
            hp = 1;
        }
        for k in 0..count as usize {
            let ent = ENTRIES + k as u32 * 0x100;
            let script: Vec<u8> = (0..0x88).map(|o| cpu.mem.rd8(ent + o)).collect();
            clips.push(Some(MonsterAnimation {
                variant_track: Default::default(),
                action_id: tags[k],
                rate: 2,
                attach_key: keys[k],
                solo_flag: script[0x87],
                impact_class: 0,
                effect_script: script,
                part_count: 1,
                frame_count: 1,
                frames: vec![vec![Default::default()]],
            }));
        }
        if is_party {
            cpu.mem.wr32(PARTY_RECORDS + 4 * r, TABLE);
        } else {
            cpu.mem.wr32(MONSTER_TABLES + 4 * (r - 3), TABLE);
        }
        cpu.mem.wr32(MONSTER_TABLES, TABLE);
        let latched = match rng.below(4) {
            0 => staged,
            1 => 0x1A,
            _ => rng.below(0x20) as u8,
        };
        let category = [3u8, 3, 1, 2, 4][rng.below(5) as usize];
        let rate = [0u8, 2, 4, 8, 8, 0x10][rng.below(6) as usize];
        let flag = [0u8, 0, 1, 2, 0xFF][rng.below(5) as usize];
        cpu.mem.wr8(ACTOR + 0x1D9, current);
        cpu.mem.wr8(ACTOR + 0x1DA, staged);
        cpu.mem.wr8(ACTOR + 0x1DB, latched);
        cpu.mem.wr8(ACTOR + 0x1DE, category);
        cpu.mem.wr16(ACTOR + 0x14C, hp);
        cpu.mem.wr8(ACTOR + 0x21D, rate);
        cpu.mem.wr8(ACTOR + 0x21C, flag);
        for o in (0..0x100).step_by(4) {
            cpu.mem.wr32(NODE + o, 0);
        }
        cpu.mem.wr16(NODE + 0x5A, r as u16);
        cpu.mem
            .wr32(NODE + 0x4C, ENTRIES + u32::from(current) * 0x100);
        cpu.mem.wr32(LABEL_TEXT, 0);
        calls.borrow_mut().clear();

        let mut w = World::new();
        w.load_party(Party::zeroed(3));
        w.enter_battle(party, monsters);
        let i = usize::from(e);
        w.battle_ctx.active_actor = 0xFF;
        w.battle_ctx.absorbed_seru = seru;
        w.battle_ctx.gauge_rearm_latch = 0;
        w.battle.move_label_closed = false;
        w.battle.monster_move_label = Some(0xEE);
        // The playing entry's player, whose solo byte a re-commit reads.
        let playing = clips[usize::from(current)]
            .as_ref()
            .and_then(legaia_engine_battle::battle_anim::MonsterAnimPlayer::new_one_shot);
        w.set_actor_battle_action_clips(i, std::sync::Arc::new(clips));
        {
            let a = &mut w.actors[i];
            a.battle_animation = playing;
            if !is_party {
                a.battle_monster_id = Some(1);
            }
            // Retail's `+0x1DB` is two fields on the port: the action
            // channel's `latched_anim` and the latch both clip channels
            // share, which the commit's sustained-cue teardown compares
            // (`World::commit_sustained_teardown`). A seat whose last commit
            // was on the action channel holds the same id in both.
            a.battle_commit_latch = latched;
            let b = &mut a.battle;
            b.current_anim = current;
            b.queued_anim = staged;
            b.latched_anim = latched;
            b.action_category = category;
            b.hp = hp;
            b.anim_rate = AnimRate(rate);
            b.render_flag = flag;
            b.render_color = 0x0010_0401;
        }

        assert_eq!(cpu.call(COMMIT, &[NODE]), Stop::Returned, "round {round}");
        w.drive_commit_staged_battle_anim(i);

        let at = format!(
            "round {round} party {is_party} cur {current:#x} staged {staged:#x} latched {latched:#x} \
             cat {category} hp {hp} seru {seru} rate {rate} flag {flag}"
        );
        let c = calls.borrow();
        let retail_release = c.iter().any(|&(va, _)| va == SUSTAIN_RELEASE);
        let retail_close = c.iter().any(|&(va, a0)| va == WIDGET_DESTROY && a0 == 0x21);
        let retail_open = c.iter().any(|&(va, a0)| va == ELEMENT_OPEN && a0 == 0x4C);
        let retail_solo = c
            .iter()
            .find(|&&(va, _)| va == SOLO)
            .map(|&(_, a0)| a0 as u8);
        let port_release = w
            .take_sfx_ring_ops()
            .iter()
            .any(|op| matches!(op, SfxRingOp::ReleaseSustained));
        let mut check = |what: &str, retail: String, port: String| {
            if retail != port && failures.len() < 12 {
                failures.push(format!("{what}: retail {retail} port {port}, {at}"));
            }
        };
        check(
            "sustained release",
            retail_release.to_string(),
            port_release.to_string(),
        );
        check(
            "shared latch +0x1DB",
            format!("{:#x}", cpu.mem.rd8(ACTOR + 0x1DB)),
            format!("{:#x}", w.actors[i].battle_commit_latch),
        );
        let b = &w.actors[i].battle;
        check(
            "latch +0x1DB",
            format!("{:#x}", cpu.mem.rd8(ACTOR + 0x1DB)),
            format!("{:#x}", b.latched_anim),
        );
        check(
            "rate +0x21D",
            cpu.mem.rd8(ACTOR + 0x21D).to_string(),
            b.anim_rate.get().to_string(),
        );
        // `FUN_8004E13C` (stubbed) dims the bystanders, this seat among
        // them with no acting seat: the fade is compared where it is not
        // called.
        if retail_solo.is_none() {
            check(
                "fade +0x21C",
                cpu.mem.rd8(ACTOR + 0x21C).to_string(),
                b.render_flag.to_string(),
            );
        }
        check(
            "ids +0x1D9/+0x1DA",
            format!(
                "{:?}",
                (cpu.mem.rd8(ACTOR + 0x1D9), cpu.mem.rd8(ACTOR + 0x1DA))
            ),
            format!("{:?}", (b.current_anim, b.queued_anim)),
        );
        if is_party {
            check(
                "art label close",
                retail_close.to_string(),
                w.battle.move_label_closed.to_string(),
            );
        } else {
            // The label as the two calls leave it: opened on the incoming
            // entry's spell name, else closed, else as it stood.
            let incoming = keys[usize::from(staged)];
            let want = if retail_open {
                let name = cpu.mem.rd32(SPELL_NAMES + u32::from(incoming) * 12 + 8);
                assert_eq!(cpu.mem.rd32(LABEL_TEXT), name, "label text, {at}");
                Some(incoming)
            } else if retail_close {
                None
            } else {
                Some(0xEE)
            };
            check(
                "monster label",
                format!("{want:?}"),
                format!("{:?}", w.battle.monster_move_label),
            );
        }
        check(
            "solo byte",
            format!("{:?}", retail_solo.unwrap_or(0)),
            format!("{:?}", w.battle_ctx.gauge_rearm_latch),
        );
        released += usize::from(retail_release);
        closed += usize::from(retail_close);
        opened += usize::from(retail_open);
        kept8 += usize::from(rate == 8);
        solos += usize::from(retail_solo.is_some());
        faded += usize::from(staged == 0 && hp == 0 && seru != 0 && flag != 2);
        recommits += usize::from(staged == current);
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        released > 5000
            && closed > 500
            && opened > 500
            && kept8 > 2000
            && solos > 2000
            && faded > 100
            && recommits > 2000,
        "released {released} closed {closed} opened {opened} kept8 {kept8} solos {solos} \
         faded {faded} recommits {recommits}"
    );
}
