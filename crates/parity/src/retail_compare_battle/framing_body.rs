//! The body pair a battle framing read when the displayed frame was built.
//!
//! The pose decoder `FUN_8004998C` leaves every drawn actor's body pair
//! `+0x3C` / `+0x40` - the live pair `+0x34` / `+0x38` plus the pose
//! centroid turned by the heading (`0x8004A3DC..0x8004A5F8`) - and the
//! framings that focus on a body read it from the action SM, which ticks
//! before the draw: a pass frames the pair the previous pass's decode left.
//! The frame on screen is two passes behind the RAM's cursor
//! ([`DISPLAY_LAG_PASSES`]), so its framing read the pair of the pose three
//! passes behind it - slot `3` of the actor's cursor ring `+0x17A`, which
//! the anim tick shifts once a pass with slot `0` the live cursor.
//!
//! That holds on both sides of the instant a save state is cut. A state
//! saved after the pass's draw holds the live pose's pair (the decode of
//! ring slot `0`: `zeto_big_wave_mid_cast`, Zeto's `(-1, 912)` at cursor
//! `60`); one saved between the pass's ticks and its draw holds the
//! previous pose's (slot `1`: `gizam_summon_mid_cast`, Noa's `(597, -795)`
//! at cursor `112` while the cursor reads `124`). Either way the displayed
//! frame is the table built two passes before the cursor's, framed on the
//! pose before that.

use super::*;

/// The cursor-ring slot whose pose the displayed frame's framing stood on.
const FRAMING_RING_SLOT: u32 = DISPLAY_LAG_PASSES as u32 + 1;
/// The actor's anim-cursor ring (`+0x17A`, one halfword a pass, slot `0`
/// live) and ring-id ring (`+0x1FB`, the clip each slot played).
const RING_CURSOR: u32 = 0x17A;
const RING_ID: u32 = 0x1FB;
/// The SCUS sine and cosine tables the decoder turns the centroid by
/// (`lw a2,-0x47E4(0x80080000)` / `lw a1,-0x4808(0x80080000)`).
const SIN_TABLE_PTR: u32 = 0x8007_B81C;
const COS_TABLE_PTR: u32 = 0x8007_B7F8;

/// The `[parts][frames][9-byte TRS]` stream's translation triple for part
/// `k` of frame `f`, sign-extended from 12 bits (`0x8004A2AC..0x8004A37C`).
fn part_translation(ram: &[u8], stream: u32, parts: u32, f: u32, k: u32) -> [i32; 3] {
    let a = stream + 2 + (f * parts + k) * 9;
    let b = |i: u32| i32::from(game_anchors::u8_at(ram, a + i));
    let t = [
        b(0) | (b(2) & 0xF) << 8,
        b(1) | (b(2) & 0xF0) << 4,
        b(3) | (b(5) & 0xF) << 8,
    ];
    t.map(|v| if v & 0x800 != 0 { v - 0x1000 } else { v })
}

/// The body pair `FUN_8004998C` leaves on battle actor `actor` when it
/// decodes the actor's committed stream at `cursor` (12.4 sixteenths of a
/// keyframe). `None` past the stream's last frame, on the queued-clip arm
/// of the next-entry rule, or with a tilt `+0x44` (the arm at `0x8004A53C`
/// that re-derives the pair through a second rotation).
pub(super) fn body_pair_at(ram: &[u8], actor: u32, cursor: u16) -> Option<[i16; 2]> {
    let node = game_anchors::u32_at(ram, actor + 0x22C);
    if !in_ram(node) {
        return None;
    }
    let entry = game_anchors::u32_at(ram, node + 0x4C);
    let live = [
        game_anchors::u16_at(ram, actor + 0x34) as i16,
        game_anchors::u16_at(ram, actor + 0x38) as i16,
    ];
    body_pair_on(ram, actor, entry, cursor, live)
}

/// The body pair the pass `k` passes behind the RAM's decode left: cursor-ring
/// slot `k` decoded on the clip record the clip-record ring `+0x234` holds for
/// that slot, on the position ring's live pair for it. The record ring keeps
/// each pass's committed entry, so a slot older than a clip commit decodes on
/// its own clip's stream rather than the one now playing.
pub(super) fn body_pair_on_ring_slot(ram: &[u8], actor: u32, k: u32) -> Option<[i16; 2]> {
    body_pair_on_ring_slot_facing(ram, actor, k, None)
}

/// [`body_pair_on_ring_slot`] turned by `facing` instead of the heading the
/// RAM holds: a slot older than a re-face stood on the heading before it
/// ([`earlier_heading`]).
pub(super) fn body_pair_on_ring_slot_facing(
    ram: &[u8],
    actor: u32,
    k: u32,
    facing: Option<i32>,
) -> Option<[i16; 2]> {
    let entry = game_anchors::u32_at(ram, actor + super::ram_read::RING_RECORD + k * 4);
    let cursor = game_anchors::u16_at(ram, actor + RING_CURSOR + k * 2);
    let at = actor + POSITION_RING + k * 8;
    let live = [
        game_anchors::u32_at(ram, at) as i32 as i16,
        game_anchors::u32_at(ram, at + 4) as i32 as i16,
    ];
    let end = slot_end(ram, actor, k);
    body_trio_on_facing(ram, actor, entry, cursor, live, facing, end).map(|(pair, _)| pair)
}

/// What the decode of ring slot `k` blends its last frame toward
/// (`0x80049A98..0x80049BD0`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum SlotEnd {
    /// The decode holds the last frame (`move a1,t0` at `0x80049BCC`): no
    /// clip is staged (`+0x1DA >= 0x10`) or the actor's live HP `+0x14C` is
    /// `0`, read off the RAM.
    Holds,
    /// The clip ran out into itself ([`slot_loops`]): the blend runs toward
    /// its own first frame.
    Loops,
    /// The staged clip is not known from the rings.
    Unknown,
}

/// [`SlotEnd`] for ring slot `k` of actor `actor`.
pub(super) fn slot_end(ram: &[u8], actor: u32, k: u32) -> SlotEnd {
    if game_anchors::u8_at(ram, actor + 0x1DA) >= 0x10
        || game_anchors::u16_at(ram, actor + 0x14C) == 0
    {
        SlotEnd::Holds
    } else if slot_loops(ram, actor, k) {
        SlotEnd::Loops
    } else {
        SlotEnd::Unknown
    }
}

/// Whether the clip on ring slot `k` ran out into itself: the pass after it
/// (slot `k - 1`) plays the same record from an earlier cursor, an idle's
/// loop, and the decode had a clip to blend toward ([`SlotEnd::Holds`] is
/// not one). The decode on the stream's last frame blends toward the first
/// frame of the clip the staged byte `+0x1DA` names (`0x80049A98..0x80049B9C`),
/// and that clip is the one the next pass committed. A dead actor's clip
/// that ends parks its cursor on the last whole frame, an earlier cursor
/// than the blended one before it, and is no loop
/// (`minigame_muscle_dome_retail_tornado_flame`: Red Piura, HP `0`, ring
/// `448, 456`).
pub(super) fn slot_loops(ram: &[u8], actor: u32, k: u32) -> bool {
    let Some(newer) = k.checked_sub(1) else {
        return false;
    };
    if game_anchors::u8_at(ram, actor + 0x1DA) >= 0x10
        || game_anchors::u16_at(ram, actor + 0x14C) == 0
    {
        return false;
    }
    let record = |s: u32| game_anchors::u32_at(ram, actor + super::ram_read::RING_RECORD + s * 4);
    let cursor = |s: u32| game_anchors::u16_at(ram, actor + RING_CURSOR + s * 2);
    record(newer) == record(k) && cursor(newer) < cursor(k)
}

thread_local! {
    /// Each battle actor's heading `+0x46` and committed clip record
    /// (slot `0` of `+0x234`) in an earlier state of the same run
    /// ([`with_earlier_headings`]), keyed by the actor's address.
    static EARLIER_HEADINGS: std::cell::RefCell<Vec<(u32, u32, i32)>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Read a capture's observables with an earlier state of the same run's
/// actor headings in scope, as `(actor, clip record, heading)`: the scenario's
/// `strike_source`. A hit reaction re-faces its target, and the rings keep
/// no heading, so the RAM alone cannot turn a slot older than the re-face;
/// the earlier state still holds the heading that slot stood on. Outside the
/// scope every reader takes the RAM's heading.
pub fn with_earlier_headings<R>(headings: Vec<(u32, u32, i32)>, read: impl FnOnce() -> R) -> R {
    let before = EARLIER_HEADINGS.with(|c| c.replace(headings));
    let out = read();
    EARLIER_HEADINGS.with(|c| c.replace(before));
    out
}

/// The heading actor `actor` stood on in the earlier state of the run
/// ([`with_earlier_headings`]) while it played clip record `record`: `None`
/// outside the scope or where the earlier state had it on another clip.
pub(super) fn earlier_heading(actor: u32, record: u32) -> Option<i32> {
    EARLIER_HEADINGS.with(|c| {
        c.borrow()
            .iter()
            .find(|&&(a, r, _)| a == actor && r == record)
            .map(|&(_, _, h)| h)
    })
}

/// Every pool actor's `(address, committed clip record, heading)` in a
/// battle RAM image, for [`with_earlier_headings`].
pub fn actor_headings(ram: &[u8]) -> Vec<(u32, u32, i32)> {
    (0..8u32)
        .filter_map(|s| {
            let a = game_anchors::u32_at(ram, super::ACTOR_TABLE + s * 4);
            in_ram(a).then(|| {
                (
                    a,
                    game_anchors::u32_at(ram, a + super::ram_read::RING_RECORD),
                    i32::from(game_anchors::i16_at(ram, a + 0x46)),
                )
            })
        })
        .collect()
}

/// [`body_pair_at`] on clip record `entry` and live pair `live`.
fn body_pair_on(
    ram: &[u8],
    actor: u32,
    entry: u32,
    cursor: u16,
    live: [i16; 2],
) -> Option<[i16; 2]> {
    body_pair_on_facing(ram, actor, entry, cursor, live, None)
}

/// [`body_pair_on`] turned by `facing` where given.
fn body_pair_on_facing(
    ram: &[u8],
    actor: u32,
    entry: u32,
    cursor: u16,
    live: [i16; 2],
    facing: Option<i32>,
) -> Option<[i16; 2]> {
    body_trio_on_facing(ram, actor, entry, cursor, live, facing, SlotEnd::Unknown)
        .map(|(pair, _)| pair)
}

/// The display trio `+0x3C / +0x3E / +0x40` the pass `k` passes behind the
/// RAM's decode left on battle actor `actor`: [`body_pair_on_ring_slot`]
/// beside the height, the live `+0x36` raised by the pose centroid's Y at
/// the render scale (the decode's `+0x3E` store, `0x8004A430..0x8004A458`).
/// The ring keeps no height, so the live one stands in.
pub(super) fn body_trio_on_ring_slot(ram: &[u8], actor: u32, k: u32) -> Option<[i16; 3]> {
    let entry = game_anchors::u32_at(ram, actor + super::ram_read::RING_RECORD + k * 4);
    let cursor = game_anchors::u16_at(ram, actor + RING_CURSOR + k * 2);
    let at = actor + POSITION_RING + k * 8;
    let live = [
        game_anchors::u32_at(ram, at) as i32 as i16,
        game_anchors::u32_at(ram, at + 4) as i32 as i16,
    ];
    let end = slot_end(ram, actor, k);
    let (pair, cy) = body_trio_on_facing(ram, actor, entry, cursor, live, None, end)?;
    let live_y = game_anchors::i16_at(ram, actor + 0x36);
    Some([pair[0], live_y.wrapping_add(cy), pair[1]])
}

/// [`body_pair_on_facing`] with the height offset the same decode stores:
/// the centroid's Y at the render scale.
fn body_trio_on_facing(
    ram: &[u8],
    actor: u32,
    entry: u32,
    cursor: u16,
    live: [i16; 2],
    facing: Option<i32>,
    end: SlotEnd,
) -> Option<([i16; 2], i16)> {
    let node = game_anchors::u32_at(ram, actor + 0x22C);
    if !in_ram(node) || !in_ram(entry) {
        return None;
    }
    let stream = game_anchors::u32_at(ram, entry + 0x88);
    if !in_ram(stream) || game_anchors::i16_at(ram, actor + 0x44) != 0 {
        return None;
    }
    let parts = u32::from(game_anchors::u8_at(ram, stream));
    let frames = u32::from(game_anchors::u8_at(ram, stream + 1));
    let f = u32::from(cursor >> 4);
    let frac = i32::from(cursor & 0xF);
    if parts == 0 || f >= frames {
        return None;
    }
    // The next-entry rule (`0x80049A28..0x80049BD0`): the loop window's
    // start on its last frame while the loop counter `+0x21B` runs, else the
    // next frame; the stream's last frame blends toward the queued clip's
    // first frame, which only a ring slot whose clip came round again names
    // ([`slot_loops`]), or holds it ([`SlotEnd::Holds`]). That target is
    // frame `0` of the queued clip's stream whatever window the clip loops on
    // (`addiu a1,a0,0x2` at `0x80049BA4`), and with the actor's `+0x228`
    // clear the Z delta of every part takes the committed entry's `+0xE`
    // halfword (`0x80049BA8..0x80049BC8`, added at `0x80049D5C..0x80049D64`).
    let mut z_bias = 0i32;
    let next = if frac == 0 {
        f
    } else if f + 1 == u32::from(game_anchors::u8_at(ram, entry + 0x86))
        && game_anchors::u8_at(ram, actor + 0x21B) != 0
    {
        u32::from(game_anchors::u8_at(ram, entry + 0x85))
    } else if f + 1 < frames {
        f + 1
    } else if end == SlotEnd::Holds {
        f
    } else if end == SlotEnd::Loops {
        if game_anchors::u8_at(ram, actor + 0x228) == 0 {
            z_bias = i32::from(game_anchors::i16_at(ram, entry + 0xE));
        }
        0
    } else {
        return None;
    };
    // The per-part lerp (`sra` then `sh`), summed in halfwords
    // (`lhu` / `addu` / `sh` into scratch `+0x120..+0x124`) and divided by
    // the part count (`lh` / `div`, truncating).
    let mut sum = [0i16; 3];
    for k in 0..parts {
        let c = part_translation(ram, stream, parts, f, k);
        let n = part_translation(ram, stream, parts, next, k);
        for i in 0..3 {
            let bias = if i == 2 { z_bias } else { 0 };
            let v = c[i] + (((n[i] - c[i] + bias) * frac) >> 4);
            sum[i] = sum[i].wrapping_add(v as i16);
        }
    }
    let [cx, cy, cz] = sum.map(|s| i32::from(s) / parts as i32);
    let facing = facing.unwrap_or_else(|| i32::from(game_anchors::i16_at(ram, actor + 0x46)));
    if !(0..=0xFFF).contains(&facing) {
        return None;
    }
    let sin = game_anchors::u32_at(ram, SIN_TABLE_PTR);
    let cos = game_anchors::u32_at(ram, COS_TABLE_PTR);
    if !in_ram(sin) || !in_ram(cos) {
        return None;
    }
    let at = |table: u32, i: i32| i32::from(game_anchors::i16_at(ram, table + (i as u32) * 2));
    let scale = i32::from(game_anchors::u16_at(ram, node + 0x72));
    let x = ((at(sin, facing) * cz) >> 12) + ((at(cos, 0xFFF - facing) * cx) >> 12);
    let z = ((at(sin, 0xFFF - facing) * cx) >> 12) + ((at(cos, facing) * cz) >> 12);
    let live_x = i32::from(live[0] as u16);
    let live_z = i32::from(live[1] as u16);
    Some((
        [
            (live_x + ((x * scale) >> 12)) as i16,
            (live_z + ((z * scale) >> 12)) as i16,
        ],
        ((cy * scale) >> 12) as i16,
    ))
}

/// The body pair the displayed frame's framing read for battle actor
/// `actor`: the decode of its cursor-ring slot [`FRAMING_RING_SLOT`],
/// when that slot played the clip the actor still plays (a clip change
/// inside the window puts the older pose on another stream).
pub(super) fn displayed_framing_body(ram: &[u8], actor: u32) -> Option<[i16; 2]> {
    let id_now = game_anchors::u8_at(ram, actor + RING_ID);
    if (1..=FRAMING_RING_SLOT).any(|s| game_anchors::u8_at(ram, actor + RING_ID + s) != id_now) {
        return None;
    }
    let cursor = game_anchors::u16_at(ram, actor + RING_CURSOR + FRAMING_RING_SLOT * 2);
    body_pair_at(ram, actor, cursor)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// An earlier state's heading answers only inside its scope and only on
    /// the clip record that state held the actor on
    /// (`battle_ropeway_party_gala_flying_knee_late`'s target: idle record
    /// `0x800B18AC` at heading `2592` in the `_mid` state, `2868` after the
    /// hit re-faced it).
    #[test]
    fn an_earlier_heading_answers_on_its_own_clip_record_inside_its_scope() {
        let actor = 0x800F_0000;
        assert_eq!(earlier_heading(actor, 0x800B_18AC), None);
        with_earlier_headings(vec![(actor, 0x800B_18AC, 2592)], || {
            assert_eq!(earlier_heading(actor, 0x800B_18AC), Some(2592));
            assert_eq!(earlier_heading(actor, 0x800B_5020), None, "another clip");
            assert_eq!(earlier_heading(actor + 0x400, 0x800B_18AC), None);
        });
        assert_eq!(earlier_heading(actor, 0x800B_18AC), None, "out of scope");
    }

    fn put(ram: &mut [u8], va: u32, bytes: &[u8]) {
        let o = (va & 0x1F_FFFF) as usize;
        ram[o..o + bytes.len()].copy_from_slice(bytes);
    }

    const ACTOR: u32 = 0x800E_0000;

    /// Two parts over two frames, facing `0`, the scratch sine tables'
    /// `0` / `0xFFF` rows retail's tables carry (`sin 0xFFF = -6`).
    fn fight() -> Vec<u8> {
        let mut ram = vec![0u8; 0x20_0000];
        let (node, entry, stream) = (0x800E_1000u32, 0x800E_2000u32, 0x800E_3000u32);
        let (sin, cos) = (0x800E_4000u32, 0x800E_6000u32);
        put(&mut ram, ACTOR + 0x22C, &node.to_le_bytes());
        put(&mut ram, node + 0x4C, &entry.to_le_bytes());
        put(&mut ram, entry + 0x88, &stream.to_le_bytes());
        put(&mut ram, node + 0x72, &4096u16.to_le_bytes());
        put(&mut ram, ACTOR + 0x34, &100u16.to_le_bytes());
        put(&mut ram, ACTOR + 0x38, &200u16.to_le_bytes());
        put(&mut ram, SIN_TABLE_PTR, &sin.to_le_bytes());
        put(&mut ram, COS_TABLE_PTR, &cos.to_le_bytes());
        put(&mut ram, sin + 0xFFF * 2, &(-6i16).to_le_bytes());
        put(&mut ram, cos, &4096i16.to_le_bytes());
        put(&mut ram, cos + 0xFFF * 2, &4096i16.to_le_bytes());
        put(&mut ram, stream, &[2, 2]);
        // (x, 0, z) per part, small and positive: no high nibbles.
        let frames = [[(10u8, 20u8), (30, 40)], [(18, 28), (38, 48)]];
        for (f, parts) in frames.iter().enumerate() {
            for (k, &(x, z)) in parts.iter().enumerate() {
                let a = stream + 2 + ((f * 2 + k) * 9) as u32;
                put(&mut ram, a, &[x, 0, 0, z, 0, 0, 0, 0, 0]);
            }
        }
        ram
    }

    /// The decode's body pair: the parts' lerped translations summed and
    /// divided by the part count, turned by the heading through the
    /// tables, added to the live pair.
    #[test]
    fn a_cursor_decodes_to_the_body_pair_the_draw_leaves() {
        let ram = fight();
        // Frame 0 alone: centroid (20, 30).
        assert_eq!(body_pair_at(&ram, ACTOR, 0), Some([120, 229]));
        // Half way to frame 1: centroid (24, 34); the `sin 0xFFF` row
        // turns the X term into Z by `(-6 * 24) >> 12 = -1`.
        assert_eq!(body_pair_at(&ram, ACTOR, 8), Some([124, 233]));
        // The last frame blends toward the queued clip: not read.
        assert_eq!(body_pair_at(&ram, ACTOR, 0x18), None);
    }

    /// A ring slot decodes on the clip record and live pair the rings hold
    /// for it, not on the clip now playing: after a commit, slot `1` is the
    /// clip before's pose where the live entry is the new clip's.
    #[test]
    fn a_ring_slot_decodes_on_its_own_clip_record_and_pair() {
        let mut ram = fight();
        // The live clip is an empty stream; slot 1 still holds the fight's.
        let (now, now_stream) = (0x800E_5000u32, 0x800E_5100u32);
        put(&mut ram, 0x800E_1000 + 0x4C, &now.to_le_bytes());
        put(&mut ram, now + 0x88, &now_stream.to_le_bytes());
        put(
            &mut ram,
            ACTOR + super::super::ram_read::RING_RECORD,
            &now.to_le_bytes(),
        );
        put(
            &mut ram,
            ACTOR + super::super::ram_read::RING_RECORD + 4,
            &0x800E_2000u32.to_le_bytes(),
        );
        put(&mut ram, ACTOR + RING_CURSOR + 2, &8u16.to_le_bytes());
        put(&mut ram, ACTOR + POSITION_RING + 8, &140i32.to_le_bytes());
        put(
            &mut ram,
            ACTOR + POSITION_RING + 12,
            &(-10i32).to_le_bytes(),
        );
        assert_eq!(
            body_pair_at(&ram, ACTOR, 8),
            None,
            "the live clip has no frames"
        );
        // Centroid (24, 34) as above, on slot 1's pair.
        assert_eq!(body_pair_on_ring_slot(&ram, ACTOR, 1), Some([164, 23]));
    }

    /// A slot on the stream's last frame whose next pass replays the clip
    /// from an earlier cursor blends toward frame `0` with the entry's `+0xE`
    /// on the Z delta while the actor lives, and holds the last frame once
    /// its HP is `0` (`0x80049AAC..0x80049AB4`): a dead body's ended clip
    /// parks on its last whole frame, which reads as a loop by the cursors
    /// alone.
    #[test]
    fn a_last_frame_slot_blends_on_a_loop_and_holds_on_a_dead_actor() {
        let mut ram = fight();
        let entry = 0x800E_2000u32;
        for s in 0..2u32 {
            put(
                &mut ram,
                ACTOR + super::super::ram_read::RING_RECORD + s * 4,
                &entry.to_le_bytes(),
            );
        }
        put(&mut ram, ACTOR + RING_CURSOR, &0x10u16.to_le_bytes());
        put(&mut ram, ACTOR + RING_CURSOR + 2, &0x18u16.to_le_bytes());
        put(&mut ram, ACTOR + POSITION_RING + 8, &140i32.to_le_bytes());
        put(
            &mut ram,
            ACTOR + POSITION_RING + 12,
            &(-10i32).to_le_bytes(),
        );
        put(&mut ram, entry + 0xE, &16i16.to_le_bytes());
        put(&mut ram, ACTOR + 0x14C, &5u16.to_le_bytes());
        assert_eq!(slot_end(&ram, ACTOR, 1), SlotEnd::Loops);
        // Centroid (24, 42): Z takes (16 * 8) >> 4 = 8 over the plain lerp.
        assert_eq!(body_pair_on_ring_slot(&ram, ACTOR, 1), Some([164, 31]));
        put(&mut ram, ACTOR + 0x228, &[1]);
        assert_eq!(body_pair_on_ring_slot(&ram, ACTOR, 1), Some([164, 23]));
        put(&mut ram, ACTOR + 0x14C, &0u16.to_le_bytes());
        assert_eq!(slot_end(&ram, ACTOR, 1), SlotEnd::Holds);
        assert!(!slot_loops(&ram, ACTOR, 1));
        // Frame 1 whole: centroid (28, 38).
        assert_eq!(body_pair_on_ring_slot(&ram, ACTOR, 1), Some([168, 27]));
    }

    /// The displayed frame's framing reads ring slot `3`, and only while
    /// the ring played one clip across the window.
    #[test]
    fn the_displayed_framing_reads_the_pose_three_passes_back() {
        let mut ram = fight();
        let ring = |s: u32| ACTOR + RING_CURSOR + s * 2;
        for (s, c) in [(0u32, 20u16), (1, 16), (2, 12), (3, 8)] {
            put(&mut ram, ring(s), &c.to_le_bytes());
        }
        assert_eq!(displayed_framing_body(&ram, ACTOR), Some([124, 233]));
        put(&mut ram, ACTOR + RING_ID + 2, &[9]);
        assert_eq!(displayed_framing_body(&ram, ACTOR), None);
    }
}
