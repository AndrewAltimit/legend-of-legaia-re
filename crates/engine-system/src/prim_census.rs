//! A **per-primitive census** of a battle frame, in the shape of retail's
//! ordering-table packets: one row per linked primitive with its packet kind,
//! CLUT, tpage, screen corners, colour and the table entry it would link at.
//!
//! [`draw_census`](crate::draw_census) folds a field frame into texture
//! families; a battle residual usually lives one level down, in where one
//! primitive of a family lands or which bucket it links at. This is that
//! level for every mesh draw of the frame (backdrop, ground grid, bodies,
//! ghosts, effect parts, effect-pool billboards) and every screen primitive
//! (weapon-trail bands, ribbons, the Theeder fan), written by `play-window`
//! under `LEGAIA_DIAG_BATTLE_PRIMS=<path>` and read against a state's table by
//! `scripts/ci/battle-prim-diff.py`. It is a diagnostic: nothing in the game
//! path reads it.
//!
//! A mesh's quads arrive split as `(v0, v1, v2)` + `(v1, v3, v2)` with one
//! page word (`legaia_tmd::mesh`), and such a pair is folded back into one
//! four-corner row, the packet retail links. A triangle with a corner on or
//! behind the eye is left out, as retail's near reject drops it, and so is one
//! whose winding the draw's NCLIP word culls.
//!
//! The entry is the battle leaf's: `AVSZ3` / `AVSZ4` under `ZSF = 0x555 >> 2` /
//! `0x400 >> 2` and the table's byte step put a primitive at its corners' mean
//! `SZ / 16`, each `SZ` saturated at `0`, and in the battle units the port draws
//! `SZ` is clip `w` ([`renderer-port/link-order.md`], "The battle sorts by each
//! primitive's link"). A draw a host links by another rule (the ground grid's
//! far bucket, a ghost's twenty buckets deeper, a far-corner word) carries its
//! `DRAW_ORDER_*` word in `order` and keeps the mean in `ot`, so a reader can
//! tell the two apart.
//!
//! [`renderer-port/link-order.md`]: ../../../docs/subsystems/renderer-port/link-order.md

use crate::gpu_draw_cost::{Faces, MeshStreams, drops_paired_copy, split_quad};
use std::fmt::Write as _;

/// The Gouraud tag of a TSB word (`legaia_tmd::mesh::TSB_GOURAUD_BIT`).
const TSB_GOURAUD: u16 = 0x4000;
/// The flat tag, which outranks it (`legaia_tmd::mesh::TSB_FLAT_QUAD_BIT`).
const TSB_FLAT: u16 = 0x0400;
/// The semi-transparency enable of a TSB / blend word.
const WORD_SEMI: u16 = 0x8000;

/// A primitive's table entry from its draw's depth row and its corners.
pub type EntryOf = fn([f32; 4], &[[f32; 3]]) -> u32;

/// One mesh draw as the census reads it.
#[derive(Debug, Clone, Copy)]
pub struct MeshDraw<'a> {
    /// The mesh's upload streams.
    pub streams: MeshStreams<'a>,
    /// The column-major view-projection the host hands its renderer.
    pub mvp: [f32; 16],
    /// The faces the draw's NCLIP word keeps.
    pub faces: Faces,
    /// `"tex"` (the textured pipeline) or `"color"` (the untextured one).
    pub pass: &'static str,
    /// The draw's index on its pass.
    pub draw: usize,
    /// What the host drew it as (`"stage"`, `"fx"`, `"scene"`).
    pub class: &'static str,
    /// The draw's `DRAW_ORDER_*` word, `0` when it links at its mean.
    pub order: u8,
    /// The table entry of a primitive from the depth row of `mvp` and its
    /// corners: the renderer's own arithmetic, where the host hands it over;
    /// `None` reads the entry off the corners' clip `w` ([`battle_bucket`]).
    pub entry: Option<EntryOf>,
}

/// One screen-space primitive (a quad in the display's own coordinates).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ScreenRow {
    pub xy: [(i16, i16); 4],
    pub textured: bool,
    pub clut: u16,
    pub tpage: u16,
    pub semi: bool,
    pub gouraud: bool,
    /// The first corner's colour (`0x80` neutral on a textured packet).
    pub color: [u8; 3],
    /// The bucket the primitive links at.
    pub ot: u32,
}

/// The packet kind of a polygon: `F` / `G` (flat / Gouraud), `T` when
/// textured, `3` / `4` corners, an `s` suffix when semi-transparent.
fn kind(gouraud: bool, textured: bool, quad: bool, semi: bool) -> String {
    format!(
        "{}{}{}{}",
        if gouraud { "G" } else { "F" },
        if textured { "T" } else { "" },
        if quad { "4" } else { "3" },
        if semi { "s" } else { "" }
    )
}

/// The battle table entry of a primitive whose corners stand at clip `ws`.
pub fn battle_bucket(ws: &[f32]) -> u32 {
    let sum: f32 = ws.iter().map(|w| w.max(0.0)).sum();
    (sum / ws.len().max(1) as f32 / 16.0)
        .floor()
        .clamp(0.0, 4095.0) as u32
}

struct Corner {
    xy: [f32; 2],
    w: f32,
    /// The corner in its mesh's own space, as the draw's matrix takes it.
    local: [f32; 3],
    /// The corner's texture coordinate, where the host kept them.
    uv: Option<[u8; 2]>,
    /// The corner's colour word, before any draw-time cue.
    rgb: [u8; 3],
}

/// `psx_snap_clip`'s tie bias, in stage pixels.
const PSX_SNAP_TIE_BIAS: f32 = 1.0 / 1024.0;

#[allow(clippy::too_many_arguments)]
fn push_row(
    out: &mut String,
    d: &MeshDraw<'_>,
    prim: usize,
    corners: &[Corner],
    word: [u16; 2],
    gouraud: bool,
    color: [u8; 3],
) {
    let textured = d.streams.textured;
    let semi = word[1] & WORD_SEMI != 0;
    let (clut, tpage) = if textured {
        (word[0] & 0x7FFF, word[1] & 0x01FF)
    } else {
        // An untextured packet's blend word carries the ABR in bits 5..=6.
        (0, word[1] & 0x0060)
    };
    let ws: Vec<f32> = corners.iter().map(|c| c.w).collect();
    let ot = match d.entry {
        Some(entry) => {
            let at: Vec<[f32; 3]> = corners.iter().map(|c| c.local).collect();
            entry([d.mvp[3], d.mvp[7], d.mvp[11], d.mvp[15]], &at)
        }
        None => battle_bucket(&ws),
    };
    let _ = write!(
        out,
        "{{\"src\":\"{}\",\"class\":\"{}\",\"draw\":{},\"prim\":{prim},\"kind\":\"{}\",\"clut\":{clut},\"tpage\":{tpage},\"semi\":{semi},\"color\":[{},{},{}],\"ot\":{},\"order\":{},\"xy\":[",
        d.pass,
        d.class,
        d.draw,
        kind(gouraud, textured, corners.len() == 4, semi),
        color[0],
        color[1],
        color[2],
        ot,
        d.order,
    );
    for (i, c) in corners.iter().enumerate() {
        let sep = if i == 0 { "" } else { "," };
        let _ = write!(out, "{sep}[{:.1},{:.1}]", c.xy[0], c.xy[1]);
    }
    out.push(']');
    // Each corner's clip `w`, the depth the frame's `SZ` scales from (a field
    // frame's `SZ` is six of them): a reader takes the primitive's own table
    // entry off it where the battle leaf's `ot` does not apply.
    out.push_str(",\"w\":[");
    for (i, w) in ws.iter().enumerate() {
        let _ = write!(out, "{}{w:.2}", if i == 0 { "" } else { "," });
    }
    out.push(']');
    // The corners in the mesh's own space: with the draw's registers
    // (`LEGAIA_DIAG_GTE_DRAWS`) a reader runs the GTE's integer product over
    // them and takes each corner's `SZ` and the primitive's field entry.
    out.push_str(",\"local\":[");
    for (i, c) in corners.iter().enumerate() {
        let [x, y, z] = c.local;
        let _ = write!(out, "{}[{x},{y},{z}]", if i == 0 { "" } else { "," });
    }
    out.push(']');
    // The corners as the PSX vertex snap draws them: each truncated onto the
    // stage's whole pixels a 1024th of a pixel past the exact position
    // (`psx_snap_clip`'s `PSX_SNAP_TIE_BIAS`), the integer `SX` / `SY` a
    // state's table carries.
    out.push_str(",\"sxy\":[");
    for (i, c) in corners.iter().enumerate() {
        let snap = |v: f32| (v + PSX_SNAP_TIE_BIAS).floor() as i32;
        let _ = write!(
            out,
            "{}[{},{}]",
            if i == 0 { "" } else { "," },
            snap(c.xy[0]),
            snap(c.xy[1])
        );
    }
    out.push(']');
    // The corners' texture coordinates, beside the packet's own in a state's
    // table (`ot-soft`'s `.pk`), where the host kept them.
    if textured && corners.iter().all(|c| c.uv.is_some()) {
        out.push_str(",\"uv\":[");
        for (i, c) in corners.iter().enumerate() {
            let [u, v] = c.uv.unwrap_or_default();
            let _ = write!(out, "{}[{u},{v}]", if i == 0 { "" } else { "," });
        }
        out.push(']');
    }
    // Each corner's colour word (a Gouraud packet's corners differ).
    out.push_str(",\"rgb\":[");
    for (i, c) in corners.iter().enumerate() {
        let [r, g, b] = c.rgb;
        let _ = write!(out, "{}[{r},{g},{b}]", if i == 0 { "" } else { "," });
    }
    out.push(']');
    out.push_str("}\n");
}

/// Every primitive of `draws` on a `width x height` stage, then every screen
/// primitive, one JSON line each.
pub fn prims_jsonl<'a>(
    draws: impl IntoIterator<Item = MeshDraw<'a>>,
    screen: &[ScreenRow],
    width: f32,
    height: f32,
) -> String {
    let mut out = String::new();
    for d in draws {
        let m = d.mvp;
        let s = d.streams;
        let project = |i: u32| -> Option<Corner> {
            let p = *s.positions.get(i as usize)?;
            let x = m[0] * p[0] + m[4] * p[1] + m[8] * p[2] + m[12];
            let y = m[1] * p[0] + m[5] * p[1] + m[9] * p[2] + m[13];
            let w = m[3] * p[0] + m[7] * p[1] + m[11] * p[2] + m[15];
            if w <= 1e-6 {
                return None;
            }
            Some(Corner {
                xy: [(x / w * 0.5 + 0.5) * width, (0.5 - y / w * 0.5) * height],
                w,
                local: p,
                uv: s.uvs.get(i as usize).copied(),
                rgb: s.colors.get(i as usize).copied().unwrap_or([0x80; 3]),
            })
        };
        let kept = |c: &[Corner], word: [u16; 2]| {
            let (a, b, e) = (c[0].xy, c[1].xy, c[2].xy);
            // Screen `y` runs down, so NDC's counter-clockwise is a negative
            // screen cross.
            let cross = (b[0] - a[0]) * (e[1] - a[1]) - (e[0] - a[0]) * (b[1] - a[1]);
            if drops_paired_copy(s.textured, word[0], cross < 0.0) {
                return false;
            }
            match d.faces {
                Faces::Both => true,
                Faces::Ccw => cross < 0.0,
                Faces::Cw => cross > 0.0,
            }
        };
        let tris = s.indices.as_chunks::<3>().0;
        let colour = |i: u32| s.colors.get(i as usize).copied().unwrap_or([0x80; 3]);
        let gouraud_of = |word: [u16; 2], vs: &[u32]| {
            (s.textured && word[1] & (TSB_GOURAUD | TSB_FLAT) == TSB_GOURAUD)
                || vs.iter().any(|&v| colour(v) != colour(vs[0]))
        };
        let tri_corners = |t: [u32; 3]| -> Option<Vec<Corner>> {
            Some(vec![project(t[0])?, project(t[1])?, project(t[2])?])
        };
        let mut k = 0;
        let mut prim = 0;
        while k < tris.len() {
            let t = tris[k];
            let word = s.words.get(t[0] as usize).copied().unwrap_or([0, 0]);
            let quad = tris
                .get(k + 1)
                .copied()
                .and_then(|b| Some((b, split_quad(&s, t, b)?)));
            let first = tri_corners(t).filter(|c| kept(c, word));
            if let Some((b, vs)) = quad {
                let second = tri_corners(b).filter(|c| kept(c, word));
                match (first, second) {
                    (Some(_), Some(_)) => {
                        let c: Option<Vec<Corner>> = vs.iter().map(|&v| project(v)).collect();
                        if let Some(c) = c {
                            push_row(
                                &mut out,
                                &d,
                                prim,
                                &c,
                                word,
                                gouraud_of(word, &vs),
                                colour(vs[0]),
                            );
                        }
                    }
                    (Some(c), None) => push_row(
                        &mut out,
                        &d,
                        prim,
                        &c,
                        word,
                        gouraud_of(word, &t),
                        colour(t[0]),
                    ),
                    (None, Some(c)) => push_row(
                        &mut out,
                        &d,
                        prim,
                        &c,
                        word,
                        gouraud_of(word, &b),
                        colour(b[0]),
                    ),
                    (None, None) => {}
                }
                k += 2;
            } else {
                if let Some(c) = first {
                    push_row(
                        &mut out,
                        &d,
                        prim,
                        &c,
                        word,
                        gouraud_of(word, &t),
                        colour(t[0]),
                    );
                }
                k += 1;
            }
            prim += 1;
        }
    }
    for (i, p) in screen.iter().enumerate() {
        let _ = write!(
            out,
            "{{\"src\":\"screen\",\"class\":\"screen\",\"draw\":{i},\"prim\":0,\"kind\":\"{}\",\"clut\":{},\"tpage\":{},\"semi\":{},\"color\":[{},{},{}],\"ot\":{},\"order\":0,\"xy\":[",
            kind(p.gouraud, p.textured, true, p.semi),
            p.clut,
            p.tpage & 0x01FF,
            p.semi,
            p.color[0],
            p.color[1],
            p.color[2],
            p.ot,
        );
        for (k, (x, y)) in p.xy.iter().enumerate() {
            let sep = if k == 0 { "" } else { "," };
            let _ = write!(out, "{sep}[{x},{y}]");
        }
        out.push_str("]}\n");
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ident() -> [f32; 16] {
        let mut m = [0.0f32; 16];
        m[0] = 1.0;
        m[5] = 1.0;
        m[10] = 1.0;
        m[15] = 1.0;
        m
    }

    /// A split quad folds back into one four-corner row at its corners' mean
    /// bucket, with its page words; a culled winding drops it.
    #[test]
    fn a_split_quad_is_one_packet() {
        let positions = [
            [-0.5, 0.5, 0.0],
            [0.5, 0.5, 0.0],
            [-0.5, -0.5, 0.0],
            [0.5, -0.5, 0.0],
        ];
        let words = [[0x770D, 0x8027]; 4];
        let colors = [[0x80; 3]; 4];
        let indices = [0, 1, 2, 1, 3, 2];
        let mut m = ident();
        // `w = 160` at every corner: bucket 10.
        m[15] = 160.0;
        m[0] = 160.0;
        m[5] = 160.0;
        let draw = |faces| MeshDraw {
            streams: MeshStreams {
                positions: &positions,
                words: &words,
                colors: &colors,
                indices: &indices,
                textured: true,
                uvs: &[],
            },
            mvp: m,
            faces,
            pass: "tex",
            draw: 3,
            class: "fx",
            order: 0,
            entry: None,
        };
        let out = prims_jsonl([draw(Faces::Both)], &[], 320.0, 240.0);
        assert_eq!(out.lines().count(), 1);
        let line = out.lines().next().unwrap();
        assert!(line.contains("\"kind\":\"FT4s\""), "{line}");
        assert!(line.contains("\"clut\":30477,\"tpage\":39"), "{line}");
        assert!(line.contains("\"ot\":10"), "{line}");
        assert!(
            line.contains("[80.0,60.0],[240.0,60.0],[80.0,180.0],[240.0,180.0]"),
            "{line}"
        );
        // Both halves wind clockwise on screen (NDC's clockwise too), so a
        // `Ccw`-only draw drops the packet and a `Cw` one keeps it.
        let kept_ccw = prims_jsonl([draw(Faces::Ccw)], &[], 320.0, 240.0);
        let kept_cw = prims_jsonl([draw(Faces::Cw)], &[], 320.0, 240.0);
        assert_eq!((kept_ccw.lines().count(), kept_cw.lines().count()), (0, 1));
        assert!(
            !line.contains("\"uv\""),
            "no UVs kept, none written: {line}"
        );
        // With the host's UVs the row carries each corner's, in corner order.
        let uvs = [[0, 0], [31, 0], [0, 63], [31, 63]];
        let mut d = draw(Faces::Both);
        d.streams.uvs = &uvs;
        let out = prims_jsonl([d], &[], 320.0, 240.0);
        assert!(
            out.contains("\"sxy\":[[80,60],[240,60],[80,180],[240,180]],\"uv\":[[0,0],[31,0],[0,63],[31,63]],\"rgb\""),
            "{out}"
        );
    }

    #[test]
    fn the_bucket_saturates_each_corner_at_zero() {
        assert_eq!(battle_bucket(&[-64.0, 32.0, 64.0]), 2);
        assert_eq!(battle_bucket(&[16.0, 16.0, 16.0, 16.0]), 1);
    }
}
