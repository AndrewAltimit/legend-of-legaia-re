//! [`tally_retail`] against the plain walk it stands for: every primitive's
//! leaf, row and pass priced on its own, in 64-bit products.

use super::*;

/// One primitive at a time, as the leaves decide.
fn plain_tally(
    obj: &LinkObject,
    corners: &[(i32, i32, i32)],
    faces: Faces,
    quad_off_screen: bool,
    bank: LeafBank,
    split: bool,
    mut sinks: LinkSinks,
) -> PrimTally {
    use legaia_engine_battle_loop::grounded_cost::{
        LeafPath, leaf_pass_cycles, off_screen_test, plain_leaf_pass_cycles,
    };
    let bank2 = bank == LeafBank::Flat;
    let mut t = PrimTally {
        groups: obj.groups,
        // The tessellating bank's leaf (`0x80045BB4`) stands clear of the
        // dispatcher's lines, as bank 0's and bank 2's do.
        evicting_groups: if bank != LeafBank::Cued || split {
            0
        } else {
            obj.gouraud_textured_groups
        },
        ..Default::default()
    };
    // The census's winding sign against retail's: `Faces::Ccw` keeps a
    // counter-clockwise turn in NDC (y up), which is a negative `NCLIP` on
    // the screen (y down).
    let (sign, mask) = match faces {
        Faces::Both => (1i64, 0x7FFF_FFFFu32),
        Faces::Ccw => (-1, 0xFFFF_FFFF),
        Faces::Cw => (1, 0xFFFF_FFFF),
    };
    let nclip = |a: (i32, i32, i32), b: (i32, i32, i32), c: (i32, i32, i32)| -> i32 {
        let (ax, ay, bx, by, cx, cy) = (
            i64::from(a.0),
            i64::from(a.1),
            i64::from(b.0),
            i64::from(b.1),
            i64::from(c.0),
            i64::from(c.1),
        );
        let v = sign * (ax * by + bx * cy + cx * ay - ax * cy - bx * ay - cx * by);
        ((v as i32 as u32) & mask) as i32
    };
    for p in &obj.prims {
        let k = if p.quad { 4 } else { 3 };
        let c: [(i32, i32, i32); 4] =
            std::array::from_fn(|i| corners[usize::from(p.v[i.min(k - 1)])]);
        let leaf = RetailLeaf::of(p.kind, p.quad);
        let first = nclip(c[0], c[1], c[2]);
        // A quad whose first half fails runs the second half's test.
        let (faced, second_half) = match leaf {
            RetailLeaf::Tri { .. } => (first >= 0, false),
            RetailLeaf::QuadStrict { .. } if first > 0 => (true, false),
            RetailLeaf::QuadStrict { .. } => (nclip(c[1], c[2], c[3]) < 0, true),
            RetailLeaf::QuadLoose if first >= 0 => (true, false),
            RetailLeaf::QuadLoose => (nclip(c[1], c[2], c[3]) <= 0, true),
        };
        let sum: i64 = c[..k].iter().map(|x| i64::from(x.2)).sum();
        let otz = if p.quad {
            (0x100 * sum) >> 12
        } else {
            (0x155 * sum) >> 12
        };
        let near = otz < 0x10;
        // The off-screen test on the corners in the order it reads them: a
        // quad's four as the leaf projects them, a triangle's last (`mfc2
        // s3,0x7000`) ahead of its three.
        let off = || {
            let xy = |i: usize| (c[i].0, c[i].1);
            off_screen_test(if p.quad {
                [xy(0), xy(1), xy(2), xy(3)]
            } else {
                [xy(2), xy(0), xy(1), xy(2)]
            })
        };
        let (fate, path) = if !faced {
            (Fate::Culled, LeafPath::Winding)
        } else {
            match leaf {
                RetailLeaf::QuadLoose => match quad_off_screen.then(off) {
                    Some((true, test)) => (Fate::OffScreen, LeafPath::OffScreen { test }),
                    _ if near => {
                        t.near_culled += 1;
                        t.near_tris += u32::from(!p.quad);
                        (Fate::Culled, LeafPath::Near)
                    }
                    tested => (
                        Fate::Linked,
                        LeafPath::Linked {
                            test: tested.map(|x| x.1),
                        },
                    ),
                },
                RetailLeaf::Tri { off_screen } | RetailLeaf::QuadStrict { off_screen } => {
                    if near {
                        t.near_culled += 1;
                        t.near_tris += u32::from(!p.quad);
                        (Fate::Culled, LeafPath::Near)
                    } else {
                        match off_screen.then(off) {
                            Some((true, test)) => (Fate::OffScreen, LeafPath::OffScreen { test }),
                            tested => (
                                Fate::Linked,
                                LeafPath::Linked {
                                    test: tested.map(|x| x.1),
                                },
                            ),
                        }
                    }
                }
            }
        };
        if split && p.quad {
            use legaia_engine_battle_loop::grounded_cost as gc;
            // The leaf's own rejects, the first half's winding and the
            // off-screen test whatever the word, price the quad; the tally
            // keeps the kind-19 reading of it.
            let dropped = (nclip(c[0], c[1], c[2]) < 0) || off().0;
            t.path_cycles += gc::split_quad_pass_cycles(dropped);
            t.split_quads += u32::from(!dropped);
        } else if let Some(row) = legaia_engine_battle_loop::derived_cost::leaf_row(p.kind, bank2) {
            let half = second_half && !matches!(path, LeafPath::Winding | LeafPath::Near);
            let pass = match bank {
                LeafBank::Plain => plain_leaf_pass_cycles(p.kind, path, half),
                _ => None,
            }
            .unwrap_or_else(|| leaf_pass_cycles(row, path, half));
            t.path_cycles += pass;
            // The same pass on bank 1's leaf, which the kind would run there.
            if bank2
                && let Some(one) = legaia_engine_battle_loop::derived_cost::leaf_row(p.kind, false)
                && one != row
            {
                t.bank2_saved_cycles += leaf_pass_cycles(one, path, half).saturating_sub(pass);
            }
        }
        if let (Fate::Linked, Some((out, semi))) = (fate, sinks.packets.as_mut()) {
            out.push(LinkedPacket {
                bucket: link_bucket(sum, p.quad),
                ..linked_packet(p, &c, bank2, *semi)
            });
        }
        if let Some(w) = sinks.pages.as_mut() {
            let far = c[..k].iter().map(|x| x.2).max().unwrap_or(0);
            match (fate, p.gpu.textured) {
                (Fate::Linked, true) => w.link(otz, far, p.gpu.tsb),
                (_, true) => {}
                (Fate::Linked, false) => w.untextured(Some((otz, far))),
                (_, false) => w.untextured(None),
            }
        }
        // Bank 0's two leaves run on a console within a dozen cycles of what
        // the flat triangle's and the cued quad's do, which stand in there.
        let tallied = bank2 || (bank == LeafBank::Plain && p.kind == 18);
        if let Some(row) = legaia_engine_battle_loop::derived_cost::leaf_row(p.kind, tallied) {
            t.leaves[row][match fate {
                Fate::Linked => 0,
                Fate::OffScreen => 1,
                Fate::Culled => 2,
            }] += 1;
        }
        match (p.quad, fate) {
            (false, Fate::Linked) => t.tris_linked += 1,
            (false, Fate::OffScreen) => t.tris_off_screen += 1,
            (false, Fate::Culled) => t.tris_culled += 1,
            (true, Fate::Linked) => t.quads_linked += 1,
            (true, Fate::OffScreen) => t.quads_off_screen += 1,
            (true, Fate::Culled) => t.quads_culled += 1,
        }
    }
    t
}

/// A run of primitives of every kind, some of them kinds the table lacks, on
/// corners as `RTPS` saturates them: on the screen, off each edge of it, at
/// the near floor and on one spot.
#[test]
fn a_run_of_primitives_tallies_as_each_alone() {
    let mut seed = 0x2545_F491u32;
    let mut next = |span: i32| {
        seed = seed.wrapping_mul(1_664_525).wrapping_add(1_013_904_223);
        (seed >> 8) as i32 % span
    };
    let mut seen = PrimTally::default();
    for round in 0..4_000 {
        let spread = [12, 90, 700, 2047][round % 4];
        let deep = [40, 120, 4_000, 65_535][round / 4 % 4];
        let at = [next(500) - 90, next(400) - 80];
        let corners: Vec<_> = (0..24)
            .map(|_| {
                let xy = at.map(|c| (c + next(spread) - spread / 2).clamp(-0x400, 0x3FF));
                (xy[0], xy[1], next(deep + 1))
            })
            .collect();
        let mut prims = Vec::new();
        while prims.len() < 40 {
            let (kind, quad) = (8 + next(12) as u8, next(2) == 1);
            for _ in 0..=next(6) {
                prims.push(LinkPrim {
                    v: std::array::from_fn(|_| next(24) as u16),
                    quad,
                    kind,
                    gpu: PrimGpu {
                        textured: next(3) > 0,
                        gouraud: next(2) == 1,
                        abe: next(2) == 1,
                        tsb: next(0x200) as u16,
                        cba: next(0x7FFF) as u16,
                        uv: [[next(256) as u8; 2]; 4],
                    },
                });
            }
        }
        let obj = LinkObject {
            prims,
            groups: 5,
            gouraud_textured_groups: 2,
            untextured: false,
            ..Default::default()
        };
        let mut draw = crate::draw_mode_walk::PageDraw::of_word(3, 0x1234_5678);
        draw.wants = Some((1, None));
        for faces in [Faces::Both, Faces::Ccw, Faces::Cw] {
            for bank in [LeafBank::Plain, LeafBank::Cued, LeafBank::Flat] {
                let (off, split) = (next(2) == 1, next(4) == 0);
                let run = |tally: &dyn Fn(LinkSinks) -> PrimTally| {
                    let mut packets = Vec::new();
                    let mut pages = crate::draw_mode_walk::DrawModeWalk::default();
                    pages.begin(draw);
                    let t = tally(LinkSinks {
                        packets: Some((&mut packets, off)),
                        pages: Some(&mut pages),
                    });
                    (t, packets, format!("{pages:?}"))
                };
                let fast = run(&|s| tally_retail(&obj, &corners, faces, off, bank, split, s));
                let plain = run(&|s| plain_tally(&obj, &corners, faces, off, bank, split, s));
                assert_eq!(
                    fast, plain,
                    "round {round} {faces:?} {bank:?} {off} {split}"
                );
                seen.add(&fast.0);
            }
        }
    }
    for (row, fates) in seen.leaves.iter().enumerate() {
        assert!(fates.iter().all(|&n| n > 100), "row {row}: {fates:?}");
    }
    assert!(seen.near_culled > 1_000 && seen.bank2_saved_cycles > 0 && seen.split_quads > 0);
}
