//! The scene-entry system-script install `FUN_8003AB2C` over every field
//! scene's MAN on the disc, against `ManFile::scene_entry_script` (where the
//! script block starts and its first opcode) and against
//! `region_encounter::encounter_counter_scene_entry_top_up`, the step-counter
//! top-up the install makes on the way (through the field overlay's reroll
//! `FUN_801DDF48`, PROT 0897).
//!
//! The actor it allocates comes back zeroed; the field VM it runs on an
//! opening `0x24` / `0x25` op returns at once, so the compared state is what
//! the install itself left: the script base `+0x90` and pc `+0x9E`.

use crate::common::{Rng, disc, scus_cpu};
use legaia_engine_battle::region_encounter::encounter_counter_scene_entry_top_up;
use psx_retail_exec::{A1, Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const INSTALL: u32 = 0x8003_AB2C;
const OVERLAY_BASE: u32 = 0x801C_E818;
const MAN_PTR: u32 = 0x8007_B898;
const MAN: u32 = 0x8010_0000;
const ACTOR: u32 = 0x8013_0000;
const ACTOR_LIST: u32 = 0x8007_C34C;
const COUNTER: u32 = 0x8007_B5FC;
/// The script a MAN with an empty partition 1 falls back to.
const DEFAULT_SCRIPT: u32 = 0x8007_3EE8;

#[test]
fn every_scene_installs_the_ports_entry_script() {
    differential!(scus(INSTALL));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    use legaia_engine_scene::vfs::Vfs;
    let vfs = legaia_engine_scene::vfs::DiscVfs::open(std::env::var_os("LEGAIA_DISC_BIN").unwrap())
        .expect("disc");
    let names = vfs
        .read("cdname.txt")
        .or_else(|_| vfs.read("data/cdname.txt"))
        .expect("CDNAME.TXT");
    let names = String::from_utf8(names).expect("text");
    let index = legaia_engine_scene::scene::ProtIndex::from_bytes(
        vfs.read("prot.dat").expect("PROT.DAT"),
        Some(&names),
    )
    .expect("index");
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(897).expect("PROT 0897"));
    cpu.stub(0x8002_0DE0, ACTOR);
    cpu.mem.wr32(ACTOR_LIST, 0x8015_0000);
    cpu.mem.wr32(0x8015_0000, 0);
    // The field VM returns the pc it was handed: nothing runs.
    cpu.hook(0x801D_E840, |r, _| r.r[V0] = r.r[A1]);
    let draws: Rc<RefCell<Vec<u32>>> = Rc::default();
    {
        let draws = draws.clone();
        cpu.hook(0x8005_6798, move |r, _| {
            r.r[V0] = draws.borrow_mut().remove(0)
        });
    }
    let mut rng = Rng(0x5343_4E45);
    let (mut scenes, mut topped, mut fallback) = (0, 0, 0);
    for name in legaia_prot::cdname::parse_str(&names)
        .expect("cdname")
        .values()
    {
        let Ok(scene) = legaia_engine_scene::scene::Scene::load(&index, name) else {
            continue;
        };
        let Ok(Some(man)) = scene.field_man_payload(&index) else {
            continue;
        };
        let Ok(file) = legaia_scene_formats::man_section::parse(&man) else {
            continue;
        };
        scenes += 1;
        cpu.mem.load(MAN, &man);
        cpu.mem.wr32(MAN_PTR, MAN);
        cpu.mem.load(ACTOR, &[0u8; 0x100]);
        let counter = if rng.below(2) == 0 {
            rng.below(0x1E7) as i32
        } else {
            0x1E7 + rng.below(0x400) as i32
        };
        cpu.mem.wr32(COUNTER, counter as u32);
        let pair = [rng.below(0x8000), rng.below(0x8000)];
        *draws.borrow_mut() = pair.to_vec();
        assert_eq!(cpu.call(INSTALL, &[]), Stop::Returned, "{name}");
        let base = cpu.mem.rd32(ACTOR + 0x90);
        let pc = cpu.mem.rd16(ACTOR + 0x9E);
        match file.scene_entry_script(&man) {
            Some((start, pc0)) => {
                assert_eq!(base, MAN + start as u32, "{name}: script base");
                assert_eq!(usize::from(pc), pc0, "{name}: first opcode");
            }
            None => {
                fallback += 1;
                assert_eq!(base, DEFAULT_SCRIPT, "{name}: no entry script");
            }
        }
        assert_eq!(cpu.mem.rd16(ACTOR + 0x50), 0xFB, "{name}: channel");
        let mut it = pair.into_iter();
        let want = encounter_counter_scene_entry_top_up(counter, || it.next().expect("a draw"));
        assert_eq!(cpu.mem.rd32(COUNTER) as i32, want, "{name}: step counter");
        topped += i32::from(want != counter);
    }
    eprintln!("{scenes} scenes, {topped} topped up, {fallback} without a script");
    assert!(scenes > 80 && topped > 20, "{scenes} {topped}");
}

/// A MAN with one partition-1 record and nothing else: the header's three
/// counts at `+0x22`, the 3-byte offset table at `+0x2B`, then the record -
/// no locals, the four header bytes, the ops.
fn man_with_entry_script(ops: &[u8]) -> (Vec<u8>, u32, u16) {
    let mut man = vec![0u8; 0x2B];
    man[0x24] = 1;
    man.extend([0, 0, 0]);
    let start = man.len() as u32;
    man.extend([0, 0, 0, 0, 0]);
    man.extend(ops);
    man.extend([0u8; 8]);
    (man, start, 5)
}

/// The install slice with the dispatcher live (`0x8003AD0C..0x8003AD88`):
/// a script opening on `0x24` / `0x25` is run op after op until the op run
/// was the stop marker `0x21` (`0x8003AD58`), or the byte the PC came to
/// rest on is below `0x20` under its mask (`0x8003AD84`). The scripts are
/// the dispatcher's one-byte markers, so each call moves the PC by one
/// (`0x8003AD68` falls through). Against `World::run_entry_script_install_slice`
/// on the same bytes: where the PC stands after it.
///
/// With it, the walk that retires the scene's previous system actor
/// (`0x8003AB44..0x8003ABA0`): the first node of list `0x8007C34C` whose
/// handler is `0x801DA51C` takes `+0x10 |= 8`, and no other.
#[test]
fn the_install_slice_runs_to_the_stop_marker() {
    differential!(scus(INSTALL));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    const HANDLER: u32 = 0x801D_A51C;
    const NODES: u32 = 0x8015_0000;
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(897).expect("PROT 0897"));
    cpu.stub(0x8002_0DE0, ACTOR);
    cpu.mem.wr32(ACTOR_LIST, NODES);
    // The top-up's reroll, out of the way.
    cpu.mem.wr32(COUNTER, 0x1E7);
    let mut rng = Rng(0x534C_4943);
    let (mut stopped, mut ran_out, mut refused, mut retired, mut none) = (0, 0, 0, 0, 0);
    for round in 0..3000 {
        let mut ops = vec![[0x24u8, 0x25][rng.below(2) as usize]];
        if rng.below(12) == 0 {
            // No spawn section: the install runs nothing.
            ops[0] = [0x21u8, 0x48][rng.below(2) as usize];
        }
        for _ in 0..rng.below(10) {
            ops.push([0x24u8, 0x25, 0x48, 0x48, 0x21][rng.below(5) as usize]);
        }
        // The byte the run comes to rest on when no stop marker ends it.
        ops.push([0x00u8, 0x1F, 0x0A, 0x80, 0x9F][rng.below(5) as usize]);
        let (man, start, pc0) = man_with_entry_script(&ops);
        cpu.mem.load(MAN, &man);
        cpu.mem.wr32(MAN_PTR, MAN);
        cpu.mem.load(ACTOR, &[0u8; 0x100]);
        // The actor list: a sentinel head, then nodes with dealt handlers.
        let n = rng.below(5);
        let mut first = None;
        cpu.mem.wr32(NODES, if n == 0 { 0 } else { NODES + 0x40 });
        for k in 0..n {
            let a = NODES + 0x40 * (k + 1);
            let system = rng.below(3) == 0;
            cpu.mem.wr32(a, if k + 1 == n { 0 } else { a + 0x40 });
            cpu.mem
                .wr32(a + 0xC, if system { HANDLER } else { 0x801D_1344 });
            cpu.mem.wr32(a + 0x10, 0x0002_0000);
            if system && first.is_none() {
                first = Some(k);
            }
        }
        assert_eq!(
            cpu.call(INSTALL, &[]),
            Stop::Returned,
            "round {round} {ops:02x?}"
        );
        let what = format!("round {round}: {ops:02x?}");
        assert_eq!(cpu.mem.rd32(ACTOR + 0x90), MAN + start, "{what}: base");
        for k in 0..n {
            let flags = cpu.mem.rd32(NODES + 0x40 * (k + 1) + 0x10);
            assert_eq!(flags & 8 != 0, first == Some(k), "{what}: node {k}");
        }
        if first.is_some() {
            retired += 1;
        } else {
            none += 1;
        }
        let pc = usize::from(cpu.mem.rd16(ACTOR + 0x9E));

        let mut w = legaia_engine_core::world::World::new();
        let script = man[start as usize..].to_vec();
        w.load_field_script_at(script, usize::from(pc0));
        let ran = w.run_entry_script_install_slice();
        assert_eq!(w.field_pc, pc, "{what}: where the slice leaves the PC");
        assert_eq!(ran, pc != usize::from(pc0), "{what}: whether it ran");
        let last = ops[pc - usize::from(pc0) - usize::from(ran)];
        if !ran {
            refused += 1;
        } else if last == 0x21 {
            stopped += 1;
        } else {
            ran_out += 1;
        }
    }
    // A MAN with no record past partition 0: the install falls back to the
    // executable's own script (`0x8003AC24`), and the port finds none.
    for records in [0u8, 3] {
        let mut man = vec![0u8; 0x2B];
        man[0x22] = records;
        man.extend(vec![0u8; usize::from(records) * 3 + 0x40]);
        cpu.mem.load(MAN, &man);
        cpu.mem.load(ACTOR, &[0u8; 0x100]);
        cpu.mem.wr32(NODES, 0);
        assert_eq!(cpu.call(INSTALL, &[]), Stop::Returned);
        assert_eq!(cpu.mem.rd32(ACTOR + 0x90), DEFAULT_SCRIPT, "{records}");
        let file = legaia_scene_formats::man_section::parse(&man).expect("a header");
        assert!(file.scene_entry_script(&man).is_none(), "{records}");
    }
    assert!(
        stopped > 800 && ran_out > 300 && refused > 100 && retired > 500 && none > 500,
        "{stopped} {ran_out} {refused} {retired} {none}"
    );
}
