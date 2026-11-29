//! The SCUS window emitter `FUN_8002C69C` on the two plate-run skins the
//! battle HUD frames its chips, plaques and commit log in - style `1` (the
//! blue plate) and style `2` (the carved-gold plate), kind `3` of the style
//! records at `0x800732A4` - against `legaia_ui_formats::screen_elements::
//! ScreenElement::plate_at` (the plate's outline off the pen) and
//! `legaia_engine_ui::battle_command_ui::plate_run` (its tiles): every SPRT the
//! emitter writes decoded, at random pens and content widths, the widths that
//! end on a body tile's edge and one either side of it included. Each sprite's
//! seat, size, texel corner and CLUT row is compared; the line height the
//! walk hands over (`+0x10`, `0x0C` on every plate-run record) does not size a
//! plate, so random heights go in too.

use crate::common::{Rng, scus_cpu};
use legaia_engine_ui::battle_command_ui::{CommandChipAtlas, plate_run};
use legaia_ui_formats::screen_elements::ScreenElement;
use legaia_ui_formats::title_pak::{
    OVERLAY_SYSTEM_UI_BATTLE_PLATE_CLUT_ROW, OVERLAY_SYSTEM_UI_TAB_BODY,
    OVERLAY_SYSTEM_UI_TAB_CAP_L, OVERLAY_SYSTEM_UI_TAB_CAP_R, OVERLAY_SYSTEM_UI_TAB_CLUT_ROW,
};
use psx_retail_exec::{Cpu, Stop};

const EMIT: u32 = 0x8002_C69C;
const STYLE: u32 = 0x8007_B318 + 0x14C;
const POOL_PTR: u32 = 0x1F80_03A0;
const OT_PTR: u32 = 0x1F80_03F4;
const POOL: u32 = 0x8012_0000;
const OT: u32 = 0x8014_0000;

fn packets(cpu: &mut Cpu) -> Vec<Vec<u32>> {
    let end = cpu.mem.rd32(POOL_PTR);
    let mut p = POOL;
    let mut out = Vec::new();
    while p < end {
        let n = u32::from(cpu.mem.rd8(p + 3));
        out.push((0..=n).map(|k| cpu.mem.rd32(p + 4 * k)).collect());
        p += 4 * (n + 1);
    }
    assert_eq!(p, end);
    out
}

/// `(x, y, w, h, u, v)` of one sprite.
type Tile = (i32, i32, u32, u32, u32, u32);

#[test]
fn the_battle_plates_tile_where_the_port_tiles_them() {
    differential!(scus(EMIT));
    let Some(mut cpu) = scus_cpu() else {
        return;
    };
    let gold = CommandChipAtlas {
        plate_cap_l: OVERLAY_SYSTEM_UI_TAB_CAP_L,
        plate_body: OVERLAY_SYSTEM_UI_TAB_BODY,
        plate_cap_r: OVERLAY_SYSTEM_UI_TAB_CAP_R,
        ..CommandChipAtlas::SHEET
    };
    let mut rng = Rng(0x504C_4154);
    let mut tiles = 0;
    for case in 0..4000 {
        let (style, atlas, clut_row) = if case % 2 == 0 {
            (
                1u32,
                CommandChipAtlas::SHEET,
                OVERLAY_SYSTEM_UI_BATTLE_PLATE_CLUT_ROW,
            )
        } else {
            (2, gold, OVERLAY_SYSTEM_UI_TAB_CLUT_ROW)
        };
        let pen = (rng.below(300) as i16, rng.below(220) as i16);
        // Widths on and either side of a body tile's edge, and any width a
        // measured name or label reaches. The walk never hands a zero width
        // over (`beq v0,zero` on `+0x0E` at `0x800323CC`).
        let width = match rng.below(3) {
            0 => (16 * (1 + rng.below(12)) as i16) - 1 + rng.below(3) as i16,
            _ => 1 + rng.below(288) as i16,
        };
        let height = [0x0Cu32, 0, 50, 120][rng.below(4) as usize];
        cpu.mem.wr32(POOL_PTR, POOL);
        cpu.mem.wr32(OT_PTR, OT);
        for i in 0..16 {
            cpu.mem.wr32(OT + 4 * i, 0x00FF_FFFF);
        }
        cpu.mem.wr32(STYLE, style);
        let args = [pen.0 as u32, pen.1 as u32, width as u32, height];
        assert_eq!(cpu.call(EMIT, &args), Stop::Returned, "case {case}");
        let label = format!("case {case}: style {style} pen {pen:?} width {width}");
        let mut retail: Vec<Tile> = Vec::new();
        for p in packets(&mut cpu) {
            match p[1] >> 24 {
                // A textured sprite, raw or blended: xy, uv + CLUT, size.
                0x64..=0x67 => {
                    let clut = p[3] >> 16;
                    assert_eq!(clut >> 6, 0x1FF, "{label}: the CLUT line");
                    assert_eq!(u32::from(clut_row), clut & 0x3F, "{label}: the CLUT row");
                    assert_eq!(p[1] & 0xFF_FFFF, 0x80_8080, "{label}: the modulation");
                    retail.push((
                        p[2] as i16 as i32,
                        (p[2] >> 16) as i16 as i32,
                        p[4] & 0xFFFF,
                        p[4] >> 16,
                        p[3] & 0xFF,
                        (p[3] >> 8) & 0xFF,
                    ));
                }
                // The chain's closing draw-mode word.
                0xE1 => {}
                other => panic!("{label}: packet {other:#x}"),
            }
        }
        let (px, py, pw, ph) = ScreenElement::plate_at(pen, width);
        let mut port: Vec<Tile> = plate_run(
            &atlas,
            i32::from(px),
            i32::from(py),
            i32::from(width),
            [1.0; 4],
            (0, 0),
            1,
        )
        .iter()
        .map(|s| (s.dst.0, s.dst.1, s.dst.2, s.dst.3, s.src.0, s.src.1))
        .collect();
        // The outline the tiles cover is the plate law's.
        let right = port.iter().map(|t| t.0 + t.2 as i32).max();
        assert_eq!(
            right,
            Some(i32::from(px + pw)),
            "{label}: the plate's right edge"
        );
        assert!(
            port.iter().all(|t| t.3 == ph as u32),
            "{label}: the plate's height"
        );
        retail.sort_unstable();
        port.sort_unstable();
        assert_eq!(retail, port, "{label}");
        tiles += retail.len();
    }
    assert!(tiles > 30_000, "{tiles}");
}
