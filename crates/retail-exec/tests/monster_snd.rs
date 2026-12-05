//! `FUN_8003E104(bank, slot, dest)`, the `monster.snd` per-bank streamer,
//! against `vab_multi_bank::bank_read`: the bound check and the read it
//! issues off the resident index at `0x801C8980`.
//!
//! The drive is stood in for: the busy prelude, the wait and the error reset
//! return at once, and the kick `FUN_8003F128` records what the routine left
//! for it - the sector count `gp+0x97C`, the destination `gp+0x894` and the
//! stream cursor `gp+0x944` (MSF), which the routine sets to raw TOC entry
//! `0x37D`'s start and advances by the bank's first sector through the real
//! `CdPosToInt` / `CdIntToPos` pair. The "ERR monster over" `printf` records
//! its bank. The index is the disc's own: the archive's first `0x400` bytes,
//! as the boot image copies them.

use crate::common::{disc, scus_cpu};
use legaia_container_formats::vab_multi_bank::{
    MONSTER_SND_PROT_INDEX, RESIDENT_INDEX_LEN, bank_read,
};
use psx_retail_exec::{Memory, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const STREAM_BANK: u32 = 0x8003_E104;
const KICK: u32 = 0x8003_F128;
const PRINTF: u32 = 0x8005_67A8;
const INT_TO_POS: u32 = 0x8005_C328;

const GP: u32 = 0x8007_B318;
const INDEX: u32 = 0x801C_8980;
/// Raw TOC entry `0x37D`'s start word in the in-RAM TOC (`0x801C70F0`, two
/// words in).
const TOC_START: u32 = 0x801C_7EEC;
const PROT_BASE_MSF: u32 = 0x8007_BC50;
const CURSOR_MSF: u32 = GP + 0x944;
const LAST_INDEX: u32 = GP + 0x90C;
const LAST_START: u32 = GP + 0x8F0;
const COUNT: u32 = GP + 0x97C;
const DEST: u32 = GP + 0x894;
const TIMEOUT: u32 = GP + 0x91C;
/// `_DAT_8007B8C2`, set on a console (reads by TOC index).
const BY_INDEX: u32 = 0x8007_B8C2;
/// Any LBA `PROT.DAT` could start at.
const PROT_LBA: u32 = 0x5A3;
const BUF: u32 = 0x8010_0000;

fn bcd(b: u8) -> u32 {
    u32::from(b >> 4) * 10 + u32::from(b & 0xF)
}

/// The cursor's LBA within `PROT.DAT`.
fn cursor(m: &mut Memory) -> u32 {
    let (mm, ss, ff) = (
        m.rd8(CURSOR_MSF),
        m.rd8(CURSOR_MSF + 1),
        m.rd8(CURSOR_MSF + 2),
    );
    ((bcd(mm) * 60 + bcd(ss)) * 75 + bcd(ff))
        .wrapping_sub(150)
        .wrapping_sub(PROT_LBA)
}

/// What the kick saw: `(sectors, dest, cursor)`.
type Kick = (u32, u32, u32);

#[test]
fn the_bank_read_is_the_retail_one() {
    differential!(scus(STREAM_BANK));
    let Some(d) = disc() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let archive = d.read_entry(MONSTER_SND_PROT_INDEX).expect("monster.snd");
    let resident = &archive[..RESIDENT_INDEX_LEN];
    let count = u32::from_le_bytes(resident[4..8].try_into().unwrap());
    assert_eq!(count, 206);
    // The entry's start, relative to `PROT.DAT`, as the in-RAM TOC holds it.
    let entry_start = d.entry_disc_lba(MONSTER_SND_PROT_INDEX).unwrap() - PROT_LBA;

    let mut cpu = scus_cpu().expect("disc");
    for va in [
        0x8003_EE7C, // the busy check's prelude
        0x8003_DE7C, // the wait
        0x8003_ED04, // the error reset
    ] {
        cpu.stub(va, 0);
    }
    let kicks: Rc<RefCell<Vec<Kick>>> = Rc::default();
    {
        let kicks = kicks.clone();
        cpu.hook(KICK, move |_, m| {
            let k = (m.rd32(COUNT), m.rd32(DEST), cursor(m));
            kicks.borrow_mut().push(k);
        });
    }
    let overs: Rc<RefCell<Vec<u32>>> = Rc::default();
    {
        let overs = overs.clone();
        cpu.hook(PRINTF, move |r, _| overs.borrow_mut().push(r.r[5]));
    }
    assert_eq!(
        cpu.call(INT_TO_POS, &[PROT_LBA, PROT_BASE_MSF]),
        Stop::Returned
    );
    cpu.mem.wr16(BY_INDEX, 1);
    cpu.mem.wr32(TOC_START, entry_start);
    cpu.mem.load(INDEX, resident);

    // Every bank, the count and the block's slack behind it, then banks
    // whose word addresses wrap: `0x4000_0000` lands on the reserved word's
    // successor, `u32::MAX` on the count.
    let banks = (0..256u32).chain([
        0x3FFF_FFFE,
        0x3FFF_FFFF,
        0x4000_0000,
        0x4000_0001,
        0x7FFF_FFFF,
        0xFFFF_FFFD,
        0xFFFF_FFFE,
        0xFFFF_FFFF,
    ]);
    let (mut in_range, mut over, mut unmodelled) = (0, 0, 0);
    for bank in banks {
        kicks.borrow_mut().clear();
        overs.borrow_mut().clear();
        cpu.mem.wr32(COUNT, 0xDEAD);
        cpu.mem.wr32(TIMEOUT, 0);
        let dest = BUF + 0x40 * (bank & 0xFF);
        assert_eq!(cpu.call(STREAM_BANK, &[bank, 7, dest]), Stop::Returned);
        let ctx = format!("bank {bank:#x}");

        // The bound: a print of the bank, and the read goes ahead regardless.
        let printed = overs.borrow().clone();
        let port = bank_read(resident, bank);
        let retail_in_range = printed.is_empty();
        if !retail_in_range {
            assert_eq!(printed, [bank], "{ctx}: the over print's bank");
        }
        assert_eq!(retail_in_range, bank < count, "{ctx}: the bound");
        assert_eq!(cpu.mem.rd32(LAST_INDEX), 0x37D, "{ctx}");
        assert_eq!(cpu.mem.rd32(LAST_START), entry_start, "{ctx}");
        assert_eq!(cpu.mem.rd32(TIMEOUT), 0x78, "{ctx}");
        let k = kicks.borrow().clone();
        assert_eq!(k.len(), 1, "{ctx}: one kick");
        let (sectors, kdest, at) = k[0];
        assert_eq!(kdest, dest, "{ctx}: the destination");

        let Some(port) = port else {
            // A word past the resident block: RAM the port does not model.
            assert!(!retail_in_range, "{ctx}: an in-range bank always resolves");
            unmodelled += 1;
            continue;
        };
        assert_eq!(port.in_range, retail_in_range, "{ctx}: the bound");
        assert_eq!(port.sectors, sectors, "{ctx}: the read's sectors");
        // The cursor goes through MSF, which holds only a disc's worth of
        // sectors: compare where the start is one.
        if port.start_sector < 0x4_0000 {
            assert_eq!(
                at,
                entry_start.wrapping_add(port.start_sector),
                "{ctx}: the read's start"
            );
        }
        if port.in_range {
            in_range += 1;
            assert!(port.sectors > 0, "{ctx}: a bank spans sectors");
        } else {
            over += 1;
        }
    }
    assert_eq!(in_range, 206);
    assert!(over > 40, "{over} out-of-range banks compared");
    assert!(unmodelled > 0, "{unmodelled} banks past the block");
}
