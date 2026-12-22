//! The MAN installer `FUN_8003AEB0`, run whole over a generated MAN with its
//! spawners and overlay calls stubbed, against the pieces of it the port
//! carries, in the order it runs them:
//!
//! - the entry flag stores (`World::man_load_entry_flags`),
//! - the save permission off the header's second byte
//!   (`World::install_scene_save_permission`'s source bit),
//! - the back-from-battle arm's flag stores and game-over hand-off
//!   (`battle_return_flags::apply_battle_return_flags`) and the escape
//!   clock's penalty (`EscapeTimer::field_return_penalty`),
//! - the place-name banner and the flag it consumes
//!   (`place_name_banner::man_load_place_name_banner`), behind the
//!   map-install tail (`World::seat_map_install_tail`),
//! - the card-load seat: the save's position words copied into the entry
//!   operand and the arrival facing zeroed (`SceneHost::arm_resume_seat`,
//!   over the position `read_retail_field_position` reads off the block).
//!
//! Compared: the first four bytes of the system flag bank as the routine
//! leaves them, the mode word, the clock, and the banner actor's name,
//! position and display total. The scene control block reset `FUN_8003A024`
//! and the map-install tail `FUN_8003ADAC` run live beneath it.

use crate::common::{Rng, scus_cpu};
use legaia_engine_battle::battle_return_flags::{FlagBank, apply_battle_return_flags};
use legaia_engine_core::world::World;
use legaia_engine_dialog::text_balloon::TextBalloon;
use legaia_engine_field::actor_handler::{
    ActorHandler, VA_CAMERA_MOVER, VA_FLOOR_LADDER, VA_MAN_LOAD_RETIRE_B,
};
use legaia_engine_field::camera::Camera;
use legaia_engine_field::escape_timer::EscapeTimer;
use legaia_engine_field::field_regions::{
    MAP_TRIGGER_FALLBACK_OFFSET, parse_tile_triggers, stamp_fallback_walk_on_cells,
};
use legaia_engine_scene_host::place_name_banner::man_load_place_name_banner;
use legaia_engine_vm::field_actor_billboard::AttachedSpriteSpawn;
use psx_retail_exec::{A0, Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const INSTALL: u32 = 0x8003_AEB0;
const ALLOC: u32 = 0x8001_7888;
/// The placement spawner the pre-run loop calls per partition-1 record.
const SPAWNER: u32 = 0x8003_A1E4;
const ALLOC_NODE: u32 = 0x8002_0DE0;
const TEXT_WIDTH: u32 = 0x8003_5F04;
const BANNER_DESCRIPTOR: u32 = 0x8007_431C;
/// Everything else the installer calls: spawners, the overlay's scene
/// hooks, the stat rebuild, the floor sampler.
const STUBS: [u32; 25] = [
    0x8002_71A8,
    0x801D_E37C,
    0x8003_A110,
    0x8004_2558,
    0x801D_E190,
    0x8003_53E0,
    0x801D_9C3C,
    0x801D_E004,
    0x8005_67A8,
    0x8002_66E0,
    0x801E_565C,
    0x8001_80EC,
    0x801D_E3E0,
    0x8003_A55C,
    0x8003_A9D4,
    0x801D_596C,
    0x801D_E478,
    0x8001_9278,
    0x801D_B8EC,
    0x801D_AA50,
    0x8001_72C0,
    0x8003_D344,
    0x8003_AB2C,
    0x8002_4E80,
    0x8001_FA00,
];

const MAN_PTR: u32 = 0x8007_B898;
/// The fog pool's live cap `_DAT_8007BCB0`.
const FOG_CAP: u32 = 0x8007_BCB0;
const MAP_PTR: u32 = 0x1F80_03EC;
const FLAG_BANK: u32 = 0x8008_5758;
const BOOT_LATCH: u32 = 0x8007_B71C;
const SAVE_PERMISSION: u32 = 0x8007_B6A8;
const FIELD_ENTRY: u32 = 0x8007_B8B8;
const GAME_MODE: u32 = 0x8007_B83C;
const STANDING: u32 = 0x8007_BD60;
const CLOCK_ARMED: u32 = 0x8008_45B8;
/// The card-load flag `_DAT_8007B8C0` the save screen's load arm raises.
const CARD_LOAD: u32 = 0x8007_B8C0;
const CLOCK: u32 = 0x8008_45A0;
/// The save block's field-position words and the entry operand (x, z,
/// arrival facing) the card-load arm fills from them.
const SAVED_POSITION: u32 = 0x8008_4568;
const ENTRY_OPERAND: u32 = 0x8007_3EF4;
const PLAYER_PTR: u32 = 0x8007_C364;
const LISTS: [u32; 3] = [0x8007_C34C, 0x8007_C350, 0x8007_C354];

const MAN: u32 = 0x8012_0000;
const MAP: u32 = 0x8014_0000;
const BLOCK: u32 = 0x8017_0000;
const PLAYER: u32 = 0x8017_1000;
const EMPTY_LIST: u32 = 0x8017_2000;
const NODE: u32 = 0x8017_3000;
/// List 0's head and the nodes the three handler sweeps walk.
const LIST0: u32 = 0x8017_6000;
const LIST0_NODES: u32 = 0x8017_6100;
/// The list `_DAT_8007C354` names, which the attached lights tick on.
const LIST2: u32 = 0x8017_6400;
const LIST2_NODES: u32 = 0x8017_6500;
/// The attached light's tick (`FUN_801E4470`).
const VA_ATTACHED_LIGHT: u32 = 0x801E_4470;
/// Handlers seated on list 0: the three the sweeps retire, then two they pass.
const LIST0_HANDLERS: [u32; 5] = [
    VA_CAMERA_MOVER,
    VA_FLOOR_LADDER,
    VA_MAN_LOAD_RETIRE_B,
    0x8002_5000,
    0x801E_4470,
];
/// The fog-region table pointer and count section 4 installs.
const FOG_REGIONS: u32 = 0x8007_3ED8;
const FOG_COUNT: u32 = 0x8007_3EDC;

struct Bank<'a>(&'a mut World);
impl FlagBank for Bank<'_> {
    fn test(&self, idx: u16) -> bool {
        self.0.system_flag_test(idx)
    }
    fn set(&mut self, idx: u16) {
        self.0.system_flag_set(idx)
    }
    fn clear(&mut self, idx: u16) {
        self.0.system_flag_clear(idx)
    }
}

#[test]
fn the_man_installer_is_retails() {
    differential!(scus(INSTALL));
    let Some(mut cpu) = scus_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for s in STUBS {
        cpu.stub(s, 0);
    }
    cpu.stub(ALLOC, BLOCK);
    // The scripted-scene closers the loader re-spawns (`FUN_801D5A24(n)`,
    // `0x8003BAF0..0x8003BB3C`), by program.
    let programs = Rc::new(RefCell::new(Vec::<u16>::new()));
    {
        let programs = programs.clone();
        cpu.hook(0x801D_5A24, move |r, _| {
            programs.borrow_mut().push(r.r[A0] as u16)
        });
    }
    let placed = Rc::new(RefCell::new(Vec::new()));
    {
        let placed = placed.clone();
        cpu.hook(SPAWNER, move |r, _| {
            placed.borrow_mut().push(r.r[A0]);
            r.r[V0] = 0;
        });
    }
    let spawned = Rc::new(RefCell::new(Vec::new()));
    let s = spawned.clone();
    cpu.hook(ALLOC_NODE, move |r, m| {
        let mut s = s.borrow_mut();
        let node = NODE + 0x100 * s.len() as u32;
        m.load(node, &[0xEEu8; 0x100]);
        s.push((r.r[A0], node));
        r.r[V0] = node;
    });
    let width = Rc::new(RefCell::new((0u32, Vec::new())));
    let w = width.clone();
    cpu.hook(TEXT_WIDTH, move |r, _| {
        let mut w = w.borrow_mut();
        w.1.push(r.r[A0]);
        r.r[V0] = w.0;
    });
    cpu.mem.wr32(MAN_PTR, MAN);
    cpu.mem.wr32(MAP_PTR, MAP);
    cpu.mem.wr32(PLAYER_PTR, PLAYER);
    for l in LISTS {
        cpu.mem.wr32(l, EMPTY_LIST);
    }
    cpu.mem.wr32(LISTS[0], LIST0);
    cpu.mem.wr32(LISTS[2], LIST2);

    // The card-load seat runs on a scene host, off the save the load
    // hydrated; its draws come from their own stream.
    let mut host = legaia_engine_scene_host::scene_host::SceneHost::new(std::sync::Arc::new(
        crate::walk_on::index(),
    ));
    let mut aux = Rng(0x5345_4154);
    let (mut seated_loads, mut unseated_loads) = (0, 0);
    let mut rng = Rng(0x4D41_4E49);
    let (mut banners, mut game_overs, mut returns, mut failures) = (0, 0, 0, Vec::new());
    let mut lights = 0usize;
    let (mut retired, mut stamped, mut detached, mut restarts, mut raised) = (0, 0, 0, 0, 0);
    let mut resumed = 0;
    let mut prerun = 0;
    for case in 0..4000 {
        let bank: [u8; 4] = std::array::from_fn(|_| rng.next() as u8 & rng.next() as u8);
        let header = rng.next() as u8;
        let entry = [0u32, 1, 2, 2][rng.below(4) as usize];
        let survived = rng.below(2) == 0;
        let armed = rng.below(2) == 0;
        let clock = rng.below(20_000) as i32;
        let name: Vec<u8> = match rng.below(3) {
            0 => vec![],
            _ => (0..1 + rng.below(12))
                .map(|_| 0x41 + rng.below(26) as u8)
                .collect(),
        };
        let text_width = rng.below(0x140);

        // A MAN whose three counts are zero: the header, then the section
        // chain of 24-bit lengths. Section 2's body is the name.
        // Section 4 is the fog-region table: a count byte, then 11-byte
        // records; a zero count detaches the pointer (`0x8003B2A0`).
        let fog_count = rng.below(3) as u8;
        let mut fog = vec![fog_count];
        fog.extend((0..11 * usize::from(fog_count)).map(|_| rng.next() as u8));
        let mut name_body = name.clone();
        name_body.push(0);
        let mut man = vec![0u8; 0x2B];
        man[0] = rng.next() as u8;
        man[1] = header;
        // The floor ladder the loader seats into scratchpad 0x1F80035C,
        // negated (`0x8003AF58..0x8003AF74`), on every entry.
        for b in &mut man[2..0x22] {
            *b = rng.next() as u8;
        }
        // Partition 1: placements the loader pre-runs through the spawner
        // `FUN_8003A1E4` when its argument (a MAN was dispatched) is non-zero
        // (`0x8003B89C..0x8003B8EC`), all on one dummy record.
        let n1 = rng.below(5) as usize;
        if n1 > 0 {
            man[0x24] = n1 as u8;
            man[0x28] = 5;
            man.extend(std::iter::repeat_n(0u8, 3 * n1));
            man.extend([0u8; 5]);
        }
        let man_arg = rng.below(2);
        for body in [vec![1u8], vec![1], name_body, vec![1], fog, vec![]] {
            man.extend([body.len() as u8, 0, 0]);
            man.extend(&body);
        }
        man.extend([0u8; 16]);
        cpu.mem.load(MAN, &man);
        // The fallback window: a kind-1 list on the grid, which the
        // installer stamps into the object cells (`0x8003AFA8..0x8003B018`).
        let mut window = vec![0u8; 0x10];
        let kind1 = rng.below(4) as usize;
        window[6..8].copy_from_slice(&0x10i16.to_le_bytes());
        window[8..10].copy_from_slice(&(kind1 as i16).to_le_bytes());
        for _ in 0..kind1 {
            window.extend([rng.below(0x80) as u8, rng.below(0x80) as u8, 0, 0]);
        }
        cpu.mem.load(MAP + 0x8000, &[0u8; 0x8000]);
        cpu.mem
            .load(MAP + MAP_TRIGGER_FALLBACK_OFFSET as u32, &window);
        // List 0: nodes the three sweeps test by handler.
        let nodes: Vec<u32> = (0..rng.below(6))
            .map(|_| LIST0_HANDLERS[rng.below(5) as usize])
            .collect();
        let mut link = LIST0;
        for (i, &h) in nodes.iter().enumerate() {
            let node = LIST0_NODES + 0x40 * i as u32;
            cpu.mem.load(node, &[0u8; 0x40]);
            cpu.mem.wr32(link, node);
            cpu.mem.wr32(node + 0xC, h);
            cpu.mem.wr32(node + 0x10, rng.next() & !8);
            link = node;
        }
        cpu.mem.wr32(link, 0);
        // List 2: the attached lights the installer retires by their tick,
        // among nodes of another handler that it leaves.
        let list2: Vec<bool> = (0..rng.below(4)).map(|_| rng.below(2) == 0).collect();
        let mut link = LIST2;
        for (i, &light) in list2.iter().enumerate() {
            let node = LIST2_NODES + 0x40 * i as u32;
            cpu.mem.load(node, &[0u8; 0x40]);
            cpu.mem.wr32(link, node);
            cpu.mem.wr32(
                node + 0xC,
                if light {
                    VA_ATTACHED_LIGHT
                } else {
                    0x8002_1DF4
                },
            );
            link = node;
        }
        cpu.mem.wr32(link, 0);
        cpu.mem.load(FLAG_BANK, &bank);
        let latch = rng.below(4) == 0;
        cpu.mem.wr32(BOOT_LATCH, u32::from(latch));
        cpu.mem.wr32(FIELD_ENTRY, entry);
        cpu.mem.wr16(GAME_MODE, 2);
        cpu.mem.wr8(STANDING, if survived { 0x80 } else { 0 });
        cpu.mem.wr32(CLOCK_ARMED, u32::from(armed) * 0x1000);
        // A card load's entry: the loader restarts an armed clock from its
        // duration (`0x8003B964..0x8003B99C`). Never a battle return.
        let card_load = entry != 2 && rng.below(3) == 0;
        cpu.mem.wr16(CARD_LOAD, u16::from(card_load));
        cpu.mem.wr32(CLOCK, clock as u32);
        // The save's field position (two sign-extended halfwords, as
        // `FUN_80016230` writes them), sometimes the never-taken `(0, 0)`, and
        // whatever the entry operand held before.
        let saved: (i16, i16) = if aux.below(8) == 0 {
            (0, 0)
        } else {
            (aux.next() as i16, aux.next() as i16)
        };
        cpu.mem.wr32(SAVED_POSITION, i32::from(saved.0) as u32);
        cpu.mem.wr32(SAVED_POSITION + 4, i32::from(saved.1) as u32);
        // (A battle return seats it off the player instead, `0x8003B610`.)
        let operand_before = [aux.next(), aux.next(), aux.next()];
        for (k, v) in operand_before.iter().enumerate() {
            cpu.mem.wr32(ENTRY_OPERAND + 4 * k as u32, *v);
        }
        cpu.mem.load(PLAYER, &[0u8; 0x100]);
        cpu.mem.wr32(FOG_CAP, 0xDEAD);
        programs.borrow_mut().clear();
        spawned.borrow_mut().clear();
        placed.borrow_mut().clear();
        *width.borrow_mut() = (text_width, Vec::new());
        assert_eq!(
            cpu.call(INSTALL, &[man_arg, 0x8017_4000]),
            Stop::Returned,
            "case {case}"
        );
        assert_eq!(
            cpu.regs.r[V0],
            u32::from(man[0]),
            "the header's first byte comes back"
        );

        let mut w = World::new();
        for (i, b) in bank.iter().enumerate() {
            for bit in 0..8u16 {
                if b & (0x80 >> bit) != 0 {
                    w.system_flag_set(8 * i as u16 + bit);
                }
            }
        }
        w.man_load_boot_latch = latch;
        w.man_load_entry_flags();
        let mut timer = EscapeTimer {
            remaining: clock,
            warn_threshold: 0,
            armed,
            duration: i32::from(armed) * 0x1000,
        };
        if card_load {
            timer.card_load_restart();
            restarts += usize::from(armed);
        }
        let mut game_over = false;
        if entry == 2 {
            game_over = apply_battle_return_flags(&mut Bank(&mut w), survived).game_over;
            timer.field_return_penalty();
            returns += 1;
        }
        // The map-install tail runs live on retail's side and takes flag `0x1B`.
        w.seat_map_install_tail();
        // The handler sweeps: the port holds the floor-ladder and register-ramp
        // nodes on the pool and the camera mover on the host `Camera`.
        let slots: Vec<Option<usize>> = nodes
            .iter()
            .map(|&h| {
                (h != VA_CAMERA_MOVER)
                    .then(|| w.spawn_handler_actor(ActorHandler::from_va(h)).unwrap())
            })
            .collect();
        w.man_load_actor_reset();
        let mut camera = Camera::default();
        camera.mover = Some(Default::default());
        camera.reset_globals_for_scene_entry();
        for (i, (&h, slot)) in nodes.iter().zip(&slots).enumerate() {
            let flagged = cpu.mem.rd32(LIST0_NODES + 0x40 * i as u32 + 0x10) & 8 != 0;
            let port = match slot {
                Some(k) => {
                    let a = &w.actors[*k];
                    !(a.active && a.handler == ActorHandler::from_va(h))
                }
                None => camera.mover.is_none(),
            };
            assert_eq!(
                flagged, port,
                "case {case}: list-0 node {i} handler {h:08x}"
            );
            retired += usize::from(flagged);
        }
        // The lights: a scene entry flags every one of list 2 and nothing else
        // on it, where the port's entry empties its light list. A battle
        // return leaves the pool as it was (`0x8003B650` jumps past the walk).
        for (i, &light) in list2.iter().enumerate() {
            let flagged = cpu.mem.rd32(LIST2_NODES + 0x40 * i as u32 + 0x10) & 8 != 0;
            assert_eq!(
                flagged,
                light && entry != 2,
                "case {case} entry {entry}: list-2 node {i}"
            );
            lights += usize::from(flagged);
        }
        let light = AttachedSpriteSpawn::decode(&[0x10, 0, 0, 0, 0, 1, 0, 1, 0, 0, 0, 0]);
        let player = w.player_actor_slot.replace(0);
        assert!(w.spawn_field_attached_light(Some(0xF8), &light.expect("op"), None));
        w.reset_field_script_actors();
        assert!(
            !w.rescript_field_attached_light(Some(0xF8), &[0]),
            "case {case}: a light outlives the entry"
        );
        w.player_actor_slot = player;
        // The fallback stamp.
        let mut port_map = vec![0u8; MAP_TRIGGER_FALLBACK_OFFSET];
        stamp_fallback_walk_on_cells(&mut port_map, &parse_tile_triggers(&window));
        let retail_grid = cpu.mem.read(MAP + 0x8000, 0x8000);
        assert!(
            retail_grid == port_map[0x8000..0x10000],
            "case {case}: the fallback stamp {window:02x?} {:?}",
            crate::common::diff_offsets(&retail_grid, &port_map[0x8000..0x10000])
        );
        stamped += usize::from(kind1 > 0);
        // Section 4: the fog table the port reads off the parsed MAN.
        let man_file = legaia_scene_formats::man_section::parse(&man).expect("MAN");
        w.install_fog_regions(&man_file, &man);
        assert_eq!(
            (cpu.mem.rd32(FOG_REGIONS) != 0, cpu.mem.rd8(FOG_COUNT)),
            (!w.fog.regions.is_empty(), w.fog.regions.len() as u8),
            "case {case}: the fog-region table"
        );
        detached += usize::from(fog_count == 0);
        // The fog particle cap the same install seats (`0x8003B6BC..
        // 0x8003B6E8`): raised when the header byte carries bit 0 or 2. A
        // battle return jumps past it (`0x8003B650`) and keeps the scene's,
        // which is the cap the port's install derives again from the same MAN.
        assert_eq!(
            cpu.mem.rd32(FOG_CAP),
            if entry == 2 {
                0xDEAD
            } else {
                u32::from(w.fog.cap)
            },
            "case {case}: the fog cap, header {header:#04x} entry {entry}"
        );
        raised += usize::from(header & 5 != 0);
        // The ladder: the scene entry seats the negated header words, and a
        // battle return re-seats them over a ladder its oscillators moved.
        // The resident copy holds an install the return's fresh decode wiped.
        let lut = man_file.header.depth_lut.map(i16::wrapping_neg);
        w.terrain.floor_height_lut_header = lut;
        w.terrain.floor_height_lut_static = std::array::from_fn(|_| rng.next() as i16);
        w.terrain.floor_height_lut = std::array::from_fn(|_| rng.next() as i16);
        if entry == 2 {
            w.battle_return_man_sweeps();
        } else {
            w.terrain.floor_height_lut = lut;
        }
        let retail_lut: [i16; 16] =
            std::array::from_fn(|i| cpu.mem.rd16(0x1F80_035C + 2 * i as u32) as i16);
        assert_eq!(
            retail_lut, w.terrain.floor_height_lut,
            "case {case}: the ladder"
        );
        if entry == 2 {
            assert_eq!(
                w.terrain.floor_height_lut_static, lut,
                "case {case}: the MAN-header copy is the shipped ladder"
            );
        }
        // The pre-run loop: records 1..N1, as `actor_placements` lists them;
        // a battle return skips it with the rest of the respawn
        // (`j 0x8003B9A8` at `0x8003B650`).
        let want: Vec<u32> = if man_arg != 0 && entry != 2 {
            man_file
                .actor_placements(&man)
                .iter()
                .map(|p| p.index as u32)
                .collect()
        } else {
            Vec::new()
        };
        assert_eq!(*placed.borrow(), want, "case {case}: the placement pre-run");
        prerun += usize::from(want.len() > 1);
        let seated = man_load_place_name_banner(&mut w, &name);

        let ctx = format!(
            "case {case}: bank {bank:02x?} entry {entry} survived {survived} name {name:02x?}"
        );
        // Flag `0x16` is the installer's "first scene since boot" mark:
        // cleared here, raised under the boot latch, which the port seats
        // as `World::man_load_boot_latch`.
        let retail_bank = cpu.mem.read(FLAG_BANK, 4);
        assert_eq!(retail_bank[2] & 2 != 0, latch, "{ctx}: flag 0x16");
        assert_eq!(cpu.mem.rd32(BOOT_LATCH), 0, "{ctx}: the latch is spent");
        assert!(!w.man_load_boot_latch, "{ctx}: the port's latch is spent");
        let port_bank: Vec<u8> = (0..4u16)
            .map(|i| {
                (0..8u16).fold(0u8, |b, bit| {
                    b | if w.system_flag_test(8 * i + bit) {
                        0x80 >> bit
                    } else {
                        0
                    }
                })
            })
            .collect();
        // The closers, off the same bank: the port's loader pass over the
        // flags the install leaves.
        if retail_bank == port_bank {
            assert_eq!(
                *programs.borrow(),
                w.man_load_resume_programs(),
                "{ctx}: the resumed programs"
            );
            resumed += usize::from(!programs.borrow().is_empty());
        }
        if retail_bank != port_bank && failures.len() < 8 {
            failures.push(format!(
                "{ctx}\n retail {retail_bank:02x?}\n port   {port_bank:02x?}"
            ));
        }
        assert_eq!(cpu.mem.rd8(SAVE_PERMISSION), header & 1, "{ctx}");
        assert_eq!(
            cpu.mem.rd16(GAME_MODE) == 0x16,
            game_over,
            "{ctx}: the mode word"
        );
        assert_eq!(
            cpu.mem.rd32(CLOCK) as i32,
            timer.remaining,
            "{ctx}: the escape clock"
        );
        // The banner: the one spawn off its descriptor.
        let banner: Vec<u32> = spawned
            .borrow()
            .iter()
            .filter(|(d, _)| *d == BANNER_DESCRIPTOR)
            .map(|(_, n)| *n)
            .collect();
        assert_eq!(banner.len(), usize::from(seated), "{ctx}");
        if let (Some(&node), Some(b)) = (banner.first(), w.cutscene.text_balloon.as_ref()) {
            let text = cpu.mem.rd32(node + 0x90);
            assert_eq!(cpu.mem.read(text, name.len()), b.text, "{ctx}");
            assert_eq!(
                width.borrow().1,
                vec![text],
                "the width is measured off the name"
            );
            let measured = TextBalloon::spawn_measured(&name, text_width as i16);
            assert_eq!(
                (
                    cpu.mem.rd16(node + 0x14) as i16,
                    cpu.mem.rd16(node + 0x16) as i16,
                    cpu.mem.rd16(node + 0x54) as i16,
                    cpu.mem.rd16(node + 0x9C) as i16,
                    cpu.mem.rd32(node + 0x94) != 0,
                ),
                (measured.x.unwrap(), b.y, b.timer, b.total, b.parent_link),
                "{ctx}"
            );
            banners += 1;
        }
        game_overs += usize::from(game_over);
        // The card-load seat (`0x8003B764..0x8003B798`).
        let operand: [u32; 3] = std::array::from_fn(|k| cpu.mem.rd32(ENTRY_OPERAND + 4 * k as u32));
        if card_load {
            let mut block = vec![0u8; legaia_save::card::RETAIL_FIELD_POS_Z_OFFSET + 4];
            block[0x428..0x42C].copy_from_slice(&i32::from(saved.0).to_le_bytes());
            block[0x42C..0x430].copy_from_slice(&i32::from(saved.1).to_le_bytes());
            let mut save = legaia_save::SaveFile::default();
            save.ext_v2.field_position = legaia_save::card::read_retail_field_position(&block);
            host.disarm_entry_seat();
            host.world.locomotion.arrival_facing = 0x123;
            host.arm_resume_seat(&save, "town01", "town01");
            assert_eq!(
                (operand[2], host.world.locomotion.arrival_facing),
                (0, 0),
                "{ctx}: the arrival facing"
            );
            match host.entry_seat() {
                Some((x, z)) => {
                    assert_eq!(
                        [operand[0], operand[1]],
                        [i32::from(x) as u32, i32::from(z) as u32],
                        "{ctx}: the seat"
                    );
                    seated_loads += 1;
                }
                // The engine reads `(0, 0)` as a snapshot never taken and
                // lets the scene seat the party (`read_retail_field_position`);
                // retail seats it on the grid's corner.
                None => {
                    assert_eq!(saved, (0, 0), "{ctx}: no seat");
                    assert_eq!([operand[0], operand[1]], [0, 0], "{ctx}");
                    unseated_loads += 1;
                }
            }
        }
    }
    assert!(
        seated_loads > 200 && unseated_loads > 20,
        "{seated_loads} {unseated_loads}"
    );
    assert!(failures.is_empty(), "{}", failures.join("\n"));
    assert!(
        banners > 500 && game_overs > 100 && returns > 1500,
        "{banners} {game_overs} {returns}"
    );
    assert!(
        retired > 1000
            && lights > 100
            && stamped > 1000
            && detached > 500
            && restarts > 200
            && prerun > 300
            && raised > 1000
            && resumed > 500,
        "{retired} {lights} {stamped} {detached} {restarts} {prerun} {raised} {resumed}"
    );
}
