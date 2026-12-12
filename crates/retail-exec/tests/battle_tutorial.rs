//! The sparring tutorial's overlay (PROT 0967) against `battle_tutorial`:
//!
//! - the hook `FUN_801F6B70` over every flow state of its table
//!   (`0x1E..=0x78`), every lesson and generated inputs (the Auto flag
//!   `ctx[+0x266]`, the two option words, the committed category and the
//!   command buffer of seat 0): the boxes it emits through `FUN_801F747C`
//!   (string and style, in order), whether it arms the countdown
//!   `FUN_801F7628`, and the completion tail's stores, against
//!   `BattleTutorial::tick`;
//! - the emitter `FUN_801F747C` over every style and generated text sizes:
//!   the registrar call `FUN_8003541C` it makes, against `BoxStyle::box_rect`;
//! - the countdown `FUN_801F7628` and the hook's run-down of it, pass by
//!   pass at every frame step, against `arm_countdown` / `tick_countdown`;
//! - the registrar `FUN_8003541C` itself over runs of the emitter's two keys,
//!   against `BattleState::register_tutorial_box`, and over runs of any key,
//!   against the key-sorted upsert `LiveWindowSet::upsert`.
//!
//! Every call out of the image returns `0` but the ones named.

use crate::common::{Rng, STACK_TOP, disc, scus_cpu};
use legaia_engine_battle::battle_tutorial::{
    BattleTutorial, BoxStyle, COMPLETION_COUNTDOWN_VSYNCS, CountdownTick, FLOW_STATE_BATTLE_OVER,
    TutorialInputs,
};
use psx_retail_exec::{A0, A1, A2, A3, Cpu, SP, Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const BASE: u32 = 0x801F_69D8;
const TICK: u32 = 0x801F_6B70;
const EMIT: u32 = 0x801F_747C;
const COUNTDOWN: u32 = 0x801F_7628;
const CTX_PTR: u32 = 0x8007_BD24;
const CTX: u32 = 0x8012_0000;
const ACTORS: u32 = 0x801C_9370;
const ACTOR: u32 = 0x8013_0000;
const LINES: u32 = 0x8003_CBA8;
const WIDTH: u32 = 0x8003_5F04;
const REGISTER: u32 = 0x8003_541C;
const SCALAR: u32 = 0x1F80_037D;
const STEP: u32 = 0x1F80_0393;
const OPT_COMMAND: u32 = 0x8008_46C8;
const OPT_SELECT: u32 = 0x8008_46C4;
const CANCEL_MASK: u32 = 0x8008_46D4;
/// The pad's new-press word `_DAT_8007B874` the countdown section reads.
const PRESSED: u32 = 0x8007_B874;

fn image_cpu() -> Option<Cpu> {
    let mut cpu = scus_cpu()?;
    let image = disc()?.read_entry(967).ok()?;
    cpu.mem.load(BASE, &image);
    cpu.mem.wr32(CTX_PTR, CTX);
    let mut targets: Vec<u32> = image
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .filter(|w| w >> 26 == 3)
        .map(|w| ((w & 0x03FF_FFFF) << 2) | 0x8000_0000)
        .filter(|&t| !(BASE..BASE + 0x2000).contains(&t))
        .collect();
    targets.sort_unstable();
    targets.dedup();
    for t in targets {
        cpu.stub(t, 0);
    }
    Some(cpu)
}

fn clear_ctx(cpu: &mut Cpu) {
    for b in (0..0x1000).step_by(4) {
        cpu.mem.wr32(CTX + b, 0);
    }
    cpu.mem.wr32(ACTORS, ACTOR);
    for b in (0..0x400).step_by(4) {
        cpu.mem.wr32(ACTOR + b, 0);
    }
}

#[test]
fn the_tutorial_hook_emits_what_retail_does() {
    differential!(prot(967, TICK));
    let Some(mut cpu) = image_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let emitted: Rc<RefCell<Vec<(u32, u8)>>> = Rc::default();
    {
        let emitted = emitted.clone();
        cpu.hook(EMIT, move |r, _| {
            emitted.borrow_mut().push((r.r[A0], r.r[A1] as u8));
        });
    }
    let armed = Rc::new(std::cell::Cell::new(0u32));
    {
        let armed = armed.clone();
        cpu.hook(COUNTDOWN, move |_, _| armed.set(armed.get() + 1));
    }
    let mut rng = Rng(0x5455_544F);
    let mut failures = Vec::new();
    let (mut boxes, mut rewinds, mut closes) = (0, 0, 0);
    // The table's states and a few past either end of it, which the bound
    // test (`sltiu v0,v1,0x5b` at `0x801F6BD8`) sends to the no-op tail.
    for flow in (0x1Eu8..=0x78).chain([0x00, 0x1D, 0x79, 0xC8, 0xFF]) {
        for lesson in 0u8..=5 {
            for _ in 0..32 {
                let mut buf = [0u8; 5];
                for b in &mut buf {
                    *b = [0x0E, 0x0F, 0x00, 0x11][rng.below(4) as usize];
                }
                if rng.below(3) == 0 {
                    let at = rng.below(3) as usize;
                    buf[at..at + 3].copy_from_slice(&[0x0F, 0x0E, 0x0F]);
                }
                let inputs = TutorialInputs {
                    auto_attack: rng.below(2) == 0,
                    battle_command_cross: rng.below(2) == 0,
                    select_attack_automatic: rng.below(3) == 0,
                    action_category: rng.below(6) as u8,
                    command_buffer: buf,
                };
                clear_ctx(&mut cpu);
                cpu.mem.wr8(CTX + 0x06, flow);
                cpu.mem.wr8(CTX + 0x28A, lesson);
                cpu.mem.wr8(CTX + 0x266, u8::from(inputs.auto_attack));
                cpu.mem
                    .wr32(OPT_COMMAND, u32::from(inputs.battle_command_cross));
                cpu.mem
                    .wr32(OPT_SELECT, u32::from(inputs.select_attack_automatic));
                cpu.mem.wr8(ACTOR + 0x1DE, inputs.action_category);
                for (i, &b) in buf.iter().enumerate() {
                    cpu.mem.wr8(ACTOR + 0x1DF + i as u32, b);
                }
                emitted.borrow_mut().clear();
                armed.set(0);
                assert_eq!(cpu.call(TICK, &[]), Stop::Returned);
                let got = emitted.borrow().clone();

                let mut t = BattleTutorial::new();
                t.lesson = lesson;
                t.inputs = inputs;
                // A lesson already past the sign-off has run its tail.
                t.finished = lesson > 4;
                let tick = t.tick(flow);
                let want: Vec<(u32, u8)> = tick
                    .emission
                    .boxes
                    .iter()
                    .map(|b| (b.message, b.style))
                    .collect();
                let c = format!("flow {flow} lesson {lesson} {inputs:?}");
                if got != want {
                    failures.push(format!("{c}: boxes retail {got:x?} port {want:x?}"));
                }
                // Retail arms the countdown on a rewind and on the sign-off;
                // the port's rewind reopens the menu itself.
                let port_arms = tick.emission.rewind || (lesson == 4 && tick.battle_over);
                if (armed.get() != 0) != port_arms {
                    failures.push(format!(
                        "{c}: countdown armed retail {} port {port_arms}",
                        armed.get()
                    ));
                }
                let over = cpu.mem.rd8(CTX + 0x06) == FLOW_STATE_BATTLE_OVER
                    && cpu.mem.rd8(CTX + 0x07) == 0xFF;
                if over != tick.battle_over || cpu.mem.rd8(CTX + 0x28A) != t.lesson {
                    failures.push(format!(
                        "{c}: tail retail over {over} lesson {} port over {} lesson {}",
                        cpu.mem.rd8(CTX + 0x28A),
                        tick.battle_over,
                        t.lesson
                    ));
                }
                boxes += got.len();
                rewinds += u32::from(tick.emission.rewind);
                closes += u32::from(tick.battle_over);
            }
        }
    }
    let n = failures.len();
    failures.truncate(40);
    assert!(n == 0, "{n} mismatches:\n{}", failures.join("\n"));
    assert!(
        boxes > 500 && rewinds > 100 && closes > 100,
        "{boxes} {rewinds} {closes}"
    );
}

#[test]
fn the_tutorial_box_is_sized_as_retail_sizes_it() {
    differential!(prot(967, EMIT));
    let Some(mut cpu) = image_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let size = Rc::new(std::cell::Cell::new((0u32, 0u32)));
    {
        let size = size.clone();
        cpu.hook(LINES, move |r, _| r.r[V0] = size.get().0);
    }
    {
        let size = size.clone();
        cpu.hook(WIDTH, move |r, _| r.r[V0] = size.get().1);
    }
    let reg: Rc<RefCell<Vec<[i32; 8]>>> = Rc::default();
    {
        let reg = reg.clone();
        cpu.hook(REGISTER, move |r, m| {
            let sp = r.r[SP];
            let mut arg = |o: u32| m.rd32(sp + o) as i32;
            reg.borrow_mut().push([
                r.r[A0] as i32,
                r.r[A1] as i32,
                r.r[A2] as i32,
                r.r[A3] as i32,
                arg(0x10),
                arg(0x14),
                arg(0x18),
                arg(0x1C),
            ]);
        });
    }
    let mut rng = Rng(0x424F_5853);
    let mut failures = Vec::new();
    for style in 0u8..=9 {
        for _ in 0..40 {
            let lines = 1 + rng.below(4);
            let width = 8 + rng.below(0x110);
            size.set((lines, width));
            reg.borrow_mut().clear();
            let text = 0x801F_8000 + rng.below(0x100) * 4;
            assert_eq!(cpu.call(EMIT, &[text, u32::from(style)]), Stop::Returned);
            let b = BoxStyle::from_raw(style).expect("style");
            let (x, y, w, h) = b.box_rect(width as i16, lines as i16);
            let waits = i32::from(b.waits_for_input);
            let want = [
                1 + waits,
                0xD,
                text as i32,
                i32::from(x),
                i32::from(y),
                i32::from(w),
                i32::from(h),
                0x44 - waits,
            ];
            match reg.borrow().as_slice() {
                [got] if *got == want => {}
                got => failures.push(format!(
                    "style {style} lines {lines} width {width}: retail {got:x?} port {want:x?}"
                )),
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

#[test]
fn the_tutorial_countdown_runs_down_as_retails() {
    differential!(prot(967, COUNTDOWN), prot(967, TICK));
    let Some(mut cpu) = image_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.stub(EMIT, 0);
    let mut failures = Vec::new();
    for step in 1u8..=4 {
        // A lesson of `4` runs the sign-off tail on the hook's first call,
        // which arms the countdown afresh; past it (`5`) the run-down closes.
        for lesson in [0u8, 2, 3, 5] {
            // A press on one pass (`0x801F720C`) zeroes the countdown unless
            // a box is up (`ctx[+0x6B2]`, `0x801F721C`).
            for (scalar, press_at, box_up) in [
                (8u8, None, false),
                (16, None, false),
                (8, Some(3usize), false),
                (16, Some(40), false),
                (8, Some(3), true),
                (16, Some(1), true),
            ] {
                clear_ctx(&mut cpu);
                cpu.mem.wr8(SCALAR, scalar);
                cpu.mem.wr8(STEP, step);
                cpu.mem.wr32(CANCEL_MASK, 0x40);
                cpu.mem.wr8(CTX + 0x28A, lesson);
                assert_eq!(cpu.call(COUNTDOWN, &[]), Stop::Returned);
                let mut t = BattleTutorial::new();
                t.lesson = lesson;
                t.arm_countdown();
                let c = format!(
                    "step {step} lesson {lesson} scalar {scalar} press {press_at:?} box {box_up}"
                );
                let seeded = i32::from(cpu.mem.rd16(CTX + 0x6B4) as i16);
                if seeded != i32::from(COMPLETION_COUNTDOWN_VSYNCS) * i32::from(scalar)
                    || cpu.mem.rd16(CTX + 0x6B0) != 1
                    || cpu.mem.rd32(CTX + 0x88C) != 0x40
                {
                    failures.push(format!("{c}: seeded {seeded}"));
                }
                // The hook runs the section on every call; the latch keeps
                // its dispatch from running.
                cpu.mem.wr16(CTX + 0x6AE, 1);
                cpu.mem.wr8(CTX + 0x06, 0x1E);
                // A box up takes the hook's suppressed arm instead
                // (`0x801F71AC`), which reaches the same countdown section.
                cpu.mem.wr16(CTX + 0x6B2, u16::from(box_up));
                let mut retail_passes = 0;
                let mut retail_end = None;
                for pass in 1..=400 {
                    let phase = cpu.mem.rd8(CTX + 0x289);
                    cpu.mem
                        .wr32(PRESSED, if press_at == Some(pass) { 0x40 } else { 0 });
                    assert_eq!(cpu.call(TICK, &[]), Stop::Returned);
                    if cpu.mem.rd16(CTX + 0x6B4) as i16 <= 0 {
                        retail_passes = pass;
                        retail_end = Some(if cpu.mem.rd8(CTX + 0x289) != phase {
                            "close"
                        } else {
                            "rewind"
                        });
                        break;
                    }
                }
                let mut port_passes = 0;
                let mut port_end = None;
                for pass in 1..=400 {
                    match t.tick_countdown(press_at == Some(pass), box_up, step) {
                        CountdownTick::Holding => {}
                        CountdownTick::Rewind => {
                            port_passes = pass;
                            port_end = Some("rewind");
                            break;
                        }
                        CountdownTick::Close => {
                            port_passes = pass;
                            port_end = Some("close");
                            break;
                        }
                        CountdownTick::Idle => break,
                    }
                }
                if (retail_passes, retail_end) != (port_passes, port_end) {
                    failures.push(format!(
                        "{c}: retail {retail_end:?} after {retail_passes} passes, port {port_end:?} after {port_passes}"
                    ));
                }
            }
        }
    }
    assert!(failures.is_empty(), "{}", failures.join("\n"));
}

const HEAP_ALLOC: u32 = 0x8001_7888;
const CONTENT: u32 = 0x8003_0628;
const TEXT_LIST: u32 = 0x8007_B318 + 0x148;

/// A text-actor node as the registrar leaves it: key, rect, glyph count,
/// record string, kind and style.
#[derive(Debug, PartialEq, Eq, Clone, Copy)]
struct Node {
    at: u32,
    key: u16,
    rect: [i16; 4],
    glyphs: u16,
    record: u32,
    kind: u8,
    style: u8,
}

/// A standing prompt as both sides hold it: key, record string, rect.
type Prompt = (u16, String, (i16, i16, i16, i16));

fn text_list(cpu: &mut Cpu) -> Vec<Node> {
    let head = cpu.mem.rd32(TEXT_LIST);
    let mut out = Vec::new();
    let mut p = cpu.mem.rd32(head);
    while p != head && out.len() < 64 {
        let m = &mut cpu.mem;
        out.push(Node {
            at: p,
            key: m.rd16(p + 8),
            rect: std::array::from_fn(|k| m.rd16(p + 0xA + 2 * k as u32) as i16),
            glyphs: m.rd16(p + 0x14),
            record: m.rd32(p + 0x18),
            kind: m.rd8(p + 0x1C),
            style: m.rd8(p + 0x1D),
        });
        p = m.rd32(p);
    }
    out
}

/// A record string of `[len][len * 2 bytes]` segments, zero-ended (now and
/// then an empty one, which the registrar's first-byte test skips).
fn seat_record(cpu: &mut Cpu, rng: &mut Rng, at: u32) {
    let mut o = at;
    for _ in 0..rng.below(5) {
        let len = 1 + rng.below(11) as u8;
        cpu.mem.wr8(o, len);
        for k in 0..u32::from(len) * 2 {
            cpu.mem.wr8(o + 1 + k, 1 + rng.below(0xFE) as u8);
        }
        o += 1 + u32::from(len) * 2;
    }
    cpu.mem.wr8(o, 0);
}

fn registrar_cpu() -> Option<(Cpu, Rc<RefCell<Vec<u32>>>)> {
    let mut cpu = scus_cpu()?;
    let next = Rc::new(std::cell::Cell::new(0x8015_0000u32));
    {
        let next = next.clone();
        cpu.hook(HEAP_ALLOC, move |r, _| {
            r.r[V0] = next.get();
            next.set(next.get() + ((r.r[A1] + 3) & !3));
        });
    }
    cpu.stub(0x8003_C110, 0);
    let rebuilt: Rc<RefCell<Vec<u32>>> = Rc::default();
    {
        let rebuilt = rebuilt.clone();
        cpu.hook(CONTENT, move |r, _| rebuilt.borrow_mut().push(r.r[A0]));
    }
    Some((cpu, rebuilt))
}

fn register(cpu: &mut Cpu, key: u32, kind: u32, record: u32, rect: [i16; 4], style: u32) -> u32 {
    cpu.mem.wr32(STACK_TOP + 0x10, rect[1] as i32 as u32);
    cpu.mem.wr32(STACK_TOP + 0x14, rect[2] as i32 as u32);
    cpu.mem.wr32(STACK_TOP + 0x18, rect[3] as i32 as u32);
    cpu.mem.wr32(STACK_TOP + 0x1C, style);
    let x = rect[0] as i32 as u32;
    assert_eq!(cpu.call(REGISTER, &[key, kind, record, x]), Stop::Returned);
    cpu.regs.r[V0]
}

#[test]
fn the_registrar_keeps_the_prompts_the_port_keeps() {
    differential!(scus(REGISTER));
    use legaia_engine_battle_loop::battle_state::BattleState;
    use legaia_engine_battle_menus::battle_flow::ActiveTutorialBox;
    use legaia_engine_menus::menu_list_rows::record_string_glyph_count;
    let Some((mut cpu, rebuilt)) = registrar_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x5245_4731);
    let (mut reused, mut both) = (0, 0);
    for run in 0..60 {
        cpu.mem.wr32(TEXT_LIST, 0);
        let mut port = BattleState::default();
        let mut held: [Option<u32>; 2] = [None, None];
        for step in 0..12 {
            // The emitter's call: key `1 + waits`, kind `0xD`, style `0x44 - waits`.
            let waits = rng.below(2) == 1;
            let key = 1 + u32::from(waits);
            let record = 0x8014_0000 + 0x100 * (step % 16);
            seat_record(&mut cpu, &mut rng, record);
            let rect: [i16; 4] = std::array::from_fn(|_| rng.next() as i16);
            rebuilt.borrow_mut().clear();
            let node = register(&mut cpu, key, 0xD, record, rect, 0x44 - u32::from(waits));
            assert_eq!(
                *rebuilt.borrow(),
                vec![node],
                "run {run} step {step}: one rebuild"
            );
            let slot = &mut held[usize::from(waits)];
            if port_has(&port, waits) {
                assert_eq!(
                    Some(node),
                    *slot,
                    "run {run} step {step}: the key's node is reused"
                );
                reused += 1;
            }
            *slot = Some(node);
            port.register_tutorial_box(ActiveTutorialBox {
                text: format!("{record:08x}"),
                style: 0,
                waits_for_input: waits,
                frames_remaining: 0,
                group: 0,
                any_press_dismisses: false,
                placed: Some((rect[0], rect[1], rect[2], rect[3])),
                stands: true,
            });
            let got = text_list(&mut cpu);
            let want: Vec<Prompt> = port
                .battle_tutorial_boxes_on_screen()
                .map(|b| {
                    (
                        1 + u16::from(b.waits_for_input),
                        b.text.clone(),
                        b.placed.unwrap(),
                    )
                })
                .collect();
            let retail: Vec<Prompt> = got
                .iter()
                .map(|n| {
                    (
                        n.key,
                        format!("{:08x}", n.record),
                        (n.rect[0], n.rect[1], n.rect[2], n.rect[3]),
                    )
                })
                .collect();
            assert_eq!(retail, want, "run {run} step {step}: the standing prompts");
            for n in &got {
                let bytes = cpu.mem.read(n.record, 0x100);
                assert_eq!(
                    n.glyphs,
                    record_string_glyph_count(&bytes),
                    "run {run} step {step}"
                );
                assert_eq!(
                    (n.kind, n.style),
                    (0xD, 0x44 - (n.key as u8 - 1)),
                    "run {run} step {step}"
                );
            }
            both += usize::from(got.len() == 2);
        }
    }
    assert!(reused > 300 && both > 300, "{reused} {both}");
}

fn port_has(port: &legaia_engine_battle_loop::battle_state::BattleState, waits: bool) -> bool {
    port.battle_tutorial_boxes_on_screen()
        .any(|b| b.waits_for_input == waits)
}

#[test]
fn the_registrar_sorts_any_key_as_the_upsert_does() {
    differential!(scus(REGISTER));
    use legaia_engine_menus::menu_list_rows::{
        LiveWindow, LiveWindowSet, record_string_glyph_count,
    };
    let Some((mut cpu, _)) = registrar_cpu() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x5245_4732);
    let (mut reused, mut empty) = (0, 0);
    for run in 0..40 {
        cpu.mem.wr32(TEXT_LIST, 0);
        let mut port = LiveWindowSet::new();
        for step in 0..40 {
            let key = rng.below(24) as u16;
            // No record now and then: the registrar counts no glyphs.
            let record = if rng.below(6) == 0 {
                0
            } else {
                let at = 0x8014_0000 + 0x100 * (step % 16);
                seat_record(&mut cpu, &mut rng, at);
                at
            };
            let rect: [i16; 4] = std::array::from_fn(|_| rng.next() as i16);
            let kind = rng.below(0x30);
            let style = rng.below(0x100);
            let before = port.get(key).is_some();
            let node = register(&mut cpu, u32::from(key), kind, record, rect, style);
            let glyphs = if record == 0 {
                0
            } else {
                record_string_glyph_count(&cpu.mem.read(record, 0x100))
            };
            empty += usize::from(glyphs == 0);
            port.upsert(LiveWindow {
                id: key,
                x: rect[0],
                y: rect[1],
                w: rect[2],
                h: rect[3],
                content_id: kind as u8,
                sub_kind: style as u8,
                glyph_count: glyphs,
                slide_active: false,
            });
            let got = text_list(&mut cpu);
            assert!(
                got.iter().any(|n| n.at == node),
                "run {run} step {step}: the node is listed"
            );
            reused += usize::from(before);
            let retail: Vec<(u16, [i16; 4], u16, u8, u8)> = got
                .iter()
                .map(|n| (n.key, n.rect, n.glyphs, n.kind, n.style))
                .collect();
            let want: Vec<(u16, [i16; 4], u16, u8, u8)> = port
                .iter()
                .map(|w| {
                    (
                        w.id,
                        [w.x, w.y, w.w, w.h],
                        w.glyph_count,
                        w.content_id,
                        w.sub_kind,
                    )
                })
                .collect();
            assert_eq!(retail, want, "run {run} step {step}: the list");
        }
    }
    assert!(reused > 400 && empty > 100, "{reused} {empty}");
}
