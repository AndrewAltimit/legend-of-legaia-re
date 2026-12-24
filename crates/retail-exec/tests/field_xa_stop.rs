//! The CD-XA stop `FUN_8003EE00` against the world's modelled drive
//! (`World::stop_field_xa`, on the vsync a one-shot's read span ends): the
//! drive word `gp+0x908` it clears, and what it does to the field's battle
//! pre-stage, whose stage `_DAT_8007BA98` and loader byte `DAT_8007B648` it
//! zeroes, or parks at `0x80` while the field's mode switch `_DAT_8007BA3C`
//! is off `0`. It touches neither with the drive word down, or outside game
//! mode `3`.

use crate::common::{Rng, scus_cpu};
use legaia_engine_core::world::World;
use legaia_engine_mode::mode::SceneMode;
use psx_retail_exec::Stop;
use std::cell::Cell;
use std::rc::Rc;

const XA_STOP: u32 = 0x8003_EE00;
/// The clip path's volume shim, which the stop calls first.
const CD_VOLUME: u32 = 0x8003_EE7C;
const DRIVE: u32 = 0x8007_BC20;
/// `gp+0x910` and `gp+0x928`: the clip's window and the starter's state.
const WINDOW: u32 = 0x8007_BC28;
const STATE: u32 = 0x8007_BC40;
const GAME_MODE: u32 = 0x8007_B83C;
const MODE_SWITCH: u32 = 0x8007_BA3C;
const STAGE: u32 = 0x8007_BA98;
const LOADER: u32 = 0x8007_B648;

#[test]
fn the_clip_stop_rearms_the_prestage_as_retail_does() {
    differential!(scus(XA_STOP));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let shims = Rc::new(Cell::new(0u32));
    let s = shims.clone();
    cpu.hook(CD_VOLUME, move |r, _| {
        assert_eq!(r.r[psx_retail_exec::A0], 0);
        s.set(s.get() + 1);
    });
    let mut w = World::default();
    let mut rng = Rng(0x5841_5354);
    let (mut rearmed, mut parked, mut idle, mut battle) = (0, 0, 0, 0);
    for run in 0..4_000 {
        // The drive word: down, a seek's `1`, a clip's `2`.
        let drive = rng.below(3);
        let field = rng.below(3) != 0;
        let target = rng.below(3);
        let stage = rng.below(3) as u8;
        let loader = [0, 1, 2, 5, 0x80][rng.below(5) as usize];
        cpu.mem.wr32(DRIVE, drive);
        cpu.mem.wr32(WINDOW, rng.next());
        cpu.mem.wr32(STATE, rng.below(11));
        cpu.mem.wr16(GAME_MODE, if field { 3 } else { 0x15 });
        cpu.mem.wr32(MODE_SWITCH, target);
        cpu.mem.wr32(STAGE, u32::from(stage));
        cpu.mem.wr8(LOADER, loader);
        assert_eq!(cpu.call(XA_STOP, &[]), Stop::Returned);
        assert_eq!(
            (cpu.mem.rd32(WINDOW), cpu.mem.rd32(STATE)),
            (0, 0),
            "run {run}"
        );

        w.mode = if field {
            SceneMode::Field
        } else {
            SceneMode::Battle
        };
        w.dialog.mode_switch.target = target;
        w.seat_battle_prestage(stage, loader, 2, 0, 0, 0);
        // The stop falls on the read span's last vsync.
        w.seat_field_xa_drive(u16::from(drive != 0), false);
        w.drive_field_xa_vsync();
        let port = &w.audio.battle_prestage;
        assert_eq!(
            (
                cpu.mem.rd32(DRIVE) != 0,
                cpu.mem.rd32(STAGE),
                cpu.mem.rd8(LOADER)
            ),
            (w.field_xa_reading(), u32::from(port.stage), port.loader),
            "run {run}: drive {drive} field {field} target {target} stage {stage} \
             loader {loader:#x}"
        );
        match (drive != 0, field, target == 0) {
            (false, ..) => idle += 1,
            (_, false, _) => battle += 1,
            (_, _, true) => rearmed += 1,
            _ => parked += 1,
        }
    }
    assert_eq!(shims.get(), 4_000);
    assert!(
        rearmed > 300 && parked > 300 && idle > 300 && battle > 300,
        "{rearmed} {parked} {idle} {battle}"
    );
}
