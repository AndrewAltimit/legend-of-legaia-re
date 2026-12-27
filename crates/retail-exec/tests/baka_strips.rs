//! The packet builders behind the Baka Fighter cabinet's wipe, bands and
//! fades (PROT 0976), each called whole: the gradient quad `FUN_801D6480` and
//! the flat rect `FUN_801D6770` against `baka_wipe_prim` and
//! `baka_blackout_prim` by the packets they link, and the fade spawner
//! `FUN_801D657C` against the cabinet's own template by the record it hands
//! the spawn `FUN_80024E80`. `baka_cabinet` compares the arms' calls to the
//! three; this compares what a call draws.

use crate::common::{Rng, STACK_TOP, disc, scus_cpu};
use legaia_engine_minigames::baka_cabinet::cabinet_fade;
use legaia_engine_ui::baka_strips::{baka_blackout_prim, baka_wipe_prim};
use legaia_render_kernels::screen_prim::{ABR_DITHER_DOWN, FlatQuad, ScreenPrim};
use psx_retail_exec::{A0, A1, Cpu, Memory, Stop};
use std::cell::RefCell;
use std::rc::Rc;

const OVERLAY_BASE: u32 = 0x801C_E818;
const WIPE: u32 = 0x801D_6480;
const FADE: u32 = 0x801D_657C;
const RECT: u32 = 0x801D_6770;
const ADD_PRIM: u32 = 0x8003_D2C4;
const FADE_SPAWN: u32 = 0x8002_4E80;
const CURSOR: u32 = 0x1F80_03A0;
const OT_PTR: u32 = 0x1F80_03F4;
const PACKETS: u32 = 0x8010_0000;
const OT: u32 = 0x8018_0000;

fn rig() -> Option<Cpu> {
    let (mut cpu, d) = (scus_cpu()?, disc()?);
    cpu.mem
        .load(OVERLAY_BASE, &d.read_entry(976).expect("PROT 0976"));
    Some(cpu)
}

fn xy(m: &mut Memory, a: u32) -> (i16, i16) {
    (m.rd16(a) as i16, m.rd16(a + 2) as i16)
}

fn rgba(m: &mut Memory, a: u32) -> [u8; 4] {
    [m.rd8(a), m.rd8(a + 1), m.rd8(a + 2), 0xFF]
}

/// The quad a call linked, in the port's terms: the untextured packet and,
/// where one was linked behind it at the same bucket, the draw mode whose
/// blend and dither bits it takes. `AddPrim` puts the later packet in front of the
/// earlier, so the mode word is read first.
fn quad(m: &mut Memory, linked: &[(u32, u32)]) -> FlatQuad {
    let (ot, p) = linked[0];
    let code = m.rd8(p + 7);
    let gouraud = code & 0x10 != 0;
    let (len, stride) = if gouraud { (8, 8) } else { (5, 4) };
    assert_eq!(m.rd32(p), len << 24, "packet length");
    let abr_mode = match linked.get(1) {
        Some(&(mode_ot, mode)) => {
            assert_eq!(mode_ot, ot, "the mode's bucket");
            assert_eq!(mode, p + 4 + len * 4, "the mode sits behind the quad");
            let w = m.rd32(mode + 4);
            assert_eq!(w >> 24, 0xE1, "a draw-mode word");
            // A Gouraud quad behind a word with the dither bit down.
            let undithered = gouraud && w & 0x200 == 0;
            ((w >> 5) & 3)
                | if undithered {
                    u32::from(ABR_DITHER_DOWN)
                } else {
                    0
                }
        }
        None => 0,
    };
    FlatQuad {
        xy: [0u32, 1, 2, 3].map(|k| xy(m, p + 8 + k * stride)),
        color: rgba(m, p + 4),
        gouraud: gouraud.then(|| [0u32, 1, 2, 3].map(|k| rgba(m, p + 4 + k * stride))),
        semi_transparent: code & 2 != 0,
        abr_mode: abr_mode as _,
        ot_index: (ot - OT) / 4,
        depth: None,
    }
}

/// One call of `f` over generated rects, against `port`.
fn compare_quads(f: u32, port: fn((i32, i32, i32, i32), u32) -> ScreenPrim, seed: u64) {
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    cpu.mem.wr32(OT_PTR, OT);
    let linked = Rc::new(RefCell::new(Vec::<(u32, u32)>::new()));
    let l = linked.clone();
    cpu.hook(ADD_PRIM, move |r, _| {
        l.borrow_mut().push((r.r[A0], r.r[A1]))
    });
    let mut rng = Rng(seed);
    for case in 0..400 {
        // The arms' own rects first, then any halfword rect.
        let (rect, bucket) = match case {
            0 => ((0, 0, 0x140, 0x3C), 0x14),
            1 => ((0, 0xB4, 0x140, 0x3C), 0x14),
            2 => ((0, 0, 0x140, 0xF0), 0x1E),
            3..=43 => ((0, (case - 3) * 6 - 0xF0, 0x140, 0xF0), 2),
            44..=84 => ((0, 0x1E0 - (case - 44) * 6, 0x140, -0xF0), 2),
            _ => {
                let mut half = || i32::from(rng.next() as i16);
                ((half(), half(), half(), half()), rng.below(0x40))
            }
        };
        let (x, y, w, h) = rect;
        // Old packet bytes under the cursor must not show through.
        for o in (0..0x40).step_by(4) {
            cpu.mem.wr32(PACKETS + o, 0xA5A5_A5A5);
        }
        cpu.mem.wr32(CURSOR, PACKETS);
        linked.borrow_mut().clear();
        let args = [x as u32, y as u32, w as u32, h as u32];
        cpu.mem.wr32(STACK_TOP + 0x10, bucket);
        assert_eq!(cpu.call(f, &args), Stop::Returned);
        let linked = linked.borrow().clone();
        let end = cpu.mem.rd32(CURSOR);
        let got = quad(&mut cpu.mem, &linked);
        // The cursor stands past the last packet: the quad, then the mode's
        // tag and two words.
        let quad_len = if got.gouraud.is_some() { 0x24 } else { 0x18 };
        let mode_len = 0xC * (linked.len() as u32 - 1);
        assert_eq!(end, PACKETS + quad_len + mode_len, "case {case} cursor");
        let ScreenPrim::Flat(want) = port(rect, bucket) else {
            panic!("a flat quad");
        };
        assert_eq!(got, want, "case {case} rect {rect:?} bucket {bucket}");
    }
}

#[test]
fn the_gradient_wipe_quad_is_retails() {
    differential!(prot(976, WIPE));
    compare_quads(WIPE, baka_wipe_prim, 0x5749_5045);
}

#[test]
fn the_flat_band_quad_is_retails() {
    differential!(prot(976, RECT));
    compare_quads(RECT, baka_blackout_prim, 0x4241_4E44);
}

#[test]
fn the_cabinet_fade_hands_over_retails_template() {
    differential!(prot(976, FADE));
    let Some(mut cpu) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let spawned = Rc::new(RefCell::new(Vec::<([i16; 13], u32)>::new()));
    let s = spawned.clone();
    cpu.hook(FADE_SPAWN, move |r, m| {
        let at = r.r[A0];
        let words = std::array::from_fn(|k| m.rd16(at + 2 * k as u32) as i16);
        s.borrow_mut().push((words, r.r[A1]));
    });
    for kind in [1i16, 2] {
        for from in [0i16, 0x40, 0xFF] {
            for to in [0i16, 0x40, 0xFF] {
                for hold in [0i16, 0x3E8] {
                    let grey = |v: i16| v as u32 * 0x01_0101;
                    spawned.borrow_mut().clear();
                    let args = [kind as u32, grey(from), grey(to), 0];
                    cpu.mem.wr32(STACK_TOP + 0x10, 0x1E);
                    cpu.mem.wr32(STACK_TOP + 0x14, hold as u32);
                    assert_eq!(cpu.call(FADE, &args), Stop::Returned);
                    let port = cabinet_fade(kind, from, to, hold).expect("the arm spawns one");
                    // Words 2 and 6 are the template's unread pads, and the
                    // layer is the spawn's second argument.
                    let [k, d, _, a, b, c, _, e, f, g, delay, held, _] = spawned.borrow()[0].0;
                    assert_eq!(spawned.borrow().len(), 1);
                    let layer = spawned.borrow()[0].1 as i16;
                    assert_eq!(
                        (k, d, [a, b, c], [e, f, g], [delay, held, layer]),
                        (
                            port.kind,
                            port.duration,
                            port.start_rgb,
                            port.end_rgb,
                            port.mode
                        )
                    );
                }
            }
        }
    }
}
