//! The damage numerals the **displayed** frame drew, read off the two
//! packet arenas' digit quads.

use super::*;

/// The readout's digit quad `FUN_801DF6B8` emits per cell: a `POLY_FT4`
/// (tag length `9`) in colour `0x2C808080`, its texels a 24-texel cell of
/// the glyph row `v = 64`.
const DIGIT_COLOUR: u32 = 0x2C80_8080;
const DIGIT_ROW_V: u8 = 64;
/// The combo cluster's digits share the quad; they sit on rows from `142`
/// down, where no numeral is drawn (the readout's rest row is `32` and its
/// runs rise toward it).
const CLUSTER_TOP_Y: i16 = 140;

/// One digit quad: top-left, extent, digit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DigitQuad {
    pub x: i16,
    pub y: i16,
    pub w: i16,
    pub digit: u8,
    pub(super) addr: u32,
}

/// Every numeral digit quad in main RAM, in address order.
pub(super) fn digit_quads(ram: &[u8]) -> Vec<DigitQuad> {
    let mut out = Vec::new();
    let len = ram.len().min(0x20_0000);
    let mut off = 0usize;
    while off + 0x28 <= len {
        let w0 = u32::from_le_bytes(ram[off..off + 4].try_into().unwrap());
        let w1 = u32::from_le_bytes(ram[off + 4..off + 8].try_into().unwrap());
        if w0 >> 24 == 9 && w1 == DIGIT_COLOUR {
            let h = |o: usize| i16::from_le_bytes([ram[off + o], ram[off + o + 1]]);
            let (x0, y0, x1, y2) = (h(8), h(10), h(16), h(26));
            let (u0, v0, v2) = (ram[off + 12], ram[off + 13], ram[off + 29]);
            if v0 == DIGIT_ROW_V
                && v2 == DIGIT_ROW_V + 23
                && u0 % 24 == 0
                && y0 < CLUSTER_TOP_Y
                && x1 >= x0
                && y2 >= y0
            {
                out.push(DigitQuad {
                    x: x0,
                    y: y0,
                    w: x1 - x0 + 1,
                    digit: (u0 / 24 + 1) % 10,
                    addr: 0x8000_0000 + off as u32,
                });
            }
        }
        off += 4;
    }
    out
}

/// The two arenas' numeral quads, split at the widest address gap: the
/// lower and the higher arena. `None` unless both hold the same number of
/// digits.
fn arena_runs(ram: &[u8]) -> Option<(Vec<DigitQuad>, Vec<DigitQuad>)> {
    let quads = digit_quads(ram);
    if quads.len() < 2 {
        return None;
    }
    let cut = (1..quads.len()).max_by_key(|&i| quads[i].addr - quads[i - 1].addr)?;
    let (a, b) = quads.split_at(cut);
    (a.len() == b.len()).then(|| (a.to_vec(), b.to_vec()))
}

/// Is the packet at `addr` linked into the ordering table whose bucket
/// array starts at `table`? A tag word's low 24 bits name the next packet,
/// so the walk runs the links backwards from the packet until it reaches a
/// bucket; the two tables' bucket arrays sit `0x416C` bytes apart, which
/// bounds one array.
fn linked_into(prev: &std::collections::HashMap<u32, u32>, addr: u32, table: u32) -> bool {
    let mut at = addr & 0x00FF_FFFF;
    for _ in 0..0x4000 {
        let Some(&p) = prev.get(&at) else {
            return false;
        };
        let full = 0x8000_0000 | p;
        if (table..table + 0x4000).contains(&full) {
            return true;
        }
        at = p;
    }
    false
}

/// The numeral cells the displayed frame drew: the older arena's quads
/// when the screen shows the older table ([`DisplayPhase::back`] `1`), and
/// those taken one more pass back - each corner stepped back by the older
/// pass's own move - when it shows the pass before it (`2`). The newer
/// arena is the one linked into the newest ordering table
/// ([`DisplayPhase::newest`]). A newer cell on the rest row `32` over an
/// older one below it stood higher than the row lets it draw, so its step
/// back is unknown and the cells are not read (the age seat,
/// [`popup_age_seat`], stands in). The test is cell by cell: the arenas
/// carry every live numeral, and an older numeral resting on the row beside
/// a younger one still rising is two known runs, not one unknown
/// (`battle_jou_party_vahn_chain_late`'s `346` at rest over its `464`).
pub fn displayed_popup_cells(ram: &[u8]) -> Option<Vec<DigitQuad>> {
    let (a, b) = arena_runs(ram)?;
    let phase = display_phase(ram);
    let table = phase.newest?;
    let len = ram.len().min(0x20_0000) & !3;
    let mut prev = std::collections::HashMap::new();
    for off in (0..len).step_by(4) {
        let w = u32::from_le_bytes(ram[off..off + 4].try_into().unwrap());
        let next = w & 0x00FF_FFFF;
        if next < 0x20_0000 && next != 0 && w >> 24 <= 0x10 {
            prev.insert(next, off as u32);
        }
    }
    let (older, newer) = match (
        linked_into(&prev, a[0].addr, table),
        linked_into(&prev, b[0].addr, table),
    ) {
        (true, false) => (b, a),
        (false, true) => (a, b),
        _ => return None,
    };
    if phase.back == 1 {
        return Some(older);
    }
    if rest_row_unknown(&older, &newer) {
        return None;
    }
    Some(step_back(&older, &newer))
}

/// Whether a cell pair's step back is unknown: the newer pass drew it on
/// the rest row `32` and the older one below it, so the newer stood higher
/// than the row let it draw. Cell by cell, so a numeral resting on the row
/// beside one still rising is not one.
pub(super) fn rest_row_unknown(older: &[DigitQuad], newer: &[DigitQuad]) -> bool {
    older.iter().zip(newer).any(|(o, n)| n.y <= 32 && o.y > 32)
}

/// Each of the older run's cells taken one more pass back, by the move the
/// older pass made from the newer one's: corners and extent, bounded by the
/// rest row `32` and the 24-px cap as `FUN_801DF6B8` bounds the draw.
pub(super) fn step_back(older: &[DigitQuad], newer: &[DigitQuad]) -> Vec<DigitQuad> {
    older
        .iter()
        .zip(newer)
        .map(|(o, n)| DigitQuad {
            x: 2 * o.x - n.x,
            y: (2 * o.y - n.y).max(32),
            w: (2 * o.w - n.w).clamp(1, 24),
            ..*o
        })
        .collect()
}

/// `x:y:w:digit,...` for `LEGAIA_SEAT_POPUP_CELLS`.
pub fn popup_cells_to_env(cells: &[DigitQuad]) -> String {
    cells
        .iter()
        .map(|c| format!("{}:{}:{}:{}", c.x, c.y, c.w, c.digit))
        .collect::<Vec<_>>()
        .join(",")
}

/// One numeral the displayed frame drew, as `FUN_801DF6B8` lays it out: the
/// struck body's display trio the pass before it left, the value, and the
/// ring timer before and the step of the displayed pass
/// (`LEGAIA_SEAT_POPUP_LAW`). The image child projects it under its own
/// camera, which stands on the displayed pass's walked-back pose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct PopupLawSeat {
    pub trio: [i16; 3],
    pub value: u16,
    pub age: u16,
    pub step: u8,
}

/// An arena's digit quads split into numerals: each numeral's cells are
/// emitted units first, right to left, on one row and one size.
pub(super) fn numeral_runs(quads: &[DigitQuad]) -> Vec<(u16, Vec<DigitQuad>)> {
    let mut runs: Vec<Vec<DigitQuad>> = Vec::new();
    for q in quads {
        match runs.last_mut() {
            Some(r)
                if r.last()
                    .is_some_and(|p| p.y == q.y && p.w == q.w && q.x < p.x && r.len() < 5) =>
            {
                r.push(*q)
            }
            _ => runs.push(vec![*q]),
        }
    }
    runs.into_iter()
        .map(|r| {
            let value = r
                .iter()
                .rev()
                .fold(0u32, |v, q| v * 10 + u32::from(q.digit))
                .min(u32::from(u16::MAX)) as u16;
            (value, r)
        })
        .collect()
}

/// The numerals of a frame two passes behind the RAM's, laid out by the
/// renderer's own law rather than stepped back corner by corner
/// ([`step_back`]): each cell's centre is the projection of the struck
/// body's display trio as the pass before the displayed one left it
/// (`lhu 0x3c/0x3e/0x40` off the `ctx[+0x318 + 2 * slot]` actor at
/// `0x801DF740..0x801DF780`, stored by the previous pass's decode
/// `FUN_8004998C`), raised by the timer before the pass's step
/// (`0x801DF784..0x801DF7B4`), and its size the projected square of half
/// the stepped timer (`0x801DF7C8..0x801DF818`). The ring's timers are the
/// newest pass's, so the displayed pass's stand the two newest passes'
/// steps back; the trio is the actor's ring slot behind the displayed pass.
///
/// Each numeral the newest arena drew is matched to its ring slot: a live
/// slot by its value, a slot the newest draw retired (value zeroed, timer
/// past `0x240`) by the arena's leftover run, newest slot first. `None`
/// unless the screen shows the pass two back and every run is matched, or
/// the older arena drew a numeral the newer one did not.
pub fn displayed_popup_law(ram: &[u8]) -> Option<Vec<PopupLawSeat>> {
    let (a, b) = arena_runs(ram)?;
    let phase = display_phase(ram);
    if phase.back != 2 {
        return None;
    }
    let table = phase.newest?;
    let len = ram.len().min(0x20_0000) & !3;
    let mut prev = std::collections::HashMap::new();
    for off in (0..len).step_by(4) {
        let w = u32::from_le_bytes(ram[off..off + 4].try_into().unwrap());
        let next = w & 0x00FF_FFFF;
        if next < 0x20_0000 && next != 0 && w >> 24 <= 0x10 {
            prev.insert(next, off as u32);
        }
    }
    let (older, newer) = match (
        linked_into(&prev, a[0].addr, table),
        linked_into(&prev, b[0].addr, table),
    ) {
        (true, false) => (b, a),
        (false, true) => (a, b),
        _ => return None,
    };
    let mut runs = numeral_runs(&newer);
    if numeral_runs(&older).len() > runs.len() {
        return None;
    }
    let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
    if !in_ram(ctx) {
        return None;
    }
    let history = recent_pass_steps(ram);
    let steps: [i32; 3] = std::array::from_fn(|k| {
        let ring = body_ring_step(ram, k as u32);
        i32::from(ring.unwrap_or(history[k]).max(1))
    });
    let cursor = u32::from(game_anchors::u8_at(ram, ctx + 0x262));
    let back = u32::from(phase.back);
    let mut out = Vec::new();
    for i in (0..8u32).rev() {
        let slot = (cursor + i) & 7;
        let value = game_anchors::u32_at(ram, ctx + 0x83C + 4 * slot);
        let timer = game_anchors::u32_at(ram, ctx + 0x85C + 4 * slot) as i32;
        if timer <= 0 {
            continue;
        }
        let run = if value != 0 {
            let k = runs.iter().position(|(v, _)| u32::from(*v) == value)?;
            runs.remove(k)
        } else if !runs.is_empty() && !runs.iter().all(|(v, _)| ring_holds(ram, ctx, *v)) {
            let k = runs.iter().position(|(v, _)| !ring_holds(ram, ctx, *v))?;
            runs.remove(k)
        } else {
            continue;
        };
        let post = timer - 0x10 * (steps[0] + steps[1]);
        let step = steps[2];
        let before = post - 0x10 * step;
        if post <= 0 || before < 0 {
            continue;
        }
        let actor_byte = u32::from(game_anchors::u16_at(ram, ctx + 0x318 + 2 * slot)).min(7);
        let actor = game_anchors::u32_at(ram, ACTOR_TABLE + actor_byte * 4);
        if !in_ram(actor) {
            return None;
        }
        let trio = super::framing_body::body_trio_on_ring_slot(ram, actor, back + 1)?;
        out.push(PopupLawSeat {
            trio,
            value: run.0,
            age: (before / 0x10) as u16,
            step: step as u8,
        });
    }
    (runs.is_empty() && !out.is_empty()).then_some(out)
}

/// Whether a live ring slot carries `value`.
fn ring_holds(ram: &[u8], ctx: u32, value: u16) -> bool {
    (0..8u32).any(|s| game_anchors::u32_at(ram, ctx + 0x83C + 4 * s) == u32::from(value))
}

/// `x:y:z:value:age:step,...` for `LEGAIA_SEAT_POPUP_LAW`.
pub fn popup_law_to_env(seats: &[PopupLawSeat]) -> String {
    seats
        .iter()
        .map(|s| {
            format!(
                "{}:{}:{}:{}:{}:{}",
                s.trio[0], s.trio[1], s.trio[2], s.value, s.age, s.step
            )
        })
        .collect::<Vec<_>>()
        .join(",")
}
