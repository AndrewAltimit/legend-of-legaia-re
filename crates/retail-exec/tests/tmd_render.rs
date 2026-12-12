//! The TMD renderer `FUN_8002735C` over every object of every Legaia TMD the
//! raw PROT entries carry, registered by `FUN_800268DC` first, against the
//! primitive decode the port draws from (`legaia_tmd::legaia_prims::iter_groups`
//! through `descriptor::Descriptor::for_flags`): for each primitive the
//! renderer reaches, the corners it loads into the GTE. The renderer reads a
//! group's row of the descriptor table `DAT_8007326C` for the index offset
//! (`0x8002744C..0x800274F0` for quads, the row's byte 4 for triangles), so a
//! corner read from the wrong word of the primitive shows here.
//!
//! The one known split is pinned rather than skipped: on the light-source
//! rows' quads (descriptor rows 0 / 1, byte 3 outside `0..=3`) this renderer
//! takes `byte4 + 2`, which lands on the normal block; the port reads the
//! four vertices at byte `12`, where the packets and the light-source
//! renderer `FUN_80029888` (which the field sends those rows to) put them.
//!
//! The corner test stubs the packet calls (`FUN_8003D1A4`, `FUN_80027F00`,
//! `FUN_80027C6C`) and reads the corners by probes at the vertex loads, ahead
//! of the back-face test. The clip test runs the back half: the clip live,
//! the packet call hooked, each ring held against `far_arm_mesh`.

use crate::common::{disc, scus_cpu};
use legaia_container_formats::tmd_scan::scan_buffer;
use legaia_tmd::descriptor::Descriptor;
use legaia_tmd::legaia_prims::iter_groups_lenient;
use psx_retail_exec::Stop;
use std::cell::RefCell;
use std::collections::BTreeMap;
use std::rc::Rc;

const RENDER: u32 = 0x8002_735C;
const REGISTER: u32 = 0x8002_68DC;
const QUAD_LOAD: u32 = 0x8002_751C;
const FOURTH_LOAD: u32 = 0x8002_7598;
const TRI_LOAD: u32 = 0x8002_78EC;
const TMD: u32 = 0x8010_0000;
const S2: usize = 18;
const S5: usize = 21;
const S6: usize = 22;

/// What the renderer loaded for one primitive: the index word offset it
/// used and the corners, as byte offsets into the vertex pool.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Load {
    offset: u32,
    corners: Vec<u32>,
}

#[test]
fn the_renderer_loads_the_corners_the_port_decodes() {
    differential!(scus(RENDER));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    for va in [0x8003_D1A4, 0x8002_7F00, 0x8002_7C6C] {
        cpu.stub(va, 0);
    }
    let loads: Rc<RefCell<BTreeMap<u32, Load>>> = Rc::default();
    for va in [QUAD_LOAD, TRI_LOAD] {
        let l = loads.clone();
        cpu.probe(va, move |r, _, _| {
            let base = r.r[S6];
            let corners = [4usize, 3, 2]
                .iter()
                .map(|&k| r.r[k].wrapping_sub(base))
                .collect();
            l.borrow_mut().insert(
                r.r[S2] - TMD,
                Load {
                    offset: r.r[S5] * 2,
                    corners,
                },
            );
        });
    }
    let l = loads.clone();
    cpu.probe(FOURTH_LOAD, move |r, _, _| {
        let prim = r.r[S2] - TMD;
        let v = r.r[2].wrapping_sub(r.r[S6]);
        l.borrow_mut()
            .get_mut(&prim)
            .expect("the quad's first three")
            .corners
            .push(v);
    });
    cpu.step_budget = 50_000_000;

    let (mut tmds, mut prims, mut fourths, mut lit_quads) = (0usize, 0usize, 0usize, 0usize);
    let mut differ: BTreeMap<u16, (usize, String)> = BTreeMap::new();
    for entry in 0..1233 {
        let Ok(buf) = d.read_entry(entry) else {
            continue;
        };
        for hit in scan_buffer(&buf).into_iter().take(64) {
            let bytes = &buf[hit.offset..hit.offset + hit.byte_len];
            if bytes.len() > 0xF_0000 {
                continue;
            }
            let Ok(tmd) = legaia_tmd::parse(bytes) else {
                continue;
            };
            cpu.mem.load(TMD, bytes);
            assert_eq!(cpu.call(REGISTER, &[TMD]), Stop::Returned);
            for (k, o) in tmd.objects.iter().enumerate() {
                let obj = TMD + 12 + 0x1C * k as u32;
                if cpu.mem.rd32(obj + 0x14) == 0 {
                    continue;
                }
                loads.borrow_mut().clear();
                let stop = cpu.call(RENDER, &[obj, 0, 0]);
                assert_eq!(stop, Stop::Returned, "entry {entry} object {k}");
                let got = loads.borrow().clone();
                let groups = iter_groups_lenient(
                    bytes,
                    o.primitives_byte_offset,
                    bytes.len() - o.primitives_byte_offset,
                );
                for g in &groups {
                    let Some(desc) = Descriptor::for_flags(g.header.flags) else {
                        continue;
                    };
                    for p in &g.prims {
                        let Some(load) = got.get(&(p.bytes_offset as u32)) else {
                            continue;
                        };
                        prims += 1;
                        let port: Vec<u32> =
                            p.vertex_indices_raw.iter().map(|&v| u32::from(v)).collect();
                        let lit_quad = desc.is_quad && desc.raw_byte3 > 3;
                        if lit_quad {
                            // The pinned split: this renderer's `byte4 + 2`.
                            assert_eq!(
                                load.offset,
                                (u32::from(desc.raw_byte4) + 2) * 2,
                                "flags {:#x}",
                                g.header.flags
                            );
                            assert_eq!(desc.vertex_offset, 12);
                            lit_quads += 1;
                            continue;
                        }
                        fourths += usize::from(load.corners.len() == 4);
                        let n = load.corners.len();
                        if load.offset as usize != desc.vertex_offset
                            || load.corners[..] != port[..n]
                        {
                            let e = differ.entry(g.header.flags).or_default();
                            e.0 += 1;
                            if e.0 == 1 {
                                e.1 = format!(
                                    "entry {entry} object {k} prim {:#x}: retail +{:#x} {:x?}, port +{:#x} {:x?}",
                                    p.bytes_offset,
                                    load.offset,
                                    load.corners,
                                    desc.vertex_offset,
                                    port
                                );
                            }
                        }
                    }
                }
            }
            tmds += 1;
        }
    }
    let report: Vec<String> = differ
        .iter()
        .map(|(f, (n, ex))| format!("flags {f:#x}: {n}, e.g. {ex}"))
        .collect();
    assert!(report.is_empty(), "{}", report.join("\n"));
    assert!(
        tmds > 900 && prims > 100_000 && fourths > 50_000 && lit_quads > 100,
        "{tmds} {prims} {fourths} {lit_quads}"
    );
}

/// The clip `FUN_80027F00` and the packet call `FUN_80027C6C`.
const CLIP: u32 = 0x8002_7F00;
const EMIT: u32 = 0x8002_7C6C;
/// Where the clip's count comes back (`move a0,v0` after the `jal`).
const CLIPPED: u32 = 0x8002_7880;
const BOUNDS: u32 = 0x1F80_0380;

/// One corner as the renderer hands it to its packet call: the clipped ring
/// out of `FUN_80027F00` (`0x10`-byte records: the position at `+0`, the
/// colour word at `+8`, the texel at `+0xC`).
#[derive(Debug, Clone, Copy)]
struct Corner {
    pos: [i16; 3],
    rgb: [u8; 3],
    uv: [u8; 2],
}

/// The renderer's back half over the disc's TMDs, the clip and its corner lerp
/// `FUN_80029724` live: the per-corner measure loop (`MVMVA` of each corner,
/// `0x800275B8..0x800275E8`), the shape arms that fill each corner's colour
/// and texel off byte 3 of the group's descriptor row (`0x800275F0..
/// 0x800277E8`: flat, textured flat, gouraud, textured gouraud), the ring wrap and
/// the `sltiu v0,a0,3` gate ahead of the packet call (`0x80027884..
/// 0x80027888`). The GTE stands on an identity rotation, no translation and
/// no depth cue, so a corner's measure is its object-space vertex and its
/// colour is the word the primitive stores; the slab at `0x1F800380` is drawn
/// across each object's own height.
///
/// Against the port's path for the same primitive: its decode
/// (`legaia_prims::iter_groups_lenient`, the corners, colours and texels the
/// mesh builders take) through `object_effect::far_arm_mesh` with a
/// `MeshClip` on `y`. The packet call `FUN_80027C6C` is hooked to read the
/// ring it is handed; every primitive that reaches the clip is compared,
/// the ones it cuts below three corners included (no packet on either side),
/// a synthesised corner to within the q12 fraction retail's lerp truncates.
/// The winding test ahead of the clip is the corner differential's
/// (`the_renderer_loads_the_corners_the_port_decodes`); a primitive retail
/// culls is not compared. The light-source rows' quads, whose corners this
/// renderer reads off the normal block, are skipped as there.
///
/// Each object is drawn under a body colour word (`a1`) whose mode byte
/// varies: the packet's command byte (the row's byte 2, `0x80027E68`) and its
/// page word (the ring's `+0x1E`, `0x80027E38`) are held against
/// `battle_body_blend::table_packet_code` / `table_page_word`, the rule the
/// hosts give a body drawn through this renderer.
#[test]
fn the_renderer_clips_and_shades_what_the_port_draws() {
    use legaia_engine_battle::battle_body_blend::{table_packet_code, table_page_word};
    use legaia_engine_effects::object_effect::{MeshClip, far_arm_mesh};
    differential!(scus(RENDER), scus(CLIP), scus(0x8002_9724));
    let (Some(mut cpu), Some(d)) = (scus_cpu(), disc()) else {
        eprintln!("[skip] LEGAIA_DISC_BIN unset");
        return;
    };
    // The clip and its corner lerp are `jal`s from the renderer.
    cpu.watched.insert(CLIP);
    cpu.watched.insert(0x8002_9724);
    cpu.stub(0x8003_D1A4, 0);
    let emitted: Rc<RefCell<BTreeMap<u32, Vec<Corner>>>> = Rc::default();
    let modes: Rc<RefCell<BTreeMap<u32, (u8, u16)>>> = Rc::default();
    {
        let e = emitted.clone();
        let md = modes.clone();
        cpu.hook(EMIT, move |r, m| {
            md.borrow_mut()
                .insert(r.r[7] - TMD, (m.rd8(r.r[5] + 2), m.rd16(r.r[6] + 0x1E)));
            let ring = (0..r.r[4])
                .map(|k| {
                    let at = r.r[6] + 0x10 * k;
                    let w = m.rd32(at + 8);
                    Corner {
                        pos: std::array::from_fn(|a| m.rd16(at + 2 * a as u32) as i16),
                        rgb: [w as u8, (w >> 8) as u8, (w >> 16) as u8],
                        uv: [m.rd8(at + 0xC), m.rd8(at + 0xD)],
                    }
                })
                .collect();
            e.borrow_mut().insert(r.r[7] - TMD, ring);
            r.r[2] = 0;
        });
    }
    let counts: Rc<RefCell<BTreeMap<u32, u32>>> = Rc::default();
    {
        let c = counts.clone();
        cpu.probe(CLIPPED, move |r, _, _| {
            c.borrow_mut().insert(r.r[S2] - TMD, r.r[2]);
        });
    }
    // Ahead of a quad's shape arms (`lbu v0,0xbb(sp)` at `0x800275F0`),
    // its four corner records' colour and texel words are poisoned: an arm
    // that skips a store shows, where a flat object's one colour, left in the
    // records by the triangles drawn before it, would hide it.
    cpu.probe(0x8002_75F0, |r, m, _| {
        for k in 1..=4u32 {
            let rec = r.r[29] + 0x10 + 0x1C * k;
            m.wr32(rec + 0x14, 0xA5C3_5A3C);
            m.wr32(rec + 0x18, 0x3C5A_C3A5);
        }
    });
    cpu.step_budget = 50_000_000;
    let mut rng = crate::common::Rng(0x544D_4443);
    let (mut compared, mut cut, mut empty) = (0usize, 0usize, 0usize);
    let (mut semi, mut modes_checked) = (0usize, 0usize);
    let mut shapes = [0usize; 4];
    let mut failures = Vec::new();
    for entry in (0..1233).step_by(3) {
        let Ok(buf) = d.read_entry(entry) else {
            continue;
        };
        for hit in scan_buffer(&buf).into_iter().take(8) {
            let bytes = &buf[hit.offset..hit.offset + hit.byte_len];
            if bytes.len() > 0xF_0000 {
                continue;
            }
            let Ok(tmd) = legaia_tmd::parse(bytes) else {
                continue;
            };
            cpu.mem.load(TMD, bytes);
            assert_eq!(cpu.call(REGISTER, &[TMD]), Stop::Returned);
            for (k, o) in tmd.objects.iter().enumerate() {
                let obj = TMD + 12 + 0x1C * k as u32;
                if cpu.mem.rd32(obj + 0x14) == 0 || o.vertices.is_empty() {
                    continue;
                }
                let (ylo, yhi) = o
                    .vertices
                    .iter()
                    .fold((i16::MAX, i16::MIN), |(a, b), v| (a.min(v.y), b.max(v.y)));
                let span = (i32::from(yhi) - i32::from(ylo)).max(1) as u32;
                let lo = (i32::from(ylo) + rng.below(span / 2 + 1) as i32) as i16;
                let hi = lo.saturating_add((span / 8 + rng.below(span / 2 + 1)) as i16);
                cpu.mem.wr16(BOUNDS, lo as u16);
                cpu.mem.wr16(BOUNDS + 2, hi as u16);
                for (r, v) in [0x1000u32, 0, 0x1000, 0, 0x1000, 0, 0, 0]
                    .iter()
                    .enumerate()
                {
                    cpu.gte.write_ctrl(r, *v);
                }
                cpu.gte.write_ctrl(27, 0);
                cpu.gte.write_ctrl(28, 0);
                emitted.borrow_mut().clear();
                modes.borrow_mut().clear();
                counts.borrow_mut().clear();
                // The colour word's mode byte: opaque, or bit 31 with any
                // rule (the fade's `0x81`, the ghost's `0x83`); its colour
                // bytes stay zero, as the cue weight `a2` does.
                let word = match rng.below(4) {
                    0 => 0,
                    1 => rng.below(4) << 24,
                    _ => 0x8000_0000 | rng.below(4) << 24,
                };
                semi += usize::from(word != 0 && word & 0x8000_0000 != 0);
                let stop = cpu.call(RENDER, &[obj, word, 0]);
                assert_eq!(stop, Stop::Returned, "entry {entry} object {k}");
                let groups = iter_groups_lenient(
                    bytes,
                    o.primitives_byte_offset,
                    bytes.len() - o.primitives_byte_offset,
                );
                let clip = MeshClip {
                    m: [0.0, 1.0, 0.0],
                    lo: f32::from(lo),
                    hi: f32::from(hi),
                };
                for g in &groups {
                    let Some(desc) = Descriptor::for_flags(g.header.flags) else {
                        continue;
                    };
                    if desc.is_quad && desc.raw_byte3 > 3 {
                        continue;
                    }
                    let shape = desc.raw_byte3 & 3;
                    // Bit 0 of the shape is the texture: arms 1 and 3 load the texels
                    // (`lw v1,0x4(a1)` / `lw v1,0x10(a1)`), 0 and 2 store none.
                    let textured = shape & 1 == 1;
                    for p in &g.prims {
                        let at = p.bytes_offset as u32;
                        let Some(&count) = counts.borrow().get(&at) else {
                            continue;
                        };
                        let ctx = format!(
                            "entry {entry} object {k} prim {at:#x} flags {:#x} lo {lo} hi {hi}",
                            g.header.flags
                        );
                        let n = p.vertex_indices_raw.len();
                        let Some(pos) = p
                            .vertex_indices_raw
                            .iter()
                            .map(|&v| o.vertices.get(usize::from(v) / 8))
                            .collect::<Option<Vec<_>>>()
                        else {
                            continue;
                        };
                        let mesh = legaia_tmd::mesh::VramMesh {
                            positions: pos.iter().map(|v| [v.x, v.y, v.z].map(f32::from)).collect(),
                            uvs: (0..n)
                                .map(|i| {
                                    p.uvs.get(i).map_or([0, 0], |&(u, v)| {
                                        if textured { [u, v] } else { [0, 0] }
                                    })
                                })
                                .collect(),
                            cba_tsb: vec![[0, 0]; n],
                            indices: if n == 4 {
                                vec![0, 1, 2, 2, 1, 3]
                            } else {
                                vec![0, 1, 2]
                            },
                            normals: vec![[0.0; 3]; n],
                            colors: (0..n).map(|i| p.colors[i]).collect(),
                        };
                        let out = far_arm_mesh(&mesh, Some(&clip), |_| true);
                        let got = emitted.borrow().get(&at).cloned();
                        compared += 1;
                        shapes[usize::from(shape)] += 1;
                        if count < 3 {
                            empty += 1;
                            if got.is_some() || !out.positions.is_empty() {
                                failures.push(format!(
                                    "{ctx}: retail cut to {count}, port {} corners",
                                    out.positions.len()
                                ));
                            }
                            continue;
                        }
                        cut += usize::from(count as usize != n);
                        let Some(got) = got else {
                            failures.push(format!("{ctx}: {count} corners, no packet call"));
                            continue;
                        };
                        let (code, page) = modes.borrow()[&at];
                        let want_code = table_packet_code(g.header.mode, word);
                        let page_ok = !textured || page == table_page_word(p.tsb, word);
                        if code != want_code || !page_ok {
                            failures.push(format!(
                                "{ctx} word {word:#010x}: retail code {code:#04x} page {page:#06x}, \
                                 port code {want_code:#04x} page {:#06x} (prim page {:#06x})",
                                table_page_word(p.tsb, word),
                                p.tsb
                            ));
                            continue;
                        }
                        modes_checked += 1;
                        if out.positions.len() != got.len() {
                            failures.push(format!(
                                "{ctx}: retail {} corners {got:?}, port {}",
                                got.len(),
                                out.positions.len()
                            ));
                            continue;
                        }
                        // Retail's lerp truncates a q12 fraction, so a synthesised
                        // corner may sit up to one 4096th of the edge off the
                        // port's `f32` one (beside the `>> 12` floor's unit).
                        let extent: Vec<f32> = (0..3)
                            .map(|a| {
                                let (l, h) = mesh
                                    .positions
                                    .iter()
                                    .fold((f32::MAX, f32::MIN), |(l, h), q| {
                                        (l.min(q[a]), h.max(q[a]))
                                    });
                                1.5 + (h - l) / 4096.0
                            })
                            .collect();
                        for (c, g) in got.iter().enumerate() {
                            let near = |a: i32, b: i32, t: i32| (a - b).abs() <= t;
                            let p3 = out.positions[c];
                            let pos_ok =
                                (0..3).all(|a| (f32::from(g.pos[a]) - p3[a]).abs() <= extent[a]);
                            let rgb_ok = (0..3)
                                .all(|a| near(i32::from(g.rgb[a]), i32::from(out.colors[c][a]), 2));
                            let uv_ok = !textured
                                || (0..2)
                                    .all(|a| near(i32::from(g.uv[a]), i32::from(out.uvs[c][a]), 2));
                            if !(pos_ok && rgb_ok && uv_ok) {
                                failures.push(format!(
                                    "{ctx} corner {c}: retail {g:?}, port pos {p3:?} rgb {:?} uv {:?}",
                                    out.colors[c], out.uvs[c]
                                ));
                                break;
                            }
                        }
                    }
                }
            }
        }
    }
    eprintln!(
        "{compared} compared, {cut} cut, {empty} emptied, shapes {shapes:?}, \
         {semi} semi words, {modes_checked} packet modes"
    );
    let n = failures.len();
    failures.truncate(12);
    assert!(n == 0, "{n} mismatches:\n{}", failures.join("\n"));
    assert!(
        compared > 10_000
            && cut > 200
            && empty > 1_000
            && shapes.iter().all(|&s| s > 100)
            && semi > 100
            && modes_checked > 5_000,
        "{compared} {cut} {empty} {shapes:?} {semi} {modes_checked}"
    );
}
