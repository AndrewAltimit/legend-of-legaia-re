//! The arts-entry screen build, `FUN_801D388C` cases `9` and `0x2C` (one
//! body), driven on its own: the four direction chips' records against
//! `retail_chip_icons` (the seat loop's icon words, Noa's swap, an empty
//! arm's plain word) and `ArtsInputFrame::chip_anchor` (each chip's seat A
//! and seat B `x` re-seated by its cost), the chip widths (`cost -
//! COST_WIDTH_BIAS`) and the four cost bytes `ctx[+0x14..]` the entry reads.
//!
//! Every character id, both arms filled or empty, costs from 0 to past the
//! zero point. The four chip records (placement records `0x1B..=0x1E`) are
//! compared whole. The name plate and the bar are outside this arm, and the
//! run stops where the case jumps to the shared step-script tail.

use crate::common::{Rng, diff_offsets, disc, scus_cpu};
use legaia_engine_battle::arts_command_input::retail_chip_icons;
use legaia_engine_ui::arts_input::{
    ArtsInputFrame, ArtsInputScreen, COST_WIDTH_BIAS, ChipDirection,
};
use psx_retail_exec::{RETURN_SENTINEL, Stop};

const BUILD: u32 = 0x801D_388C;
const MEASURE: u32 = 0x8003_5F04;
const OVERLAY_BASE: u32 = 0x801C_E818;
const CASE_TAIL: u32 = 0x801D_4BA4;
const CTX_PTR: u32 = 0x8007_BD24;
const CTX: u32 = 0x8012_0000;
const ACTORS: u32 = 0x801C_9370;
const ACTOR: u32 = 0x8013_0000;
const SEATS: u32 = 0x8007_BD10;
const RECORDS: u32 = 0x8008_4708;
const STRIDE: u32 = 0x414;
const COST_TABLE: u32 = 0x801C_9360;
const COST_ROWS: u32 = 0x8016_0000;
const SEAT_COMMANDS: u32 = 0x801F_4B8C;
const PLACEMENTS: u32 = 0x8007_6C10;
const CHIP_RECORDS: u32 = PLACEMENTS + 0x1B * 0x18;

const SEAT_DIRS: [ChipDirection; 4] = [
    ChipDirection::Left,
    ChipDirection::High,
    ChipDirection::Low,
    ChipDirection::Right,
];

#[test]
fn the_arts_entry_seats_its_chips_as_retail() {
    differential!(prot(898, BUILD));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(898).expect("PROT 0898"));
    // The case's body ends in a jump to the shared step-script tail; the run
    // stops there.
    cpu.hook(CASE_TAIL, |r, _| r.r[31] = RETURN_SENTINEL);
    cpu.stub(MEASURE, 0x40);
    cpu.mem.wr32(CTX_PTR, CTX);
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + 4 * s, ACTOR + 0x400 * s);
    }
    let seat_cmds: Vec<u8> = cpu.mem.read(SEAT_COMMANDS, 4);
    let mut rng = Rng(0x4152_5453);
    let (mut swapped, mut plain, mut wide) = (0u32, 0u32, 0u32);
    for n in 0..20_000 {
        let case = if rng.below(2) == 0 { 9 } else { 0x2C };
        let acting = rng.below(3) as u8;
        let char_id = 1 + rng.below(4) as u8;
        cpu.mem.wr8(SEATS + u32::from(acting), char_id);
        cpu.mem.wr8(CTX + 0x13, acting);
        let mut equip = [0u8; 8];
        for b in equip.iter_mut() {
            *b = if rng.below(3) == 0 {
                0
            } else {
                1 + rng.below(0xFF) as u8
            };
        }
        cpu.mem
            .load(RECORDS + (u32::from(char_id) - 1) * STRIDE + 0x196, &equip);
        // The per-seat cost row: `*(*(0x801C9360[seat]) + cmd * 4) + 0x74`.
        let row = COST_ROWS + 0x400 * u32::from(acting);
        cpu.mem.wr32(COST_TABLE + 4 * u32::from(acting), row);
        let mut costs = [0u8; 4];
        for (seat, &cmd) in seat_cmds.iter().enumerate() {
            let cell = row + 0x100 + 0x80 * seat as u32;
            cpu.mem.wr32(row + 4 * u32::from(cmd), cell);
            costs[seat] = match rng.below(3) {
                0 => 30,
                1 => rng.below(0x100) as u8,
                _ => 20 + rng.below(30) as u8,
            };
            cpu.mem.wr8(cell + 0x74, costs[seat]);
        }
        let chips: Vec<u8> = (0..4 * 0x18).map(|_| rng.next() as u8).collect();
        cpu.mem.load(CHIP_RECORDS, &chips);
        cpu.mem
            .wr32(ACTOR + 0x400 * u32::from(acting) + 0x154, rng.below(0x100));
        assert_eq!(cpu.call(BUILD, &[case, 0]), Stop::Returned, "n {n}");

        // The port.
        let icons = retail_chip_icons(char_id, &equip);
        let mut chip_costs = [0u16; 4];
        for (seat, d) in SEAT_DIRS.iter().enumerate() {
            chip_costs[d.command_index()] = u16::from(costs[seat]);
        }
        let frame = |slide| ArtsInputFrame {
            buffer: &[],
            spent: &[],
            chip_costs,
            chip_icons: icons,
            pool: 0,
            pool_max: 0,
            plate_value: 0,
            list_page: None,
            list_pages: 0,
            phase: ArtsInputScreen::Entering,
            glides: &[],
            retreat: None,
            chip_slide: slide,
            chip_exit: None,
            dpad: slide.is_none(),
        };
        let mut want = chips.clone();
        for (seat, d) in SEAT_DIRS.iter().enumerate() {
            let r = &mut want[seat * 0x18..seat * 0x18 + 0x18];
            let (ax, _) = frame(Some((0, 16))).chip_anchor(*d);
            let (bx, _) = frame(None).chip_anchor(*d);
            let w = i32::from(costs[seat]) - COST_WIDTH_BIAS;
            r[2..4].copy_from_slice(&(ax as i16).to_le_bytes());
            r[6..8].copy_from_slice(&(w as i16).to_le_bytes());
            r[0xA..0xC].copy_from_slice(&(bx as i16).to_le_bytes());
            let icon = icons[d.command_index()];
            r[0xE] = icon;
            r[0xF] = icon;
        }
        let got = cpu.mem.read(CHIP_RECORDS, 4 * 0x18);
        assert!(
            got == want,
            "n {n} char {char_id} equip {equip:?} costs {costs:?}: {:?}",
            diff_offsets(&got, &want)
        );
        assert_eq!(cpu.mem.read(CTX + 0x14, 4), costs, "n {n}");
        swapped += u32::from(char_id == 2 && equip[2] != 0);
        plain += u32::from(equip[2] == 0 || equip[3] == 0);
        wide += u32::from(costs.iter().any(|&c| c != 30));
    }
    assert!(swapped > 1000 && plain > 1000 && wide > 1000);
}

/// The same cases run on into the shared tail's second switch
/// (`0x801D4DC8..0x801D5074`): with a command string staged on the actor
/// (`+0x1DF`, the auto string `FUN_801DA34C` loads), the tail seats one pennant
/// record `0x20 + k` per command the gauge `+0x154` affords and cuts the
/// string at the first it does not, then re-seats the pennant cursor
/// `ctx[+0x6D8]` and the pool `ctx[+0x6DC]` at the full gauge. Against
/// `ArtsCommandInputSession::with_preseed` (the cut) and `ArtsInputFrame`'s
/// pennant law (`pennant_anchor_x`, `pennant_w`, `PENNANT_RECORD_Y`).
#[test]
fn a_staged_string_seats_its_pennants_as_retail() {
    use legaia_engine_battle::arts_command_input::ArtsCommandInputSession;
    use legaia_engine_ui::arts_input::PENNANT_RECORD_Y;
    differential!(prot(898, BUILD));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(898).expect("PROT 0898"));
    cpu.stub(MEASURE, 0x40);
    // The tail's leaves: the glide spawner hands back a scratch record, the
    // commit-log row copy and the HUD handle resets are stubbed.
    const SCRATCH: u32 = 0x8017_0000;
    let spawned = std::rc::Rc::new(std::cell::RefCell::new(Vec::new()));
    let log = spawned.clone();
    cpu.hook(0x801D_8DE8, move |r, _| {
        log.borrow_mut()
            .push((r.r[psx_retail_exec::A0], r.r[psx_retail_exec::A1]));
        r.r[psx_retail_exec::V0] = SCRATCH;
    });
    for leaf in [0x801D_5778u32, 0x801D_99BC, 0x801D_9AE8] {
        cpu.stub(leaf, 0);
    }
    cpu.mem.wr32(CTX_PTR, CTX);
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + 4 * s, ACTOR + 0x400 * s);
    }
    let seat_cmds: Vec<u8> = cpu.mem.read(SEAT_COMMANDS, 4);
    let table = cpu.mem.read(PLACEMENTS, 0x18 * 0x60);
    let mut rng = Rng(0x5045_4E4E);
    let (mut cut, mut whole, mut long) = (0u32, 0u32, 0u32);
    for n in 0..20_000 {
        cpu.mem.load(PLACEMENTS, &table);
        cpu.mem.load(CTX, &[0u8; 0x900]);
        spawned.borrow_mut().clear();
        let case = if rng.below(2) == 0 { 9 } else { 0x2C };
        let acting = rng.below(3) as u8;
        let char_id = 1 + rng.below(4) as u8;
        cpu.mem.wr8(SEATS + u32::from(acting), char_id);
        cpu.mem.wr8(CTX + 0x13, acting);
        let row = COST_ROWS + 0x400 * u32::from(acting);
        cpu.mem.wr32(COST_TABLE + 4 * u32::from(acting), row);
        let mut costs = [0u8; 4];
        for (seat, &cmd) in seat_cmds.iter().enumerate() {
            let cell = row + 0x100 + 0x80 * seat as u32;
            cpu.mem.wr32(row + 4 * u32::from(cmd), cell);
            costs[seat] = [30, 30, 36, 42, 48, 20 + rng.below(40) as u8][rng.below(6) as usize];
            cpu.mem.wr8(cell + 0x74, costs[seat]);
        }
        let actor = ACTOR + 0x400 * u32::from(acting);
        cpu.mem.load(actor, &[0u8; 0x400]);
        let pool = [0u16, 29, 30, 60, 100, 0xCF, rng.below(0x120) as u16][rng.below(7) as usize];
        cpu.mem.wr16(actor + 0x154, pool);
        let len = rng.below(9) as usize;
        let string: Vec<u8> = (0..len).map(|_| 1 + rng.below(4) as u8).collect();
        for (i, b) in string.iter().enumerate() {
            cpu.mem.wr8(actor + 0x1DF + i as u32, b + 0x0B);
        }
        assert_eq!(cpu.call(BUILD, &[case, 0]), Stop::Returned, "n {n}");

        // The port: Left, Right, Down, Up against retail's Left, Up, Down, Right.
        let port_costs = [costs[0], costs[3], costs[2], costs[1]].map(u16::from);
        let s = ArtsCommandInputSession::new(acting, acting, pool, port_costs, 0)
            .with_preseed(string.clone());
        let kept = s.bar_commands().len();
        let mut chip_costs = [0u16; 4];
        for (seat, d) in SEAT_DIRS.iter().enumerate() {
            chip_costs[d.command_index()] = u16::from(costs[seat]);
        }
        let frame = ArtsInputFrame {
            buffer: s.bar_commands(),
            spent: s.bar_spent(),
            chip_costs,
            chip_icons: [0; 4],
            pool,
            pool_max: pool,
            plate_value: 0,
            list_page: None,
            list_pages: 0,
            phase: ArtsInputScreen::Entering,
            glides: &[],
            retreat: None,
            chip_slide: None,
            chip_exit: None,
            dpad: true,
        };
        let at = format!("n {n} case {case:#x} pool {pool} costs {costs:?} string {string:?}");
        let got: Vec<u8> = (0..9).map(|i| cpu.mem.rd8(actor + 0x1DF + i)).collect();
        let mut want = vec![0u8; 9];
        for (i, b) in string.iter().enumerate() {
            want[i] = b + 0x0B;
        }
        if kept < len {
            want[kept] = 0;
        }
        assert_eq!(got, want, "the cut string: {at}");
        for k in 0..kept {
            let r = PLACEMENTS + 0x18 * (0x20 + k as u32);
            let x = cpu.mem.rd16(r + 2) as i16 as i32;
            let w = cpu.mem.rd16(r + 6) as i16 as i32;
            assert_eq!(x, frame.pennant_anchor_x(k), "pennant {k} seat A x: {at}");
            assert_eq!(
                cpu.mem.rd16(r + 0xA) as i16 as i32,
                frame.pennant_anchor_x(k),
                "pennant {k} seat B x: {at}"
            );
            assert_eq!(w, frame.pennant_w(k), "pennant {k} width: {at}");
            assert_eq!(cpu.mem.rd16(r + 0xC) as i32, PENNANT_RECORD_Y, "{at}");
        }
        let pennants: Vec<u32> = spawned
            .borrow()
            .iter()
            .filter(|(rec, _)| (0x20..0x29).contains(rec))
            .map(|&(rec, _)| rec)
            .collect();
        assert_eq!(
            pennants,
            (0..kept as u32).map(|k| 0x20 + k).collect::<Vec<_>>(),
            "{at}"
        );
        // Drawing the staged string charges nothing.
        assert_eq!(cpu.mem.rd16(CTX + 0x6D8), 0x10, "{at}");
        assert_eq!(cpu.mem.rd16(CTX + 0x6DC), pool, "{at}");
        cut += u32::from(kept < len);
        whole += u32::from(kept == len && len > 0);
        long += u32::from(kept >= 4);
    }
    assert!(
        cut > 1000 && whole > 1000 && long > 100,
        "{cut} {whole} {long}"
    );
}

/// The entry's end into `0x5A`, step `0xC`, run whole after the build of
/// case `9` / `0x2C` with the HUD element spawner `FUN_801D8DE8` live: the
/// text-actor register `FUN_8003541C` and the glide leaf `FUN_801DB7B0`
/// hooked, so each record the step's list raises is read where it is drawn
/// first and where it glides to. The four chips go out from where they rest
/// to their seat A, and the AP plate (`0x52`) from its rest seat off the
/// right edge, against `ArtsInputFrame::chip_anchor` under `chip_exit` and
/// `ArtsCommandInputSession::plate_dx`; the AP bar (`0x0F`) stays put.
#[test]
fn the_entry_end_sends_the_chips_and_the_plate_out_as_retail() {
    use legaia_engine_battle::arts_command_input::{
        AP_PLATE_SEAT_A_X, AP_PLATE_SEAT_B_X, ArtsCommandInputSession, ArtsCommandPad,
        CHIP_SLIDE_FRAMES,
    };
    use psx_retail_exec::{A0, A3, SP, V0};
    use std::cell::RefCell;
    use std::rc::Rc;
    differential!(prot(898, BUILD));
    let (Some(mut cpu), Some(disc)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem
        .load(OVERLAY_BASE, &disc.read_entry(898).expect("PROT 0898"));
    cpu.stub(MEASURE, 0x40);
    for leaf in [
        0x801D_5854u32, // the camera
        0x801D_9AE8,    // the sprite teardown
        0x801D_99BC,    // the handle table reset
        0x801D_5778,
        0x8003_19A8,
    ] {
        cpu.stub(leaf, 0);
    }
    // `(record, first seat x, first seat y, glide target)` per raise.
    type Raise = (u32, i32, i32, Option<(i32, i32)>);
    let raised: Rc<RefCell<Vec<Raise>>> = Rc::default();
    let current = Rc::new(std::cell::Cell::new(0u32));
    {
        let current = current.clone();
        cpu.probe(0x801D_8DE8, move |r, _, _| current.set(r.r[A0]));
    }
    {
        let (raised, current) = (raised.clone(), current.clone());
        cpu.hook(0x8003_541C, move |r, m| {
            let y = m.rd32(r.r[SP] + 0x10) as i32;
            raised
                .borrow_mut()
                .push((current.get(), r.r[A3] as i16 as i32, y, None));
            r.r[V0] = 0x8016_0000;
        });
    }
    {
        let raised = raised.clone();
        cpu.hook(0x801D_B7B0, move |r, m| {
            let y = m.rd32(r.r[SP] + 0x10) as i16 as i32;
            if let Some(last) = raised.borrow_mut().last_mut() {
                last.3 = Some((r.r[A3] as i16 as i32, y));
            }
        });
    }
    cpu.mem.wr32(CTX_PTR, CTX);
    for s in 0..8 {
        cpu.mem.wr32(ACTORS + 4 * s, ACTOR + 0x400 * s);
    }
    let seat_cmds: Vec<u8> = cpu.mem.read(SEAT_COMMANDS, 4);
    let table = cpu.mem.read(PLACEMENTS, 0x18 * 0x60);
    let mut rng = Rng(0x4558_4954);
    let mut checked = 0u32;
    for n in 0..3000 {
        cpu.mem.load(PLACEMENTS, &table);
        cpu.mem.load(CTX, &[0u8; 0x1400]);
        // The round reset's glide length and its blocking flag.
        cpu.mem.wr8(CTX + 0x1C, CHIP_SLIDE_FRAMES);
        cpu.mem.wr8(CTX + 0x1B, 1);
        let case = if rng.below(2) == 0 { 9 } else { 0x2C };
        let acting = rng.below(3) as u8;
        let char_id = 1 + rng.below(4) as u8;
        cpu.mem.wr8(SEATS + u32::from(acting), char_id);
        cpu.mem.wr8(CTX + 0x13, acting);
        let row = COST_ROWS + 0x400 * u32::from(acting);
        cpu.mem.wr32(COST_TABLE + 4 * u32::from(acting), row);
        let mut costs = [0u8; 4];
        for (seat, &cmd) in seat_cmds.iter().enumerate() {
            let cell = row + 0x100 + 0x80 * seat as u32;
            cpu.mem.wr32(row + 4 * u32::from(cmd), cell);
            costs[seat] = [30, 30, 24, 36, 48, 10 + rng.below(60) as u8][rng.below(6) as usize];
            cpu.mem.wr8(cell + 0x74, costs[seat]);
        }
        let actor = ACTOR + 0x400 * u32::from(acting);
        cpu.mem.load(actor, &[0u8; 0x400]);
        let pool = 30 + rng.below(0xA0) as u16;
        cpu.mem.wr16(actor + 0x154, pool);
        assert_eq!(cpu.call(BUILD, &[case, 0]), Stop::Returned, "n {n}");
        raised.borrow_mut().clear();
        assert_eq!(cpu.call(BUILD, &[0xC, 0]), Stop::Returned, "n {n}");
        let raised = raised.borrow().clone();
        let at = format!("n {n} case {case:#x} costs {costs:?}");

        // The port: an entry ended by its confirm.
        let port_costs = [costs[0], costs[3], costs[2], costs[1]].map(u16::from);
        let mut s = ArtsCommandInputSession::new(acting, acting, pool, port_costs, 0);
        s.buffer.push(0x0C);
        s.spent.push(port_costs[0]);
        s.chip_slide = None;
        s.input(
            ArtsCommandPad {
                cross: true,
                ..Default::default()
            },
            Default::default(),
            Default::default(),
        );
        assert_eq!(s.chip_exit, Some(0), "{at}");
        let mut chip_costs = [0u16; 4];
        for (seat, d) in SEAT_DIRS.iter().enumerate() {
            chip_costs[d.command_index()] = u16::from(costs[seat]);
        }
        let frame = |slide, exit| ArtsInputFrame {
            buffer: &[],
            spent: &[],
            chip_costs,
            chip_icons: [0; 4],
            pool: 0,
            pool_max: 0,
            plate_value: 0,
            list_page: None,
            list_pages: 0,
            phase: ArtsInputScreen::Review,
            glides: &[],
            retreat: None,
            chip_slide: slide,
            chip_exit: exit,
            dpad: false,
        };
        let total = CHIP_SLIDE_FRAMES;
        assert!(
            frame(None, Some((0, total))).chips_visible(),
            "the chips draw while they go: {at}"
        );
        for (seat, d) in SEAT_DIRS.iter().enumerate() {
            let rec = 0x1B + seat as u32;
            let got = raised.iter().find(|r| r.0 == rec).copied();
            let from = frame(None, Some((0, total))).chip_anchor(*d).0;
            let to = frame(Some((0, total)), None).chip_anchor(*d).0;
            let (_, gx, _, glide) = got.unwrap_or_else(|| panic!("chip {rec:#x} raised: {at}"));
            assert_eq!(gx, from, "chip {rec:#x} goes from its rest seat: {at}");
            assert_eq!(
                glide.map(|g| g.0),
                Some(to),
                "chip {rec:#x} goes to seat A: {at}"
            );
            // Straight across: the glide keeps the row it was raised on.
            assert_eq!(glide.map(|g| g.1), got.map(|g| g.2), "{at}");
        }
        let plate = raised.iter().find(|r| r.0 == 0x52).copied();
        let (_, px, _, pglide) = plate.unwrap_or_else(|| panic!("the plate raised: {at}"));
        assert_eq!(
            px - AP_PLATE_SEAT_B_X,
            s.plate_dx(),
            "the plate's first frame: {at}"
        );
        assert_eq!(
            pglide.map(|g| g.0),
            Some(AP_PLATE_SEAT_A_X),
            "the plate's target: {at}"
        );
        // The bar snaps where it stands (mode `3`: no glide).
        let bar = raised.iter().find(|r| r.0 == 0x0F).copied();
        assert_eq!(bar.and_then(|b| b.3), None, "the bar stays: {at}");
        // The plate is off the right edge once the exit lands.
        for _ in 0..total {
            s.step_glides();
        }
        assert_eq!(s.chip_exit, None, "{at}");
        assert_eq!(s.plate_dx(), AP_PLATE_SEAT_A_X - AP_PLATE_SEAT_B_X, "{at}");
        checked += 1;
    }
    assert!(checked == 3000);
}
