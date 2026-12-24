//! PROT 0955's Void Accessories (`FUN_801F6A28`, action `0x73`) arm 3 off the
//! disc against `void_accessories_tick`: the slot draw, the second draw only a
//! worn slot takes, and on an even one the accessory handed back to the bag,
//! its record byte cleared and the victim's knockdown clip staged.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_cast::cast_module_ticks::{CastActorState, CastModuleCtx, void_accessories_tick};
use psx_retail_exec::{A0, A1, Stop, V0};
use std::cell::{Cell, RefCell};
use std::rc::Rc;

const BODY: u32 = 0x801F_6A28;
const MODULE_BASE: u32 = 0x801F_69D8;
const RAND: u32 = 0x8005_6798;
const ADD_ITEM: u32 = 0x8004_21D4;
const FIND_MARK: u32 = 0x8003_CBF8;
const AGGREGATOR: u32 = 0x8004_2558;
const MESSAGE: u32 = 0x801D_8DE8;
const CTX_PTR: u32 = 0x8007_BD24;
const ACTORS: u32 = 0x801C_9370;
/// The seated party's character ids, one-based.
const CHARS: u32 = 0x8007_BD10;
const COUNTDOWN: u32 = 0x801F_9D28;
/// Character 1's first accessory byte in the live game-state block.
const WORN: u32 = 0x8008_4140 + 5 + 0x75E;
const RECORD: u32 = 0x414;
const CTX: u32 = 0x8012_0000;
const ACTOR: u32 = 0x8013_0000;
const STRIDE: u32 = 0x400;

#[test]
fn void_accessories_strips_what_retail_strips() {
    differential!(prot(955, BODY));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let module = disc.read_entry(955).expect("PROT 0955");
    let rolls = Rc::new(RefCell::new(Vec::<u32>::new()));
    let draws = Rc::new(Cell::new(0usize));
    {
        let (rolls, draws) = (rolls.clone(), draws.clone());
        cpu.hook(RAND, move |r, _| {
            r.r[V0] = rolls.borrow()[draws.get()];
            draws.set(draws.get() + 1);
        });
    }
    let bagged = Rc::new(RefCell::new(Vec::<(u8, u32)>::new()));
    {
        let bagged = bagged.clone();
        cpu.hook(ADD_ITEM, move |r, _| {
            bagged.borrow_mut().push((r.r[A0] as u8, r.r[A1]));
        });
    }
    for va in [FIND_MARK, AGGREGATOR, MESSAGE] {
        cpu.stub(va, 0);
    }
    cpu.mem.wr32(CTX_PTR, CTX);
    let mut rng = Rng(0x564F_4944);
    let (mut stripped, mut kept, mut bare) = (0, 0, 0);
    for round in 0..3000 {
        cpu.mem.load(MODULE_BASE, &module);
        for s in 0..8u32 {
            let a = ACTOR + s * STRIDE;
            cpu.mem.wr32(ACTORS + s * 4, a);
            for b in 0..STRIDE {
                cpu.mem.wr8(a + b, 0);
            }
        }
        let caster = 3 + rng.below(4) as u8;
        let seat = rng.below(3);
        let party = [[1u8, 2, 3], [3, 1, 2], [2, 4, 1]][rng.below(3) as usize];
        for (s, &c) in party.iter().enumerate() {
            cpu.mem.wr8(CHARS + s as u32, c);
        }
        let record = WORN + (u32::from(party[seat as usize]) - 1) * RECORD;
        let worn: Vec<u8> = (0..3)
            .map(|_| [0, 0xA0 + rng.below(0x40) as u8][rng.below(2) as usize])
            .collect();
        for (i, &id) in worn.iter().enumerate() {
            cpu.mem.wr8(record + i as u32, id);
        }
        let va = ACTOR + seat * STRIDE;
        cpu.mem
            .wr8(ACTOR + u32::from(caster) * STRIDE + 0x1DD, seat as u8);
        let restage = rng.below(4) as u8;
        cpu.mem.wr8(va + 0x1F1, 0x0C);
        cpu.mem.wr8(va + 0x1DC, restage);
        cpu.mem.wr8(CTX + 0x13, caster);
        cpu.mem.wr8(CTX + 0x279, 3);
        cpu.mem.wr8(0x1F80_037D, 1);
        cpu.mem.wr8(0x1F80_0393, 1);
        cpu.mem.wr32(COUNTDOWN, 1);
        let pair = (rng.next() & 0x7FFF, rng.next() & 0x7FFF);
        *rolls.borrow_mut() = vec![pair.0, pair.1];
        draws.set(0);
        bagged.borrow_mut().clear();
        assert_eq!(cpu.call(BODY, &[]), Stop::Returned, "round {round}");

        let mut ctx = CastModuleCtx {
            caster_seat: caster,
            phase: 3,
            ..CastModuleCtx::default()
        };
        let mut victim = CastActorState {
            knockdown_anim: 0x0C,
            restage,
            ..CastActorState::default()
        };
        let out = void_accessories_tick(&mut ctx, &mut victim, &worn, Some(pair))
            .1
            .expect("arm 3 rolls");
        let c = format!("round {round} worn {worn:?} rolls {pair:?}");
        let slot = usize::from(out.slot);
        assert_eq!(draws.get(), 1 + usize::from(worn[slot] != 0), "draws: {c}");
        let bag: Vec<(u8, u32)> = out.voided.map(|id| (id, 1)).into_iter().collect();
        assert_eq!(*bagged.borrow(), bag, "bag: {c}");
        for (i, &id) in worn.iter().enumerate() {
            let left = if out.voided.is_some() && i == slot {
                0
            } else {
                id
            };
            assert_eq!(cpu.mem.rd8(record + i as u32), left, "slot {i}: {c}");
        }
        assert_eq!(cpu.mem.rd8(va + 0x1DA), victim.staged_anim, "clip: {c}");
        assert_eq!(cpu.mem.rd8(va + 0x1DC), victim.restage, "restage: {c}");
        assert_eq!(cpu.mem.rd8(CTX + 0x279), ctx.phase, "phase: {c}");
        stripped += u32::from(out.voided.is_some());
        kept += u32::from(out.voided.is_none() && worn[slot] != 0);
        bare += u32::from(worn[slot] == 0);
    }
    assert!(
        stripped > 500 && kept > 500 && bare > 1000,
        "{stripped} {kept} {bare}"
    );
}
