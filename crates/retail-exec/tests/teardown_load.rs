//! The battle teardown's staged loader against `TeardownLoad`: the sequencer
//! `FUN_80025358` with the overlay tick `FUN_801F6B24` it reaches in PROT
//! 0978 running for real on its field-restore path (`_DAT_8007BAC0 == 0`),
//! pass by pass to the end: the state word `DAT_8007B6C8`, the still-loading
//! return and the pass each read is issued on.
//!
//! The drive is the test's: a read holds the poll `FUN_8003DE7C(1)` busy for
//! its own length in sectors, as retail's calls give it, so a read the port
//! prices at another size leaves its poll on another pass.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_battle::victory::TeardownLoad;
use legaia_engine_battle_vm::battle_cd_drive::pcsx_read_vsyncs_milli;
use psx_retail_exec::{A0, A1, Stop, V0};
use std::cell::Cell;
use std::rc::Rc;

const SEQUENCER: u32 = 0x8002_5358;
const TICK: u32 = 0x801F_6B24;
const SLOT_B_BASE: u32 = 0x801F_69D8;
const STATE: u32 = 0x8007_B6C8;
const DRIVE: u32 = 0x8007_BC20;
const CONTEST: u32 = 0x8007_BAC0;
const DISC_PATH: u32 = 0x8007_B8C2;
const POLL: u32 = 0x8003_DE7C;
const OVERLAY_LOADER: u32 = 0x8003_EC70;
const READ: u32 = 0x8003_E800;
const LARGEST_FREE: u32 = 0x8002_B790;
/// The recorded size of the scene pack the last read brings back.
const PACK_SECTORS: u32 = 145;

/// The drive under the walk, in thousandths of a vsync.
#[derive(Default)]
struct Drive {
    now: Cell<u32>,
    done_at: Cell<u32>,
    issued: Cell<u32>,
}

impl Drive {
    fn read(&self, sectors: u32) {
        self.done_at
            .set(self.now.get() + pcsx_read_vsyncs_milli(sectors));
        self.issued.set(self.issued.get() + 1);
    }
}

#[test]
fn the_teardown_staging_steps_as_retail_steps_it() {
    differential!(scus(SEQUENCER), prot(978, TICK));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let overlay = d.read_entry(978).expect("PROT 0978");
    let overlay_sectors = overlay.len().div_ceil(0x800) as u32;
    cpu.mem.load(SLOT_B_BASE, &overlay);
    cpu.watched.insert(TICK);
    let drive = Rc::new(Drive::default());
    let v = drive.clone();
    cpu.hook(OVERLAY_LOADER, move |r, _| {
        assert_eq!((r.r[A0], r.r[A1]), (0x53, 0));
        v.read(overlay_sectors);
    });
    let v = drive.clone();
    cpu.hook(READ, move |r, _| v.read(r.r[A1]));
    let v = drive.clone();
    cpu.hook(POLL, move |r, _| {
        assert_eq!(r.r[A0], 1);
        r.r[V0] = u32::from(v.now.get() < v.done_at.get());
    });
    cpu.stub(LARGEST_FREE, PACK_SECTORS * 0x800);
    // The heap's allocation, the open, the seek, LoadImage and the prints.
    cpu.stub(0x8001_7888, 0x8010_0000);
    for quiet in [
        0x8003_E8A8,
        0x8003_E964,
        0x8005_83C8,
        0x8001_A068,
        0x8005_67A8,
    ] {
        cpu.stub(quiet, 0);
    }
    cpu.mem.wr32(CONTEST, 0);
    cpu.mem.wr16(DISC_PATH, 1);

    let mut rng = Rng(0x5445_4152);
    let (mut waits, mut held) = (0, 0);
    for run in 0..400 {
        cpu.mem.wr32(STATE, 0);
        drive.now.set(0);
        drive.done_at.set(0);
        let mut load = TeardownLoad::new(false);
        let mut ended = false;
        for pass in 0..2_000 {
            // A pass runs one to four vsyncs behind the last.
            for _ in 0..=rng.below(4) {
                load.tick();
                drive.now.set(drive.now.get() + 1_000);
            }
            // A sounding CD-XA clip holds the whole walk.
            let clip = rng.below(8) == 0;
            cpu.mem.wr32(DRIVE, if clip { 2 } else { 0 });
            drive.issued.set(0);
            let before = load.state;
            assert_eq!(cpu.call(SEQUENCER, &[]), Stop::Returned);
            let loading = load.step(clip);
            let ctx = format!("run {run} pass {pass} state {before:#x} clip {clip}");
            assert_eq!(
                (cpu.mem.rd32(STATE), cpu.regs.r[V0]),
                (u32::from(load.state), u32::from(loading)),
                "{ctx}"
            );
            // The port restarts its clock on the pass that issues a read.
            assert_eq!(drive.issued.get() != 0, load.waited == 0, "{ctx}");
            held += u32::from(clip);
            waits += u32::from(!clip && loading && load.state == before);
            if !loading {
                ended = true;
                break;
            }
        }
        assert!(ended, "run {run} never ended");
    }
    assert!(waits > 5_000 && held > 2_000, "{waits} {held}");
}
