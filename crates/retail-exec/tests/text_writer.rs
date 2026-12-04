//! The line renderer `FUN_80036888` and its two wrappers `FUN_8003CC98` /
//! `FUN_8003CD00`, run live, against `legaia-font`'s layout.
//!
//! Every glyph retail draws is one `SPRT` it links into ordering-table slot
//! one: `(x, y)`, the cell `u = (c & 0xF) << 4`, `v = (c & 0xF0) - 0x20` on the
//! 16-px font page, a 14x15 rect, and the ink's CLUT `0x7F86 + ink`. The
//! packets are read back off the packet buffer and held, in order, to
//! `Font::layout_padded` over the expanded string: pen, cell and advance,
//! the `|` break, and a `0xCE` sprite escape's seat (the pictogram call
//! `FUN_8002C488`, hooked) and advance.
//!
//! What the renderer does that the layout leaves to its callers, and the
//! test holds apart: a space draws no sprite (the layout keeps its blank
//! cell); a `0xCF` operand becomes the ink of the glyphs after it; the glyph
//! pad `DAT_800740E8` is zeroed on the way out. Numeric escapes
//! (`0xCE 0x0B..=0x0E`, a script counter through `FUN_80034B78`) are not
//! generated: the dialog layer resolves them before layout.

use crate::common::{Rng, STACK_TOP, disc, scus, scus_cpu};
use legaia_font::Font;
use legaia_font::glyph_count::typewriter_glyph_count;
use psx_retail_exec::{A0, A1, A2, Cpu, Stop, V0};
use std::cell::RefCell;
use std::rc::Rc;

const WRITER: u32 = 0x8003_6888;
const DRAW_COUNTED: u32 = 0x8003_CC98;
const LABEL: u32 = 0x8003_CD00;
const ADD_PRIM: u32 = 0x8003_D2C4;
const SET_DRAW_MODE: u32 = 0x8005_9010;
const PICTO: u32 = 0x8002_C488;
const NUMBER: u32 = 0x8003_4B78;

const CURSOR: u32 = 0x1F80_03A0;
const OT_BASE: u32 = 0x1F80_03F4;
const PACKETS: u32 = 0x8010_0000;
const OT: u32 = 0x8018_0000;
const INK: u32 = 0x8007_B454;
const PAD: u32 = 0x8007_40E8;
const ESCAPES: u32 = 0x8007_4050;
const TEXT: u32 = 0x8014_0000;

/// One glyph sprite: pen, cell `(column, row)`, ink.
type Glyph = (i32, i32, u32, u32, u16);

struct Rig {
    cpu: Cpu,
    font: Font,
    prims: Rc<RefCell<Vec<(u32, u32)>>>,
    pictos: Rc<RefCell<Vec<(i32, i32, u32)>>>,
}

fn rig() -> Option<Rig> {
    let (mut cpu, d, scus) = (scus_cpu()?, disc()?, scus()?);
    let tim = d
        .read_prot_bytes(
            legaia_font::FONT_TIM_PROT_DAT_OFFSET,
            legaia_font::FONT_TIM_LEN,
        )
        .expect("font TIM");
    let head = d
        .read_prot_bytes(
            legaia_font::escape_icons::ICON_PROT_DAT_OFFSET,
            legaia_font::escape_icons::ICON_PROT_DAT_LEN,
        )
        .expect("escape icons");
    let font = Font::from_disc_tim_and_scus(&tim, &scus)
        .expect("font")
        .with_escape_icons_from_disc(&head, &scus);
    let prims: Rc<RefCell<Vec<(u32, u32)>>> = Rc::default();
    let p = prims.clone();
    cpu.hook(ADD_PRIM, move |r, _| {
        p.borrow_mut().push((r.r[A0], r.r[A1]))
    });
    // `SetDrawMode` fills a packet the test does not read; mark it so a
    // stale sprite under it is not taken for one.
    cpu.hook(SET_DRAW_MODE, |r, m| m.wr32(r.r[A0] + 4, 0xE100_0000));
    let pictos: Rc<RefCell<Vec<(i32, i32, u32)>>> = Rc::default();
    let p = pictos.clone();
    cpu.hook(PICTO, move |r, _| {
        p.borrow_mut()
            .push((r.r[A0] as i32, r.r[A1] as i32, r.r[A2]))
    });
    cpu.hook(NUMBER, |_, _| panic!("no numeric escape is generated"));
    // BIOS A(0x2B) `memset`.
    cpu.hook(0x8005_6788, |r, m| {
        for i in 0..r.r[A2] {
            m.wr8(r.r[A0] + i, r.r[A1] as u8);
        }
    });
    Some(Rig {
        cpu,
        font,
        prims,
        pictos,
    })
}

impl Rig {
    fn reset(&mut self) {
        self.cpu.mem.wr32(CURSOR, PACKETS);
        self.cpu.mem.wr32(OT_BASE, OT);
        self.prims.borrow_mut().clear();
        self.pictos.borrow_mut().clear();
    }

    /// The glyph sprites linked since [`Rig::reset`], in order.
    fn glyphs(&mut self) -> Vec<Glyph> {
        let prims = self.prims.borrow().clone();
        let mut out = Vec::new();
        for (ot, p) in prims {
            assert_eq!(ot, OT + 4, "every packet links into slot one");
            if self.cpu.mem.rd8(p + 7) != 0x64 {
                continue;
            }
            assert_eq!(self.cpu.mem.rd32(p + 4), 0x6480_8080, "a neutral SPRT");
            assert_eq!(self.cpu.mem.rd8(p + 3), 4, "four words");
            assert_eq!(
                (self.cpu.mem.rd16(p + 0x10), self.cpu.mem.rd16(p + 0x12)),
                (14, 15),
                "the glyph rect"
            );
            let (u, v) = (self.cpu.mem.rd8(p + 0xC), self.cpu.mem.rd8(p + 0xD));
            assert_eq!((u % 16, v % 16), (0, 0), "a cell origin");
            out.push((
                i32::from(self.cpu.mem.rd16(p + 8) as i16),
                i32::from(self.cpu.mem.rd16(p + 0xA) as i16),
                u32::from(u) / 16,
                u32::from(v) / 16,
                self.cpu.mem.rd16(p + 0xE).wrapping_sub(0x7F86),
            ));
        }
        out
    }
}

/// A generated line: glyphs, accent cells, breaks, colour pairs, the author
/// aliases, and sprite escapes the font carries a cell for.
fn gen_text(rng: &mut Rng, sprites: &[u8], aliases: bool) -> Vec<u8> {
    let mut s = Vec::new();
    for _ in 0..1 + rng.below(28) {
        let pick = match rng.below(18) {
            1 | 3 if !aliases => 8,
            n => n,
        };
        match pick {
            0 => s.push(0x7C),
            1 => s.extend([
                0x5E,
                0x2D + sprites[rng.below(sprites.len() as u32) as usize],
            ]),
            2 => s.extend([0xCE, sprites[rng.below(sprites.len() as u32) as usize]]),
            3 => s.extend([0xFF, rng.below(10) as u8]),
            4 => s.extend([0xCF, rng.below(10) as u8]),
            5 => s.push(0x80 + rng.below(0x40) as u8),
            6 | 7 => s.push(0x20),
            _ => s.push(match 0x21 + rng.below(0x5B) as u8 {
                0x5E => 0x5F,
                b => b,
            }),
        }
    }
    // The renderer draws nothing for a string that opens below `0x20`.
    if s[0] == 0x20 && rng.below(2) == 0 {
        s[0] = b'A';
    }
    s
}

/// What the port lays out for `text` at `(x, y)`: the glyph sprites retail
/// would draw (spaces dropped) with the ink each is drawn in, the sprite
/// escapes, and the glyph count the renderer returns.
#[allow(clippy::type_complexity)]
fn port_line(
    font: &Font,
    text: &[u8],
    pad: u32,
    (x, y): (i32, i32),
    ink0: u16,
) -> (Vec<Glyph>, Vec<(i32, i32)>, u32) {
    let (expanded, unresolved) =
        legaia_font::measure::expand_text(text, &legaia_font::MeasureOptions::default(), true);
    assert!(unresolved.is_empty());
    let layout = font.layout_padded(&expanded, pad);
    // The ink each laid glyph is drawn in: the last colour operand before it.
    let mut inks = Vec::new();
    let (mut ink, mut i) = (ink0, 0);
    while i < expanded.len() {
        match expanded[i] {
            0xCF => {
                ink = u16::from(expanded[i + 1]);
                i += 2;
            }
            0xCE => {
                inks.push(ink);
                i += 2;
            }
            0x7C => i += 1,
            _ => {
                inks.push(ink);
                i += 1;
            }
        }
    }
    assert_eq!(inks.len(), layout.glyphs.len(), "one ink a laid glyph");
    let (mut glyphs, mut escapes) = (Vec::new(), Vec::new());
    for (g, ink) in layout.glyphs.iter().zip(inks) {
        if g.byte == legaia_font::ESCAPE_GLYPH_BYTE {
            escapes.push((x + g.dst_x, y + g.dst_y));
        } else if g.byte != 0x20 {
            glyphs.push((
                x + g.dst_x,
                y + g.dst_y,
                g.atlas_x / 14,
                g.atlas_y / 15,
                ink,
            ));
        }
    }
    let breaks = expanded.iter().filter(|&&b| b == 0x7C).count();
    // A colour operand of `0x7C` is not a break; none is generated.
    (glyphs, escapes, (layout.glyphs.len() + breaks) as u32)
}

fn sprite_ops(rig: &mut Rig) -> Vec<u8> {
    let ops: Vec<u8> = (0..0x26u8)
        .filter(|&op| {
            rig.cpu.mem.rd16(ESCAPES + u32::from(op) * 4) != 0 && rig.font.escape_cell(op).is_some()
        })
        .collect();
    assert!(ops.len() > 20, "{} sprite escapes", ops.len());
    // The font's cells sit and advance as the table says.
    for &op in &ops {
        let e = ESCAPES + u32::from(op) * 4;
        let cell = rig.font.escape_cell(op).unwrap();
        assert_eq!(
            (u32::from(cell.advance), i32::from(cell.y_offset)),
            (
                u32::from(rig.cpu.mem.rd8(e + 2)),
                i32::from(rig.cpu.mem.rd8(e + 3) as i8)
            ),
            "escape {op:#x}"
        );
    }
    ops
}

#[test]
fn the_line_renderer_draws_the_glyphs_the_layout_places() {
    differential!(scus(WRITER));
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let ops = sprite_ops(&mut rig);
    let mut rng = Rng(0x5752_4954);
    let (mut broken, mut escaped, mut inked, mut blank, mut refused) = (0, 0, 0, 0, 0);
    for round in 0..12_000 {
        let mut text = gen_text(&mut rng, &ops, true);
        // A string that opens below `0x20` (an empty row's `NUL`, a stray
        // control byte) is refused whole.
        if rng.below(16) == 0 {
            text.insert(0, rng.below(0x20) as u8);
        }
        let pad = rng.below(2);
        let (x, y) = (rng.below(300) as i32 - 20, rng.below(220) as i32 - 10);
        let ink0 = rng.below(10) as u16;
        let mut z = text.clone();
        z.extend([0u8; 4]);
        rig.cpu.mem.load(TEXT, &z);
        rig.cpu.mem.wr32(PAD, pad);
        rig.cpu.mem.wr32(INK, u32::from(ink0));
        rig.reset();
        rig.cpu.mem.wr32(STACK_TOP + 0x10, y as u32);
        assert_eq!(
            rig.cpu.call(WRITER, &[TEXT, 0, 0, x as u32]),
            Stop::Returned,
            "round {round}"
        );
        let count = rig.cpu.regs.r[V0];
        let what = format!("round {round}: {text:02x?} pad {pad} at ({x}, {y})");
        let got = rig.glyphs();
        if text[0] < 0x20 {
            // The early return skips the pad's clear (`0x800368D0` jumps
            // past the `sw zero,0x40e8` at `0x80036C18`).
            assert_eq!(rig.cpu.mem.rd32(PAD), pad, "{what}: the pad is kept");
            assert!(got.is_empty() && count == 0, "{what}");
            let port = rig.font.layout_padded(&text, pad);
            assert!(port.glyphs.is_empty(), "{what}: port {:?}", port.glyphs);
            refused += 1;
            continue;
        }
        let (glyphs, escapes, laid) = port_line(&rig.font, &text, pad, (x, y), ink0);
        assert_eq!(rig.cpu.mem.rd32(PAD), 0, "{what}: the pad is spent");
        assert_eq!(got, glyphs, "{what}: glyph sprites");
        let pictos = rig.pictos.borrow().clone();
        let seats: Vec<(i32, i32)> = pictos.iter().map(|p| (p.0, p.1)).collect();
        assert_eq!(seats, escapes, "{what}: sprite escapes");
        assert_eq!(count, laid, "{what}: the count returned");
        broken += u32::from(text.contains(&0x7C));
        escaped += u32::from(!pictos.is_empty());
        inked += u32::from(glyphs.iter().any(|g| g.4 != ink0));
        blank += u32::from(text.contains(&0x20));
    }
    assert!(
        broken > 3000 && escaped > 3000 && inked > 3000 && blank > 3000 && refused > 300,
        "{broken} {escaped} {inked} {blank} {refused}"
    );
}

/// `FUN_8003CC98` draws one string and returns its typewriter count;
/// `FUN_8003CD00` draws a label, whose `|` lines the renderer itself steps
/// `0x0E` apart (`0x80036934`) - the wrapper's own `0x0D` step
/// (`0x8003CD84`) is for a string resumed past a control lead, which a label
/// is not.
#[test]
fn the_two_string_wrappers_draw_and_count_as_retail_does() {
    differential!(scus(DRAW_COUNTED), scus(LABEL));
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let ops = sprite_ops(&mut rig);
    let mut rng = Rng(0x4C41_424C);
    let mut multi = 0;
    for round in 0..6_000 {
        // No author alias: the count's pre-walk reads those as they lie.
        let mut text = gen_text(&mut rng, &ops, false);
        if text[0] < 0x21 || text[0] & 0xF0 == 0xC0 {
            text.insert(0, b'B');
        }
        let (x, y) = (rng.below(300) as i32, rng.below(200) as i32);
        let ink0 = rng.below(10) as u16;
        let mut z = text.clone();
        z.extend([0u8; 8]);
        let what = format!("round {round}: {text:02x?} at ({x}, {y})");

        rig.cpu.mem.load(TEXT, &z);
        rig.cpu.mem.wr32(PAD, 0);
        rig.cpu.mem.wr32(INK, u32::from(ink0));
        rig.reset();
        rig.cpu.mem.wr32(STACK_TOP + 0x10, y as u32);
        assert_eq!(
            rig.cpu.call(DRAW_COUNTED, &[TEXT, 0, 0, x as u32]),
            Stop::Returned
        );
        let (glyphs, _, _) = port_line(&rig.font, &text, 0, (x, y), ink0);
        assert_eq!(
            rig.cpu.regs.r[V0],
            typewriter_glyph_count(&z, None).count,
            "{what}: the count"
        );
        assert_eq!(rig.glyphs(), glyphs, "{what}: the counted draw");

        // The label painter: every `|` line one pitch down, in one ink run.
        let plain: Vec<u8> = {
            let mut p = Vec::new();
            let mut i = 0;
            while i < text.len() {
                match text[i] {
                    0xCF | 0xCE => i += 2,
                    b => {
                        p.push(b);
                        i += 1;
                    }
                }
            }
            p
        };
        let port = legaia_engine_ui::label_lines_draws(&rig.font, &plain, (x, y), [1.0; 4]);
        let want: Vec<(i32, i32, u32, u32)> = port
            .iter()
            // A space's blank cell is laid, not drawn.
            .filter(|d| (d.src.0, d.src.1) != (0, 0))
            .map(|d| (d.dst.0, d.dst.1, d.src.0 / 14, d.src.1 / 15))
            .collect();
        let (lines, _, laid) = port_line(&rig.font, &plain, 0, (x, y), ink0);
        let lines: Vec<(i32, i32, u32, u32)> = lines.iter().map(|g| (g.0, g.1, g.2, g.3)).collect();
        assert_eq!(want, lines, "{what}: the label painter against the layout");
        rig.cpu.mem.load(TEXT, &{
            let mut z = plain.clone();
            z.extend([0u8; 8]);
            z
        });
        rig.reset();
        assert_eq!(
            rig.cpu.call(LABEL, &[TEXT, x as u32, y as u32]),
            Stop::Returned
        );
        let got: Vec<(i32, i32, u32, u32)> =
            rig.glyphs().iter().map(|g| (g.0, g.1, g.2, g.3)).collect();
        assert_eq!(got, want, "{what}: the label");
        assert_eq!(rig.cpu.regs.r[V0], laid, "{what}: the label's count");
        multi += u32::from(plain.contains(&0x7C));
    }
    assert!(multi > 1500, "{multi}");
    // An empty label: the count's zero ends the walk before a draw
    // (`beqz v0` at `0x8003CD30`).
    rig.cpu.mem.load(TEXT, &[0u8; 8]);
    rig.reset();
    assert_eq!(rig.cpu.call(LABEL, &[TEXT, 40, 60]), Stop::Returned);
    assert_eq!(
        (rig.glyphs().len(), rig.cpu.regs.r[V0]),
        (
            legaia_engine_ui::label_lines_draws(&rig.font, &[], (40, 60), [1.0; 4]).len(),
            port_line(&rig.font, &[], 0, (40, 60), 0).2
        ),
        "the empty label"
    );
    // A label opening on a byte below `0x20`: the count `FUN_80036044`
    // answers `0` below `0x1F` (`0x8003CD30` leaves before a draw), and the
    // line renderer draws nothing for a `0x1F` lead, which the painter then
    // walks past by its count, one `0x0D` pitch down
    // (`0x8003CD60..0x8003CD84`). A colour pair counts nothing, so past one
    // the walk lands inside the segment and draws its tail.
    let (mut led, mut rewalked) = (0u32, 0u32);
    for round in 0..3_000 {
        let lead = [0x1Fu8, 0x1F, 0x1F, 0x1E, 0x00, 0x0A][rng.below(6) as usize];
        let mut text = vec![lead];
        for _ in 0..rng.below(4) {
            text.extend([0xCF, rng.below(10) as u8]);
        }
        text.extend((0..1 + rng.below(12)).map(|_| b"Ab7| Q"[rng.below(6) as usize]));
        if rng.below(3) == 0 {
            // A second segment past the first one's terminator.
            text.push(0);
            text.push([0x1F, b'K'][rng.below(2) as usize]);
            text.extend((0..rng.below(6)).map(|_| b"x|Z"[rng.below(3) as usize]));
        }
        let (x, y) = (rng.below(300) as i32, rng.below(200) as i32);
        let what = format!("led round {round}: {text:02x?} at ({x}, {y})");
        rig.cpu.mem.load(TEXT, &{
            let mut z = text.clone();
            z.extend([0u8; 8]);
            z
        });
        rig.reset();
        assert_eq!(
            rig.cpu.call(LABEL, &[TEXT, x as u32, y as u32]),
            Stop::Returned
        );
        let got: Vec<(i32, i32, u32, u32)> =
            rig.glyphs().iter().map(|g| (g.0, g.1, g.2, g.3)).collect();
        let want: Vec<(i32, i32, u32, u32)> =
            legaia_engine_ui::label_lines_draws(&rig.font, &text, (x, y), [1.0; 4])
                .iter()
                .filter(|d| (d.src.0, d.src.1) != (0, 0))
                .map(|d| (d.dst.0, d.dst.1, d.src.0 / 14, d.src.1 / 15))
                .collect();
        assert_eq!(got, want, "{what}");
        led += u32::from(lead == 0x1F);
        rewalked += u32::from(!got.is_empty());
    }
    assert!(led > 1000 && rewalked > 300, "{led} {rewalked}");
}

const SEPARATOR: u32 = 0x8003_C1F8;

/// The separator glyph `FUN_8003C1F8(glyph, x, y)`, run live: one 8x12
/// `SPRT` at the pen off the menu-glyph page, its CLUT the staged ink's.
/// Held to the rect the atlas build cuts each separator cell from
/// (`separator_glyph_page_rect`) and to the seat and size the painters'
/// separator draw gives a cell of that id.
#[test]
fn the_separator_glyph_is_the_cell_the_atlas_cuts() {
    differential!(scus(SEPARATOR));
    use legaia_engine_menus::save_menu_atlas::{SEPARATOR_GLYPHS, separator_glyph_page_rect};
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // A font carrying a cell for every separator under every ink, as the
    // menu atlas build hands it over.
    let mut cells = Vec::new();
    for staging in 0..10u8 {
        for g in 0..SEPARATOR_GLYPHS as u16 {
            cells.push(legaia_font::SpriteCellSrc {
                id: legaia_font::sprite_cell_ids::ink_separator(staging, g),
                w: 8,
                h: 12,
                rgba: vec![0xFF; 8 * 12 * 4],
            });
        }
    }
    let font = rig.font.clone().with_sprite_cells(&cells);
    let mut rng = Rng(0x5345_5041);
    for round in 0..6_000 {
        let glyph = rng.below(SEPARATOR_GLYPHS);
        let (x, y) = (rng.below(340) as i32 - 10, rng.below(250) as i32 - 5);
        let ink = rng.below(10);
        rig.cpu.mem.wr32(INK, ink);
        rig.reset();
        assert_eq!(
            rig.cpu.call(SEPARATOR, &[glyph, x as u32, y as u32]),
            Stop::Returned
        );
        let what = format!("round {round}: glyph {glyph} ink {ink} at ({x}, {y})");
        let prims = rig.prims.borrow().clone();
        assert_eq!(prims.len(), 2, "{what}: the sprite and its draw mode");
        assert!(prims.iter().all(|p| p.0 == OT + 4), "{what}: slot one");
        let p = prims[0].1;
        assert_eq!(
            rig.cpu.mem.rd32(p + 4),
            0x6480_8080,
            "{what}: a neutral SPRT"
        );
        let rect = (
            u32::from(rig.cpu.mem.rd8(p + 0xC)),
            u32::from(rig.cpu.mem.rd8(p + 0xD)),
            u32::from(rig.cpu.mem.rd16(p + 0x10)),
            u32::from(rig.cpu.mem.rd16(p + 0x12)),
        );
        assert_eq!(
            rect,
            separator_glyph_page_rect(glyph),
            "{what}: the page rect"
        );
        assert_eq!(
            u32::from(rig.cpu.mem.rd16(p + 0xE)),
            0x7F86 + ink,
            "{what}: the ink's CLUT"
        );
        // The painters' separator draw: the cell of this id and ink, at
        // the pen, in the cell's own size.
        let (cell, _) = legaia_engine_ui::menu_numeral_cell(
            &font,
            true,
            glyph as u16,
            legaia_engine_ui::menu_ink_color(ink as u8),
        )
        .expect("a separator cell");
        assert_eq!(
            (
                i32::from(rig.cpu.mem.rd16(p + 8) as i16),
                i32::from(rig.cpu.mem.rd16(p + 0xA) as i16),
                rect.2,
                rect.3
            ),
            (x, y, cell.w, cell.h),
            "{what}: seat and size"
        );
    }
}

const ARROW: u32 = 0x8003_C310;
const PICTOGRAM: u32 = 0x8002_C488;

/// One linked `SPRT` read back: `(code, x, y, (u, v, w, h), clut word)`.
type Sprt = (u8, i32, i32, (u32, u32, u32, u32), u16);

fn sprt(rig: &mut Rig, p: u32) -> Sprt {
    let m = &mut rig.cpu.mem;
    (
        m.rd8(p + 7),
        i32::from(m.rd16(p + 8) as i16),
        i32::from(m.rd16(p + 0xA) as i16),
        (
            u32::from(m.rd8(p + 0xC)),
            u32::from(m.rd8(p + 0xD)),
            u32::from(m.rd16(p + 0x10)),
            u32::from(m.rd16(p + 0x12)),
        ),
        m.rd16(p + 0xE),
    )
}

/// The command arrow `FUN_8003C310(dir, x, y)`, run live: one 12x12 `SPRT`
/// at the pen off the menu-glyph page, under the staged ink's CLUT. Held to
/// the rect the atlas build cuts each arrow from (`command_arrow_page_rect`).
#[test]
fn the_command_arrow_is_the_cell_the_atlas_cuts() {
    differential!(scus(ARROW));
    use legaia_engine_menus::save_menu_atlas::command_arrow_page_rect;
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let mut rng = Rng(0x4152_524F);
    for round in 0..4_000 {
        let dir = rng.below(4);
        let (x, y) = (rng.below(340) as i32 - 10, rng.below(250) as i32 - 5);
        let ink = rng.below(10);
        rig.cpu.mem.wr32(INK, ink);
        rig.reset();
        assert_eq!(
            rig.cpu.call(ARROW, &[dir, x as u32, y as u32]),
            Stop::Returned
        );
        let what = format!("round {round}: dir {dir} ink {ink} at ({x}, {y})");
        let prims = rig.prims.borrow().clone();
        assert_eq!(prims.len(), 2, "{what}: the sprite and its draw mode");
        assert!(prims.iter().all(|p| p.0 == OT + 4), "{what}: slot one");
        let got = sprt(&mut rig, prims[0].1);
        assert_eq!(
            got,
            (
                0x64,
                x,
                y,
                command_arrow_page_rect(dir),
                0x7F86 + ink as u16
            ),
            "{what}"
        );
    }
}

/// The pictogram emitter `FUN_8002C488(x, y, code)`, run live over every
/// code the menus bake: its record arm links one `SPRT` at the pen, on the
/// system-UI page, under the CLUT the record's palette byte names
/// (`0x7FC0 + row` for a row below `0x40`). Held to `menu_pictogram`.
#[test]
fn the_baked_pictograms_are_the_cells_retail_draws() {
    differential!(scus(PICTOGRAM));
    use legaia_engine_menus::save_menu_atlas::{MENU_PICTOGRAMS, menu_pictogram};
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // The rig stands this routine in for the line renderer's escapes; here
    // it runs.
    rig.cpu.unhook(PICTOGRAM);
    // `SetDrawMode(p, 0, 0, tpage, 0)`: keep the page it is handed.
    rig.cpu.unhook(SET_DRAW_MODE);
    rig.cpu.hook(SET_DRAW_MODE, |r, m| {
        m.wr32(r.r[A0] + 4, 0xE100_0000 | r.r[psx_retail_exec::A3])
    });
    let mut rng = Rng(0x5049_4354);
    let mut modes = Vec::new();
    for round in 0..2_000 {
        let &(_, code) = &MENU_PICTOGRAMS[rng.below(MENU_PICTOGRAMS.len() as u32) as usize];
        let (x, y) = (rng.below(340) as i32 - 10, rng.below(250) as i32 - 5);
        rig.reset();
        assert_eq!(
            rig.cpu
                .call(PICTOGRAM, &[x as u32, y as u32, u32::from(code)]),
            Stop::Returned
        );
        let what = format!("round {round}: code {code:#x} at ({x}, {y})");
        let prims = rig.prims.borrow().clone();
        assert_eq!(prims.len(), 2, "{what}: the sprite and its draw mode");
        let p = menu_pictogram(code).expect("a baked code");
        let got = sprt(&mut rig, prims[0].1);
        assert_eq!(
            got,
            (0x64, x, y, p.rect, 0x7FC0 + u16::from(p.clut_row)),
            "{what}"
        );
        modes.push(rig.cpu.mem.rd32(prims[1].1 + 4));
    }
    // Every pictogram samples the system-UI page (tpage `0x1E`).
    assert!(
        modes.iter().all(|&m| m & 0x1F == 0x1E),
        "{:x?}",
        &modes[..4]
    );
}

/// The emitter's block-CLUT bit over the plain element badges (records
/// `0x8B..=0x92`, palette byte `0x40 + i`): the `SPRT` samples the badge's
/// rect and draws under the CLUT four-wide rows from VRAM `(896, 498)` hold
/// (`0x8002C5E0..0x8002C604`). Held to `element_badge_record`, which the menu
/// atlas bakes the badges from.
#[test]
fn an_element_badge_takes_its_clut_from_the_block() {
    differential!(scus(PICTOGRAM));
    use legaia_engine_menus::save_menu_atlas::element_badge_record;
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    rig.cpu.unhook(PICTOGRAM);
    let mut rng = Rng(0x4241_4447);
    for round in 0..400 {
        let i = rng.below(8) as usize;
        let (x, y) = (rng.below(340) as i32 - 10, rng.below(250) as i32 - 5);
        rig.reset();
        assert_eq!(
            rig.cpu
                .call(PICTOGRAM, &[x as u32, y as u32, 0x8B + i as u32]),
            Stop::Returned
        );
        let prims = rig.prims.borrow().clone();
        let (rect, (clut_x, clut_y)) = element_badge_record(i).expect("a badge");
        let got = sprt(&mut rig, prims[0].1);
        assert_eq!(
            got,
            (0x64, x, y, rect, (clut_y << 6) | (clut_x >> 4)),
            "round {round}: badge {i} at ({x}, {y})"
        );
    }
}

/// The numeric `0xCE` escape (`0x0B..=0x0E`, string id `0`) through the line
/// renderer at the dialog pad: retail reads the script counter
/// `0x801C6460[y_offset]` with `lh`, hands it to the numeral writer
/// `FUN_80034B78(value, 0, x, y)` at the pen (hooked and logged) and steps the
/// pen 8 px a digit off its threshold ladder (`0x80036A9C..0x80036B10`). The
/// port resolves the escape to the page's numeral pairs
/// (`legaia_font::numeral_escape_run` over `script_counter_digits`) and the
/// pager row draw (`engine-ui::dialog_row_draws_into`) lays the text and the
/// numeral cells. Every glyph sprite retail links and every numeral cell the
/// writer would place (`decimal_field_cells(value, 0)`) is a draw of the port
/// at the same pen, and nothing else is.
#[test]
fn a_numeric_escape_draws_the_counter_where_retail_draws_it() {
    differential!(scus(WRITER));
    use legaia_engine_dialog::dialog::script_counter_digits;
    use legaia_engine_ui::dialog_row_draws_into;
    use legaia_engine_ui::menu::decimal_field::decimal_field_cells;
    const COUNTERS: u32 = 0x801C_6460;
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let numbers = Rc::new(RefCell::new(Vec::<(i32, u32, i32, i32)>::new()));
    let n = numbers.clone();
    rig.cpu.hook(NUMBER, move |r, _| {
        n.borrow_mut().push((
            r.r[A0] as i32,
            r.r[A1],
            r.r[psx_retail_exec::A2] as i32,
            r.r[psx_retail_exec::A3] as i32,
        ))
    });
    let mut rng = Rng(0x4E55_4D42);
    let mut wide = 0;
    for round in 0..4000 {
        let slots: Vec<i16> = (0..4)
            .map(|_| match rng.below(4) {
                0 => rng.below(10) as i16,
                1 => -(rng.below(200) as i16),
                2 => rng.below(0x8000) as i16,
                _ => rng.below(1000) as i16,
            })
            .collect();
        for (k, &v) in slots.iter().enumerate() {
            rig.cpu.mem.wr16(COUNTERS + 2 * k as u32, v as u16);
        }
        let mut text = Vec::new();
        let mut page = Vec::new();
        for _ in 0..1 + rng.below(8) {
            match rng.below(5) {
                0 => {
                    let op = 0x0B + rng.below(4) as u8;
                    // The table's `+3` byte is the counter slot.
                    let slot = rig.cpu.mem.rd8(ESCAPES + u32::from(op) * 4 + 3) as usize;
                    text.extend([0xCE, op]);
                    page.extend(legaia_font::numeral_escape_run(&script_counter_digits(
                        slots[slot],
                    )));
                }
                1 => {
                    let ink = rng.below(10) as u8;
                    text.extend([0xCF, ink]);
                    page.extend([0xCF, ink]);
                }
                _ => {
                    let b = 0x21 + rng.below(0x5B) as u8;
                    let b = if b == 0x5E || b == 0x7C { b'A' } else { b };
                    text.push(b);
                    page.push(b);
                }
            }
        }
        if text[0] < 0x21 {
            text.insert(0, b'B');
            page.insert(0, b'B');
        }
        let (x, y) = (rng.below(200) as i32, rng.below(200) as i32);
        let mut z = text.clone();
        z.extend([0u8; 4]);
        rig.cpu.mem.load(TEXT, &z);
        rig.cpu.mem.wr32(PAD, 1);
        rig.cpu.mem.wr32(INK, 7);
        rig.reset();
        numbers.borrow_mut().clear();
        rig.cpu.mem.wr32(STACK_TOP + 0x10, y as u32);
        assert_eq!(
            rig.cpu.call(WRITER, &[TEXT, 0, 0, x as u32]),
            Stop::Returned,
            "round {round}"
        );
        let what = format!("round {round}: {text:02x?} slots {slots:?} at ({x}, {y})");
        let mut want: Vec<(i32, i32)> = rig.glyphs().iter().map(|g| (g.0, g.1)).collect();
        for &(value, digits, nx, ny) in numbers.borrow().iter() {
            assert_eq!(digits, 0, "{what}: no field");
            assert!(slots.contains(&(value as i16)), "{what}: {value}");
            let cells = decimal_field_cells(value, 0, false);
            wide += u32::from(cells.len() > 1);
            want.extend(cells.iter().map(|&(dx, _)| (nx + dx, ny)));
        }
        let mut ink = 7;
        let mut draws = Vec::new();
        dialog_row_draws_into(&rig.font, &page, (x, y), &mut ink, &mut draws);
        let mut got: Vec<(i32, i32)> = draws.iter().map(|d| (d.dst.0, d.dst.1)).collect();
        want.sort_unstable();
        got.sort_unstable();
        assert_eq!(got, want, "{what}");
    }
    assert!(wide > 1000, "{wide}");
}

/// The renderer's unit cap, its third argument: the field pager hands the
/// row it is typing with the reveal counter there (`0x801D9720..0x801D9758`,
/// skipped while the counter is zero), and the loop stops once the units
/// walked reach it (`0x80036908..0x80036910`) - one per glyph, space, `|`
/// and `0xCE` pair, none for a `0xCF` pair. The port's panel keeps, for each
/// glyph of the row, the units before it, and shows a glyph while that is
/// below the counter (`OwnedDialogPanel`'s page). One generated row a round,
/// typed call by call at every frame step: each call's page laid out at the
/// dialog pad is the sprites, the escape seats and the count retail's capped
/// draw makes.
#[test]
fn a_typing_row_shows_the_units_the_capped_draw_reaches() {
    differential!(scus(WRITER));
    use legaia_engine_dialog::dialog::OwnedDialogPanel;
    let Some(mut rig) = rig() else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    let ops = sprite_ops(&mut rig);
    let mut rng = Rng(0x4341_5021);
    let (mut capped, mut whole, mut paired, mut cut_at_pair) = (0u32, 0u32, 0u32, 0u32);
    for round in 0..1500 {
        let mut row = Vec::new();
        for _ in 0..1 + rng.below(36) {
            match rng.below(12) {
                0 => row.extend([0xCF, rng.below(10) as u8]),
                1 => row.extend([0xCE, ops[rng.below(ops.len() as u32) as usize]]),
                2 | 3 => row.push(0x20),
                _ => row.push(match 0x21 + rng.below(0x5B) as u8 {
                    0x5E | 0x7C => b'A',
                    b => b,
                }),
            }
        }
        if row[0] == 0x20 {
            row[0] = b'A';
        }
        let mut text = vec![0x1F];
        text.extend(&row);
        text.extend([0, 0x25, 0]);
        let dt = [1u8, 2, 2, 3, 5][rng.below(5) as usize];
        let (x, y) = (rng.below(200) as i32, rng.below(200) as i32);
        let mut z = row.clone();
        z.extend([0u8; 4]);
        rig.cpu.mem.load(TEXT, &z);
        let mut port = OwnedDialogPanel::at_segment(std::sync::Arc::new(text.clone()), 0);
        let mut seen = std::collections::BTreeSet::new();
        for call in 0..400 {
            port.tick_at(dt);
            let Some((_, units)) = port.window().and_then(|w| w.typing_row()) else {
                if seen.is_empty() {
                    continue;
                }
                break;
            };
            // The pager draws no typing row under a zero counter
            // (`beq a2,zero` at `0x801D9728`).
            if units == 0 || !seen.insert(units) {
                continue;
            }
            rig.cpu.mem.wr32(PAD, 1);
            rig.cpu.mem.wr32(INK, 7);
            rig.reset();
            rig.cpu.mem.wr32(STACK_TOP + 0x10, y as u32);
            assert_eq!(
                rig.cpu.call(WRITER, &[TEXT, 0, units, x as u32]),
                Stop::Returned
            );
            let count = rig.cpu.regs.r[V0];
            let what = format!("round {round} call {call}: {row:02x?} cap {units} dt {dt}");
            let page = port.page_bytes();
            let (glyphs, escapes, laid) = port_line(&rig.font, &page, 1, (x, y), 7);
            assert_eq!(rig.glyphs(), glyphs, "{what}: glyph sprites");
            let seats: Vec<(i32, i32)> = rig.pictos.borrow().iter().map(|p| (p.0, p.1)).collect();
            assert_eq!(seats, escapes, "{what}: sprite escapes");
            assert_eq!(count, laid, "{what}: the units drawn");
            let total = port_line(&rig.font, &row, 1, (x, y), 7).2;
            if units < total {
                capped += 1;
                assert_eq!(count, units, "{what}: the cap is reached");
                // The byte the cap stops on, by the renderer's own walk.
                let (mut i, mut n) = (0usize, 0u32);
                while n < units {
                    match row[i] {
                        0xCF => i += 2,
                        0xCE => {
                            i += 2;
                            n += 1;
                        }
                        _ => {
                            i += 1;
                            n += 1;
                        }
                    }
                }
                cut_at_pair += u32::from(matches!(row.get(i), Some(0xCE | 0xCF)));
            } else {
                whole += 1;
            }
            paired += u32::from(row.contains(&0xCE) && row.contains(&0xCF));
        }
        assert!(!seen.is_empty(), "round {round}: the row never typed");
    }
    assert!(
        capped > 5000 && whole > 500 && paired > 2000 && cut_at_pair > 500,
        "{capped} {whole} {paired} {cut_at_pair}"
    );
}
