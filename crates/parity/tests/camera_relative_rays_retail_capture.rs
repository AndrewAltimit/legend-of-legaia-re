//! Camera-relative ring-builder nodes (`+0x52 & 0x780`) stand on retail's
//! pixels: [`ActorGtePlace::node`]'s partial rotation, `0x6000` scale and
//! twice-floored translation against the packets a RAM image holds.
//!
//! The image is PCSX-Redux's, retail vsync `1101` inside arm 7 of Zenoir's
//! cast (PROT 0908's rays and flash, `+0x52 = 0x380`: no camera axis at all).
//! The newest finished table is record 1's, the pass before the one in flight,
//! so each node is taken back by the one tick it has run since: its draw
//! channels by their rates (`FUN_80021DF4`, `0x80021E78..0x80021FA0`) and its
//! roll by `+0x84`, at the film's frame step `4`, under the camera the film
//! logged for that pass. Nothing is fitted: every corner of every packet the
//! nodes link must stand on a vertex of one node, pixel for pixel.
//!
//! Needs `captures/film-retail/_w81-s5d`; skips and passes without it.

use legaia_engine_camera::projection::{BattleCamPose, GTE_H, GTE_OFY};
use legaia_engine_effects::effect_default_arm::{build, decode};
use legaia_engine_effects::effect_ribbon::RetailTrig;
use legaia_render_kernels::gte::{ActorGtePlace, FieldGteView};
use std::collections::HashSet;

const IMAGE: &str = "captures/film-retail/_w81-s5d/s86_arm7_ram/ram_01101.bin";
/// The frame step `4` times the speed byte `8`.
const TICK: i32 = 32;
/// The default arm's CLUT.
const CLUT: u32 = 0x7F84;
/// The two display records, each naming its ordering table.
const DOUBLE_BUFFER: u32 = 0x8007_BF30;
const DOUBLE_BUFFER_STRIDE: u32 = 0x74;
const DOUBLE_BUFFER_OT: u32 = 0x70;
const OT_BUCKETS: u32 = 4096;

struct Ram(Vec<u8>);

impl Ram {
    fn w(&self, va: u32) -> u32 {
        let o = (va & 0x1F_FFFF) as usize;
        u32::from_le_bytes(self.0[o..o + 4].try_into().unwrap())
    }
    fn h(&self, va: u32) -> i16 {
        let o = (va & 0x1F_FFFF) as usize;
        i16::from_le_bytes([self.0[o], self.0[o + 1]])
    }
    /// A halfword channel as it stood one tick back.
    fn back(&self, at: u32, rate: u32) -> i16 {
        self.h(at)
            .wrapping_sub(((i32::from(self.h(rate)) * TICK) >> 6) as i16)
    }
}

/// The corners of every default-arm `GT4` record 1's ordering table links.
fn ray_packets(ram: &Ram) -> Vec<[(i16, i16); 4]> {
    let ot = ram.w(DOUBLE_BUFFER + DOUBLE_BUFFER_STRIDE + DOUBLE_BUFFER_OT);
    let mut a = ot + (OT_BUCKETS - 1) * 4;
    let mut out = Vec::new();
    for _ in 0..200_000 {
        let tag = ram.w(a);
        if tag >> 24 == 12 && ram.w(a + 4) >> 26 == 0x3C >> 2 && ram.w(a + 12) >> 16 == CLUT {
            let s11 = |v: u32| (((v & 0x7FF) ^ 0x400) as i16) - 0x400;
            out.push([0u32, 1, 2, 3].map(|k| {
                let xy = ram.w(a + 8 + 12 * k);
                (s11(xy), s11(xy >> 16))
            }));
        }
        if tag & 0xFF_FFFF == 0xFF_FFFF {
            break;
        }
        a = 0x8000_0000 | (tag & 0xFF_FFFF);
    }
    out
}

/// Each live default-arm node's vertices on screen, a tick back, under the
/// matrix its `+0x52` word picks (`flags` overrides the word).
fn node_pixels(ram: &Ram, place: &ActorGtePlace, flags: Option<u16>) -> Vec<HashSet<(i16, i16)>> {
    let mut out = Vec::new();
    let head = ram.w(0x8007_C350);
    let mut n = ram.w(head);
    while n != head && n >> 21 == 0x400 {
        // Draw kind 4, the default arm, not marked dead.
        if ram.h(n + 0x56) == 4 && ram.h(n + 0x9E) & 0x6000 == 0 && ram.w(n + 0x10) & 8 == 0 {
            let mut src: [u8; 0x24] =
                std::array::from_fn(|k| ram.0[((n + 0x9C) & 0x1F_FFFF) as usize + k]);
            for k in 0..4u32 {
                let v = ram.back(n + 0xB4 + 2 * k, n + 0xC0 + 2 * k);
                src[0x18 + 2 * k as usize..][..2].copy_from_slice(&v.to_le_bytes());
            }
            let turn = i32::from(ram.back(n + 0xC8, n + 0xCA)) >> 3;
            let packed = (i32::from(ram.h(n + 0x9C)) + (turn << 8)) as u32;
            let mode = ram.h(n + 0x9E) as u16;
            let page = ram.h(0x8007_B74C);
            let mesh = build(
                0x8010_0000,
                mode.into(),
                packed,
                &src,
                &RetailTrig,
                || 0,
                page,
            )
            .expect("a table shape");
            let word = ram.h(n + 0x52) as u16;
            assert_eq!(word & 0x780, 0x380, "node {n:#x}");
            let rot = [0x24, 0x26, 0x28]
                .map(|k| f32::from(ram.back(n + k, n + k + 0x5C)) / 4096.0 * std::f32::consts::TAU);
            let bone = place.node(
                flags.unwrap_or(word),
                [0x14, 0x16, 0x18].map(|k| f32::from(ram.h(n + k))),
                rot,
                ram.h(n + 0x72) as u16,
            );
            let view = FieldGteView {
                rot: bone.rot,
                tr: bone.tr,
                h: GTE_H as u16,
                ofx: 160,
                ofy: GTE_OFY as i32,
            };
            out.push(
                decode(&mesh)
                    .verts
                    .iter()
                    .map(|&v| view.rtps(v).sxy)
                    .collect(),
            );
        }
        n = ram.w(n);
    }
    out
}

#[test]
fn camera_relative_rays_stand_on_retails_pixels() {
    let Some(image) = ["", "../", "../../"]
        .iter()
        .find_map(|p| std::fs::read(format!("{p}{IMAGE}")).ok())
    else {
        eprintln!("[skip] {IMAGE} missing");
        return;
    };
    let ram = Ram(image);
    // The camera of the pass record 1 holds (the film's vsyncs 1096..1099).
    let place = ActorGtePlace::battle(&BattleCamPose {
        pitch: 9.0,
        yaw: 2694.0,
        roll: 0.0,
        tr: [0.0, 956.0, 2896.0],
        focus: [278.0, 0.0, -2546.0],
    });
    let packets = ray_packets(&ram);
    assert_eq!(packets.len(), 101, "two flashes and sixteen rays");
    let on_a_node = |nodes: &[HashSet<(i16, i16)>]| {
        packets
            .iter()
            .filter(|p| nodes.iter().any(|n| p.iter().all(|c| n.contains(c))))
            .count()
    };
    let nodes = node_pixels(&ram, &place, None);
    assert_eq!(nodes.len(), 18);
    assert_eq!(on_a_node(&nodes), packets.len());
    // The full camera's matrix puts none of them there.
    assert_eq!(on_a_node(&node_pixels(&ram, &place, Some(0))), 0);
}
