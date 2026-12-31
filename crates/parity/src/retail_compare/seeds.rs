//! Retail-side seed readers: the facts each comparison seeds the engine with,
//! read out of a state's RAM / VRAM (ambient headings and stream turns, the
//! clear colour, scroll rects and panels, object models, walkers, morph
//! weights, fog, CLUT cell FX, the pause menu and the camera block), each with
//! its environment hand-off.

use super::*;

/// Motion-VM ops that write `+0x26`: the directional steps `0x03` / `0x19`
/// / `0x20`, the ramps `0x04` / `0x0D`, the home-relative step `0x06` and
/// the AABB wander `0x18` (`docs/subsystems/motion-vm.md`).
pub(super) const AMBIENT_HEADING_OPS: [u8; 7] = [0x03, 0x04, 0x06, 0x0D, 0x18, 0x19, 0x20];

/// Whether actor node `n`'s heading is the ambient motion VM's: the VM is
/// dispatched on it (`+0x10 & 0x80`), no script or pursue context holds it
/// (`+0x10 & 0x500`, the busy test the interpreter defers to), and the
/// variant its PC sits in (`*(+0x80) + *(+0x84)`, the variant table
/// `[u16 selector][s16 delta]` the preamble walks) carries a heading op
/// before its loop-back `0x01`.
pub fn retail_ambient_heading(ram: &[u8], n: u32) -> bool {
    game_anchors::u32_at(ram, n + 0x10) & 0x500 == 0 && retail_stream_turns(ram, n)
}

/// Whether node `n` runs an ambient motion stream that walks or turns it
/// (`+0x10 & 0x80`, a heading op in the variant its PC sits in), whatever
/// holds it now: an engaged wanderer stopped where its walks left it.
pub fn retail_stream_turns(ram: &[u8], n: u32) -> bool {
    retail_stream_heading_op(ram, n).is_some()
}

/// Node `n`'s ambient stream (`+0x10 & 0x80`, the stream `+0x80`): the
/// code start of the variant its PC sits in (`*(+0x80) + *(+0x84)`, the
/// variant table `[u16 selector][s16 delta]` the preamble walks) and the PC.
fn stream_variant_code(ram: &[u8], n: u32) -> Option<(u32, u32)> {
    let flags = game_anchors::u32_at(ram, n + 0x10);
    if flags & 0x80 == 0 {
        return None;
    }
    let stream = game_anchors::u32_at(ram, n + 0x80);
    if !(0x8000_0000..0x8020_0000).contains(&stream) {
        return None;
    }
    let pc = stream + u32::from(game_anchors::u16_at(ram, n + 0x84));
    let mut header = stream;
    for _ in 0..64 {
        let selector = game_anchors::u16_at(ram, header);
        let delta = game_anchors::i16_at(ram, header + 2);
        let end = if selector == 0xFFFF || delta <= 0 {
            u32::MAX
        } else {
            header + delta as u32
        };
        if (header + 4..end).contains(&pc) {
            return Some((header + 4, pc));
        }
        if end == u32::MAX {
            break;
        }
        header = end;
    }
    None
}

/// The heading node `n`'s op-`0x04` facing ramp drew `passes` stream ticks
/// before the RAM's: `None` when its PC is not on an op `0x04` whose leg the
/// stream reached from another op-`0x04` leg.
///
/// The ramp is not undone from `+0x26` alone. Its step `arc / remaining`
/// truncates, so two headings a unit apart can step to the same one. It is
/// replayed from the leg's start instead: the op before it in the variant
/// (the last one before the loop-back `0x01` when the PC is on the first)
/// is a ramp whose terminal tick stores its compass entry verbatim, and the
/// cursor `+0x8B` counts the ticks this leg has stepped since
/// (`0x800385D0..0x800386A0`, the cursor unit-per-tick, not frame-scaled).
/// The terminal tick runs the next op in the same tick, so a leg spends
/// `b2 & 0x7F` ticks and the one before a cursor-`c` leg ended `c` ticks
/// back: a displayed pass further back than that is on the previous leg,
/// that many steps short of its end. The replay of the live leg must land
/// on the RAM's `+0x26`, or the seat keeps the RAM's word.
///
/// `conc3`'s Mist rings over the plaza basin (records `14`, `16`, `17` and
/// `18`, `04 04 0C` / `04 00 0C`) are such legs:
/// `conc3_ceremony_mist_monsters_displayed` holds record `18` at cursor `4`
/// on `2728`, and the displayed pass drew `2388`.
// REF: FUN_80038158 (case `0x04`, `0x8003859C`)
pub(super) fn displayed_ramp_heading(ram: &[u8], n: u32, passes: u32) -> Option<u16> {
    use legaia_engine_motion_vm::ambient_motion::heading_lut_retail;
    use legaia_engine_motion_vm::motion_vm::rotate_step;
    use legaia_scene_formats::man_motion::op_width;
    let (code, pc) = stream_variant_code(ram, n)?;
    // The variant's ops up to its loop-back, and which one the PC is on.
    let mut ops = Vec::new();
    let mut at = code;
    for _ in 0..256 {
        let op = game_anchors::u8_at(ram, at);
        match (op, op_width(op)) {
            (0x01, _) | (_, None) => break,
            (_, Some(w)) => {
                ops.push(at);
                at += w as u32;
            }
        }
    }
    let i = ops.iter().position(|&a| a == pc)?;
    let before = |k: usize| ops[(k + ops.len() - 1) % ops.len()];
    // A ramp leg's heading after `steps` ticks, from the compass entry the
    // ramp before it landed on; `None` unless both are op-`0x04` legs.
    let leg = |at: u32, steps: u32| -> Option<u16> {
        let prev = ops[(ops.iter().position(|&a| a == at)? + ops.len() - 1) % ops.len()];
        if prev == at
            || game_anchors::u8_at(ram, at) != 0x04
            || game_anchors::u8_at(ram, prev) != 0x04
        {
            return None;
        }
        let b1 = game_anchors::u8_at(ram, at + 1);
        let frames = u32::from(game_anchors::u8_at(ram, at + 2) & 0x7F);
        if steps > frames {
            return None;
        }
        let target = heading_lut_retail(b1);
        let decreasing = b1 & 0x80 != 0;
        let start = heading_lut_retail(game_anchors::u8_at(ram, prev + 1));
        Some((0..steps).fold(start, |h, c| {
            rotate_step(h, target, decreasing, 1, frames - c)
        }))
    };
    let cursor = u32::from(game_anchors::u8_at(ram, n + 0x8B));
    if cursor == 0 || leg(pc, cursor)? != game_anchors::u16_at(ram, n + 0x26) {
        return None;
    }
    if cursor >= passes {
        return leg(pc, cursor - passes);
    }
    let prev = before(i);
    let frames = u32::from(game_anchors::u8_at(ram, prev + 2) & 0x7F);
    leg(prev, (frames + cursor).checked_sub(passes)?)
}

/// The heading node `n`'s op-`0x18` wander drew `passes` stream ticks before
/// the RAM's, while the RAM catches it turning: the default-move record's
/// phase byte (`0x801C6470[+0x50]`, byte 2) is `1`, the picked compass point is
/// `+0x86` bits 12-13, and each tick turns `0x1000 >> (bits + 2)` along the
/// shorter arc (`bits` the operands' high bits). A picked direction is a
/// cardinal, so the turn started on one: a displayed pass that would stand
/// past the last cardinal behind it is left to the RAM's word, since the turn
/// may have started there or come through it.
///
/// `izumi_hunters_field`'s hunter (flat `11`) holds `3968`, `128` short of the
/// `0` it picked, and the displayed pass drew `3712`.
// REF: FUN_80038158 (case `0x18`, `0x80038B90`)
pub(super) fn displayed_wander_heading(ram: &[u8], n: u32, passes: u32) -> Option<u16> {
    use legaia_engine_motion_vm::ambient_motion::heading_lut_retail;
    let (_, pc) = stream_variant_code(ram, n)?;
    if game_anchors::u8_at(ram, pc) != 0x18 {
        return None;
    }
    let flat = u32::from(game_anchors::u16_at(ram, n + 0x50));
    if game_anchors::u8_at(ram, DEFAULT_MOVE_ARENA + flat * 4 + 2) != 1 {
        return None;
    }
    let bits = (1..5).fold(0u32, |b, i| {
        b << 1 | u32::from(game_anchors::u8_at(ram, pc + i) >> 7)
    });
    let step = 0x1000u16.checked_shr(bits + 2)?;
    let target = heading_lut_retail(((game_anchors::u16_at(ram, n + 0x86) >> 11) & 6) as u8);
    let h = game_anchors::u16_at(ram, n + 0x26) & 0x0FFF;
    let ahead = target.wrapping_sub(h) & 0x0FFF;
    let back = step.checked_mul(passes as u16)?;
    // Travelled since the last cardinal behind it, along the arc it runs.
    let behind = if ahead <= 0x800 { h } else { h.wrapping_neg() } & 0x3FF;
    if ahead == 0 || behind < back {
        return None;
    }
    Some(
        if ahead <= 0x800 {
            h.wrapping_sub(back)
        } else {
            h.wrapping_add(back)
        } & 0x0FFF,
    )
}

/// The first heading op of the variant node `n`'s ambient stream PC sits in
/// (`None` when the node runs no ambient stream or the variant never turns
/// it): which op makes `+0x26` stream history.
pub fn retail_stream_heading_op(ram: &[u8], n: u32) -> Option<u8> {
    use legaia_scene_formats::man_motion::op_width;
    let (code, _) = stream_variant_code(ram, n)?;
    let mut at = code;
    for _ in 0..256 {
        if at >= 0x8020_0000 {
            break;
        }
        let op = game_anchors::u8_at(ram, at);
        if AMBIENT_HEADING_OPS.contains(&op) {
            return Some(op);
        }
        match (op, op_width(op)) {
            (0x01, _) | (_, None) => break,
            (_, Some(w)) => at += w as u32,
        }
    }
    None
}

/// The heading `+0x26` of every actor the field actor tick (`FUN_8003BC08`)
/// runs, keyed by its flat MAN index `+0x50` (first node per index).
pub fn retail_actor_facings(ram: &[u8]) -> Vec<ActorFacing> {
    let player = game_anchors::player_ptr(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            seen.insert(flat).then(|| ActorFacing {
                flat,
                facing: game_anchors::i16_at(ram, n + 0x26),
                x: game_anchors::i16_at(ram, n + 0x14),
                z: game_anchors::i16_at(ram, n + 0x18),
                y: game_anchors::i16_at(ram, n + 0x16),
                model: game_anchors::i16_at(ram, n + 0x64),
                flags: game_anchors::u32_at(ram, n + 0x10),
                ambient: retail_ambient_heading(ram, n),
                ambient_op: retail_stream_heading_op(ram, n),
                watch: super::npc_census::retail_watch(ram, n),
            })
        })
        .collect()
}

/// The draw environment's clear colour bytes (`r0 / g0 / b0`).
pub(super) const DRAW_ENV_CLEAR: u32 = 0x8007_BF5D;

/// The clear colour a field state's frame is filled with wherever no
/// primitive lands: the draw environment's `r0 / g0 / b0` (`0x8007BF5D..5F`),
/// which op `4C 13` writes and the MAN loader zeroes. It is the system
/// script's history - `town01`'s entry loop sets cave brown inside its cliff
/// box only on a pass the player is free for, and the opening holds the
/// player from the install pass on (the `rim_elm_zoom_intro` capture's system
/// context is still parked on its install-pass PC, the colour black) - which
/// a seed that runs the loop before the resume cannot reproduce. The image
/// child writes it over the engine's on the frame it captures.
pub fn retail_clear_rgb(ram: &[u8]) -> [u8; 3] {
    [0, 1, 2].map(|i| game_anchors::u8_at(ram, DRAW_ENV_CLEAR + i))
}

/// The pointer to the overworld curvature table (`FUN_800271A8`'s first
/// buffer).
const CURVATURE_TABLE_PTR: u32 = 0x8007_BB04;

/// The build offset of a state's overworld curvature table, in screen rows:
/// its entry `0`, the zero vector's `SY - 0x78`, which is the `OFY` the
/// table was built under less `120`. `0` after a scene load; `-6` in a state
/// whose player has opened the map display since
/// (`legaia_render_kernels::overworld_curvature::REBUILD_BIAS`,
/// `sebucus_overworld_resident`). That is pad history the seat does not
/// replay, so the image child takes it as `LEGAIA_SEAT_CURVE_BIAS`. `None`
/// when no table is allocated.
pub fn retail_curve_bias(ram: &[u8]) -> Option<i16> {
    let ptr = game_anchors::u32_at(ram, CURVATURE_TABLE_PTR);
    let end = 0x8000_0000u32 + ram.len() as u32;
    if !(0x8001_0000..end.saturating_sub(2)).contains(&ptr) {
        return None;
    }
    let bias = game_anchors::i16_at(ram, ptr);
    (-16..=16).contains(&bias).then_some(bias)
}

/// The field pager's state word `_DAT_801F2734` (`0x19` = a page waits).
const PAGER_STATE: u32 = 0x801F_2734;
/// The pager's automatic-press countdown `_DAT_80073F00`.
const PAGER_AUTO_PRESS: u32 = 0x8007_3F00;
/// The cursor sprite primitive's kind-1 frame index / timer
/// (`0x801C6000 + 4`, `0x801C6010 + 4`; `FUN_8002B994`).
const PAGE_MARK_FRAME: u32 = 0x801C_6004;
const PAGE_MARK_TIMER: u32 = 0x801C_6014;

/// Which frame of the dialogue page mark's two-frame strip a field state's
/// **displayed** frame shows, or `None` when the pager draws no mark (no
/// page waits, or an automatic press is counting down -
/// `0x801D9804..0x801D9828`).
///
/// The strip flips every sixteen vsyncs of the kind's timer
/// (`legaia_engine_dialog::cursor_sprite`), which counts from the first call
/// at the box's height - time the seed does not replay. The frame on screen
/// is two game frames older than the RAM, so the timer is taken back by the
/// lag and the frame with it when that crosses a flip.
///
/// A state saved just past the press holds a pager arm (`juui1_vortex_gala_box`
/// the `0x0A` one) over a displayed frame whose page still waits, so the words
/// the strip stopped on name that frame. A replay that draws no mark on the
/// displayed pass reads nothing of them.
pub fn retail_page_mark(ram: &[u8]) -> Option<u8> {
    if game_anchors::i16_at(ram, PAGER_AUTO_PRESS) > 0 {
        return None;
    }
    match game_anchors::u32_at(ram, PAGER_STATE) {
        0x19 => retail_mark_strip_frame(ram),
        // No page waits, and none has since the box opened or shut.
        0 => None,
        // The press that ended the wait landed ahead of the RAM's pass: the
        // strip stopped on the last waiting one, which the displayed frame is
        // at most two passes behind. Read where no flip falls inside that.
        _ => {
            let lag = crate::retail_compare_battle::display_lag_vsyncs(ram).max(2);
            let timer = game_anchors::u32_at(ram, PAGE_MARK_TIMER);
            (timer >= u32::from(lag))
                .then(|| retail_mark_strip_frame(ram))
                .flatten()
        }
    }
}

/// The kind-1 strip frame the displayed frame drew, whichever painter called
/// the primitive: the RAM's frame word, flipped when its timer is younger
/// than the display lag. The kind's state is global (`0x801C6004` /
/// `0x801C6014`), so the Incense wear-off notice's painter `FUN_801F1B64`,
/// whose marker call is `FUN_8002B994(1, 1, x + w - 0x10, y - 2)`, steps the
/// same strip the dialogue pager does. `None` when the words are not a
/// two-frame strip's.
pub fn retail_mark_strip_frame(ram: &[u8]) -> Option<u8> {
    let frame = game_anchors::u32_at(ram, PAGE_MARK_FRAME);
    let timer = game_anchors::u32_at(ram, PAGE_MARK_TIMER) as i32;
    if frame > 1 || !(0..16).contains(&timer) {
        return None;
    }
    let lag = i32::from(crate::retail_compare_battle::display_lag_vsyncs(ram).max(2));
    Some(if timer < lag {
        frame as u8 ^ 1
    } else {
        frame as u8
    })
}

/// Retail's play counter, the vsyncs the game has run (`0x80084570`).
const PLAY_COUNTER: u32 = 0x8008_4570;

/// The play counter as a menu or battle state's **displayed** frame read it:
/// the RAM's word taken back by the display lag.
///
/// Two things on screen are this word, and the seed's drive does not replay
/// it: the root window's play time (seconds are the word over `60`) and the
/// list kernel's page triangles, drawn while `word & 0x18` is non-zero
/// (`0x80032FC0..0x80032FCC`). `menu_use_list_conc_retail` showed both a
/// triangle retail had blinked off and, on the root window of its sister
/// state, a play time two seconds on.
pub fn retail_play_counter(ram: &[u8]) -> u32 {
    let lag = u32::from(crate::retail_compare_battle::display_lag_vsyncs(ram));
    game_anchors::u32_at(ram, PLAY_COUNTER).wrapping_sub(lag)
}

/// The cursor primitive's per-kind timer words (`0x801C6010 + kind*4`;
/// `FUN_8002B994`).
const CURSOR_TIMERS: u32 = 0x801C_6010;
/// The primitive's four records (stride `0x18`, `+2` the frame period).
const CURSOR_RECORDS: u32 = 0x8007_3D18;

/// The cursor primitive's timer per kind as a menu state's **displayed**
/// frame drew it: the RAM's word taken back by the display lag, wrapped by
/// the kind's period when that crosses a wrap.
///
/// A timer counts vsyncs since its call arrived where it stands
/// (`legaia_engine_dialog::cursor_sprite`), and every four select the next
/// entry of the idle bob - time the seed's drive does not replay. The Status
/// pages show it: the party hand and both pager triangles stand two pixels
/// right of their call on a state whose timers read `2` (`(4, 38)`,
/// `(0, 90)` / `(70, 90)` in both packet buffers for calls at `(2, 38)`,
/// `(-2, 90)` / `(72, 90)`).
pub fn retail_cursor_timers(ram: &[u8]) -> [i32; 4] {
    let lag = i32::from(crate::retail_compare_battle::display_lag_vsyncs(ram));
    std::array::from_fn(|kind| {
        let k = kind as u32;
        let timer = game_anchors::u32_at(ram, CURSOR_TIMERS + k * 4) as i32;
        let period = i32::from(game_anchors::i16_at(ram, CURSOR_RECORDS + k * 0x18 + 2)).max(1);
        let shown = timer.wrapping_sub(lag);
        if shown < 0 && timer >= 0 {
            shown.rem_euclid(period)
        } else {
            shown
        }
    })
}

/// The cursor primitive's state per kind as the RAM holds it, for a run that
/// goes on from the saved instant.
pub fn retail_cursor_words(ram: &[u8]) -> [legaia_engine_dialog::cursor_sprite::CursorWords; 4] {
    std::array::from_fn(|kind| {
        let k = kind as u32;
        let record = CURSOR_RECORDS + k * 0x18;
        legaia_engine_dialog::cursor_sprite::CursorWords {
            frame: game_anchors::u32_at(ram, PAGE_MARK_FRAME - 4 + k * 4) as i32,
            timer: game_anchors::u32_at(ram, CURSOR_TIMERS + k * 4) as i32,
            last: (
                game_anchors::i16_at(ram, record + 4),
                game_anchors::i16_at(ram, record + 6),
            ),
        }
    })
}

/// The actor tick that runs a move-VM part (`FUN_80021DF4`).
pub(super) const PART_TICK: u32 = 0x8002_1DF4;

/// Which of the parked palettes `(x, 476)` the effect row `(224, 476)` holds in
/// a retail VRAM: the cue-group expansion `FUN_801E22C8` copies one there ahead
/// of each effect (`MoveImage` at `0x801E244C`) and nothing restores it, so a
/// state carries the swap of the last action that made one. `None` when the
/// row matches none of them.
pub fn retail_cue_clut_source(vram: &[u8]) -> Option<u8> {
    if vram.len() != 1024 * 512 * 2 {
        return None;
    }
    let row = |x: usize| &vram[(476 * 1024 + x) * 2..(476 * 1024 + x + 16) * 2];
    [0xB0u8, 0xC0, 0xD0]
        .into_iter()
        .find(|&x| row(usize::from(x)) == row(224))
}

/// Every live mode-4 VRAM scroller on a retail state's actor lists - a
/// `FUN_80021DF4` part with `+0x5A = 4`, rect `+0xD0..+0xD6`
/// (`legaia_engine_field::vram_scroll`) - with the
/// texels the state's VRAM (`1024 x 512` BGR555 LE) holds there, taken back
/// to the displayed frame ([`DISPLAY_LAG_FRAMES`]). Parts that share a rect
/// each roll it (`keikoku`'s mist holds two on `(576, 0, 32, 256)`, so it
/// moves by both), and each one's rolls are taken back; a roll the GPU has
/// not drawn yet ([`queued_scroll`]) is not in the VRAM to take back.
pub fn retail_scroll_rects(ram: &[u8], vram: &[u8]) -> Vec<SeededVramRect> {
    retail_scroll_rects_lagged(ram, vram, DISPLAY_LAG_FRAMES)
}

/// [`retail_scroll_rects`] taken back `lag` game frames. A state's VRAM
/// already holds the rolls of the pass its CPU is building: the table the GPU
/// has just drawn sampled the rects one fire back, and the displayed frame,
/// the older buffer, two. A cast film lands the rects on the engine's first
/// pass and rolls them on that pass, so its seed is the drawn table's, one
/// frame back (`LEGAIA_RC_SCROLL_LAG=1`, the cast-sequence driver's seed).
pub fn retail_scroll_rects_lagged(ram: &[u8], vram: &[u8], lag: i32) -> Vec<SeededVramRect> {
    if vram.len() != 1024 * 512 * 2 {
        return Vec::new();
    }
    let mut out: Vec<SeededVramRect> = Vec::new();
    let step = i16::from(scroll_lag_step(ram, lag));
    for n in crate::retail_compare_script::actor_nodes(ram) {
        if game_anchors::u32_at(ram, n + 0x0C) != PART_TICK
            || game_anchors::i16_at(ram, n + 0x5A) != 4
        {
            continue;
        }
        let rect = (
            game_anchors::u16_at(ram, n + 0xD0),
            game_anchors::u16_at(ram, n + 0xD2),
            game_anchors::u16_at(ram, n + 0xD4),
            game_anchors::u16_at(ram, n + 0xD6),
        );
        let (x, y, w, h) = rect;
        if w == 0 || h == 0 || w > 1024 || h > 512 {
            continue;
        }
        // Each part rolls the rect it names, whoever else does: a second on
        // a rect already listed takes its own rolls back on top.
        let seat = out.iter().position(|(r, _)| *r == rect);
        let texels = match seat {
            Some(i) => std::mem::take(&mut out[i].1),
            None => {
                let held = (0..h)
                    .flat_map(|row| (0..w).map(move |col| (row, col)))
                    .map(|(row, col)| {
                        let o = (((usize::from(y + row) & 0x1FF) * 1024)
                            + (usize::from(x + col) & 0x3FF))
                            * 2;
                        u16::from_le_bytes([vram[o], vram[o + 1]])
                    })
                    .collect::<Vec<u16>>();
                // The rolls still queued, as if the GPU had drawn them.
                let (left, up) = queued_scroll(ram, rect);
                let (w, h) = (usize::from(w), usize::from(h));
                unrotate_rect(&held, w, h, w - left % w, h - up % h)
            }
        };
        // The frame the seed stands for is `lag` game frames older than the
        // VRAM: take back the rotations the scroller fired in between.
        let period = game_anchors::i16_at(ram, n + 0xC4);
        let fires = scroll_fires_within(period, game_anchors::i16_at(ram, n + 0xC6), step, lag);
        let rates = [
            game_anchors::i16_at(ram, n + 0xCC),
            game_anchors::i16_at(ram, n + 0xCE),
        ];
        // Ticks inside the lag before the program last set its rates rolled
        // at the rates it set before them.
        let earlier = if period == 0 {
            scroll_ticks_before_set(ram, n, u8::try_from(step).unwrap_or(1), lag)
                .and_then(|t| scroll_previous_rates(ram, n, rect, rates).map(|r| (t, r)))
        } else {
            None
        };
        let back = |axis: usize, extent: u16| -> usize {
            let e = i32::from(extent).max(1);
            let rolled = match earlier {
                Some((t, prev)) => i32::from(rates[axis]) * (fires - t) + i32::from(prev[axis]) * t,
                None => i32::from(rates[axis]) * fires,
            };
            (rolled * i32::from(step)).rem_euclid(e) as usize
        };
        let (bw, bh) = (back(0, w), back(1, h));
        let older = unrotate_rect(&texels, usize::from(w), usize::from(h), bw, bh);
        match seat {
            Some(i) => out[i].1 = older,
            None => out.push((rect, older)),
        }
    }
    out
}

/// How far left and up the GPU commands a state still holds queued roll `rect`.
///
/// A scroller's `StoreImage` / `MoveImage` / `LoadImage` go through libgpu's
/// queue, which holds them behind a table the GPU is still drawing: a ring of
/// 64 `0x60`-byte entries at `0x801C9590` (function, argument, third argument,
/// then the argument's words), written at `0x80078E58` and drained from
/// `0x80078E5C`. `MoveImage` (`FUN_80058490`) queues its packet under the
/// linked-list kick `FUN_8005A120`: the tag, `0x80000000`, then the source,
/// destination and size words. `keikoku_chest_open` holds six commands, both
/// of its mist scrollers' rolls, and `keikoku_chest_pre`, a pass later on the
/// same period, none.
// REF: FUN_8005A1C0 (0x8005A308..0x8005A44C), FUN_80058490
pub(super) fn queued_scroll(ram: &[u8], rect: (u16, u16, u16, u16)) -> (usize, usize) {
    const RING: u32 = 0x801C_9590;
    const ENTRY: u32 = 0x60;
    const KICK: u32 = 0x8005_A120;
    const MOVE_IMAGE: u32 = 0x8000_0000;
    let head = game_anchors::u32_at(ram, 0x8007_8E58);
    let mut at = game_anchors::u32_at(ram, 0x8007_8E5C);
    let (mut left, mut up) = (0, 0);
    if head > 63 || at > 63 {
        return (0, 0);
    }
    let (x, y, w, h) = rect;
    while at != head {
        let e = RING + at * ENTRY;
        at = (at + 1) & 63;
        if game_anchors::u32_at(ram, e) != KICK || game_anchors::u32_at(ram, e + 0x10) != MOVE_IMAGE
        {
            continue;
        }
        let half = |o: u32| game_anchors::u16_at(ram, e + o);
        let (src, dst, size) = (
            (half(0x14), half(0x16)),
            (half(0x18), half(0x1A)),
            (half(0x1C), half(0x1E)),
        );
        if dst != (x, y) {
            continue;
        }
        if src.1 == y && size.1 == h && src.0.checked_sub(x) == w.checked_sub(size.0) {
            left += usize::from(w - size.0);
        } else if src.0 == x && size.0 == w && src.1.checked_sub(y) == h.checked_sub(size.1) {
            up += usize::from(h - size.1);
        }
    }
    (left, up)
}

/// The actor pool's control block: the free stack's top index at `+0x00`,
/// the stack of free slot pointers from `+0x28`
/// (`docs/subsystems/field-ambient-fx.md`, the pool's control block).
const POOL_BLOCK: u32 = 0x8007_C348;
/// Slots on the pool's free stack.
const POOL_SLOTS: i32 = 143;

/// The rects of the mode-4 scrollers a state's fight has retired, with the
/// texels its VRAM holds there: a `FUN_80021DF4` part back on the pool's free
/// stack still holds its rect at `+0xD0..+0xD6`, and the rows it rolled
/// stay rolled. A replay's fresh fight never ran the cast that seated it:
/// Rogue's element change (PROT 0964, op `0x1E` with `dy 4` over
/// `(504, 112, 8, 128)`) leaves the layer its later casts draw four rows on.
///
/// Only a rect off the display buffers (`x >= 320`) at least `8 x 8`, and no
/// rect a live part holds, counts: a free slot's `+0xD0` words are whatever
/// its last owner left, a rect for a scroller only.
pub fn retail_retired_scroll_rects(ram: &[u8], vram: &[u8]) -> Vec<SeededVramRect> {
    if vram.len() != 1024 * 512 * 2 {
        return Vec::new();
    }
    let live: Vec<u32> = crate::retail_compare_script::actor_nodes(ram);
    let top = game_anchors::u32_at(ram, POOL_BLOCK) as i32;
    if !(0..POOL_SLOTS).contains(&top) {
        return Vec::new();
    }
    let mut out: Vec<SeededVramRect> = Vec::new();
    for i in 0..=top as u32 {
        let n = game_anchors::u32_at(ram, POOL_BLOCK + 0x28 + 4 * i);
        if !(0x8000_0000..0x8020_0000).contains(&n)
            || live.contains(&n)
            || game_anchors::u32_at(ram, n + 0x0C) != PART_TICK
        {
            continue;
        }
        let rect = (
            game_anchors::u16_at(ram, n + 0xD0),
            game_anchors::u16_at(ram, n + 0xD2),
            game_anchors::u16_at(ram, n + 0xD4),
            game_anchors::u16_at(ram, n + 0xD6),
        );
        let (x, y, w, h) = rect;
        if x < 320
            || w < 8
            || h < 8
            || u32::from(x) + u32::from(w) > 1024
            || u32::from(y) + u32::from(h) > 512
            || out.iter().any(|(r, _)| *r == rect)
        {
            continue;
        }
        let texels = (0..h)
            .flat_map(|row| (0..w).map(move |col| (row, col)))
            .map(|(row, col)| {
                let o = ((usize::from(y + row) * 1024) + usize::from(x + col)) * 2;
                u16::from_le_bytes([vram[o], vram[o + 1]])
            })
            .collect();
        out.push((rect, texels));
    }
    out
}

/// Every live flipbook's target rects as the displayed frame sampled them: a
/// `FUN_80021DF4` part idling in a never-retiring loop of `MoveImage` copies
/// (op `0x40 sx sy w h dx dy`) and waits (`0x09 v`) alone.
///
/// The program steps a row a run, so which strip frame a target holds is time
/// since the entry, which the replay does not share. The copies are queued
/// behind the table already handed to the GPU, so the displayed frame sampled
/// the last copy made by its own pass, [`DISPLAY_LAG_FRAMES`] ticks before the
/// RAM's; its source still stands in VRAM. `koin3`'s wall screens turn six
/// frames `(712 + 8k, 256, 8, 128)` onto `(704, 256)`, one a pass.
pub fn retail_flipbook_rects(ram: &[u8], vram: &[u8]) -> Vec<SeededVramRect> {
    if vram.len() != 1024 * 512 * 2 {
        return Vec::new();
    }
    let step = crate::retail_compare_battle::frame_step(ram);
    let mut out: Vec<SeededVramRect> = Vec::new();
    for n in crate::retail_compare_script::actor_nodes(ram) {
        if game_anchors::u32_at(ram, n + 0x0C) != PART_TICK {
            continue;
        }
        let Some(k) = cell_fx_idle_ticks(ram, n, step) else {
            continue;
        };
        let buf = game_anchors::u32_at(ram, n + 0x48);
        let words: Vec<i16> = (0..CYCLER_PROGRAM_WORDS)
            .map(|i| game_anchors::i16_at(ram, buf + i * 2))
            .collect();
        let Ok(pc) = usize::try_from(game_anchors::i16_at(ram, n + 0x70)) else {
            continue;
        };
        for c in flipbook_displayed(&words, pc, k, step, DISPLAY_LAG_FRAMES).unwrap_or_default() {
            let [sx, sy, w, h, dx, dy] = c.map(|v| v as u16);
            let rect = (dx, dy, w, h);
            if w == 0 || h == 0 || w > 1024 || h > 512 || out.iter().any(|(r, _)| *r == rect) {
                continue;
            }
            let texels = (0..h)
                .flat_map(|row| (0..w).map(move |col| (row, col)))
                .map(|(row, col)| {
                    let o = (((usize::from(sy + row) & 0x1FF) * 1024)
                        + (usize::from(sx + col) & 0x3FF))
                        * 2;
                    u16::from_le_bytes([vram[o], vram[o + 1]])
                })
                .collect();
            out.push((rect, texels));
        }
    }
    out
}

/// The actor walker's draw kind for a CLUT-walk shimmer actor
/// (`FUN_8001ADA4` case `0xB`, `+0x56`).
const CLUT_WALK_KIND: u16 = 0xB;

/// Every CLUT-walk cell as the displayed frame sampled it: the water and
/// shimmer palettes the walker actors copy 16x1 onto their destinations
/// (`FUN_8001ADA4` case `0xB`; port `ClutWalkAnim`).
///
/// An actor's record `+0x4C` is the table entry (`+1` frame count, `+4` /
/// `+6` the destination, then per frame `+1` the hold and `+4` / `+6` the
/// source strip); `+0x68` is its accumulator and `+0x6E` the frame it copies
/// next. Each game tick the accumulator banks the frame step, and once it
/// reaches the frame's hold the walker copies that frame, resets the
/// accumulator to zero and steps the index. Which frame a destination holds
/// is therefore time since the scene's entry, which the replay does not
/// share; the displayed frame holds the copy of its own pass,
/// [`DISPLAY_LAG_FRAMES`] ticks before the RAM's, and its source strip still
/// stands in VRAM. `map02_field_door_hop`'s ocean head `(0, 506)` holds frame
/// `3` in the RAM's pass and frame `2` on screen.
pub fn retail_clut_walk_rects(ram: &[u8], vram: &[u8]) -> Vec<SeededVramRect> {
    if vram.len() != 1024 * 512 * 2 {
        return Vec::new();
    }
    let step = crate::retail_compare_battle::frame_step(ram);
    let end = 0x8000_0000u32 + ram.len() as u32;
    let mut out: Vec<SeededVramRect> = Vec::new();
    for n in crate::retail_compare_script::actor_nodes(ram) {
        if game_anchors::u16_at(ram, n + 0x56) != CLUT_WALK_KIND {
            continue;
        }
        let rec = game_anchors::u32_at(ram, n + 0x4C);
        if !(0x8000_0000..end.saturating_sub(8)).contains(&rec)
            || game_anchors::u8_at(ram, rec) != 1
        {
            continue;
        }
        let frames = u32::from(game_anchors::u8_at(ram, rec + 1));
        if frames == 0 || rec + 8 + frames * 8 > end {
            continue;
        }
        let holds: Vec<u8> = (0..frames)
            .map(|i| game_anchors::u8_at(ram, rec + 8 + i * 8 + 1))
            .collect();
        let Some(f) = clut_walk_displayed(
            &holds,
            game_anchors::u16_at(ram, n + 0x68),
            game_anchors::u16_at(ram, n + 0x6E),
            step,
            DISPLAY_LAG_FRAMES,
        ) else {
            continue;
        };
        let at = rec + 8 + f as u32 * 8;
        let (sx, sy) = (
            usize::from(game_anchors::u16_at(ram, at + 4)),
            usize::from(game_anchors::u16_at(ram, at + 6)),
        );
        let (dx, dy) = (
            game_anchors::u16_at(ram, rec + 4),
            game_anchors::u16_at(ram, rec + 6),
        );
        let rect = (dx, dy, 16, 1);
        if sx + 16 > 1024 || sy >= 512 || usize::from(dx) + 16 > 1024 || dy >= 512 {
            continue;
        }
        if out.iter().any(|(r, _)| *r == rect) {
            continue;
        }
        let texels = (0..16)
            .map(|col| {
                let o = (sy * 1024 + sx + col) * 2;
                u16::from_le_bytes([vram[o], vram[o + 1]])
            })
            .collect();
        out.push((rect, texels));
    }
    out
}

/// The frame a CLUT-walk actor's destination held `lag` game ticks before
/// the state whose accumulator is `acc` and next frame `idx`, at a frame step
/// of `step` vsyncs: the walker's tick run backwards. A tick that left the
/// accumulator at zero fired and stepped the index; any other took one step
/// off it. Before a fire the accumulator stood at the last multiple of the
/// step short of the fired frame's hold. `None` for a word the walker cannot
/// have left (an index past the strip, an accumulator off the step).
pub(super) fn clut_walk_displayed(
    holds: &[u8],
    acc: u16,
    idx: u16,
    step: u8,
    lag: i32,
) -> Option<usize> {
    let n = holds.len();
    let step = u32::from(step.max(1));
    let mut idx = usize::from(idx);
    if n == 0 || idx >= n {
        return None;
    }
    let mut acc = u32::from(acc);
    for _ in 0..lag {
        if acc == 0 {
            idx = (idx + n - 1) % n;
            let hold = u32::from(holds[idx]);
            acc = hold.div_ceil(step).saturating_sub(1) * step;
        } else if acc >= step && acc % step == 0 {
            acc -= step;
        } else {
            return None;
        }
    }
    Some((idx + n - 1) % n)
}

/// The copies (`[sx, sy, w, h, dx, dy]`) of the row a flipbook had run `lag`
/// ticks before the RAM's, its program `words` standing `k` ticks past its last
/// run at word `pc`. `None` for a program that is not a never-retiring loop of
/// `0x40` copies and `0x09` waits.
pub(super) fn flipbook_displayed(
    words: &[i16],
    pc: usize,
    k: i32,
    step: u8,
    lag: i32,
) -> Option<Vec<[i16; 6]>> {
    if !matches!(words.get(2)?, 0x18 | 0x1A) || *words.get(3)? as u16 & 0x4000 == 0 {
        return None;
    }
    // Each row: its copies, its wait, and the word past that wait.
    let mut rows: Vec<(Vec<[i16; 6]>, i16, usize)> = Vec::new();
    let mut copies = Vec::new();
    let mut i = 4;
    loop {
        match *words.get(i)? {
            0x40 => {
                copies.push(<[i16; 6]>::try_from(words.get(i + 1..i + 7)?).ok()?);
                i += 7;
            }
            0x09 => {
                rows.push((std::mem::take(&mut copies), *words.get(i + 1)?, i + 2));
                i += 2;
            }
            0x19 | 0x1B if copies.is_empty() => break,
            _ => return None,
        }
    }
    let mut at = rows.iter().position(|r| r.2 == pc)?;
    let dt = i32::from(step.max(1)) * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
    let mut run_ago = k;
    while run_ago < lag {
        at = (at + rows.len() - 1) % rows.len();
        run_ago += i32::from(rows[at].1).max(0) * 8 / dt + 1;
    }
    let copies = std::mem::take(&mut rows[at].0);
    (!copies.is_empty()).then_some(copies)
}

/// The frame step a scroller's rolls are taken back over, `lag` passes.
///
/// A mode-4 scroller rolls `rate * step` texels a tick, on the step the pass
/// ran. [`crate::retail_compare_battle::frame_step`] reads that step off the
/// history's largest entry, which on a clamped history (every entry `0x2BC`)
/// is `3`, while each pass behind a clamped entry ran step `4`
/// ([`crate::retail_compare_battle::pass_steps`]). Where the passes taken back
/// all ran one step ([`crate::retail_compare_battle::display_pass_steps`],
/// which confirms a clamp against the older table's floor or the pacer's step
/// bytes) the rolls go back on it; passes of different steps keep the
/// history's rung.
fn scroll_lag_step(ram: &[u8], lag: i32) -> u8 {
    let fs = crate::retail_compare_battle::frame_step(ram);
    let shown = crate::retail_compare_battle::display_pass_steps(ram);
    match lag {
        1 => shown[0],
        2 if shown[0] == shown[1] => shown[0],
        _ => fs,
    }
}

/// Game frames the displayed frame lags the RAM by (the double-buffer law of
/// [`crate::retail_compare_battle::display_lag_vsyncs`], in frames).
pub(super) const DISPLAY_LAG_FRAMES: i32 = 2;

/// How many times a mode-4 scroller fired over its last `lag` game ticks,
/// from its live countdown `+0xC6` and reload `+0xC4`: the countdown drains
/// `step` a tick and fires the tick it goes negative, reloading to the
/// period (`vram_scroll::mode4_integrate`), so it fires every
/// `period / step + 1` ticks and a countdown equal to the period fired on the
/// current tick.
pub(super) fn scroll_fires_within(period: i16, countdown: i16, step: i16, lag: i32) -> i32 {
    let (p, c, s) = (
        i32::from(period),
        i32::from(countdown),
        i32::from(step.max(1)),
    );
    if p < 0 || c > p {
        return 0;
    }
    let cycle = p / s + 1;
    let since = (p - c) / s;
    if since > lag - 1 {
        0
    } else {
        1 + (lag - 1 - since) / cycle
    }
}

/// How many of a scroller's last `lag` ticks ran before its move program last
/// set its rates: the program parks on a wait (op `0x09`) after its scroll op
/// (`0x1E`), so the idle ticks since that run ([`cell_fx_idle_ticks`]) name
/// the tick the current rates were set on, and the scroll rolls on that tick
/// at them. `None` when the part is not parked on a wait or the rates were set
/// before the lag.
pub(super) fn scroll_ticks_before_set(ram: &[u8], n: u32, step: u8, lag: i32) -> Option<i32> {
    let idle = cell_fx_idle_ticks(ram, n, step)?;
    (idle + 1 < lag).then_some(lag - (idle + 1))
}

/// The rates a scroller rolled at before its program reached the wait it is
/// parked on: the program walked forward from that wait, under the state's
/// flags, until it comes round to the wait again, and the rates it held on
/// the wait before. The dance hall's drum alternates `dy 2` and `dy 0` two
/// ticks each, so a state taken on the tick its program switched shows, two
/// frames back, the other pair's roll. `koin3`'s guards the switch with flag
/// `0x4F3` (`2F 14`, branch when clear) and, with the flag down, comes back to
/// the same wait at the same rates: a wait set on the state's tick is then
/// no change of rate. `None` for a program with any other op on the way, one
/// that does not come round, or one whose rates at the wait are not `current`.
pub(super) fn scroll_previous_rates(
    ram: &[u8],
    n: u32,
    rect: (u16, u16, u16, u16),
    current: [i16; 2],
) -> Option<[i16; 2]> {
    let buf = game_anchors::u32_at(ram, n + 0x48);
    if (buf & 0xFFE0_0000) != 0x8000_0000 {
        return None;
    }
    let word = |i: i32| game_anchors::i16_at(ram, buf.wrapping_add_signed(i * 2));
    let parked = i32::from(game_anchors::i16_at(ram, n + 0x70));
    // The loop the wait stands in: the nearest head behind it.
    let mut head = (0..parked - 1)
        .rev()
        .find(|&i| word(i) == 0x1A && word(i + 1) == 0x4000)
        .map(|i| i + 2)?;
    let (mut pc, mut rates, mut before) = (parked, current, current);
    for _ in 0..CYCLER_PROGRAM_WORDS {
        match word(pc) {
            // Loop head and end (forever).
            0x1A if word(pc + 1) == 0x4000 => {
                head = pc + 2;
                pc = head;
            }
            0x1B => pc = head,
            0x1E => {
                let on_rect = [rect.0, rect.1, rect.2, rect.3]
                    .iter()
                    .zip(4..)
                    .all(|(&v, o)| word(pc + o) as u16 == v);
                if !on_rect {
                    return None;
                }
                rates = [word(pc + 2), word(pc + 3)];
                pc += 8;
            }
            // A branch on a system flag set (0x13) or clear (0x14).
            0x2F if matches!(word(pc + 1), 0x13 | 0x14) => {
                let taken = retail_system_flag(ram, word(pc + 2)) == (word(pc + 1) == 0x13);
                pc += 4 + if taken { i32::from(word(pc + 3)) } else { 0 };
            }
            0x09 => {
                pc += 2;
                if pc == parked {
                    return (rates == current).then_some(before);
                }
                before = rates;
            }
            _ => return None,
        }
        if !(0..CYCLER_PROGRAM_WORDS as i32).contains(&pc) {
            return None;
        }
    }
    None
}

/// Rotate a `w x h` rect **right** by `dx` and **down** by `dy` - the inverse
/// of the scroller's left / up rotation.
pub(super) fn unrotate_rect(texels: &[u16], w: usize, h: usize, dx: usize, dy: usize) -> Vec<u16> {
    if w == 0 || h == 0 || texels.len() < w * h {
        return texels.to_vec();
    }
    (0..h)
        .flat_map(|row| (0..w).map(move |col| (row, col)))
        .map(|(row, col)| texels[((row + h - dy % h) % h) * w + (col + w - dx % w) % w])
        .collect()
}

/// The op-`0x34` screen-effect slot `_DAT_8007B62C`: the colour-tween actor
/// the scene's live scripted grade runs on, `0` with none.
const EFFECT_TWEEN_SLOT: u32 = 0x8007_B62C;

/// The colour-tween actor's handler (`FUN_801DDC20`).
const COLOUR_TWEEN_TICK: u32 = 0x801D_DC20;

/// The scene's live scripted grade: the colour tween `_DAT_8007B62C` names
/// (`from` `+0xB8..`, `to` `+0xBE..`, delay `+0xC4`, hold `+0xC6`, clock
/// `+0xC8`, duration `+0xD4`, blend `+0xD2`, kind `+0xD6`), `None` with no
/// live slot. A grade is the history of the record that ran it, which a
/// state's reload does not replay: `urudre1_house_free` holds `P2[0]`'s
/// `(0, 16, 24)` (the dream opening, spawned only while `0x3F5` is set and
/// done long before the capture), where the entry script the child replays
/// paints `(48, 48, 0)`.
pub fn retail_scene_grade(
    ram: &[u8],
) -> Option<legaia_engine_field::actor_colour_tween::ColourTween> {
    let n = game_anchors::u32_at(ram, EFFECT_TWEEN_SLOT);
    if n == 0 || game_anchors::u32_at(ram, n + 0x0C) != COLOUR_TWEEN_TICK {
        return None;
    }
    let c = |o: u32| {
        (
            game_anchors::u16_at(ram, n + o),
            game_anchors::u16_at(ram, n + o + 2),
            game_anchors::u16_at(ram, n + o + 4),
        )
    };
    Some(legaia_engine_field::actor_colour_tween::ColourTween {
        from: c(0xB8),
        to: c(0xBE),
        delay: game_anchors::i16_at(ram, n + 0xC4),
        duration: game_anchors::i16_at(ram, n + 0xD4),
        hold: game_anchors::i16_at(ram, n + 0xC6),
        clock: game_anchors::u16_at(ram, n + 0xC8),
        flags: 0,
        push_kind: game_anchors::i16_at(ram, n + 0xD6),
        push_blend: game_anchors::i16_at(ram, n + 0xD2),
    })
}

/// The attached light's handler (`FUN_801E4470`, field overlay PROT 0897;
/// word `2` of template `0x801F28B8`).
const ATTACHED_LIGHT_TICK: u32 = 0x801E_4470;
/// The field actor tick a placement context runs on (`FUN_8003BC08`).
const FIELD_CONTEXT_TICK: u32 = 0x8003_BC08;
/// How far past `+0x94` a light's keyframe script is read: the walker reads
/// fifteen-byte records, block headers and a terminator, and no field
/// script runs longer than this.
const LIGHT_SCRIPT_READ: usize = 0x200;

/// A retail state's live attached lights (`FUN_801E4470` actors on the
/// actor lists, op `34 1x`), each keyed by its parent's flat MAN index (or
/// [`legaia_engine_core::world::AttachedLightSeed::PLAYER`]): the offset,
/// extents, colours, blend, keyframe script and its cursor / clock, and the
/// from-values the keyframe interpolates out of (`FUN_801E3E00` writes
/// `+0x40` / `+0x58` / `+0x6A` and `+0x80..+0x85` on a keyframe's first
/// frame, `0x801E3F6C..0x801E3FB4`). A light whose tear-down bit is up, or
/// whose parent is neither the player nor a field context, is left out.
///
/// A keyframe phase is the wall time since the op that started it, so it is
/// history the seed's replay re-times: `dream_noa_lights` holds the light on
/// flat `8` at keyframe clock `42`, where the replay reaches the gate at
/// `20`.
pub fn retail_attached_lights(ram: &[u8]) -> Vec<legaia_engine_core::world::AttachedLightSeed> {
    let player = game_anchors::player_ptr(ram);
    let in_ram = |p: u32| (p & 0xFFE0_0000) == 0x8000_0000;
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == ATTACHED_LIGHT_TICK)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0)
        .filter_map(|n| {
            let parent = game_anchors::u32_at(ram, n + 0x90);
            let flat = if Some(parent) == player {
                legaia_engine_core::world::AttachedLightSeed::PLAYER
            } else if in_ram(parent)
                && game_anchors::u32_at(ram, parent + 0x0C) == FIELD_CONTEXT_TICK
            {
                game_anchors::u16_at(ram, parent + 0x50)
            } else {
                return None;
            };
            let script_at = game_anchors::u32_at(ram, n + 0x94);
            let script = if in_ram(script_at) {
                let lo = (script_at & 0x1F_FFFF) as usize;
                let bytes = &ram[lo.min(ram.len())..(lo + LIGHT_SCRIPT_READ).min(ram.len())];
                bytes[..legaia_engine_vm::field_actor_billboard::attached_script_extent(bytes)]
                    .to_vec()
            } else {
                Vec::new()
            };
            let rgb = |o: u32| {
                [
                    ram[((n + o) & 0x1F_FFFF) as usize],
                    ram[((n + o + 1) & 0x1F_FFFF) as usize],
                    ram[((n + o + 2) & 0x1F_FFFF) as usize],
                ]
            };
            Some(legaia_engine_core::world::AttachedLightSeed {
                flat,
                offset_y: game_anchors::i16_at(ram, n + 0x16),
                half_extent: (
                    game_anchors::i16_at(ram, n + 0x3C),
                    game_anchors::i16_at(ram, n + 0x3E),
                ),
                color_a: game_anchors::u32_at(ram, n + 0x74) & 0xFF_FFFF,
                color_b: game_anchors::u32_at(ram, n + 0x88) & 0xFF_FFFF,
                abr: ram[((n + 0x5A) & 0x1F_FFFF) as usize],
                script,
                cursor: game_anchors::i16_at(ram, n + 0x9E),
                frame: game_anchors::i16_at(ram, n + 0x9C),
                from_extent: (
                    game_anchors::i16_at(ram, n + 0x40),
                    game_anchors::i16_at(ram, n + 0x58),
                ),
                from_y: game_anchors::i16_at(ram, n + 0x6A),
                from_a: rgb(0x80),
                from_b: rgb(0x83),
                rewind: 0,
            })
        })
        .collect()
}

/// The scripted sprite widget's handler (`FUN_801F7A9C`, PROT 0900).
pub(super) const SPRITE_TICK: u32 = 0x801F_7A9C;

/// Whether a retail state's actor lists hold a live sprite widget - the
/// ending crawl's lines and the vignettes' credit names, each a `43 10`
/// spawn from the credits record. The image child stands the engine's
/// widgets on them ([`retail_sprite_seats`], [`displayed_sprite_seats`]).
pub fn retail_has_sprite_widget(ram: &[u8]) -> bool {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .any(|n| game_anchors::u32_at(ram, n + 0x0C) == SPRITE_TICK)
}

/// Every live sprite widget on a retail state's actor lists, in list order
/// (the spawn links each at its list's tail, so spawn order), as the image
/// child stands the engine's on them (`LEGAIA_SEAT_SPRITES`). A widget whose
/// kill bit (`+0x10 & 8`, sub-op `0`) is up draws nothing and is left out.
pub fn retail_sprite_seats(ram: &[u8]) -> Vec<legaia_engine_effects::screen_fx::SpriteSeat> {
    let rgb = |n: u32| {
        [
            game_anchors::u8_at(ram, n),
            game_anchors::u8_at(ram, n + 1),
            game_anchors::u8_at(ram, n + 2),
        ]
    };
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == SPRITE_TICK)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 8 == 0)
        .map(|n| legaia_engine_effects::screen_fx::SpriteSeat {
            x: game_anchors::i16_at(ram, n + 0x14),
            y: game_anchors::i16_at(ram, n + 0x16),
            start_x: game_anchors::i16_at(ram, n + 0x3C),
            start_y: game_anchors::i16_at(ram, n + 0x3E),
            t: game_anchors::i16_at(ram, n + 0x9C),
            rgb: rgb(n + 0x74),
            start_rgb: rgb(n + 0x7C),
        })
        .collect()
}

/// [`retail_sprite_seats`] on the displayed frame: a tween in flight with its
/// clock `+0x9C` taken back the display lag (`lag` vsyncs; the clock credits
/// the frame step a frame, as the lag does). The engine's widget then
/// re-derives its position and colour from that clock on the capture frame
/// (`SpriteWidget::tick` with no delta). A tween whose clock stands inside
/// the lag had not begun: the widget stood on its start fields
/// (`+0x3C` / `+0x3E`, `+0x7C`), a line spawned black still black. One at rest
/// (`0`) keeps the RAM's fields.
///
/// `credits_edlast_casting_pcsx`'s `Casting` line holds `+0x16 = 100` at
/// clock `432` of its `832`-frame climb from `208`, and its glyph rows
/// stand one row lower on the displayed frame: `101`, the climb at `428`.
/// `credits_edstati3_panel_pcsx` holds its second name two vsyncs into the
/// fade from black, and the display shows the first name alone.
pub fn displayed_sprite_seats(
    seats: &[legaia_engine_effects::screen_fx::SpriteSeat],
    lag: u16,
) -> Vec<legaia_engine_effects::screen_fx::SpriteSeat> {
    let lag = lag as i16;
    seats
        .iter()
        .map(|s| {
            let mut s = *s;
            if s.t > lag {
                s.t -= lag;
            } else if s.t > 0 {
                s.t = 0;
                (s.x, s.y) = (s.start_x, s.start_y);
                s.rgb = s.start_rgb;
            }
            s
        })
        .collect()
}

/// The image-panel widget's handler (`FUN_801F849C`, PROT 0900).
pub(super) const PANEL_TICK: u32 = 0x801F_849C;

/// The first live image-panel widget on a retail state's actor lists
/// ([`legaia_engine_effects::screen_fx::PanelWidget`]'s field map: current
/// `+0x14..+0x1A` / `+0x24`, targets `+0x3C..+0x42` / `+0x26`, base sizes
/// `+0xB8..+0xBC`, tween `+0x9C` / `+0x9E`, spawn size `+0xAA` / `+0xAC`,
/// texel origin `+0xA4` / `+0xA8`, pages `+0xA0` / `+0xA2`).
///
/// The ending vignettes spawn the panel from the vignette's own record
/// (`43 12` grabs the drawn frame into `(512, 0)`, `43 13` shows it), and a
/// capture is usually parked in the credits record that runs after it -
/// `ending_panel_corner` holds record 13, the panel already shrunk to the
/// corner - so a seed that resumes the running record never spawns it.
pub fn retail_panel(ram: &[u8]) -> Option<legaia_engine_effects::screen_fx::PanelWidget> {
    let n = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .find(|&n| game_anchors::u32_at(ram, n + 0x0C) == PANEL_TICK)?;
    let h = |o: u32| game_anchors::i16_at(ram, n + o);
    Some(legaia_engine_effects::screen_fx::PanelWidget {
        cur: [h(0x14), h(0x16), h(0x18), h(0x1A), h(0x24)],
        target: [h(0x3C), h(0x3E), h(0x40), h(0x42), h(0x26)],
        base: [h(0xB8), h(0xBA), h(0xBC)],
        t: h(0x9C),
        dur: h(0x9E),
        w0: h(0xAA),
        h0: h(0xAC),
        u: game_anchors::u8_at(ram, n + 0xA4),
        v: game_anchors::u8_at(ram, n + 0xA8),
        texpage: game_anchors::u16_at(ram, n + 0xA0),
        texpage2: game_anchors::u16_at(ram, n + 0xA2),
    })
}

/// The panel tween as the displayed frame drew it: `back` vsyncs earlier.
///
/// The clock `+0x9C` gains the frame step `_DAT_1F800393` each frame
/// (`0x801F84EC..0x801F8500`) and the five channels are a linear
/// `FUN_801DE4C8` (mode `1`) from `cur` toward `target`, so taking the lag
/// off the clock is the frame on screen. A clock the lag takes past `0` was
/// not running yet then, and the start rect is what drew. A
/// PCSX-Redux film of `edson` `P2[0]`'s shrink (`43 14 A4 00 70 00 00 07 40
/// 00`, `64` frames on a step-`3` frame) shows the display's panel edge on
/// the RAM clock less `6`: `credits_edson_fullscreen_pcsx` holds clock `6`
/// (left edge `15`) under a display that still shows the whole frame. A
/// finished tween (`dur == 0`) keeps no start, so it stays as it is.
pub fn rewind_panel(
    mut p: legaia_engine_effects::screen_fx::PanelWidget,
    back: i16,
) -> legaia_engine_effects::screen_fx::PanelWidget {
    if p.dur != 0 {
        p.t = (p.t - back).max(0);
    }
    p
}

/// The VRAM the panel samples, with the state's texels there: page 0 from
/// the texel origin over the spawn size (one page at most), and - for a
/// panel wider than a page - page 1 out to the far edge its quad's `u`
/// reaches. That edge is not the image's: `FUN_801F849C` starts the second
/// quad at `u + 0x100 + 0xE` and ends it at `u + w0 + 0x10`
/// (`0x801F8838..0x801F88B0`, byte-wrapped), past the `320`-wide grab, and
/// the `43 12` split copies `0x60` columns from source `+0xF0` to match
/// (`legaia_engine_vm::vram_rect_copy::op43_sub12_calls`) - so a seed cut at
/// the image's own width left the strip's last texels unseeded.
pub(super) fn panel_source_rects(
    p: &legaia_engine_effects::screen_fx::PanelWidget,
    vram: &[u8],
) -> Vec<SeededVramRect> {
    let (w0, h) = (p.w0.clamp(0, 1024) as u16, p.h0.clamp(0, 512) as u16);
    if w0 == 0 || h == 0 || vram.len() != 1024 * 512 * 2 {
        return Vec::new();
    }
    let page = |tp: u16| ((tp & 0xF) * 64, ((tp >> 4) & 1) * 256 + u16::from(p.v));
    let grab = |x: u16, y: u16, w: u16| -> SeededVramRect {
        let texels = (0..h)
            .flat_map(|row| (0..w).map(move |col| (row, col)))
            .map(|(row, col)| {
                let o =
                    (((usize::from(y + row) & 0x1FF) * 1024) + (usize::from(x + col) & 0x3FF)) * 2;
                u16::from_le_bytes([vram[o], vram[o + 1]])
            })
            .collect();
        ((x, y, w, h), texels)
    };
    let (x0, y0) = page(p.texpage);
    let mut out = vec![grab(x0 + u16::from(p.u), y0, w0.min(0x100))];
    if p.texpage2 != 0 {
        let (x1, y1) = page(p.texpage2);
        let far = u16::from(p.u.wrapping_add(p.w0 as u8).wrapping_add(0x10)) + 1;
        out.push(grab(x1, y1, far));
    }
    out
}

/// The scene model bank's pool base (`*(u16*)0x8007B6F8`): a field actor's
/// `+0x64` is this plus its scene-bank model id (`FUN_8003A1E4`,
/// `FUN_80024E08`).
pub(super) const MODEL_BANK_BASE: u32 = 0x8007_B6F8;

/// Each bind record's `(record +0x50, scene-bank model id)`, off the
/// **first** field actor in list order that carries it: the one a motion
/// stream is bound to (`FUN_8003A9D4`, [`legaia_engine_scene::field_env::stream_bound_draws`]),
/// whose `+0x64` less the bank base is the model the stream's op `0x0E` last
/// swapped in - taken back to the **displayed** frame's model where that swap
/// ran inside the display lag ([`displayed_stream_model`]).
pub fn retail_object_models(ram: &[u8]) -> Vec<(u16, i16)> {
    let base = i32::from(game_anchors::u16_at(ram, MODEL_BANK_BASE));
    let steps = crate::retail_compare_battle::recent_pass_steps(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let record = game_anchors::u16_at(ram, n + 0x50);
            if !seen.insert(record) {
                return None;
            }
            let id = i32::from(game_anchors::i16_at(ram, n + 0x64)) - base;
            let id = displayed_stream_model(ram, n, id, &steps).unwrap_or(id);
            (0..0xF0).contains(&id).then_some((record, id as i16))
        })
        .collect()
}

/// The model a stream-bound object showed on the displayed frame, when the
/// stream's newest op `0x0E` ran inside the display lag: the operand of the
/// swap before it. `None` leaves the RAM's model.
///
/// The stream (`+0x80`, op cursor `+0x84` from its first variant header) is
/// parked on a `0x05` wait straight after the swap: `FUN_80038158` runs the
/// swap without a yield, and the wait's arm (`0x80038880`) adds the frame
/// step to its `u8` cursor `+0x8B` on every tick it runs, the swap's tick
/// included. So the cursor, spent back over the recent passes' steps, counts
/// the ticks since the swap, and a swap within [`DISPLAY_LAG_PASSES`] ticks
/// is newer than the frame on screen. `koin3`'s video wall
/// (`P0[5..=8]`, a swap every `12` or `6` vsyncs) holds two panels six vsyncs
/// past their swap on `koin3_disco_king_talk_open`, their waits just run out.
///
/// A wait that runs out clears the cursor and steps over itself on that tick
/// and yields (`0x800388AC..0x800388C0`), so a cursor of `0` past a `0x05` is a wait spent whole.
///
/// [`DISPLAY_LAG_PASSES`]: crate::retail_compare_battle::DISPLAY_LAG_PASSES
// REF: FUN_80038158 (case 0x05 at 0x8003882C, case 0x0E)
pub(super) fn displayed_stream_model(
    ram: &[u8],
    node: u32,
    model: i32,
    steps: &[u8; 16],
) -> Option<i32> {
    use legaia_scene_formats::man_motion::{SELECTOR_DEFAULT, op_width};
    let stream = game_anchors::u32_at(ram, node + 0x80);
    if !(0x8000_0000..0x801F_F000).contains(&stream) {
        return None;
    }
    let pc = u32::from(game_anchors::u16_at(ram, node + 0x84));
    let cursor = game_anchors::u8_at(ram, node + 0x8B);
    // The wait the swap ran into and how much of it is spent: the one the
    // stream is parked on, or the one it finished on the RAM's own tick, which
    // cleared the cursor, stepped over the op and yielded ahead of the next.
    let (wait, spent) = if game_anchors::u8_at(ram, stream + pc) == 0x05 {
        (pc, cursor)
    } else if cursor == 0 && pc >= 2 && game_anchors::u8_at(ram, stream + pc - 2) == 0x05 {
        (pc - 2, game_anchors::u8_at(ram, stream + pc - 1))
    } else {
        return None;
    };
    // Ticks since the swap, its own included.
    let mut left = i32::from(spent);
    let mut ticks = 0u16;
    while left > 0 && usize::from(ticks) < steps.len() {
        left -= i32::from(steps[usize::from(ticks)].max(1));
        ticks += 1;
    }
    if ticks == 0 || ticks > crate::retail_compare_battle::DISPLAY_LAG_PASSES {
        return None;
    }
    // The variant holding the cursor: `[selector, delta]` headers, the
    // `0xFFFF` default last.
    let mut header = 0u32;
    let code = loop {
        let selector = game_anchors::u16_at(ram, stream + header);
        let delta = u32::from(game_anchors::u16_at(ram, stream + header + 2));
        let end = header + delta;
        if selector == SELECTOR_DEFAULT || (header + 4..end).contains(&wait) {
            break header + 4;
        }
        if delta < 4 || header > 0x400 {
            return None;
        }
        header = end;
    };
    if wait < code {
        return None;
    }
    // Every swap operand in the variant, and which one ran last before the
    // cursor; a stream on its first swap took the model of the last swap
    // before its `0x01` restart.
    let swap_at = |at: u32| {
        let lo = game_anchors::u8_at(ram, stream + at + 1);
        let hi = game_anchors::u8_at(ram, stream + at + 2);
        i32::from(i16::from_le_bytes([lo, hi]))
    };
    let mut swaps = Vec::new();
    let mut newest = None;
    let mut at = code;
    while at < code + 0x400 {
        let op = game_anchors::u8_at(ram, stream + at);
        if at == wait {
            newest = Some(swaps.len());
        }
        if op == 0x01 {
            break;
        }
        if op == 0x0E {
            swaps.push((at, swap_at(at)));
        }
        at += op_width(op)? as u32;
    }
    let newest = newest?;
    if newest == 0 || swaps.len() < 2 {
        return None;
    }
    // The wait sits straight after the swap that set the RAM's model.
    if swaps[newest - 1] != (wait - 3, model) {
        return None;
    }
    let before = if newest >= 2 {
        newest - 2
    } else {
        swaps.len() - 1
    };
    Some(swaps[before].1)
}

/// Each bind record's `(record +0x50, primitive-flag byte)` whose first field
/// actor in list order (as [`retail_object_models`] takes them) draws with
/// the semi-transparency enable in its `+0x74` word: the byte's bit 7 and its
/// ABR bits 0..=1, the part of the word the prim dispatcher ORs into every
/// packet (`FUN_80043390`). Field-VM `4C D6` writes it from a walk-on record
/// (`chitei2`'s corridor pillars) that a seat does not replay; the image
/// child writes it over the object's context (`World::seed_object_draw_flags`).
pub fn retail_object_draw_flags(ram: &[u8]) -> Vec<(u16, u8)> {
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let record = game_anchors::u16_at(ram, n + 0x50);
            if !seen.insert(record) {
                return None;
            }
            let word = game_anchors::u32_at(ram, n + 0x74);
            (word & 0x8000_0000 != 0).then_some((record, ((word >> 24) & 0x83) as u8))
        })
        .collect()
}

/// Each bind record's `(record +0x50, +0x10 & 3)`, off the first field
/// actor in list order that carries it (as [`retail_object_models`] takes
/// them). The bits are the collision exemption `FUN_801CF754` /
/// `FUN_801CF9F4` skip on: a door's touch pass raises bit `0` (`31 00`) as
/// its swing starts, so a state saved after a door opened holds it exempt,
/// touch history a seat does not replay. `mei_house_door_pcsx` holds
/// `town01`'s door at `0x08008881` with its clip at the open end; seated
/// solid, the film's first step into the doorway struck it and ran its
/// record a pass before retail's walk-on.
pub fn retail_object_exempt_bits(ram: &[u8]) -> Vec<(u16, u32)> {
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let record = game_anchors::u16_at(ram, n + 0x50);
            seen.insert(record)
                .then(|| (record, game_anchors::u32_at(ram, n + 0x10) & 3))
        })
        .collect()
}

/// Every field actor with a clip bound, first in list order per record
/// (as [`retail_object_models`] takes them). A placed object's clip is touch
/// and walk history - a door the player has just pushed open, a lid mid
/// swing - which a seat does not replay; the image child writes the cursor
/// and control word over the matching prop's own on the frame it captures
/// (`World::seed_object_prop_clip`, which leaves a prop on another clip
/// alone). The cursor is the **displayed** frame's: the RAM's taken back by
/// the display lag's game frames ([`rewind_clip_cursor`]).
pub fn retail_object_clips(ram: &[u8]) -> Vec<ObjectClipSeed> {
    object_clips_back(ram, crate::retail_compare_battle::DISPLAY_LAG_PASSES)
}

/// [`retail_object_clips`] as the RAM holds them, not taken back to the
/// displayed frame: the walk film runs on from the RAM's pass.
pub fn retail_object_clips_ram(ram: &[u8]) -> Vec<ObjectClipSeed> {
    object_clips_back(ram, 0)
}

fn object_clips_back(ram: &[u8], lag_frames: u16) -> Vec<ObjectClipSeed> {
    let step = crate::retail_compare_battle::frame_step(ram).max(1);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let record = game_anchors::u16_at(ram, n + 0x50);
            if !seen.insert(record) {
                return None;
            }
            let clip = game_anchors::u16_at(ram, n + 0x5C);
            let flags = game_anchors::u16_at(ram, n + 0x62);
            let rate = game_anchors::i16_at(ram, n + 0x6A);
            // The bound record's header (`+0x4C`): frame count at `+2`, the
            // blend gate at `+1` bit 0 and its divisor at `+6`.
            let rec = game_anchors::u32_at(ram, n + 0x4C);
            let frames = game_anchors::u16_at(ram, rec + 2);
            let gated = game_anchors::u8_at(ram, rec + 1) & 1 != 0;
            let div = game_anchors::u8_at(ram, rec + 6);
            let cursor = rewind_clip_cursor(
                game_anchors::i16_at(ram, n + 0x68),
                flags,
                frames,
                clip_display_lag_units(
                    legaia_engine_vm::actor_tick::clip_step(rate as u16, gated, div),
                    step,
                    lag_frames,
                ),
            );
            (1..0x100).contains(&clip).then_some(ObjectClipSeed {
                record,
                clip: clip as u8,
                cursor,
                flags,
                rate,
            })
        })
        .collect()
}

/// The ramp scheduler's pool (`FUN_8003C5F0` installs, `FUN_80036D80`
/// ticks): 64 slots of `0x20`, slot 0 the list header.
const RAMP_POOL: u32 = 0x801C_66A0;

/// The drawn field placements' X / Z Euler angles (`+0x24` / `+0x28`, the
/// pair `FUN_8001ADA4` hands the three-angle composer with the heading) as
/// the displayed frame drew them, per flat MAN index: what
/// `LEGAIA_SEAT_TILTS` stands the engine's placements on. A word a live
/// ramp-pool slot drives (`kind 2`, the motion stream's `0x15` / `0x16` or
/// the field VM's `4C 43` / `4C 44`) is taken back the display lag on the
/// slot's own law: the tick subtracts the frame step from `remaining`
/// (`+0x14`) and stores `end + (start - end) * remaining / total`, so the
/// displayed frame's value is the same lerp `lag * step` higher, the
/// install's `start` at most. `juui1_vortex_tunnel` holds Gala's `16 00 00
/// 3C 00` two passes in (`-20 -> 0` over `60`, `54` left): the RAM's `-18`,
/// the displayed `-20`.
///
/// REF: FUN_80036D80
pub fn retail_object_tilts(ram: &[u8]) -> Vec<(u16, i16, i16)> {
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            seen.insert(flat).then(|| {
                let tilt = |dest: u32, op: u8| {
                    ended_stream_tween(ram, n, n + dest, op)
                        .unwrap_or_else(|| displayed_ramp_word(ram, n + dest))
                };
                (flat, tilt(0x24, 0x15), tilt(0x28, 0x16))
            })
        })
        .collect()
}

/// A motion-stream tween that ended inside the display lag, as the displayed
/// pass drew its word: `None` where the stream's newest op is no such tween, or
/// where it was over by then.
///
/// A finished slot leaves the pool's list with its words in place
/// (`FUN_80036D80` clears the busy word `+0x1E` alone), so its start, end and
/// length stand; when it ended is the stream's to say. The tween arm
/// installs without a yield (`0x800398F0` / `0x800399F4`), so the `0x05` wait
/// behind it adds the frame step to `+0x8B` from the install's own pass on
/// ([`displayed_stream_model`]), and the slot takes its first step a pass
/// later: the wait's spent count less the install pass's step is the tween's
/// age. `juui1_vortex_noa_close` holds Vahn's and Noa's rolls at `60` and
/// `120`, the ends of two `30`-vsync tweens under waits `33` spent: the frame
/// on screen drew `66` and `132`.
// REF: FUN_80036D80, FUN_80038158 (cases 0x05, 0x15, 0x16)
fn ended_stream_tween(ram: &[u8], node: u32, dest: u32, op: u8) -> Option<i16> {
    let stream = game_anchors::u32_at(ram, node + 0x80);
    let pc = u32::from(game_anchors::u16_at(ram, node + 0x84));
    if !(0x8000_0000..0x801F_F000).contains(&stream)
        || pc < 5
        || game_anchors::u8_at(ram, stream + pc) != 0x05
        || game_anchors::u8_at(ram, stream + pc - 5) != op
    {
        return None;
    }
    let word = |at: u32| {
        u16::from_le_bytes([
            game_anchors::u8_at(ram, stream + at),
            game_anchors::u8_at(ram, stream + at + 1),
        ])
    };
    let (end, total) = (word(pc - 4) as i16, i32::from(word(pc - 2)));
    let slot = |busy: bool| {
        (1..64u32).map(|i| RAMP_POOL + i * 0x20).find(|&s| {
            (game_anchors::u16_at(ram, s + 0x1E) != 0) == busy
                && game_anchors::u32_at(ram, s + 4) == dest
                && (busy
                    || (game_anchors::u32_at(ram, s + 0xC) as i32 == i32::from(end)
                        && game_anchors::u32_at(ram, s + 0x10) as i32 == total))
        })
    };
    // A live slot is taken back on its own count.
    if total == 0 || slot(true).is_some() {
        return None;
    }
    let start = game_anchors::u32_at(ram, slot(false)? + 8) as i32;
    let steps = crate::retail_compare_battle::recent_pass_steps(ram);
    let mut age = i32::from(game_anchors::u8_at(ram, node + 0x8B));
    // Off with the install pass's step: the last one the count is made of.
    let mut left = age;
    for &step in &steps {
        let step = i32::from(step.max(1));
        if left <= step {
            age -= left;
            break;
        }
        left -= step;
    }
    let lag = usize::from(crate::retail_compare_battle::DISPLAY_LAG_PASSES);
    let back: i32 = steps[..lag].iter().map(|&s| i32::from(s.max(1))).sum();
    let left = total - (age - back);
    (1..=total)
        .contains(&left)
        .then(|| (i32::from(end) + (start - i32::from(end)) * left / total) as i16)
}

/// The look turns of a retail state's posed field actors (op `4C 45`), as the
/// displayed frame drew them: `(flat, object, [x, y, z])`. The animated
/// renderer turns the object the model list's `+0x9A` names by its `+0x94` /
/// `+0x96` / `+0x98` (`0x8001BB40..0x8001BB88`), and the op ramps each angle
/// through a slot of the ramp pool, so an angle still turning is taken back
/// by that slot's own lerp ([`retail_object_tilts`]). `juui1`'s flying party
/// turn their heads this way: on the replay's clock the body matched to the
/// pixel and the head did not. A list with no look holds object `-1`.
///
/// A turn that has run out says nothing of when it did (its slot is freed at
/// count `0`), so an actor with one is left on the replay's own ramp
/// ([`ramp_ran_out`]): `vozz_tree_closeup_noa_vahn` holds Vahn's head on the end
/// of two `40`-vsync turns that the screen shows a few vsyncs short of it.
///
/// REF: FUN_8001B964, FUN_80036D80
pub fn retail_looks(ram: &[u8]) -> Vec<(u16, u8, [i16; 3])> {
    let in_ram = |p: u32| (p & 0xFFE0_0000) == 0x8000_0000;
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let list = game_anchors::u32_at(ram, n + 0x44);
            // Only a posed node is drawn by the routine that reads the look.
            if !in_ram(list) || !in_ram(game_anchors::u32_at(ram, n + 0x4C)) {
                return None;
            }
            let object = u8::try_from(game_anchors::i16_at(ram, list + 0x9A)).ok()?;
            if (0x94..=0x98)
                .step_by(2)
                .any(|o| ramp_ran_out(ram, list + o))
            {
                return None;
            }
            let flat = game_anchors::u16_at(ram, n + 0x50);
            (u32::from(object) < game_anchors::u32_at(ram, list) && seen.insert(flat)).then(|| {
                let angle = |o: u32| displayed_ramp_word(ram, list + o);
                (flat, object, [angle(0x94), angle(0x96), angle(0x98)])
            })
        })
        .collect()
}

/// The field actors' render scales `+0x72` (`0x1000` = 1.0) as the displayed
/// frame drew them, per flat index: what `LEGAIA_SEAT_OBJECT_SCALES` stands
/// the engine's on. The word is the last `4C 40` a script ran on the actor,
/// so it is history where the record that wrote it has ended: `conc3`
/// `P2[10]` grows the Mist spring's flames (flat `18`) out of scale `0`, and
/// `conc3_mist_night_free`, saved past it, holds them at full size where a
/// card load keeps the bind record's `0`. A word a ramp-pool slot drives is
/// taken back the display lag ([`retail_object_tilts`]'s law).
///
/// REF: FUN_8001ADA4 (0x8001B240..0x8001B28C), FUN_80036D80
pub fn retail_object_scales(ram: &[u8]) -> Vec<(u16, u16)> {
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            seen.insert(flat)
                .then(|| (flat, displayed_ramp_word(ram, n + 0x72) as u16))
        })
        .collect()
}

/// The field actors' headings (`+0x26`) as the displayed frame drew them, per
/// flat index: what `LEGAIA_SEAT_OBJECT_HEADINGS` stands the engine's placed
/// objects on. An object a finished record turned keeps that angle, which a
/// card load's bind does not hold (`conc3`'s Mist pool, flat `17`, at
/// `0xF00`). A placement's heading has its own seats
/// ([`super::scripted_seats`]).
pub fn retail_object_headings(ram: &[u8]) -> Vec<(u16, u16)> {
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            seen.insert(flat)
                .then(|| (flat, displayed_ramp_word(ram, n + 0x26) as u16 & 0x0FFF))
        })
        .collect()
}

/// The halfword at `dest` as the displayed frame read it: a word a live
/// ramp-pool slot drives taken back the display lag on the slot's lerp, any
/// other as the RAM holds it ([`retail_object_tilts`]).
fn displayed_ramp_word(ram: &[u8], dest: u32) -> i16 {
    let step = i32::from(crate::retail_compare_battle::frame_step(ram).max(1));
    let back = step * i32::from(crate::retail_compare_battle::DISPLAY_LAG_PASSES);
    (1..64u32)
        .map(|i| RAMP_POOL + i * 0x20)
        .find(|&s| {
            game_anchors::u16_at(ram, s + 0x1E) != 0
                && game_anchors::u32_at(ram, s + 4) == dest
                && game_anchors::u16_at(ram, s + 0x18) == 2
        })
        .and_then(|s| {
            let start = game_anchors::u32_at(ram, s + 8) as i32;
            let end = game_anchors::u32_at(ram, s + 0xC) as i32;
            let total = game_anchors::u32_at(ram, s + 0x10) as i32;
            let left = game_anchors::u32_at(ram, s + 0x14) as i32;
            (total > 0).then(|| {
                // Installed inside the lag, over a slot still running: the
                // displayed pass drew the older ramp.
                if left + back > total
                    && let Some(v) = replaced_ramp_word(ram, s, start, left + back - total)
                {
                    return v;
                }
                let left = (left + back).min(total);
                (end + (start - end) * left / total) as i16
            })
        })
        .unwrap_or_else(|| game_anchors::i16_at(ram, dest))
}

/// Whether the word at `dest` rests on the end of a ramp that has run out:
/// no live slot drives it, and a freed one on it counted down to that value.
fn ramp_ran_out(ram: &[u8], dest: u32) -> bool {
    let mut ended = false;
    for s in (1..64u32).map(|i| RAMP_POOL + i * 0x20) {
        if game_anchors::u32_at(ram, s + 4) != dest {
            continue;
        }
        if game_anchors::u16_at(ram, s + 0x1E) != 0 {
            return false;
        }
        ended |= game_anchors::u32_at(ram, s + 8) != game_anchors::u32_at(ram, s + 0xC)
            && game_anchors::u32_at(ram, s + 0xC) as i32
                == i32::from(game_anchors::i16_at(ram, dest));
    }
    ended
}

/// The word of slot `s` `before` vsyncs ahead of its install, where the install
/// cut into another slot's ramp on the same destination: `start` is that
/// ramp's live value, so the count it had left is the one whose lerp gives
/// `start`, and the older word is the same lerp `before` higher. The older slot
/// stands in the pool whether it has run out since or not.
/// `koin3_disco_king_talk_open` ramps a head `0 -> 300` over `14` and, at
/// `258`, back to `0` over `12`; its displayed pass drew `193`.
fn replaced_ramp_word(ram: &[u8], s: u32, start: i32, before: i32) -> Option<i16> {
    let dest = game_anchors::u32_at(ram, s + 4);
    let mut older = (1..64u32).map(|i| RAMP_POOL + i * 0x20).filter_map(|p| {
        let (from, to, total) = (
            game_anchors::u32_at(ram, p + 8) as i32,
            game_anchors::u32_at(ram, p + 0xC) as i32,
            game_anchors::u32_at(ram, p + 0x10) as i32,
        );
        if p == s || total <= 0 || total > 0x1000 || game_anchors::u32_at(ram, p + 4) != dest {
            return None;
        }
        let at = |left: i32| to + (from - to) * left / total;
        (1..total)
            .find(|&left| at(left) == start)
            .map(|left| at((left + before).min(total)) as i16)
    });
    let one = older.next()?;
    // Two ramps through the same value do not say which was cut.
    older.next().is_none().then_some(one)
}

/// The blend a pulsing motion stream had on the displayed frame, where the
/// fade in slot `s` was installed inside the display lag: the fade before it
/// was still running. The new one takes over the old one's slot, so the pool
/// has nothing left of it, and the stream is read instead. Only a loop of
/// fades (`0C`) and waits (`05`) closed by a jump (`01`) is taken, and only
/// where one pair of neighbours fits the slot's two ends.
///
/// `bubu1`'s window light runs `0C ->0 over 6, 05 6, 0C ->0x300 over 6, 05 6`:
/// a room state saved on the pass that turns it down holds `768`, and its
/// frame, two passes of `2` back, drew the climb at `256`.
// REF: FUN_80038158 (0x8003918C, op 0x0C)
fn stream_fade_before(ram: &[u8], node: u32, s: u32, back: i32) -> Option<i32> {
    let (start, end, total, left) = (
        game_anchors::u32_at(ram, s + 8) as i32,
        game_anchors::u32_at(ram, s + 0xC) as i32,
        game_anchors::u32_at(ram, s + 0x10) as i32,
        game_anchors::u32_at(ram, s + 0x14) as i32,
    );
    let before = left + back - total;
    let stream = game_anchors::u32_at(ram, node + 0x80);
    if total <= 0 || before <= 0 || !(0x8000_0000..0x8020_0000).contains(&stream) {
        return None;
    }
    let mut fades = Vec::new();
    let mut at = stream + STREAM_BODY;
    loop {
        match game_anchors::u8_at(ram, at) {
            0x0C => {
                fades.push((
                    i32::from(game_anchors::u16_at(ram, at + 4)),
                    i32::from(game_anchors::u16_at(ram, at + 6)),
                ));
                at += 8;
            }
            0x05 => at += 2,
            0x01 if u32::from(game_anchors::u8_at(ram, at + 1)) == STREAM_BODY => break,
            _ => return None,
        }
        if fades.len() > 32 {
            return None;
        }
    }
    let n = fades.len();
    let mut fits = (0..n).filter(|&i| fades[i].0 == start && fades[(i + 1) % n].0 == end);
    let i = fits.next()?;
    if fits.next().is_some() || fades[i].1 <= 0 {
        return None;
    }
    let (from, (to, over)) = (fades[(i + n - 1) % n].0, fades[i]);
    Some(to + (from - to) * before.min(over) / over)
}

/// The cursor of a one-variant motion stream's first op, against the pointer
/// the actor keeps at `+0x80`: past the variant's selector and body length.
const STREAM_BODY: u32 = 4;

/// The field actors' draw tints (`+0x74` colour, `+0x78` blend: field-VM
/// `4C 81`, `FUN_8003C5F0`), both words as the displayed frame drew them:
/// `(flat, colour, blend)`. A ramp-pool slot tints the colour under kind `3`
/// and the blend under kind `2`, or `4` where a motion stream's op `0x0C`
/// installed it. A tint whose tween is over is the result of
/// a script that ran once, so it is listed too: `conc3` `P2[10]` cues the
/// Mist spring's flames (flat `18`) blue and ends. The player is listed under
/// its field-VM id `0xF8`: `tunnelc`'s snow door leaves it an eighth white.
/// The tick subtracts the frame step from `remaining` (`+0x14`) and stores
/// the lerp of `start` / `end` by it, so the displayed frame's word is the
/// same lerp `lag * step` higher, the install's `start` at most
/// ([`retail_object_tilts`]'s law). The dispatcher stages the pair as the GTE
/// far colour and `IR0` (`FUN_8001ADA4` -> `FUN_80043390`).
///
/// `conc3_ceremony_mist_pillar_displayed`'s basin soldier (flat `64`) fades
/// out of a white cue, `0x400 -> 0` over `60` with `8` left: the RAM's
/// `136`, the displayed `238`.
// REF: FUN_80036D80 (the ticker), FUN_8003C5F0
pub fn retail_actor_tints(ram: &[u8]) -> Vec<(u16, u32, u16)> {
    let step = i32::from(crate::retail_compare_battle::frame_step(ram).max(1));
    let back = step * i32::from(crate::retail_compare_battle::DISPLAY_LAG_PASSES);
    let slot = |dest: u32, kinds: &[u16]| {
        (1..64u32).map(|i| RAMP_POOL + i * 0x20).find(|&s| {
            game_anchors::u16_at(ram, s + 0x1E) != 0
                && game_anchors::u32_at(ram, s + 4) == dest
                && kinds.contains(&game_anchors::u16_at(ram, s + 0x18))
        })
    };
    let displayed = |s: u32, colour: bool| -> Option<i32> {
        let start = game_anchors::u32_at(ram, s + 8) as i32;
        let end = game_anchors::u32_at(ram, s + 0xC) as i32;
        let total = game_anchors::u32_at(ram, s + 0x10) as i32;
        let left = game_anchors::u32_at(ram, s + 0x14) as i32;
        (total > 0).then(|| {
            let left = (left + back).min(total);
            if colour {
                legaia_engine_motion_vm::ambient_motion::rgb_lerp(start, end, left, total, false)
            } else {
                end + (start - end) * left / total
            }
        })
    };
    let player = game_anchors::player_ptr(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) == player || game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = if Some(n) == player {
                0xF8
            } else {
                game_anchors::u16_at(ram, n + 0x50)
            };
            let colour = slot(n + 0x74, &[3]);
            let blend = slot(n + 0x78, &[2, 4]);
            if !seen.insert(flat) {
                return None;
            }
            let c = colour
                .and_then(|s| displayed(s, true))
                .map_or(game_anchors::u32_at(ram, n + 0x74), |v| v as u32);
            let b = blend
                .and_then(|s| stream_fade_before(ram, n, s, back).or_else(|| displayed(s, false)))
                .map_or(game_anchors::u16_at(ram, n + 0x78), |v| v as u16);
            Some((flat, c, b))
        })
        .collect()
}

/// The player's clip words as the displayed frame stood them. The player's
/// node ticks through its own handler `FUN_801D2298`, so
/// [`retail_object_clips`] does not list it, and a seat stands it idle; a
/// capture the pad was running holds the run clip `3` mid-stride
/// (`+0x10 & PARTY_BANK_FLAG` selects the bank, `lw v0,0x10(s0)` at
/// `0x80020534`). `record` is `0` for a party-bank clip and `1` for one of
/// the scene's own records (the bit down: `dream`'s Noa on scene clip `6`).
pub fn retail_player_clip(ram: &[u8]) -> Option<ObjectClipSeed> {
    player_clip_seed(ram, true)
}

/// The player's clip words as the RAM holds them, for a seat that runs on
/// from the state's own pass (the walk film's): no rewind to the displayed
/// frame and no skip of a walking player, whose position the film seats
/// from the same RAM.
pub fn retail_player_clip_ram(ram: &[u8]) -> Option<ObjectClipSeed> {
    player_clip_seed(ram, false)
}

/// The clip override `_DAT_8007B6AC` (field-VM op `4C CE`).
const PLAYER_CLIP_OVERRIDE: u32 = 0x8007_B6AC;

/// The scene model a script has re-staged the player onto (op `4C 50`: the
/// node's `+0x64` less the scene bank's base), its party-bank bit and the
/// clip override, as `(model, party bank, override)`. `None` for a player on
/// its own party body, whose `+0x64` is a party slot below the base.
pub fn retail_player_rig(ram: &[u8]) -> Option<(i16, bool, u8)> {
    let p = game_anchors::player_ptr(ram)?;
    let base = game_anchors::u16_at(ram, MODEL_BANK_BASE) as i16;
    let model = game_anchors::i16_at(ram, p + 0x64) - base;
    let party = game_anchors::u32_at(ram, p + 0x10)
        & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG
        != 0;
    (base > 0 && (0..0xF0).contains(&model))
        .then(|| (model, party, game_anchors::u8_at(ram, PLAYER_CLIP_OVERRIDE)))
}

fn player_clip_seed(ram: &[u8], displayed: bool) -> Option<ObjectClipSeed> {
    let p = game_anchors::player_ptr(ram)?;
    // A party-flagged pick under the override binds a scene record too, the
    // bit cleared around the bind (`legaia_engine_field::field_player_clip`).
    let scene = game_anchors::u32_at(ram, p + 0x10)
        & legaia_engine_field::field_player_clip::PARTY_BANK_FLAG
        == 0
        || game_anchors::u32_at(ram, PLAYER_CLIP_OVERRIDE) != 0;
    // A scene clip is seated only on a player standing still (`+0x14` /
    // `+0x18` where the tick began, `+0x1C` / `+0x20`): a script walking the
    // player (`credits_rimelm_walkaway_pcsx`) draws its pose beside a
    // position the seat does not take back to the displayed frame. A carried
    // one (`retail_carried_player_seat`) is taken back, and its clip with it.
    if displayed
        && scene
        && retail_carried_player_seat(ram).is_none()
        && (game_anchors::u16_at(ram, p + 0x14) != game_anchors::u16_at(ram, p + 0x1C)
            || game_anchors::u16_at(ram, p + 0x18) != game_anchors::u16_at(ram, p + 0x20))
    {
        return None;
    }
    let clip = game_anchors::u16_at(ram, p + 0x5C);
    let flags = game_anchors::u16_at(ram, p + 0x62);
    let rate = game_anchors::i16_at(ram, p + 0x6A);
    let rec = game_anchors::u32_at(ram, p + 0x4C);
    let frames = game_anchors::u16_at(ram, rec + 2);
    let gated = game_anchors::u8_at(ram, rec + 1) & 1 != 0;
    let div = game_anchors::u8_at(ram, rec + 6);
    let raw = game_anchors::i16_at(ram, p + 0x68);
    let cursor = if displayed {
        rewind_clip_cursor(
            raw,
            flags,
            frames,
            clip_display_lag_units(
                legaia_engine_vm::actor_tick::clip_step(rate as u16, gated, div),
                crate::retail_compare_battle::frame_step(ram).max(1),
                crate::retail_compare_battle::DISPLAY_LAG_PASSES,
            ),
        )
    } else {
        raw
    };
    (1..0x100).contains(&clip).then_some(ObjectClipSeed {
        record: u16::from(scene),
        clip: clip as u8,
        cursor,
        flags,
        rate,
    })
}

/// How far a clip cursor moved over the display lag: one anim tick
/// (`FUN_800204F8`) adds the clip step times the frame-step scalar
/// `DAT_1F800393` (`mult a0,v0` at `0x80020660` / `0x80020680`), so each of
/// the `lag_frames` game frames moves it `clip_step * frame_step` units.
/// `nilboa`'s Noa runs a gated clip (divisor `4`, step `4`) on a step-`2`
/// frame: `8` a game frame, `16` over the two-frame lag.
pub fn clip_display_lag_units(clip_step: u16, frame_step: u8, lag_frames: u16) -> u16 {
    clip_step
        .saturating_mul(u16::from(frame_step))
        .saturating_mul(lag_frames)
}

/// A clip cursor `back` units before the capture, as the anim tick
/// (`FUN_800204F8`) would have stood it: a held clip (`+0x62 & 2`) does not
/// move; otherwise it steps against its direction (`& 0x80` reverses), and
/// a cursor taken past the start clamps to it for a one-shot clip
/// (`& 8`) and wraps by the clip's span (`frames * 16`) for a looping one.
/// `nilboa`'s Noa loops her clip `45` (eight frames at `8` a game frame) and
/// the state holds cursor `48` on a step-`2` frame: the displayed frame is
/// two game frames back, at `32`, and her arms are down there where the
/// RAM's `48` has them raised.
///
/// A one-shot clip standing on the limit it clamps to (`frames * 16 - 1`
/// forward, `0` reversed) with the end latch `0x100` up is parked there and
/// is not taken back. The tick clears the latch and raises it again on every
/// pass that finds the cursor at the limit (`0x80020638`, `0x800206D4` /
/// `0x80020728`), so the state cannot say how long ago the clip arrived; a
/// one-shot spends every tick after its swing on that limit, which makes
/// "parked" the reading the frame bears out. `mei_house_door_pcsx`'s door
/// (`town01` record 1, clip 1, cursor `479` of a 30-frame clip) shows the
/// open leaf of the end pose, not the leaf two game frames short of it.
pub fn rewind_clip_cursor(cursor: i16, flags: u16, frames: u16, back: u16) -> i16 {
    use legaia_engine_scene::field_env::{ANIM_CLAMP, ANIM_END, ANIM_HOLD, ANIM_REVERSE};
    if flags & ANIM_HOLD != 0 || back == 0 || frames == 0 {
        return cursor;
    }
    let span = i32::from(frames) * 16;
    let limit = if flags & ANIM_REVERSE == 0 {
        span - 1
    } else {
        0
    };
    if flags & ANIM_CLAMP != 0 && flags & ANIM_END != 0 && i32::from(cursor) == limit {
        return cursor;
    }
    let back = i32::from(back);
    let c = i32::from(cursor);
    let c = if flags & ANIM_REVERSE == 0 {
        c - back
    } else {
        c + back
    };
    let c = if flags & ANIM_CLAMP != 0 {
        c.clamp(0, span - 1)
    } else {
        c.rem_euclid(span)
    };
    c as i16
}

/// Every placement the ambient motion VM is walking or turning
/// ([`retail_ambient_heading`]), at its **displayed** seat - the `rand()`
/// history the facing channel does not score, which the image child stands
/// where retail's frame shows it (`World::seed_ambient_walker`).
///
/// The RAM's `+0x14` / `+0x18` is the newest tick's; the frame on the TV is
/// [`DISPLAY_LAG_FRAMES`] older ([`walker_displayed_seat`]).
pub fn retail_walkers(ram: &[u8]) -> Vec<WalkerSeed> {
    let mut walkers = ambient_walkers(ram);
    let watchers = walker_watchers(ram, &walkers);
    walkers.extend(watchers);
    walkers
}

/// The placements a script holds facing an ambient walker, on the bearing of
/// that walker's **displayed** seat.
///
/// `geremi`'s record at `0x800E7E79` runs `CC 35 85 00 00 37` on every pass:
/// the woman with the plant pot (flat `53`) turns with no budget toward the
/// neighbour (flat `55`) who wanders beside her, so her heading is his
/// `rand()` history too. The op's payload pointer stays on her node at
/// `+0x94` once the turn has landed.
///
/// REF: FUN_801DE840 (`0x4C` nibble 8 sub `5` / `E` / `F`), FUN_8003774C
fn walker_watchers(ram: &[u8], walkers: &[WalkerSeed]) -> Vec<WalkerSeed> {
    let player = game_anchors::player_ptr(ram);
    let mut seen: std::collections::BTreeSet<u16> = walkers.iter().map(|w| w.flat).collect();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let op = game_anchors::u32_at(ram, n + 0x94);
            (0x8000_0000..0x8020_0000).contains(&op).then_some(())?;
            let b = |i: u32| game_anchors::u8_at(ram, op + i);
            // The target byte, the zero budget and the bind.
            (b(0) == 0xCC
                && u16::from(b(1)) == flat
                && matches!(b(2), 0x85 | 0x8E | 0x8F)
                && [b(3), b(4)] == [0, 0])
            .then_some(())?;
            let bind = walkers.iter().find(|w| w.flat == u16::from(b(5)))?;
            let at = |o: u32| game_anchors::i16_at(ram, n + o);
            let (x, z) = (at(0x14), at(0x18));
            // The op named above is the last one to turn her only while she
            // still stands on its bearing.
            let live =
                super::scripted_seats::face_at_heading((x, z), walker_ram_seat(ram, bind.flat)?)?;
            (live & 0x0FFF == at(0x26) as u16 & 0x0FFF).then_some(())?;
            let heading = super::scripted_seats::face_at_heading((x, z), (bind.x, bind.z))?;
            seen.insert(flat).then_some(WalkerSeed {
                flat,
                x,
                z,
                heading: heading & 0x0FFF,
            })
        })
        .collect()
}

/// Where the RAM holds the field actor on flat index `flat`.
fn walker_ram_seat(ram: &[u8], flat: u16) -> Option<(i16, i16)> {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .find(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08
                && game_anchors::u16_at(ram, n + 0x50) == flat
        })
        .map(|n| {
            (
                game_anchors::i16_at(ram, n + 0x14),
                game_anchors::i16_at(ram, n + 0x18),
            )
        })
}

/// [`retail_walkers`] less the placements that watch one.
fn ambient_walkers(ram: &[u8]) -> Vec<WalkerSeed> {
    let player = game_anchors::player_ptr(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| retail_stream_turns(ram, n))
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let (x, z) = walker_displayed_seat(
                (
                    game_anchors::i16_at(ram, n + 0x14),
                    game_anchors::i16_at(ram, n + 0x18),
                ),
                (
                    game_anchors::i16_at(ram, n + 0x1C),
                    game_anchors::i16_at(ram, n + 0x20),
                ),
                DISPLAY_LAG_FRAMES,
            );
            seen.insert(flat).then(|| WalkerSeed {
                flat,
                x,
                z,
                // A facing ramp turns the walker a step every tick: the
                // displayed pass drew it `DISPLAY_LAG_FRAMES` steps back.
                heading: displayed_ramp_heading(ram, n, DISPLAY_LAG_FRAMES as u32)
                    .or_else(|| displayed_wander_heading(ram, n, DISPLAY_LAG_FRAMES as u32))
                    .unwrap_or_else(|| game_anchors::u16_at(ram, n + 0x26))
                    & 0x0FFF,
            })
        })
        .collect()
}

/// Every other field-actor-ticked placement the RAM catches mid-move, at its
/// **displayed** seat: a node whose `+0x14` / `+0x18` stands off the
/// `+0x1C` / `+0x20` the tick iterator copied before its tick
/// ([`walker_displayed_seat`]) moved this frame, whatever moved it - a
/// script's move op, a motion VM - and the screen shows it
/// [`DISPLAY_LAG_FRAMES`] steps back. The ambient walkers
/// ([`retail_walkers`]) and the player are left to their own seats.
/// `credits_edstati3_fullscreen_pcsx`'s departing train (flats `25..=32`,
/// eight units a frame) and the three bodies beside it (`49..=51`, sixteen)
/// stood a frame's step past the capture on the RAM's seats: `.983` (`.996`
/// under the console's fill rule, which put every slanted edge a pixel
/// right) to `1.000`.
pub fn retail_displayed_movers(ram: &[u8]) -> Vec<WalkerSeed> {
    let player = game_anchors::player_ptr(ram);
    let walkers: std::collections::BTreeSet<u16> =
        retail_walkers(ram).iter().map(|w| w.flat).collect();
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let pos = (
                game_anchors::i16_at(ram, n + 0x14),
                game_anchors::i16_at(ram, n + 0x18),
            );
            let prev = (
                game_anchors::i16_at(ram, n + 0x1C),
                game_anchors::i16_at(ram, n + 0x20),
            );
            if pos == prev || walkers.contains(&flat) || !seen.insert(flat) {
                return None;
            }
            let (x, z) = walker_displayed_seat(pos, prev, DISPLAY_LAG_FRAMES);
            Some(WalkerSeed {
                flat,
                x,
                z,
                heading: game_anchors::u16_at(ram, n + 0x26) & 0x0FFF,
            })
        })
        .collect()
}

/// The overworld bodies a motion stream carries over the ground - Zora's
/// Floating Castle, the Karisto cart - at their **displayed** seats
/// ([`walker_displayed_seat`]). They are the nodes with a live stream
/// (`+0x10 & 0x80`, `+0x80`) at a script-held height (`0x2000_0000`, `+0x8E`).
///
/// Where a stream has carried its body is time since the scene was entered,
/// which the image child's load does not replay. A stream steps its body on
/// some frames and rests it on others, so a node whose tick did not move it
/// is listed all the same, on the seat it holds. Every other body keeps the
/// engine's own seat, so the position channel still scores it.
pub fn retail_overworld_movers(ram: &[u8]) -> Vec<WalkerSeed> {
    let player = game_anchors::player_ptr(ram);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x2000_0080 == 0x2000_0080)
        .filter(|&n| (0x8000_0000..0x8020_0000).contains(&game_anchors::u32_at(ram, n + 0x80)))
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let at = |o: u32| game_anchors::i16_at(ram, n + o);
            let (x, z) = walker_displayed_seat(
                (at(0x14), at(0x18)),
                (at(0x1C), at(0x20)),
                DISPLAY_LAG_FRAMES,
            );
            seen.insert(flat).then(|| WalkerSeed {
                flat,
                x,
                z,
                heading: game_anchors::u16_at(ram, n + 0x26) & 0x0FFF,
            })
        })
        .collect()
}

/// A player a script is carrying, at its **displayed** seat `(X, Y, Z)`.
///
/// The player's node is engaged (`+0x10 & 0x80000`, a record holds it) and
/// stands off the `+0x1C` / `+0x20` the tick iterator copied before its
/// tick, so a move op or a glide stepped it this frame, and the screen shows
/// it [`DISPLAY_LAG_FRAMES`] steps back ([`walker_displayed_seat`]), as it
/// shows every other mover ([`retail_displayed_movers`]). A pad walk is not
/// listed: its player is free, and its rewind takes the camera back with it.
/// `rugi_p2_72_flyin_crossing` flies Vahn `32` a frame through the slab his
/// raised `+0x42` clips him on: the RAM stands him `64` past its edge, whole,
/// and the frame on screen has him on the edge, half through.
pub fn retail_carried_player_seat(ram: &[u8]) -> Option<(i16, i16, i16)> {
    let p = game_anchors::player_ptr(ram)?;
    if game_anchors::u32_at(ram, p + 0x10) & 0x0008_0000 == 0 {
        return None;
    }
    let pos = (
        game_anchors::i16_at(ram, p + 0x14),
        game_anchors::i16_at(ram, p + 0x18),
    );
    let prev = (
        game_anchors::i16_at(ram, p + 0x1C),
        game_anchors::i16_at(ram, p + 0x20),
    );
    if pos == prev {
        return None;
    }
    let (x, z) = walker_displayed_seat(pos, prev, DISPLAY_LAG_FRAMES);
    let y = game_anchors::i16_at(ram, p + 0x16);
    let (y, _) = walker_displayed_seat(
        (y, 0),
        (game_anchors::i16_at(ram, p + 0x1E), 0),
        DISPLAY_LAG_FRAMES,
    );
    Some((x, y, z))
}

/// One actor's ambient stream exactly as the RAM holds it on the state's
/// newest tick: the stream state a retail-seeded run resumes, and the seat
/// and raw heading it resumes from. [`retail_walkers`] holds the *displayed*
/// seat for the image; this is the live one.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailAmbientStream {
    pub seat: legaia_engine_core::world::AmbientStreamSeat,
    pub x: i16,
    pub z: i16,
    pub heading: u16,
}

/// The default-move arena `0x801C6470`, one `[move, anim, phase, _]` record
/// per actor keyed by `+0x50`.
const DEFAULT_MOVE_ARENA: u32 = 0x801C_6470;

/// Every actor node running an ambient stream (`+0x10 & 0x80`, a live
/// `+0x80` stream pointer), in actor-list order. Its order, walked with the
/// lists head to tail, is the tick order retail's `FUN_8002519C` runs and so
/// the order the streams' `rand()` draws land in.
pub fn retail_ambient_streams(ram: &[u8]) -> Vec<RetailAmbientStream> {
    let player = game_anchors::player_ptr(ram);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x80 != 0)
        .filter(|&n| (0x8000_0000..0x8020_0000).contains(&game_anchors::u32_at(ram, n + 0x80)))
        .map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let selector = game_anchors::u16_at(ram, n + 0x86);
            let arena = DEFAULT_MOVE_ARENA + u32::from(flat) * 4;
            RetailAmbientStream {
                seat: legaia_engine_core::world::AmbientStreamSeat {
                    flat,
                    selector: selector & 0x0FFF,
                    pc: game_anchors::u16_at(ram, n + 0x84),
                    cursor: u16::from(game_anchors::u8_at(ram, n + 0x8B))
                        | (u16::from(game_anchors::u8_at(ram, n + 0xB7)) << 8),
                    wander_dir: ((selector >> 11) & 6) as u8,
                    wander_phase: game_anchors::u8_at(ram, arena + 2),
                    default_move: [
                        game_anchors::u8_at(ram, arena),
                        game_anchors::u8_at(ram, arena + 1),
                    ],
                },
                x: game_anchors::i16_at(ram, n + 0x14),
                z: game_anchors::i16_at(ram, n + 0x18),
                heading: game_anchors::u16_at(ram, n + 0x26),
            }
        })
        .collect()
}

/// The placements' actor list (`_DAT_8007C354`) as flat MAN indices
/// (`+0x50`), head to tail, those without a stream included.
// REF: FUN_8002519C, FUN_80020454
pub fn retail_actor_list(ram: &[u8]) -> Vec<u16> {
    let player = game_anchors::player_ptr(ram);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .map(|n| game_anchors::u16_at(ram, n + 0x50))
        .collect()
}

/// Every field-actor-ticked placement whose walk kernel runs a budgeted
/// op-`0x38` turn at the save: the halt bit `+0x10 & 0x400` up and the op
/// the acquire seated at `+0x94` (`sw s0,0x94(s5)`, the shared halt-acquire
/// store) a `38 <op0> <op1>` with a non-zero budget. Returns the flat index
/// `+0x50`, the two operands and the frames the kernel has spent on it
/// (`+0x54`). How far a turn has run is time since its arm, which a seed's
/// own run does not replay.
// REF: FUN_801DE840 (case 0x38), FUN_8003774C (case 0x38)
pub fn retail_held_turns(ram: &[u8]) -> Vec<(u16, u8, u8, u16)> {
    let player = game_anchors::player_ptr(ram);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x400 != 0)
        .filter_map(|n| {
            let op = game_anchors::u32_at(ram, n + 0x94);
            if !(0x8000_0000..0x8020_0000).contains(&op) {
                return None;
            }
            let code = game_anchors::u8_at(ram, op);
            if code & 0x7F != 0x38 {
                return None;
            }
            let at = op + if code & 0x80 != 0 { 2 } else { 1 };
            let (op0, op1) = (
                game_anchors::u8_at(ram, at),
                game_anchors::u8_at(ram, at + 1),
            );
            (op1 & 0x7F != 0).then(|| {
                (
                    game_anchors::u16_at(ram, n + 0x50),
                    op0,
                    op1,
                    game_anchors::u16_at(ram, n + 0x54),
                )
            })
        })
        .collect()
}

/// A placement's compass walk at the save ([`retail_held_walks`]).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RetailHeldWalk {
    /// The placement's flat index `+0x50`.
    pub flat: u16,
    /// The op's two operand bytes.
    pub body: (u8, u8),
    /// The units the kernel has spent on the leg, `+0x54`.
    pub spent: u16,
    /// Where the walker stands, `+0x14` / `+0x18`.
    pub pos: (i16, i16),
}

/// Every placement mid-way through a compass walk at the save: the halt bit
/// `+0x10 & 0x400` up and a `37` / `41` seated at `+0x94` for this actor
/// (`B7 <id>` / `C1 <id>`, or the plain op of its own record). A leg spends
/// the frame step a tick, so its phase holds every frame of another length
/// the scene drew before the save, which a seed's own run at one step does
/// not: the giant of `edstati3` (`C1 19 02 D4` and seven more) stands at
/// `7332` with `494` spent, between two places a run of whole steps stops at.
// REF: FUN_801DE840 (0x801DEE90..0x801DEF1C), FUN_8003774C (the 0x37 / 0x41 arm)
pub fn retail_held_walks(ram: &[u8]) -> Vec<RetailHeldWalk> {
    let player = game_anchors::player_ptr(ram);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x400 != 0)
        .filter_map(|n| {
            let op = game_anchors::u32_at(ram, n + 0x94);
            if !(0x8000_0000..0x8020_0000).contains(&op) {
                return None;
            }
            let code = game_anchors::u8_at(ram, op);
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let crossed = code & 0x80 != 0;
            if !matches!(code & 0x7F, 0x37 | 0x41)
                || (crossed && u16::from(game_anchors::u8_at(ram, op + 1)) != flat)
            {
                return None;
            }
            let at = op + if crossed { 2 } else { 1 };
            Some(RetailHeldWalk {
                flat,
                body: (
                    game_anchors::u8_at(ram, at),
                    game_anchors::u8_at(ram, at + 1),
                ),
                spent: game_anchors::u16_at(ram, n + 0x54),
                pos: (
                    game_anchors::i16_at(ram, n + 0x14),
                    game_anchors::i16_at(ram, n + 0x18),
                ),
            })
        })
        .collect()
}

/// The scene control block's touch hold `*(0x801C6EA4) + 0x62`: what is left
/// of the `0x20` the dialog SM stores as it walks past shown text
/// (`FUN_80039B7C`, `0x80039C80`), which the player tick drains by the frame
/// step and the pad controller's touch and interact probes wait out
/// (`FUN_801D01B0`, `0x801D07EC..0x801D07FC`). A state saved in the half
/// second after a talk's last page holds it. `0` when the block pointer does
/// not point into RAM.
pub fn retail_touch_hold(ram: &[u8]) -> u8 {
    let block = game_anchors::u32_at(ram, 0x801C_6EA4);
    if !(0x8000_0000..0x8020_0000).contains(&block) {
        return 0;
    }
    game_anchors::u8_at(ram, block + 0x62)
}

/// The placement a talk holds and the heading its touch saved: the one
/// field-actor-ticked placement whose own record runs (`+0x10 & 0x100`), and
/// its `+0x5A`, which the touch post copies from `+0x26` before the snap
/// turns it (`FUN_801D5B5C` `0x801D5BE4`) and the record's end writes back
/// (`FUN_80039B7C` `0x80039CE8`). `None` when no placement, or more than one,
/// is engaged. A state saved inside a talk holds the snapped `+0x26`; a run
/// resumed from it restores nothing unless the save is seated too.
pub fn retail_talk_facing_save(ram: &[u8]) -> Option<(u16, u16)> {
    retail_engaged_talk(ram).map(|(flat, _, saved)| (flat, saved))
}

/// The engaged placement of [`retail_talk_facing_save`] with its record
/// cursor `+0x9E`: `(flat, cursor, saved heading)`. A merchant's state saved
/// under its shop holds the talk parked on the op `0x49` that opened it
/// (`retock`'s Arms Shop keeper, flat `59`, cursor `91`), which resumes past
/// the op once the shop closes (`FUN_80039B7C` runs from `+0x9E`).
pub fn retail_engaged_talk(ram: &[u8]) -> Option<(u16, u16, u16)> {
    let player = game_anchors::player_ptr(ram);
    let mut engaged = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| Some(n) != player && game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x100 != 0);
    let n = engaged.next()?;
    if engaged.next().is_some() {
        return None;
    }
    Some((
        game_anchors::u16_at(ram, n + 0x50),
        game_anchors::u16_at(ram, n + 0x9E),
        game_anchors::u16_at(ram, n + 0x5A),
    ))
}

/// Where a walker stood `lag` game frames before the RAM's tick.
///
/// The actor-list tick iterator `FUN_8002519C` copies each node's `+0x14`
/// word (X and Y) to `+0x1C` and its `+0x18` (Z) to `+0x20` before it calls
/// the node's tick (`0x800251D4..0x800251F0`), so `+0x1C` / `+0x20` is where
/// the walker stood when this tick began - the seat the previous frame drew
/// it at - and `pos - prev` is one tick's step. The frame before that is
/// taken back by the same step, which holds for a walk at constant speed
/// and is the one extrapolation here. A walker standing still has
/// `prev == pos` and keeps its seat.
pub fn walker_displayed_seat(pos: (i16, i16), prev: (i16, i16), lag: i32) -> (i16, i16) {
    let back = |p: i16, q: i16| {
        let step = i32::from(p) - i32::from(q);
        (i32::from(p) - step * lag).clamp(i32::from(i16::MIN), i32::from(i16::MAX)) as i16
    };
    (back(pos.0, prev.0), back(pos.1, prev.1))
}

/// Every field-actor-ticked node whose envelope is up (`+0x10 & 0x1000`)
/// with armed lanes - where its morph stands is time since the arm
/// (`town01`'s shoreline tide), so the image child writes it over the
/// engine's on the frame it captures (`World::seed_field_morph`). The
/// weights are the **displayed** frame's: the RAM's taken back by the
/// display lag ([`rewind_morph_weights`]).
pub fn retail_morphs(ram: &[u8]) -> Vec<MorphSeed> {
    retail_morphs_lagged(ram, crate::retail_compare_battle::DISPLAY_LAG_PASSES)
}

/// [`retail_morphs`] as the RAM holds them, not taken back by the display
/// lag: the walk film's seat, whose first engine step is the frame after
/// the save.
pub fn retail_morphs_ram(ram: &[u8]) -> Vec<MorphSeed> {
    retail_morphs_lagged(ram, 0)
}

fn retail_morphs_lagged(ram: &[u8], lag_frames: u16) -> Vec<MorphSeed> {
    let step = crate::retail_compare_battle::frame_step(ram).max(1);
    let mut seen = std::collections::BTreeSet::new();
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8003_BC08)
        .filter(|&n| game_anchors::u32_at(ram, n + 0x10) & 0x1000 != 0)
        .filter_map(|n| {
            let flat = game_anchors::u16_at(ram, n + 0x50);
            let lanes = u32::from(game_anchors::u8_at(ram, n + 0x6C)).min(8);
            (lanes > 0 && seen.insert(flat)).then(|| {
                let mut weights: Vec<u16> = (0..lanes)
                    .map(|i| game_anchors::u16_at(ram, n + 0xA0 + i * 2))
                    .collect();
                let up: Vec<i16> = (0..lanes)
                    .map(|i| game_anchors::i16_at(ram, n + 0xB8 + i * 2))
                    .collect();
                let down: Vec<i16> = (0..lanes)
                    .map(|i| game_anchors::i16_at(ram, n + 0xC8 + i * 2))
                    .collect();
                let mut done_mask = game_anchors::u32_at(ram, n + 0x7C);
                let env = game_anchors::u16_at(ram, n + 0x62);
                rewind_morph_weights(
                    &mut weights,
                    &up,
                    &down,
                    &mut done_mask,
                    env,
                    step,
                    lag_frames,
                );
                let lanes = (0..lanes)
                    .map(|i| {
                        (
                            game_anchors::u8_at(ram, n + 0xB0 + i),
                            up[i as usize] as u16,
                            down[i as usize] as u16,
                        )
                    })
                    .collect();
                MorphSeed {
                    flat,
                    weights,
                    lanes,
                    done_mask,
                    env,
                }
            })
        })
        .collect()
}

/// Every floor-ladder oscillator's live words (`+0x0C == 0x801DA930`). Where a
/// rung stands is time since the scene's install ran: `concnow`'s four rungs
/// swing about `22` units in antiphase, so its floor under the party reads
/// anywhere in `-213..-235` by when the seed samples it.
pub fn retail_floor_bobs(ram: &[u8]) -> Vec<legaia_engine_capture::field_seeds::FloorBobSeed> {
    let mut bobs: Vec<_> = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x801D_A930)
        .filter(|&n| game_anchors::i16_at(ram, n + 0x54) == 1)
        .map(|n| legaia_engine_capture::field_seeds::FloorBobSeed {
            rung: game_anchors::u16_at(ram, n + 0x50),
            pos: game_anchors::u32_at(ram, n + 0x80) as i32,
            vel: game_anchors::u32_at(ram, n + 0x84) as i32,
            accel: game_anchors::u32_at(ram, n + 0x88) as i32,
            target: game_anchors::u32_at(ram, n + 0x8C) as i32,
        })
        .collect();
    bobs.sort_by_key(|b| b.rung);
    bobs
}

/// Every actor of the windowed static-object list (head `0x8007C36C`), as the
/// sweep `FUN_801D7B50` seated it.
pub fn retail_window_actors(
    ram: &[u8],
) -> Vec<legaia_engine_capture::field_seeds::WindowActorSeed> {
    let mut out = Vec::new();
    let mut p = game_anchors::u32_at(ram, 0x8007_C36C);
    while (0x8000_0000..0x8020_0000).contains(&p) && out.len() < 0x400 {
        out.push(legaia_engine_capture::field_seeds::WindowActorSeed {
            descriptor: game_anchors::u16_at(ram, p + 0x60),
            x: game_anchors::i16_at(ram, p + 0x14),
            y: game_anchors::i16_at(ram, p + 0x16),
            z: game_anchors::i16_at(ram, p + 0x18),
        });
        p = game_anchors::u32_at(ram, p);
    }
    out
}

/// A floor-ladder oscillator `steps` of its tick (`0x801DA9B0..0x801DAA34`) back:
/// `vel` steps toward the rest height off the position it read, then `pos` adds
/// `vel`, so the position before a step is `pos - vel` and the accel sign is the
/// one that position read.
pub fn rewind_floor_bob(
    mut b: legaia_engine_capture::field_seeds::FloorBobSeed,
    steps: usize,
) -> legaia_engine_capture::field_seeds::FloorBobSeed {
    for _ in 0..steps {
        b.pos = b.pos.wrapping_sub(b.vel);
        if b.pos < b.target {
            b.vel = b.vel.wrapping_sub(b.accel);
        }
        if b.target < b.pos {
            b.vel = b.vel.wrapping_add(b.accel);
        }
    }
    b
}

/// Every `4C D8` morph-weight actor's envelope (`+0x0C == 0x8002174C`,
/// [`legaia_engine_field::morph_weight_apply::MorphWeightEnvelope`]) at the
/// weight the frame on screen blended its mesh at: the RAM's taken back the
/// display lag the way [`retail_morphs`] takes its lanes, and one step more,
/// since the handler's apply pass reads `+0x6E` (`0x80021838`) before its
/// tail steps it (`0x80021880..0x8002190C`). `jagaroom_field_door_hop`'s
/// six actors seated two steps back drew the room's walls one step swollen
/// past the capture (`9471` pixels off); three steps back, `51`.
// REF: FUN_8002174C
pub fn retail_morph_weights(
    ram: &[u8],
) -> Vec<legaia_engine_capture::field_seeds::MorphWeightSeed> {
    let step = i32::from(crate::retail_compare_battle::frame_step(ram).max(1));
    let lag = crate::retail_compare_battle::DISPLAY_LAG_PASSES as i32 + 1;
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == 0x8002_174C)
        .map(|n| {
            let up_rate = game_anchors::i16_at(ram, n + 0x3C);
            let down_rate = game_anchors::i16_at(ram, n + 0x3E);
            let weight = game_anchors::i16_at(ram, n + 0x6E);
            let descending = game_anchors::u16_at(ram, n + 0x40) != 0;
            let rate = i32::from(if descending { down_rate } else { up_rate });
            let back = if descending {
                i32::from(weight) + rate * step * lag
            } else {
                i32::from(weight) - rate * step * lag
            };
            legaia_engine_capture::field_seeds::MorphWeightSeed {
                up_rate,
                down_rate,
                weight: back.clamp(0, 0x1000) as i16,
                descending,
            }
        })
        .collect()
}

/// Take a morph envelope's lane weights back `frames` game frames of
/// `step` vsyncs each - the displayed frame's weights, not the RAM's.
///
/// The envelope (`FUN_80020740`, `legaia_engine_vm::move_buffer::envelope_tick`)
/// moves a lane that has not peaked up by its `+0xB8` velocity times the
/// frame step while the finishing bit (`done_mask` bit 31) is clear, and a
/// peaked lane down by its `+0xC8` velocity once it is set (unless HOLD
/// `0x0400` or FROZEN `0x8000` stops it). Run backwards over the lag, each
/// lane retraces its own ramp, clamped to `0 ..= 0x1000`. A last lane that
/// peaked inside the lag goes back onto its climb: the up arm clamps and
/// marks it (`0x80020928..0x80020944`) and the down arm of the same tick,
/// reading the mask again at `0x800209b0`, drains it a step, so no frame draws
/// it at `0x1000`. `jouina_field_door_hop`'s cave walls hold `0xCD0`, two
/// drains of `408` down, and the screen has the climb's `0xFF0`. Only an
/// envelope that loops (`0x1000`) reaches its drain by climbing: a one-shot
/// drain is a script's `2B 0D`, whose tick primes every lane at `0x1000`
/// (`0x80020764..0x800207D0`) over lanes that stood there held.
/// `vozz_tree_burst`'s trunk (`AC 0B 0C`, `AC 0B 0A`, `AB 0B 0D`) is one drain
/// of `102` down and the screen has it whole. The turn at the bottom is not
/// undone. Gated `jouine` (`cort_evolved_pre_battle`)
/// is parked six vsyncs ahead of its displayed frame with its flesh-wall
/// lanes rising `51` / `81` a vsync: seeded on the RAM's weights the wall
/// was drawn further swollen than the frame on the TV.
pub fn rewind_morph_weights(
    weights: &mut [u16],
    up: &[i16],
    down: &[i16],
    done_mask: &mut u32,
    env: u16,
    step: u8,
    frames: u16,
) {
    use legaia_engine_vm::move_buffer::env_flag::{FROZEN, HOLD, LANE0_SNAP_DOWN};
    const PEAK: i32 = 0x1000;
    if env & FROZEN != 0 || frames == 0 {
        return;
    }
    let finishing = *done_mask & 0x8000_0000 != 0;
    let n = weights.len();
    if !finishing {
        rewind_morph_climb(weights, up, done_mask, step, frames);
        return;
    }
    let done_mask = *done_mask;
    for (lane, slot) in weights.iter_mut().enumerate() {
        let bit = 1u32 << (lane & 0x1F);
        let peaked = done_mask & bit != 0;
        let w = i32::from(*slot as i16);
        let rewound = if peaked && env & HOLD == 0 {
            let next_drained = lane + 1 == n || done_mask & (1u32 << ((lane + 1) & 0x1F)) == 0;
            if !next_drained {
                continue;
            }
            let drain = i32::from(down.get(lane).copied().unwrap_or(0)) * i32::from(step);
            let climb = i32::from(up.get(lane).copied().unwrap_or(0)) * i32::from(step);
            let passes = i32::from(frames);
            // The pass that peaks the last lane drains it too, so a lane
            // `k` drains under the peak stood on its climb's last step
            // before it, whole steps off `0`, `k` passes back.
            let drains = (PEAK - w) / drain.max(1);
            if lane + 1 == n
                && env & LANE0_SNAP_DOWN != 0
                && drain > 0
                && climb > 0
                && drains <= passes
                && drains * drain == PEAK - w
            {
                PEAK / climb * climb - climb * (passes - drains)
            } else {
                w + drain * passes
            }
        } else {
            continue;
        };
        *slot = rewound.clamp(0, PEAK) as u16;
    }
}

/// [`rewind_morph_weights`] while the envelope climbs, a pass at a time.
///
/// The lanes climb in turn, and the walk reads the done mask anew for each one
/// (`lw v1,0x7c(s0)` at `0x8002089C`, the head of the lane loop), so the pass
/// that clamps a lane at its peak also gives the next lane its first step. A
/// lane one step up therefore stands a pass after its predecessor's peak: the
/// pass before has it at `0` and the predecessor on its climb's last step. With
/// the predecessor left at the peak, one corner of the flesh floor of
/// `jou_room_32_102` stood `37` units too high.
// REF: FUN_80020740
fn rewind_morph_climb(weights: &mut [u16], up: &[i16], done_mask: &mut u32, step: u8, frames: u16) {
    const PEAK: i32 = 0x1000;
    let climb = |lane: usize| i32::from(up.get(lane).copied().unwrap_or(0)) * i32::from(step);
    for _ in 0..frames {
        let Some(k) = (0..weights.len()).find(|&l| *done_mask & (1u32 << (l & 0x1F)) == 0) else {
            return;
        };
        let (w, c) = (i32::from(weights[k] as i16), climb(k));
        if w > c {
            weights[k] = (w - c) as u16;
            continue;
        }
        weights[k] = 0;
        if w <= 0 || k == 0 {
            return;
        }
        let before = climb(k - 1).max(1);
        weights[k - 1] = (PEAK / before * before) as u16;
        *done_mask &= !(1u32 << ((k - 1) & 0x1F));
    }
}

/// The fog pool pointer (`_DAT_8007B7E0`, [`legaia_engine_field::fog_particles`]).
pub(super) const FOG_POOL_PTR: u32 = 0x8007_B7E0;

/// Every live record of a retail state's fog pool: 80 `0x18`-byte records
/// from pool `+0xA4`, alive byte `+0x05`
/// ([`legaia_engine_field::fog_particles`] has the layout), taken back to where
/// the child's step over them draws the displayed table's sheets.
///
/// The child's step draws each record from its position **before** the step
/// (`FUN_8003F3FC` projects the pre-update `x` / `z`), so the records go back
/// exactly the passes between the displayed table and the state's pool. The
/// pool walk's table still in RAM is one pass behind the pool on a
/// PCSX-Redux state and two on a Mednafen one (the integer fog kernel
/// reproduces every fog packet of that table, corner for corner, at that
/// roll-back and at no other: [`FOG_TABLE_PASSES`]), and the frame on screen
/// is the table before it - libgpu double-buffers its ordering tables.
pub fn retail_fog(ram: &[u8]) -> Vec<legaia_engine_field::fog_particles::FogParticle> {
    let passes = fog_table_passes(crate::retail_compare_image::capture_emulator()) + 1;
    let step = crate::retail_compare_battle::frame_step(ram).max(1);
    retail_fog_stepped_back(ram, &vec![step; passes as usize])
}

/// [`retail_fog`] where the state says whether its own frame's walk has run.
///
/// The pacer `FUN_80016B6C` puts the display on the page the previous
/// `DrawOTag` drew and then draws the frame's table into the other
/// (`PutDispEnv` at `0x80017230`, the page toggle at `0x8001727C..84`,
/// `DrawOTag` at `0x80017288`), so the frame on screen is the table two
/// frame ends back. Each table draws the pool as it stood before that
/// frame's walk. The table the CPU is building ([`retail_frame_table`])
/// says how far the frame got: holding fog sheets, its walk has run, the
/// pool is a pass newer than the last drawn table's and the screen stands
/// three passes back; holding none, the last drawn table is the pool's
/// previous pass and the screen two back. `nilboa2_field_door_hop` holds
/// two fog tables in RAM, the pool rolled back one and two passes, and its
/// displayed page is the pool three passes back (the other page two).
/// Without the building table the emulator's measured lag stands.
///
/// Each pass goes back by the step it ran ([`fog_pass_steps`]), and a state
/// saved inside the walk takes its unwalked records back one pass fewer
/// ([`fog_walk_cursor`]). The second value is the displayed pass's own step,
/// which the child's walk over the records runs at: the walk sizes a sheet on
/// the age it has just advanced (`0x8003F71C..0x8003F748`).
pub fn retail_fog_displayed(
    ram: &[u8],
    frame_table: Option<(usize, usize)>,
    step_bytes: Option<(u8, u8)>,
) -> (
    Vec<legaia_engine_field::fog_particles::FogParticle>,
    Option<u8>,
) {
    let Some((_, fog)) = frame_table else {
        return (retail_fog(ram), None);
    };
    let steps = fog_pass_steps(ram, step_bytes);
    let walked = &steps[usize::from(fog == 0)..];
    let mut records = retail_fog_stepped_back(ram, walked);
    if let Some(behind) = fog_walk_cursor(ram, fog) {
        let unwalked = retail_fog_stepped_back(ram, &steps[1..]);
        for (r, u) in records.iter_mut().zip(unwalked).skip(behind) {
            *r = u;
        }
    }
    (records, Some(steps[2]))
}

/// The steps the state's newest three passes ran at, newest first: the pass
/// the RAM is inside, the last drawn one and the one on screen.
///
/// The pacer `FUN_80016B6C` stores the next pass's step at `0x1F800393`
/// (`0x80017120..0x80017198`), waits on the vsync by the byte at
/// `0x1F800392` and copies the first onto it (`0x800171C8..0x800171D8`). Bytes
/// that differ were saved inside that wait, so the pass the RAM holds ran the
/// older one and the history's newest entry already names the next pass. The
/// older passes read the history ([`crate::retail_compare_battle::recent_pass_steps`]).
/// `field_walled_collision_pin` holds step byte `3` over a history of clamps:
/// its last two passes' fog packets stand on the pool taken back `4` and `8`
/// vsyncs, each walked at `4`.
// REF: FUN_80016B6C
pub(super) fn fog_pass_steps(ram: &[u8], step_bytes: Option<(u8, u8)>) -> [u8; 3] {
    let recent = crate::retail_compare_battle::recent_pass_steps(ram);
    match step_bytes {
        Some((wait, next)) if wait != next && recent[1] == wait => {
            [recent[1], recent[2], recent[3]]
        }
        Some((_, next)) if (1..=4).contains(&next) => [next, recent[1], recent[2]],
        _ => [recent[0], recent[1], recent[2]],
    }
}

/// How many of the pool's records, in slot order, the frame's walk had
/// passed where the state was saved inside it; `None` where the walk had
/// finished or not begun.
///
/// `FUN_8003F348` zeroes the live word before the walk (`0x8003F398`) and adds
/// each survivor as it passes it (`0x8003F3C8`), so a table that already holds
/// fog sheets under a word smaller than the records up was saved mid-walk. The
/// records past the cursor have not taken the frame's step and stand one pass
/// nearer the displayed frame than the ones behind it. `vell_fog_field` holds
/// `24` up under the word `14`.
// REF: FUN_8003F348, FUN_8003F3FC
pub(super) fn fog_walk_cursor(ram: &[u8], table_sheets: usize) -> Option<usize> {
    if table_sheets == 0 {
        return None;
    }
    let up = retail_fog_live(ram).len();
    let behind = usize::from(game_anchors::u16_at(ram, 0x8007_BCA8))
        + usize::from(retail_fog_in_flight(ram).is_some());
    (behind < up).then_some(behind)
}

/// The fog tint `_DAT_8007BCB8..BA` (op `4C 12`, `0x80` neutral) the frame on
/// screen lit its sheets with.
///
/// The op ramps each byte through its own slot of the generic ramp pool
/// (`FUN_8003C5F0`; pool `0x801C66A0`, stride `0x20`: `+0x04` destination,
/// `+0x08` start, `+0x0C` end, `+0x10` total, `+0x14` remaining, `+0x1E`
/// busy). The pool's ticker `FUN_80036D80` runs on the actor walk, ahead of
/// the frame's render pass, subtracts the frame step from `remaining` and
/// stores `end + (start - end) * remaining / total`. The RAM word is the
/// newest frame's; the frame on screen is two game frames older, so a byte
/// still ramping is taken back two frame steps. A byte with no slot holds.
/// `retona_field_card_boot` holds `27` (`0x80 -> 0` over `46`, `10` left) and
/// `concnow_field_door_hop` `105` (`0x80 -> 90` over `240`, `99` left).
// REF: FUN_8003C5F0, FUN_80036D80, FUN_8003F3FC
pub fn retail_fog_tint(ram: &[u8]) -> [u8; 3] {
    const TINT: u32 = 0x8007_BCB8;
    const POOL: u32 = 0x801C_66A0;
    let back = 2 * i32::from(crate::retail_compare_battle::frame_step(ram).max(1));
    std::array::from_fn(|k| {
        let dest = TINT + k as u32;
        let live = game_anchors::u8_at(ram, dest);
        (1..64u32)
            .map(|i| POOL + i * 0x20)
            .find(|&slot| {
                game_anchors::u16_at(ram, slot + 0x1E) != 0
                    && game_anchors::u32_at(ram, slot + 0x04) == dest
            })
            .and_then(|slot| {
                let start = game_anchors::u32_at(ram, slot + 0x08) as i32;
                let end = game_anchors::u32_at(ram, slot + 0x0C) as i32;
                let total = game_anchors::u32_at(ram, slot + 0x10) as i32;
                let left = game_anchors::u32_at(ram, slot + 0x14) as i32;
                (total > 0 && left > 0).then(|| {
                    let rem = (left + back).min(total);
                    (end + (start - end) * rem / total).clamp(0, 255) as u8
                })
            })
            .unwrap_or(live)
    })
}

/// Pool passes between a retail state's fog pool and the fog table still in
/// its RAM, per emulator: `(emulator, passes)`. Measured on the five fog
/// states of the corpus (`keikoku_chest_preload` on Mednafen, the three
/// `map0*_field_door_hop` states and `drake_castle_to_worldmap` on
/// PCSX-Redux) by rolling the records back and running the fog kernel.
pub const FOG_TABLE_PASSES: [(&str, i32); 2] = [("pcsx-redux", 1), ("mednafen", 2)];

fn fog_table_passes(emulator: &str) -> i32 {
    FOG_TABLE_PASSES
        .iter()
        .find(|(e, _)| *e == emulator)
        .map_or(
            i32::from(crate::retail_compare_battle::DISPLAY_LAG_PASSES),
            |(_, p)| *p,
        )
}

/// The record a state saved inside its own fog walk holds in flight: an
/// allocated slot (not on the free stack at `pool + 0` / `pool + 4`) whose
/// alive byte `+5` is down. `FUN_8003F3FC` clears the byte at `0x8003F734`,
/// after the record's age and drift are stored, and ORs each half's on-screen
/// result back into it (`0x8003F79C`, `0x8003F7DC`); a record the halves left
/// down goes back on the free stack at `0x8003F800`, so an allocated record
/// with the byte down is the one the walk was drawing at the save, already
/// aged by the frame's step. `son_arrival_from_doman` holds slot `52` this
/// way, the live word at `46`, the count of the walked survivors below it.
// REF: FUN_8003F3FC (0x8003F720..0x8003F804), FUN_8001FA68
pub fn retail_fog_in_flight(ram: &[u8]) -> Option<u8> {
    let pool = game_anchors::u32_at(ram, FOG_POOL_PTR);
    if (pool & 0xFFE0_0000) != 0x8000_0000 {
        return None;
    }
    let slots = legaia_engine_field::fog_particles::FOG_POOL_SLOTS as u32;
    let top = game_anchors::i16_at(ram, pool);
    if !(-1..slots as i16).contains(&top) {
        return None;
    }
    let free: Vec<i16> = (0..=top)
        .map(|k| game_anchors::i16_at(ram, pool + 4 + k as u32 * 2))
        .collect();
    let mut found = (0..slots).filter(|&i| {
        let r = pool + 0xA4 + i * 0x18;
        game_anchors::u8_at(ram, r + 5) == 0
            && u32::from(game_anchors::u8_at(ram, r + 4)) == i
            && !free.contains(&(i as i16))
    });
    let one = found.next()?;
    // The walk draws one record at a time: more than one allocated record
    // down is not a walk in flight.
    found.next().is_none().then_some(one as u8)
}

/// The pool's records exactly as the state holds them: what a run resuming
/// from the state starts on.
pub fn retail_fog_live(ram: &[u8]) -> Vec<legaia_engine_field::fog_particles::FogParticle> {
    retail_fog_stepped_back(ram, &[])
}

/// The player actor pointer `FUN_8003F3FC` reads for its proximity box
/// (`lui v1,0x8008` / `lw v1,-0x3C9C(v1)` at `0x8003F64C`): `+0x14` / `+0x16`
/// / `+0x18` its `x` / `y` / `z`.
const FOG_PLAYER_PTR: u32 = 0x8007_C364;

/// The packed held pad word the fog walk masks with
/// [`legaia_engine_field::fog_particles::FOG_DPAD_MASK`]
/// (`lw v1,-0x47B0(v1)` at `0x8003F6D0`).
const FOG_HELD_PAD: u32 = 0x8007_B850;

/// The fog camera offset `FUN_8003F3FC` takes off a record's `y`
/// (`lw v0,0x994(gp)` at `0x8003F448`).
const FOG_Y_OFFSET: u32 = 0x8007_BCAC;

/// How many more steps than its rate one walk aged a record: the walk ages a record again inside the player's box
/// (`0x8003F64C..0x8003F710`), three times more again with a D-pad bit
/// held, tested on the record's position before that pass's drift. The
/// player and the pad are the state's, taken to stand through the passes.
fn fog_box_extra_steps(ram: &[u8], x: i32, z: i32, y: i16) -> i32 {
    use legaia_engine_field::fog_particles::{FOG_DPAD_MASK, FOG_PLAYER_BOX};
    let player = game_anchors::u32_at(ram, FOG_PLAYER_PTR);
    if (player & 0xFFE0_0000) != 0x8000_0000 {
        return 0;
    }
    let p = [0x14u32, 0x16, 0x18].map(|o| i32::from(game_anchors::i16_at(ram, player + o)));
    let sy = i32::from(y) - game_anchors::u32_at(ram, FOG_Y_OFFSET) as i32;
    let held = game_anchors::u32_at(ram, FOG_HELD_PAD) & FOG_DPAD_MASK != 0;
    let (sx, sz) = (x >> 4, z >> 4);
    let [bx, by, bz] = FOG_PLAYER_BOX;
    let inside = sx - bx < p[0]
        && p[0] < sx + bx
        && sz - bz < p[2]
        && p[2] < sz + bz
        && sy - by < p[1]
        && p[1] < sy + by;
    match (inside, held) {
        (false, _) => 0,
        (true, false) => 1,
        (true, true) => 4,
    }
}

#[cfg(test)]
pub(super) fn retail_fog_stepped_back_for_test(
    ram: &[u8],
    steps: &[u8],
) -> Vec<legaia_engine_field::fog_particles::FogParticle> {
    retail_fog_stepped_back(ram, steps)
}

/// The pool taken back one pass per entry of `steps` (newest first).
fn retail_fog_stepped_back(
    ram: &[u8],
    steps: &[u8],
) -> Vec<legaia_engine_field::fog_particles::FogParticle> {
    let pool = game_anchors::u32_at(ram, FOG_POOL_PTR);
    if (pool & 0xFFE0_0000) != 0x8000_0000 {
        return Vec::new();
    }
    let in_flight = retail_fog_in_flight(ram);
    (0..legaia_engine_field::fog_particles::FOG_POOL_SLOTS as u32)
        .map(|i| pool + 0xA4 + i * 0x18)
        .filter(|&r| {
            game_anchors::u8_at(ram, r + 5) != 0
                || Some(game_anchors::u8_at(ram, r + 4)) == in_flight
        })
        .map(|r| {
            let rate = game_anchors::u16_at(ram, r + 2);
            let vx = game_anchors::u8_at(ram, r + 6) as i8;
            let vz = game_anchors::u8_at(ram, r + 7) as i8;
            let y = game_anchors::i16_at(ram, r + 0x10);
            let mut x = game_anchors::u32_at(ram, r + 8) as i32;
            let mut z = game_anchors::u32_at(ram, r + 0xC) as i32;
            let mut age = i32::from(game_anchors::u16_at(ram, r));
            // One pass at a time, newest first: the drift comes off first,
            // then the age, its proximity share read at the position the
            // pass started from.
            for &d in steps {
                let d = i32::from(d);
                x -= i32::from(vx) * d;
                z -= i32::from(vz) * d;
                let step = i32::from(rate) * d;
                age -= step * (1 + fog_box_extra_steps(ram, x, z, y));
            }
            legaia_engine_field::fog_particles::FogParticle {
                age: age as u16,
                rate,
                slot: game_anchors::u8_at(ram, r + 4),
                alive: true,
                vx,
                vz,
                x,
                z,
                y,
                grey: game_anchors::u8_at(ram, r + 0x14),
            }
        })
        .collect()
}

/// The stager bundle the ambient parts run out of (`_DAT_8007B8D0`); a
/// part's `+0x48` points at its record inside it.
pub(super) const STAGER_BUNDLE_PTR: u32 = 0x8007_B8D0;

/// Every live draw-kind-4 part on a retail state's actor lists, in list
/// order: a part ticked by `FUN_80021DF4` with `+0x56 == 4`, not halted
/// (`+0x10 & 0x8`) ([`legaia_engine_core::world::ambient::SpriteArmSeed`]
/// names the fields). Every part's level `+0x78` is taken back `lag` vsyncs
/// to the displayed frame ([`displayed_part_level`]): the part tick's motion
/// block moves it on the sprite-arm sheets (`+0x9E & 0x4000`) as on the rest,
/// and `garmel_zeto_appears_rising`'s cave mist fades in at `-26` a vsync,
/// colour `4` in the RAM over a frame that draws `0`. The sheets keep their
/// RAM scale; the other kind-4 parts (the default arm's rings and walls) are
/// seated by placement, their growing channels taken back
/// (`World::install_sprite_arm_snapshot`), and their render scale `+0x72`
/// with them, on its rate `+0x92`: `juui1_vortex_exit_flash`'s two flash
/// discs grow `11` a vsync (`594` in the RAM, `528` on the frame six vsyncs
/// back), and seated on the RAM's they drew a tenth wider than retail's.
pub fn retail_sprite_arms(
    ram: &[u8],
    lag: u16,
) -> Vec<legaia_engine_core::world::ambient::SpriteArmSeed> {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u16_at(ram, n + 0x56) == 4
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
        })
        .filter_map(|n| sprite_arm_seed(ram, n, lag))
        .collect()
}

/// [`retail_sprite_arms`] as a capture's displayed-frame sidecar recorded the
/// parts on the displayed pass ([`super::displayed_sidecar::PartRow`]): the
/// parts that pass drew, in its list order, each on the position, banks,
/// scale, colour word and level the pass's draw passes read, and, where the
/// sidecar records them, its ring-shape words and packed pose (`pose_of`, by
/// node). In an older sidecar a part still standing on its node in the RAM
/// keeps its pose entries and shape taken back from the RAM as
/// [`retail_sprite_arms`] takes them.
pub fn retail_sprite_arms_displayed(
    ram: &[u8],
    lag: u16,
    parts: &[super::displayed_sidecar::PartRow],
    pose_of: impl Fn(u32) -> Option<Vec<[u8; 8]>>,
) -> Vec<legaia_engine_core::world::ambient::SpriteArmSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    parts
        .iter()
        .filter_map(|p| {
            let record_off = p.record.checked_sub(base)?;
            let same_node = game_anchors::u32_at(ram, p.node + 0x48) == p.record
                && game_anchors::u32_at(ram, p.node + 0x0C) == PART_TICK;
            let from_ram = same_node
                .then(|| sprite_arm_seed(ram, p.node, lag))
                .flatten();
            let columns = from_ram.as_ref().and_then(|s| s.columns);
            let cell = from_ram.as_ref().and_then(|s| s.cell);
            Some(legaia_engine_core::world::ambient::SpriteArmSeed {
                record_off,
                pos: p.pos,
                rot: p.rot,
                scale: p.scale,
                colour: p.colour,
                level: p.level,
                // The pose entries and ring words the pass drew with, where
                // the sidecar recorded them; else taken back from the RAM.
                // (a sidecar that records the ring words records a mode-6
                // part's pose too, so a part with none drew no pose).
                pose: if p.shape.is_some() {
                    pose_of(p.node).unwrap_or_default()
                } else {
                    from_ram
                        .as_ref()
                        .map(|s| s.pose.clone())
                        .unwrap_or_default()
                },
                shape: if p.shape.is_some() {
                    p.shape
                } else {
                    from_ram.and_then(|s| s.shape)
                },
                columns,
                cell,
            })
        })
        .collect()
}

/// One draw-kind-4 part's seed, taken back `lag` vsyncs ([`retail_sprite_arms`]).
fn sprite_arm_seed(
    ram: &[u8],
    n: u32,
    lag: u16,
) -> Option<legaia_engine_core::world::ambient::SpriteArmSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    let rec = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
    let sheet = game_anchors::u16_at(ram, n + 0x9E) & 0x4000 != 0;
    Some(legaia_engine_core::world::ambient::SpriteArmSeed {
        record_off: rec,
        pos: [0x14u16, 0x16, 0x18].map(|o| {
            crate::retail_compare_battle::ram_read::displayed_part_halfword(
                ram,
                n,
                o,
                i32::from(lag),
            ) as i16
        }),
        rot: [0x24, 0x26, 0x28].map(|o| game_anchors::i16_at(ram, n + o)),
        // A sheet is seated whole; a ring or a wall's scale is taken
        // back with its channels.
        scale: if sheet {
            game_anchors::u16_at(ram, n + 0x72)
        } else {
            displayed_part_scale(ram, n, lag)
        },
        colour: game_anchors::u32_at(ram, n + 0x74),
        level: displayed_part_level(ram, n, lag),
        pose: displayed_pose_entries(ram, n, lag),
        shape: (!sheet).then(|| {
            [0xB4u16, 0xB6, 0xB8, 0xBA, 0xC8].map(|o| {
                crate::retail_compare_battle::ram_read::displayed_part_halfword(
                    ram,
                    n,
                    o,
                    i32::from(lag),
                ) as i16
            })
        }),
        // Set once by the part's program, so the newest pass's is the
        // displayed one's.
        columns: (!sheet).then(|| game_anchors::u16_at(ram, n + 0x9C)),
        cell: (sheet && game_anchors::i16_at(ram, n + 0x5A) == 2)
            .then(|| displayed_sheet_cell(ram, n))
            .flatten(),
    })
}

/// The texture cell a flipbook sheet showed on the displayed frame, the two
/// passes before the RAM's undone ([`super::sheet_cell`]).
fn displayed_sheet_cell(ram: &[u8], n: u32) -> Option<[i16; 4]> {
    use super::sheet_cell::{PREDICATE, ProgramStand, displayed_cell};
    let start = (game_anchors::u32_at(ram, n + 0x48) & 0x1F_FFFF) as usize;
    let record: Vec<u16> = ram
        .get(start..(start + 0x200).min(ram.len()))?
        .as_chunks::<2>()
        .0
        .iter()
        .map(|b| u16::from_le_bytes(*b))
        .collect();
    let now = ProgramStand {
        pc: game_anchors::i16_at(ram, n + 0x70),
        loops: [0x88u32, 0x8A, 0x8C, 0x8E].map(|o| game_anchors::u16_at(ram, n + o)),
        cell: [0xA8u32, 0xAA, 0xAC, 0xAE].map(|o| game_anchors::i16_at(ram, n + o)),
    };
    displayed_cell(
        &record,
        now,
        game_anchors::i16_at(ram, n + 0x54),
        &crate::retail_compare_battle::display_pass_steps(ram),
        game_anchors::u32_at(ram, PREDICATE),
    )
}

/// A field part's render scale `+0x72` as the displayed frame held it, `lag`
/// vsyncs before the RAM. The part tick's default motion block adds the rate
/// `+0x92` scaled as its other channels are (`0x80022B18..0x80022B7C`; a
/// vsync's worth is the rate `>> 3`) and clamps at zero
/// (`0x80022BC0..0x80022C1C`). Under render mode `3` the word is a CLUT-cell
/// channel and is left alone.
fn displayed_part_scale(ram: &[u8], node: u32, lag: u16) -> u16 {
    let h = |o: u32| i32::from(game_anchors::i16_at(ram, node + o));
    let now = i32::from(game_anchors::u16_at(ram, node + 0x72));
    if h(0x5A) == 3 {
        return now as u16;
    }
    (now - (h(0x92) >> 3) * i32::from(lag)).clamp(0, i32::from(u16::MAX)) as u16
}

/// Every live mesh-bearing ambient part on a retail state's actor lists, in
/// list order: a part ticked by `FUN_80021DF4`, not halted (`+0x10 & 0x8`),
/// whose stager record's `model_sel` (`record[+0]`) names a scene mesh
/// (`5..0x4000`, the seater's model-list arm `0x80021BF4..0x80021C54`). Each
/// carries its position and banks taken back `lag` vsyncs
/// ([`crate::retail_compare_battle::ram_read::displayed_part_halfword`]),
/// scale `+0x72`, colour word `+0x74` and level `+0x78` taken back likewise
/// (`World::install_mesh_part_snapshot`).
pub fn retail_mesh_parts(
    ram: &[u8],
    lag: u16,
) -> Vec<legaia_engine_core::world::ambient::SpriteArmSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
        })
        .filter_map(|n| {
            let rec = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            (rec < 0x10_0000).then_some(())?;
            let model_sel = game_anchors::i16_at(ram, base + rec);
            (5..0x4000).contains(&model_sel).then_some(())?;
            (!spawned_inside_lag(ram, n, base + rec, lag)).then_some(())?;
            let shown = |o: u16| {
                crate::retail_compare_battle::ram_read::displayed_part_halfword(
                    ram,
                    n,
                    o,
                    i32::from(lag),
                ) as i16
            };
            Some(legaia_engine_core::world::ambient::SpriteArmSeed {
                record_off: rec,
                pos: [0x14u16, 0x16, 0x18].map(shown),
                rot: [0x24u16, 0x26, 0x28].map(shown),
                scale: game_anchors::u16_at(ram, n + 0x72),
                colour: game_anchors::u32_at(ram, n + 0x74),
                level: displayed_part_level(ram, n, lag),
                pose: Vec::new(),
                shape: None,
                columns: None,
                cell: None,
            })
        })
        .collect()
}

/// [`retail_mesh_parts`] as a capture's displayed-frame sidecar recorded the
/// parts on the displayed pass (`mpart` rows,
/// [`super::displayed_sidecar::PartRow`]): the mesh-bearing parts that pass
/// drew, in its list order, each on the position, banks, scale, colour word
/// and level its draw read. A part seated inside the lag is not among the
/// pass's rows, so the rule [`spawned_inside_lag`] infers is not needed.
pub fn retail_mesh_parts_displayed(
    ram: &[u8],
    parts: &[super::displayed_sidecar::PartRow],
) -> Vec<legaia_engine_core::world::ambient::SpriteArmSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    parts
        .iter()
        .filter_map(|p| {
            let rec = p.record.checked_sub(base)?;
            (rec < 0x10_0000).then_some(())?;
            let model_sel = game_anchors::i16_at(ram, base + rec);
            (5..0x4000).contains(&model_sel).then_some(())?;
            Some(legaia_engine_core::world::ambient::SpriteArmSeed {
                record_off: rec,
                pos: p.pos,
                rot: p.rot,
                scale: p.scale,
                colour: p.colour,
                level: p.level,
                pose: Vec::new(),
                shape: None,
                columns: None,
                cell: None,
            })
        })
        .collect()
}

/// Whether part `node` was seated inside the display lag, so the displayed
/// frame did not draw it: its record's program is a straight run into one
/// `WAIT` and its `HALT` (the wait the part's life), and its wait `+0x54`,
/// drained `8` a vsync, has run for no more than `lag` vsyncs.
///
/// `rugi` `P2[72]`'s fly-in seats a wind streak (`model_sel` `45`, record
/// `WORLD_SET` at the slab's face, `VEL_SET` along `+Z`, `WAIT 26`) one a
/// frame. `rugi_p2_72_flyin_crossing` holds six live, their waits `16` to
/// `176` of `208`: the two newest had run `4` and `8` vsyncs against the
/// state's lag of `8`, and taken back the lag the newest stood behind its own
/// seat. Seated, both drew as streaks across the floor that retail's frame
/// does not show.
fn spawned_inside_lag(ram: &[u8], node: u32, record: u32, lag: u16) -> bool {
    use legaia_overlay_images::move_disasm::{Flow, WalkOptions, disassemble};
    let Some(start) = record.checked_sub(0x8000_0000).map(|o| o as usize + 4) else {
        return false;
    };
    let Some(bytes) = ram.get(..(start + 0x200).min(ram.len())) else {
        return false;
    };
    let insns = disassemble(
        bytes,
        start,
        WalkOptions {
            max_insns: 64,
            ..WalkOptions::default()
        },
    );
    let mut waits = insns.iter().filter_map(|i| match i.flow {
        Flow::Wait { units } => Some(units),
        _ => None,
    });
    let (Some(spawn_wait), None) = (waits.next(), waits.next()) else {
        return false;
    };
    let straight = insns
        .iter()
        .all(|i| matches!(i.flow, Flow::Next | Flow::Wait { .. } | Flow::Halt));
    let ends_on_halt = insns.last().is_some_and(|i| i.flow == Flow::Halt);
    let now = i32::from(game_anchors::i16_at(ram, node + 0x54));
    straight
        && ends_on_halt
        && (0..=spawn_wait).contains(&now)
        && now + 8 * i32::from(lag) >= spawn_wait
}

/// A part's depth-cue level `+0x78` as the displayed frame drew it: the
/// motion block adds `(+0x90 * delta) >> 6` a pass (`FUN_80021DF4`
/// `0x80022B18..0x80022B7C`, `delta` the frame step times `8`), so `lag`
/// vsyncs take back `(+0x90 >> 3) * lag`. A level at either clamp
/// (`0` / `0x1000`, `0x80022BC0..0x80022C1C`) with its rate pushing into it
/// may have stood there through the lag and stays, and so does the level of
/// a part in render mode `3` / `5`, whose tick skips the motion block
/// (`0x800228A0..0x800228B0`).
fn displayed_part_level(ram: &[u8], node: u32, lag: u16) -> u16 {
    let now = i32::from(game_anchors::u16_at(ram, node + 0x78));
    let rate = i32::from(game_anchors::i16_at(ram, node + 0x90));
    let mode = game_anchors::i16_at(ram, node + 0x5A);
    if mode == 3 || mode == 5 || (now >= 0x1000 && rate > 0) || (now == 0 && rate < 0) {
        return now as u16;
    }
    (now - (rate >> 3) * i32::from(lag)).clamp(0, 0x1000) as u16
}

/// Every live ambient part on a retail state's actor lists that turns: a
/// part ticked by `FUN_80021DF4`, not halted (`+0x10 & 0x8`), whose record
/// lies in the stager bundle and whose bank rates `+0x80..+0x84` are not all
/// zero, outside render modes `3` / `5` (whose banks the tick leaves alone,
/// `0x800228A0..0x800228B0`) and the sprite-arm sheets
/// ([`retail_sprite_arms`] seats those whole). Each carries its render banks taken back the
/// display lag ([`crate::retail_compare_battle::ram_read::displayed_part_halfword`]),
/// in list order.
pub fn retail_turning_parts(
    ram: &[u8],
    lag: u16,
) -> Vec<legaia_engine_core::world::ambient::AmbientBankSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            let mode = game_anchors::i16_at(ram, n + 0x5A);
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && mode != 3
                && mode != 5
                && !(game_anchors::u16_at(ram, n + 0x56) == 4
                    && game_anchors::u16_at(ram, n + 0x9E) & 0x4000 != 0)
                && [0x80, 0x82, 0x84]
                    .iter()
                    .any(|&o| game_anchors::u16_at(ram, n + o) != 0)
        })
        .filter_map(|n| {
            let rec = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            (rec < 0x10_0000).then_some(())?;
            let rot = [0x24u16, 0x26, 0x28].map(|o| {
                crate::retail_compare_battle::ram_read::displayed_part_halfword(
                    ram,
                    n,
                    o,
                    i32::from(lag),
                ) as i16
            });
            Some(legaia_engine_core::world::ambient::AmbientBankSeed {
                record_off: rec,
                rot,
            })
        })
        .collect()
}

/// The word the map display keeps its pointer's node in, which its tick reads
/// to call the node's handler (`lw a0,-0x878(v0)` at `0x801CEC2C`, `v0 =
/// 0x801D0000`).
const MAP_POINTER_NODE: u32 = 0x801C_F788;

/// The map display's pointer with its render banks taken back the display lag,
/// as [`retail_turning_parts`] takes an ambient part's: it turns a step a
/// frame from the moment the display opens. Empty where no pointer is up.
pub fn retail_map_pointer(
    ram: &[u8],
    lag: u16,
) -> Vec<legaia_engine_core::world::ambient::AmbientBankSeed> {
    use legaia_engine_core::world::ambient::AmbientBankSeed;
    let n = game_anchors::u32_at(ram, MAP_POINTER_NODE);
    if !(0x8000_0000..0x8020_0000).contains(&n)
        || game_anchors::u32_at(ram, n + 0x0C) != PART_TICK
        || game_anchors::u32_at(ram, n + 0x10) & 0x8 != 0
    {
        return Vec::new();
    }
    let rot = [0x24u16, 0x26, 0x28].map(|o| {
        crate::retail_compare_battle::ram_read::displayed_part_halfword(ram, n, o, i32::from(lag))
            as i16
    });
    vec![AmbientBankSeed {
        record_off: AmbientBankSeed::MAP_POINTER,
        rot,
    }]
}

/// Every live ambient part on a retail state's actor lists with its move-VM
/// program words, in list order: a part ticked by `FUN_80021DF4`, not
/// halted (`+0x10 & 0x8`), whose record lies in the stager bundle
/// ([`legaia_engine_core::world::ambient::AmbientVmSeed`] names the words).
/// The RAM is the state's own, not taken back to the displayed frame: a run
/// resuming from the state ticks from here.
pub fn retail_part_vm(ram: &[u8]) -> Vec<legaia_engine_core::world::ambient::AmbientVmSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
        })
        .filter_map(|n| {
            let rec = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            (rec < 0x10_0000).then_some(())?;
            Some(legaia_engine_core::world::ambient::AmbientVmSeed {
                record_off: rec,
                pc: game_anchors::i16_at(ram, n + 0x70),
                wait_timer: game_anchors::i16_at(ram, n + 0x54),
                loops: [0x88u32, 0x8A, 0x8C, 0x8E].map(|o| game_anchors::u16_at(ram, n + o)),
                field_5c: game_anchors::i16_at(ram, n + 0x5C),
                pos: [0x14u32, 0x16, 0x18].map(|o| game_anchors::i16_at(ram, n + o)),
                cell: cell_levels(ram, n),
                scroll_countdown: scroll_countdown(ram, n),
            })
        })
        .collect()
}

/// A mode-3 cycler's levels: a lamp's flicker and a torch row's ease stand on
/// them. `None` on any other part, and on one that has not armed yet.
fn cell_levels(ram: &[u8], n: u32) -> Option<legaia_engine_core::world::ambient::AmbientCellSeed> {
    let h = |o: u32| game_anchors::i16_at(ram, n + o);
    (h(0x5A) == 3).then(|| legaia_engine_core::world::ambient::AmbientCellSeed {
        adds: [h(0x90), h(0x92), h(0x94)],
        rates: [h(0x96), h(0x98), h(0x9A)],
        white: [h(0x68), h(0x6A)],
        gate: h(0x9C),
        mode: game_anchors::u16_at(ram, n + 0x9E),
    })
}

/// The live sheets and effect nodes of a retail state (`+0x5A` in `0..=2`)
/// and its keyframe-pose parts (`6`), whole, in list order: a palette cycler
/// and a VRAM scroller also stand on what they captured, which these words do
/// not hold, and a posed part on its block ([`retail_part_keyframes`]).
pub fn retail_whole_parts(ram: &[u8]) -> Vec<legaia_engine_core::world::ambient::AmbientPartSeed> {
    let mut parts = whole_parts_at(ram, game_anchors::u32_at(ram, STAGER_BUNDLE_PTR));
    parts.retain(|p| p.record_off < 0x10_0000);
    parts
}

/// [`retail_whole_parts`] with each record's offset taken from `base`.
fn whole_parts_at(
    ram: &[u8],
    base: u32,
) -> Vec<legaia_engine_core::world::ambient::AmbientPartSeed> {
    const RECORD_BYTES: u32 = 0xD8;
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && matches!(game_anchors::i16_at(ram, n + 0x5A), 0..=2 | 6)
        })
        .filter_map(|n| {
            let record_off = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            Some(legaia_engine_core::world::ambient::AmbientPartSeed {
                record_off,
                words: (0..RECORD_BYTES)
                    .step_by(2)
                    .map(|o| game_anchors::u16_at(ram, n + o))
                    .collect(),
            })
        })
        .collect()
}

/// The pose blocks of a retail state's keyframe-pose parts (`+0x5A == 6`), in
/// list order: behind the block's 8-byte clip header and its `count` packed
/// entries stand `count` 24-byte records (op `0x3C`,
/// `0x80023CA4..0x80023D60`). The model list `+0x44` leads with the count.
pub fn retail_part_keyframes(
    ram: &[u8],
) -> Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed> {
    let mut parts = part_keyframes_at(ram, game_anchors::u32_at(ram, STAGER_BUNDLE_PTR));
    parts.retain(|p| p.record_off < 0x10_0000);
    parts
}

/// [`retail_part_keyframes`] with each record's offset taken from `base`.
fn part_keyframes_at(
    ram: &[u8],
    base: u32,
) -> Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed> {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && game_anchors::i16_at(ram, n + 0x5A) == 6
        })
        .filter_map(|n| {
            let record_off = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            let block = game_anchors::u32_at(ram, n + 0x4C);
            let count = game_anchors::u32_at(ram, game_anchors::u32_at(ram, n + 0x44));
            (block != 0 && (1..=64).contains(&count)).then_some(())?;
            let records = block + 8 + 8 * count;
            Some(legaia_engine_core::world::ambient::AmbientKeyframeSeed {
                record_off,
                cursor: game_anchors::i16_at(ram, n + 0x22),
                latch: [0xCCu32, 0xCE, 0xD0, 0xD2].map(|o| game_anchors::u16_at(ram, n + o)),
                frames: (0..count)
                    .map(|i| {
                        std::array::from_fn(|k| {
                            game_anchors::i16_at(ram, records + 24 * i + 2 * k as u32)
                        })
                    })
                    .collect(),
            })
        })
        .collect()
}

/// A retail state's CLUT-walk actors, the draw-kind-`0xB` nodes
/// `FUN_80024CFC` seats, each with its table entry at `+0x4C`; and the VRAM
/// rows `498..=505` their palettes lie on.
pub fn retail_clut_walk(
    ram: &[u8],
    vram: &[u8],
) -> legaia_engine_scene::clut_walk_anim::ClutWalkSeat {
    use legaia_engine_scene::clut_walk_anim::{ClutWalkSeat, ClutWalkerSeed};
    const ROW_WORDS: usize = 320;
    let walkers: Vec<ClutWalkerSeed> = crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u16_at(ram, n + 0x56) == 0x0B)
        .map(|n| {
            let entry = game_anchors::u32_at(ram, n + 0x4C);
            ClutWalkerSeed {
                dest: (
                    game_anchors::u16_at(ram, entry + 4),
                    game_anchors::u16_at(ram, entry + 6),
                ),
                accumulator: u32::from(game_anchors::u16_at(ram, n + 0x68)),
                frame: usize::from(game_anchors::u16_at(ram, n + 0x6E)),
            }
        })
        .collect();
    let rows = (498u16..=505)
        .filter_map(|y| {
            let at = usize::from(y) * 2048;
            let row = vram.get(at..at + 2 * ROW_WORDS)?;
            let words = row
                .as_chunks::<2>()
                .0
                .iter()
                .map(|w| u16::from_le_bytes(*w));
            Some((y, words.collect()))
        })
        .collect();
    ClutWalkSeat { walkers, rows }
}

/// A mode-4 scroller part's period countdown `+0xC6`: time since its spawn,
/// which an engine that respawns the scene's tree does not replay.
fn scroll_countdown(ram: &[u8], n: u32) -> Option<i16> {
    (game_anchors::i16_at(ram, n + 0x5A) == 4).then(|| game_anchors::i16_at(ram, n + 0xC6))
}

/// Where the field's actor-pool block lives in RAM (`0x8007C348`), which a
/// battle's mode-entry prologue parks in VRAM and the field init copies back.
const ACTOR_POOL_BLOCK: u32 = 0x8007_C348;
/// The field re-entry word `_DAT_8007B8B8`: the prologue stores `1` when it
/// parks the pool.
const FIELD_REENTRY_WORD: u32 = 0x8007_B8B8;

/// [`retail_part_vm`] of the field a battle state will return to: the
/// battle's mode-entry prologue `FUN_80016230` parks the whole `0x7B0C`-byte
/// actor-pool block at `0x8007C348` in the VRAM rect `(960, 0, 64, 256)` and
/// raises the re-entry word to `1`, the battle reseeds the pool for its own
/// actors, and the field init `FUN_801D6704` copies the block back on the
/// return, so the field's ambient parts resume where the fight stopped them.
/// The block is spliced over a copy of the state's RAM and its part ticks
/// read as a field state's are, with one difference: the battle has pointed
/// the stager-bundle word `0x8007B8D0` at its own bundle (`0x8009D69C` on
/// `battle_menu_rugi_barra_retail`, `0x8014BD30` on the field), so each
/// seed's `record_off` is the record's absolute address, which the child
/// rebases on the scene's records (`World::rebase_part_vm_seeds`). Empty
/// when the word is not `1` or no VRAM is at hand.
/// `battle_menu_rugi_barra_retail` holds sixteen parts there, Rogue's
/// Tower's record 34 among them, inside its rock hold.
pub fn retail_stashed_part_vm(
    ram: &[u8],
    vram: &[u8],
) -> Vec<legaia_engine_core::world::ambient::AmbientVmSeed> {
    let Some(ram) = &stashed_field_ram(ram, vram) else {
        return Vec::new();
    };
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
        })
        .map(|n| legaia_engine_core::world::ambient::AmbientVmSeed {
            record_off: game_anchors::u32_at(ram, n + 0x48),
            pc: game_anchors::i16_at(ram, n + 0x70),
            wait_timer: game_anchors::i16_at(ram, n + 0x54),
            loops: [0x88u32, 0x8A, 0x8C, 0x8E].map(|o| game_anchors::u16_at(ram, n + o)),
            field_5c: game_anchors::i16_at(ram, n + 0x5C),
            pos: [0x14u32, 0x16, 0x18].map(|o| game_anchors::i16_at(ram, n + o)),
            cell: cell_levels(ram, n),
            scroll_countdown: scroll_countdown(ram, n),
        })
        .collect()
}

/// [`retail_whole_parts`] and [`retail_part_keyframes`] of the field a battle
/// state will return to, out of the same parked pool. Each `record_off` is
/// the record's absolute address, as [`retail_stashed_part_vm`]'s. `kor`'s
/// mist sheets and `map01`'s cloud sheets stand on these through a fight.
pub fn retail_stashed_whole_parts(
    ram: &[u8],
    vram: &[u8],
) -> (
    Vec<legaia_engine_core::world::ambient::AmbientPartSeed>,
    Vec<legaia_engine_core::world::ambient::AmbientKeyframeSeed>,
) {
    stashed_field_ram(ram, vram).map_or_else(Default::default, |ram| {
        (whole_parts_at(&ram, 0), part_keyframes_at(&ram, 0))
    })
}

/// [`retail_ambient_streams`] of the field a battle state will return to,
/// read out of the same parked pool: the placements' seats, headings and
/// motion-stream cursors. The return branch of `FUN_8003AEB0` jumps from
/// `0x8003B650` past the default-move arena's reset, the ramp pool's and the
/// placement spawn loop, so every stream resumes where the fight stopped it
/// (`battle_menu_rugi_barra_retail` holds flat 44 four units into the wait
/// ahead of cue `0x210`). Empty as [`retail_stashed_part_vm`] is.
pub fn retail_stashed_streams(ram: &[u8], vram: &[u8]) -> Vec<RetailAmbientStream> {
    stashed_field_ram(ram, vram)
        .map(|ram| retail_ambient_streams(&ram))
        .unwrap_or_default()
}

/// What else of the field a battle state will return to stands in the
/// parked pool, beside its ambient parts and streams: touch, walk and
/// cutscene history a replay's fresh scene does not hold.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct RetailStashedField {
    /// The placed objects' and placements' clip words ([`retail_object_clips_ram`]).
    pub object_clips: Vec<ObjectClipSeed>,
    /// The armed morph lanes ([`retail_morphs_ram`]): `jou`'s sea.
    pub morphs: Vec<MorphSeed>,
    /// The player's heading `+0x26` (retail space, `0` = -Z).
    pub heading: Option<i16>,
    /// The player's clip words ([`retail_player_clip_ram`]).
    pub player_clip: Option<ObjectClipSeed>,
}

/// [`RetailStashedField`] of a battle state, read as the RAM holds it: the
/// return copies the block back whole and the field's first frame runs on
/// from those words. Empty as [`retail_stashed_part_vm`] is.
pub fn retail_stashed_field(ram: &[u8], vram: &[u8]) -> RetailStashedField {
    let Some(ram) = &stashed_field_ram(ram, vram) else {
        return RetailStashedField::default();
    };
    RetailStashedField {
        object_clips: retail_object_clips_ram(ram),
        morphs: retail_morphs_ram(ram),
        heading: game_anchors::player_ptr(ram).map(|p| game_anchors::i16_at(ram, p + 0x26)),
        player_clip: retail_player_clip_ram(ram),
    }
}

/// A battle state's RAM with the field's parked actor-pool block copied back
/// over it, as the return does; `None` when the re-entry word is neither a
/// battle's `1` nor a minigame's `2`, or no VRAM is at hand.
fn stashed_field_ram(ram: &[u8], vram: &[u8]) -> Option<Vec<u8>> {
    use legaia_engine_mode::mode_transition::{ACTOR_POOL_BYTES, ACTOR_POOL_STASH_RECT};
    if !matches!(game_anchors::u32_at(ram, FIELD_REENTRY_WORD), 1 | 2) {
        return None;
    }
    let (x, y, w, h) = ACTOR_POOL_STASH_RECT;
    let (x, y, w, h) = (
        usize::from(x),
        usize::from(y),
        usize::from(w),
        usize::from(h),
    );
    let mut block = Vec::with_capacity(w * h * 2);
    for row in y..y + h {
        let at = (row * 1024 + x) * 2;
        block.extend_from_slice(vram.get(at..at + w * 2)?);
    }
    let start = (ACTOR_POOL_BLOCK & 0x1F_FFFF) as usize;
    let mut spliced = ram.to_vec();
    spliced
        .get_mut(start..start + ACTOR_POOL_BYTES)?
        .copy_from_slice(&block[..ACTOR_POOL_BYTES]);
    Some(spliced)
}

/// The live positional sound emitters: [`retail_part_vm`]'s parts whose
/// part-tick mode `+0x5A` is `5`, with their world position and levels.
pub fn retail_emitters(ram: &[u8]) -> Vec<legaia_engine_core::world::ambient::AmbientEmitterSeed> {
    let base = game_anchors::u32_at(ram, STAGER_BUNDLE_PTR);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 == 0
                && game_anchors::u16_at(ram, n + 0x5A) == 5
        })
        .filter_map(|n| {
            let rec = game_anchors::u32_at(ram, n + 0x48).checked_sub(base)?;
            (rec < 0x10_0000).then_some(())?;
            let h = |o: u32| game_anchors::i16_at(ram, n + o);
            Some(legaia_engine_core::world::ambient::AmbientEmitterSeed {
                vm: legaia_engine_core::world::ambient::AmbientVmSeed {
                    record_off: rec,
                    pc: h(0x70),
                    wait_timer: h(0x54),
                    loops: [0x88u32, 0x8A, 0x8C, 0x8E].map(|o| game_anchors::u16_at(ram, n + o)),
                    field_5c: h(0x5C),
                    pos: [h(0x14), h(0x16), h(0x18)],
                    cell: None,
                    scroll_countdown: None,
                },
                pos: [h(0x14), h(0x16), h(0x18)],
                levels: (h(0x90), h(0x92)),
            })
        })
        .collect()
}

/// What the ordering table the frame on the CPU is building holds, as
/// `(packets, fog sheets)`: `None` without a scratchpad image.
///
/// The frame opener `FUN_8001698C` points scratchpad `0x1F8003F4` at the
/// current buffer's table and clears it (`sw a0,0xe0(a2)` and the
/// `ClearOTagR` call `jal 0x8005860C` at `0x80016AEC`), and the pacer
/// `FUN_80016B6C` submits it from there (`DrawOTag` at `0x80017288`, head
/// `table + (len - 1) * 4`, `len` the halfword at `0x1F8003A6`). A state
/// whose table holds no packet was saved before its frame's render pass ran.
pub fn retail_frame_table(ram: &[u8], scratch: &[u8]) -> Option<(usize, usize)> {
    let rd32 = |o: usize| Some(u32::from_le_bytes(scratch.get(o..o + 4)?.try_into().ok()?));
    let ot = rd32(0x3F4)?;
    let len = usize::from(u16::from_le_bytes(
        scratch.get(0x3A6..0x3A8)?.try_into().ok()?,
    ));
    if (ot & 0xFFE0_0000) != 0x8000_0000 || len == 0 {
        return None;
    }
    let head = (ot & 0x1F_FFFF) as usize + (len - 1) * 4;
    let prims = psx_ram_image::prim_pool::chain_walk(ram, 0x8000_0000, head);
    let fog = prims
        .iter()
        .filter(|c| {
            matches!(c.prim, psx_ram_image::prim_pool::Prim::PolyFt4 { clut, tpage, .. }
                if clut == legaia_engine_field::fog_particles::FOG_CLUT
                    && tpage == legaia_engine_field::fog_particles::FOG_TPAGE)
        })
        .count();
    let undecoded: usize = psx_ram_image::prim_pool::chain_undecoded(ram, 0x8000_0000, head)
        .values()
        .sum();
    Some((prims.len() + undecoded, fog))
}

/// The frame-buffer records' ordering-table pointers: buffer `b`'s stands at
/// `0x8007BF30 + b * 0x74 + 0x70` (`0x80016AAC..0x80016AE8`).
const BUFFER_TABLES: [u32; 2] = [0x8007_BFA0, 0x8007_C014];

/// Whether the field readout `FUN_801D0D38` first drew on the frame the CPU
/// is building: its table holds the readout's `LV` chip and the table of the
/// frame before it does not. The frame on screen is older still, so it shows
/// no readout, though the idle countdown already reads `0`.
pub fn readout_rose_since_display(ram: &[u8], scratch: &[u8]) -> bool {
    let word = |o: usize| {
        scratch
            .get(o..o + 4)
            .and_then(|b| b.try_into().ok())
            .map(u32::from_le_bytes)
    };
    let Some(now) = word(0x3F4) else {
        return false;
    };
    let len = word(0x3A4).map_or(0, |w| w >> 16) as usize;
    let tables = BUFFER_TABLES.map(|a| game_anchors::u32_at(ram, a));
    let Some(before) = tables.iter().position(|&t| t == now).map(|i| tables[1 - i]) else {
        return false;
    };
    if len == 0 || tables.iter().any(|t| (t & 0xFFE0_0000) != 0x8000_0000) {
        return false;
    }
    let has_chip = |table: u32| {
        let head = (table & 0x1F_FFFF) as usize + (len - 1) * 4;
        psx_ram_image::prim_pool::chain_walk(ram, 0x8000_0000, head)
            .iter()
            .any(|c| {
                matches!(
                    c.prim,
                    psx_ram_image::prim_pool::Prim::Sprt {
                        uv: (0xC0, 0x56),
                        clut: 0x7FC1,
                        ..
                    }
                )
            })
    };
    has_chip(now) && !has_chip(before)
}

/// The `4C E1` text balloon's handler word (`FUN_801DA7F0`, field overlay),
/// which the place-name banner shares.
const BALLOON_TICK: u32 = 0x801D_A7F0;

/// One live text-balloon node: its text (`+0x90`), timer `+0x54`, total
/// `+0x9C`, parent link `+0x94` and kill bit `+0x10 & 8`.
struct RetailBalloonNode {
    text: Vec<u8>,
    ptr: u32,
    timer: i16,
    total: i16,
    link: bool,
    killed: bool,
}

impl RetailBalloonNode {
    /// The port's balloon on this node's words, at `timer`.
    fn at(&self, timer: i16) -> legaia_engine_dialog::text_balloon::TextBalloon {
        let mut out = legaia_engine_dialog::text_balloon::TextBalloon::spawn(&self.text);
        out.timer = timer;
        out.total = self.total;
        out.parent_link = self.link;
        out
    }
}

/// The text-balloon nodes on the actor lists, spent and killed ones too.
fn retail_balloon_nodes(ram: &[u8]) -> Vec<RetailBalloonNode> {
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| game_anchors::u32_at(ram, n + 0x0C) == BALLOON_TICK)
        .map(|n| {
            let ptr = game_anchors::u32_at(ram, n + 0x90);
            let text = (0..64u32)
                .map(|i| game_anchors::u8_at(ram, ptr + i))
                .take_while(|&c| c != 0)
                .collect();
            RetailBalloonNode {
                text,
                ptr,
                timer: game_anchors::i16_at(ram, n + 0x54),
                total: game_anchors::i16_at(ram, n + 0x9C),
                link: game_anchors::u32_at(ram, n + 0x94) != 0,
                killed: game_anchors::u32_at(ram, n + 0x10) & 0x8 != 0,
            }
        })
        .filter(|b| !b.text.is_empty())
        .collect()
}

/// The balloon a state's RAM holds live, at the RAM's own timer: what a film
/// opening on the state's instant goes on drawing.
pub fn retail_live_balloon(ram: &[u8]) -> Option<legaia_engine_dialog::text_balloon::TextBalloon> {
    retail_balloon_nodes(ram)
        .iter()
        .find(|b| !b.killed && b.timer < b.total)
        .map(|b| b.at(b.timer))
}

/// The text balloon a field state's **displayed** frame drew, if any - the
/// place-name banner a capture taken under two seconds after a door shows.
///
/// The handler `FUN_801DA7F0` draws on every pass its timer `+0x54` stands
/// in `1..total`, before it adds the frame step (`timer < 1` is a one-pass
/// startup that adds `1` and draws nothing), and a new balloon's first pass
/// kills its predecessor. The displayed frame is the pass two before the
/// RAM's newest table, so each live balloon's timer is taken back three
/// increments - the two passes and that pass's own - to the value it drew
/// with. When the newest balloon was still in its startup there, the
/// predecessor it killed on that pass (kill bit up, timer short of its
/// total, already unlinked) is the one on screen: `kor4_field_route_walk`
/// holds `Elevator 7F` at timer `5` and, in the freed node, a killed
/// `Sol Dayschool` banner at `75`, and shows the latter.
pub fn retail_balloon(
    ram: &[u8],
) -> Option<Option<legaia_engine_dialog::text_balloon::TextBalloon>> {
    let step = i16::from(crate::retail_compare_battle::frame_step(ram).max(1));
    let nodes = retail_balloon_nodes(ram);
    // One handler increment undone: `step` while drawing, `1` out of the
    // startup band; `None` once it runs back past the spawn.
    let undo = |t: i16| -> Option<i16> {
        match t {
            t if t > step => Some(t - step),
            1 => Some(0),
            _ => None,
        }
    };
    let drawn_at = |b: &RetailBalloonNode| undo(b.timer).and_then(undo).and_then(undo);
    // A balloon that ran out inside the two passes since is still on screen
    // (`kor3_room_107_9` holds `Elevator 4F` at `121` of `120`).
    let on_screen =
        |b: &RetailBalloonNode| b.timer < b.total || drawn_at(b).is_some_and(|t| t < b.total);
    let Some(live) = nodes.iter().find(|b| !b.killed && on_screen(b)) else {
        return Some(None);
    };
    let drawn = drawn_at(live);
    if let Some(t) = drawn.filter(|&t| t >= 1) {
        return Some(Some(live.at(t)));
    }
    // The newest balloon was in its startup pass (or not yet spawned): the
    // predecessor its first pass killed drew that frame. The owner has
    // unlinked a killed node by the capture, so it is found by its handler
    // word in the actor pool: a killed node whose text sits in the same
    // script bank as the live one's (within `0x1000` bytes) and whose timer
    // was still short of its total. Anything but exactly one such node
    // leaves the frame unknown, and the child keeps its own balloon.
    let live_ptr = live.ptr;
    let killed: Vec<u32> = (ACTOR_POOL_LO..ACTOR_POOL_HI)
        .step_by(4)
        .filter(|&n| {
            let ptr = game_anchors::u32_at(ram, n + 0x90);
            game_anchors::u32_at(ram, n + 0x0C) == BALLOON_TICK
                && game_anchors::u32_at(ram, n + 0x10) & 0x8 != 0
                && ptr != live_ptr
                && ptr.abs_diff(live_ptr) < 0x1000
                && (1..game_anchors::i16_at(ram, n + 0x9C))
                    .contains(&game_anchors::i16_at(ram, n + 0x54))
        })
        .collect();
    let [n] = killed[..] else {
        return None;
    };
    let ptr = game_anchors::u32_at(ram, n + 0x90);
    let text: Vec<u8> = (0..64u32)
        .map(|i| game_anchors::u8_at(ram, ptr + i))
        .take_while(|&c| c != 0)
        .collect();
    (!text.is_empty()).then(|| {
        let timer = game_anchors::i16_at(ram, n + 0x54);
        let node = RetailBalloonNode {
            text,
            timer,
            total: game_anchors::i16_at(ram, n + 0x9C),
            link: game_anchors::u32_at(ram, n + 0x94) != 0,
            killed: true,
            ptr,
        };
        Some(node.at(timer))
    })
}

/// The span of main RAM the actor nodes are allocated in.
const ACTOR_POOL_LO: u32 = 0x8007_0000;
const ACTOR_POOL_HI: u32 = 0x800A_0000;

/// A mode-6 node's packed pose (`+0x4C` block: part count byte at `+0`,
/// 8-byte entries from `+8`), or empty for any other node.
pub(super) fn retail_pose_entries(ram: &[u8], n: u32) -> Vec<[u8; 8]> {
    if game_anchors::i16_at(ram, n + 0x5A) != 6 {
        return Vec::new();
    }
    let block = game_anchors::u32_at(ram, n + 0x4C);
    if (block & 0xFFE0_0000) != 0x8000_0000 {
        return Vec::new();
    }
    let count = u32::from(game_anchors::u8_at(ram, block));
    (0..count.min(32))
        .map(|i| std::array::from_fn(|b| game_anchors::u8_at(ram, block + 8 + i * 8 + b as u32)))
        .collect()
}

/// [`retail_pose_entries`] as the displayed frame packed them: the cursor
/// `+0x22` steps `+0xD0` a vsync (`0x80021E50..0x80021E74`), so `lag` vsyncs
/// earlier it stood `+0xD0 * lag` back, and each part re-blends from the
/// block's keyframe records (`count` 24-byte records after the entries:
/// six halfwords current, six target) through the mode-6 pack
/// ([`legaia_engine_vm::move_vm::keyframe_pose_entries`]). A cursor that
/// rewinds past zero was retargeted inside the lag (op `0x3D` clears it),
/// and the packed entries the RAM holds stay.
pub(super) fn displayed_pose_entries(ram: &[u8], n: u32, lag: u16) -> Vec<[u8; 8]> {
    let packed = retail_pose_entries(ram, n);
    if packed.is_empty() {
        return packed;
    }
    let block = game_anchors::u32_at(ram, n + 0x4C);
    let count = packed.len() as u32;
    let cursor = i32::from(game_anchors::i16_at(ram, n + 0x22))
        - i32::from(game_anchors::i16_at(ram, n + 0xD0)) * i32::from(lag);
    if cursor < 0 {
        return packed;
    }
    let records = block + 8 + count * 8;
    let st = legaia_engine_vm::move_vm::ActorState {
        move_submode: 6,
        y_rot: cursor as i16,
        keyframe_pose: (0..count)
            .map(|i| {
                std::array::from_fn(|k| game_anchors::i16_at(ram, records + i * 24 + k as u32 * 2))
            })
            .collect(),
        ..Default::default()
    };
    legaia_engine_vm::move_vm::keyframe_pose_entries(&st)
}

/// Every live mode-3 CLUT-cell cycler on a retail state's actor lists, in
/// list order: a part ticked by `FUN_80021DF4` with render mode `+0x5A = 3`
/// past its first armed frame (`+0x9C > 1`), as the snapshot its next
/// `FUN_80019D50` write uses - rect `+0xA0..+0xA6`, adds `+0x90/92/94`, mode
/// `+0x9E`, white amount `+0x68` ([`legaia_engine_field::clut_cell_fx`]).
///
/// Each is taken back to the displayed frame where the state says how
/// ([`cell_fx_displayed_phase`]), so the seed is the phase on screen, not the
/// RAM's.
pub fn retail_cell_fx(ram: &[u8]) -> Vec<legaia_engine_field::clut_cell_fx::ClutCellFx> {
    let step = crate::retail_compare_battle::frame_step(ram);
    crate::retail_compare_script::actor_nodes(ram)
        .into_iter()
        .filter(|&n| {
            game_anchors::u32_at(ram, n + 0x0C) == PART_TICK
                && game_anchors::i16_at(ram, n + 0x5A) == 3
                && game_anchors::i16_at(ram, n + 0x9C) > 1
        })
        .map(|n| {
            let fx = legaia_engine_field::clut_cell_fx::ClutCellFx {
                rect: (
                    game_anchors::u16_at(ram, n + 0xA0),
                    game_anchors::u16_at(ram, n + 0xA2),
                    game_anchors::u16_at(ram, n + 0xA4),
                    game_anchors::u16_at(ram, n + 0xA6),
                ),
                h_add: game_anchors::i16_at(ram, n + 0x90),
                s_add: game_anchors::i16_at(ram, n + 0x92),
                v_add: game_anchors::i16_at(ram, n + 0x94),
                mode: game_anchors::i16_at(ram, n + 0x9E),
                white: game_anchors::i16_at(ram, n + 0x68),
            };
            cell_fx_displayed_phase(ram, n, step, fx).unwrap_or(fx)
        })
        .collect()
}

/// Cycler node `n`'s cell as the displayed frame uploaded it, when the state
/// says: the RAM's `fx` taken back across the display lag by
/// [`cycler_displayed_adds`] (its program's runs inside the lag undone), or,
/// for a program that walker cannot read, by [`cell_fx_displayed`] when the
/// program sat out the whole lag. `None` when neither holds.
pub(super) fn cell_fx_displayed_phase(
    ram: &[u8],
    n: u32,
    step: u8,
    fx: legaia_engine_field::clut_cell_fx::ClutCellFx,
) -> Option<legaia_engine_field::clut_cell_fx::ClutCellFx> {
    // `LEGAIA_RC_CELL_PHASE=off`: seed the RAM's adds and the older packet
    // buffer's cells, as before the displayed phase was derived.
    if std::env::var("LEGAIA_RC_CELL_PHASE").is_ok_and(|v| v == "off") {
        return None;
    }
    if let Some(follower) = dance_cell_displayed(ram, n, step, fx) {
        return Some(follower);
    }
    if let Some(cell) = slot_cell_displayed(ram, n, step, fx) {
        return Some(cell);
    }
    let lag = DISPLAY_LAG_FRAMES;
    // The ticks taken back ran on the lag's own passes: a battle history
    // whose two newest entries are clamps ran both on step `4`, where the
    // history's rung reads `3` ([`scroll_lag_step`]). The evolved-Cort
    // arena's flesh cycler (`0x80078760`, CLUT `(32, 479)`) in
    // `cort_evolved_card_doomsday_mid_cast` set its hue / value rate `+4`
    // on the RAM's tick: two step-`4` ticks back the adds read `36`, where
    // the rung's two step-`3` ticks read `28`.
    let step = scroll_lag_step(ram, lag);
    let k = cell_fx_idle_ticks(ram, n, step)?;
    let vel = [
        game_anchors::i16_at(ram, n + 0x96),
        game_anchors::i16_at(ram, n + 0x98),
        game_anchors::i16_at(ram, n + 0x9A),
    ];
    let white_rate = game_anchors::i16_at(ram, n + 0x6A);
    let idle = cell_fx_displayed(fx, vel, white_rate, step, lag);
    let buf = game_anchors::u32_at(ram, n + 0x48);
    let words: Vec<i16> = (0..CYCLER_PROGRAM_WORDS)
        .map(|i| game_anchors::i16_at(ram, buf + i * 2))
        .collect();
    let pc = usize::try_from(game_anchors::i16_at(ram, n + 0x70)).ok()?;
    let walked = cycler_displayed_adds_flagged(
        &words,
        &|f| Some(retail_system_flag(ram, f)),
        pc,
        k,
        [fx.h_add, fx.s_add, fx.v_add],
        vel,
        step,
        lag,
    );
    // A program with counted loops and `2F 05` writes, walked along its
    // executed path (`cycler_traced_adds`).
    let walked = walked.or_else(|| {
        let reg = |o: u32| game_anchors::u16_at(ram, n + o);
        cycler_traced_adds(
            &words,
            [(reg(0x88), reg(0x8C)), (reg(0x8A), reg(0x8E))],
            pc,
            k,
            [fx.h_add, fx.s_add, fx.v_add],
            vel,
            step,
            lag,
        )
    });
    match walked {
        Some([h, s, v]) => Some(legaia_engine_field::clut_cell_fx::ClutCellFx {
            h_add: h,
            s_add: s,
            v_add: v,
            ..idle
        }),
        None => (k >= lag).then_some(idle),
    }
}

/// System flag `f` as retail holds it: bit `0x80 >> (f & 7)` of byte
/// `f >> 3` of the bank at `0x80085758` (`FUN_8003CE64`, the move VM's ext
/// branches' flag query).
fn retail_system_flag(ram: &[u8], f: i16) -> bool {
    let byte = game_anchors::u8_at(ram, 0x8008_5758 + (u32::from(f as u16) >> 3));
    byte & (0x80 >> (f & 7)) != 0
}

/// The palettes the live mode-3 cyclers captured with op `0x2C`, by rect: the
/// inline buffer `+0xAC` under `0x11` texels wide, else the heap buffer `+0xA8`
/// (`FUN_8005842C`'s caller). The cyclers paint from these.
pub fn retail_cell_sources(ram: &[u8]) -> Vec<SeededVramRect> {
    let mut out: Vec<SeededVramRect> = Vec::new();
    for n in crate::retail_compare_script::actor_nodes(ram) {
        if game_anchors::u32_at(ram, n + 0x0C) != PART_TICK
            || game_anchors::i16_at(ram, n + 0x5A) != 3
            || game_anchors::i16_at(ram, n + 0x9C) < 1
        {
            continue;
        }
        let rect = (
            game_anchors::u16_at(ram, n + 0xA0),
            game_anchors::u16_at(ram, n + 0xA2),
            game_anchors::u16_at(ram, n + 0xA4),
            game_anchors::u16_at(ram, n + 0xA6),
        );
        let (_, _, w, h) = rect;
        if w == 0 || h == 0 || w > 256 || h > 64 || out.iter().any(|(r, _)| *r == rect) {
            continue;
        }
        let at = if w < 0x11 {
            n + 0xAC
        } else {
            game_anchors::u32_at(ram, n + 0xA8)
        };
        let texels = (0..u32::from(w) * u32::from(h))
            .map(|i| game_anchors::u16_at(ram, at + i * 2))
            .collect();
        out.push((rect, texels));
    }
    out
}

/// The dance's sub-id in `_DAT_8007BA34`.
const DANCE_SUB_ID: i16 = 6;
/// Whether the overlay resident is the dance's.
fn in_dance_hall(ram: &[u8]) -> bool {
    game_anchors::i16_at(ram, super::minigame_run::MINIGAME_SUB_ID) == DANCE_SUB_ID
}
/// The dance hall's ambient leader (`DAT_801D51A0`, PROT 0980): the part record
/// `2` of the hall's stager bundle spawns, whose adds its followers copy through
/// op `0x20 0` (`FUN_801D387C`'s arm `0`).
const DANCE_AMBIENT_LEADER: u32 = 0x801D_51A0;

/// A dance cycler's adds as the displayed frame uploaded them, when `n` is the
/// hall's leader or one of its followers.
///
/// The leader re-keys its V every pass (`18 3`, then `2D` adds on `09 1` rows),
/// so the RAM's adds are several runs from the frame on screen. A follower's whole
/// loop is `20 0 _`, an optional `2D` offset and its `09 0` waits: it paints the
/// adds of the leader's pass on which it last copied, no later than the pass
/// the displayed frame painted from. The floor's rows wait twice and so copy
/// every other pass: they stand a run behind the walls' on half the frames.
/// Only the leader's strobe loop is walked; its rows sum to zero, so a walk past
/// the loop's first row lands on the V the outer loop opens with.
fn dance_cell_displayed(
    ram: &[u8],
    n: u32,
    step: u8,
    fx: legaia_engine_field::clut_cell_fx::ClutCellFx,
) -> Option<legaia_engine_field::clut_cell_fx::ClutCellFx> {
    if !in_dance_hall(ram) {
        return None;
    }
    let leader = game_anchors::u32_at(ram, DANCE_AMBIENT_LEADER);
    if !crate::retail_compare_script::actor_nodes(ram).contains(&leader)
        || game_anchors::u32_at(ram, leader + 0x0C) != PART_TICK
    {
        return None;
    }
    let program = |node: u32| -> Vec<i16> {
        let buf = game_anchors::u32_at(ram, node + 0x48);
        (0..CYCLER_PROGRAM_WORDS)
            .map(|i| game_anchors::i16_at(ram, buf + i * 2))
            .collect()
    };
    // Passes behind the RAM's: a leader run the displayed frame's paint saw.
    let painted = DISPLAY_LAG_FRAMES + 1;
    let (offset, passes_back) = if n == leader {
        ([0; 3], painted)
    } else {
        let f = dance_follower(
            &program(n),
            usize::try_from(game_anchors::i16_at(ram, n + 0x70)).ok()?,
        )?;
        (f.offset, f.copy_at_or_before(painted))
    };
    let words = program(leader);
    let (syn, pc) = dance_leader_strobe(
        &words,
        usize::try_from(game_anchors::i16_at(ram, leader + 0x70)).ok()?,
    )?;
    let k = cell_fx_idle_ticks(ram, leader, step)?;
    let adds = [
        game_anchors::i16_at(ram, leader + 0x90),
        game_anchors::i16_at(ram, leader + 0x92),
        game_anchors::i16_at(ram, leader + 0x94),
    ];
    // The walk's lag `l` lands on the adds after the run `l + 1` passes back.
    let [h, s, v] = cycler_displayed_adds(&syn, pc, k, adds, [0; 3], step, passes_back - 1)?;
    Some(legaia_engine_field::clut_cell_fx::ClutCellFx {
        h_add: h + offset[0],
        s_add: s + offset[1],
        v_add: v + offset[2],
        ..fx
    })
}

/// A field cycler's adds as the displayed frame uploaded them, when `n` is a
/// slot leader or one of its followers. The leader saves its adds into an actor
/// slot on every run (`2F 27 slot`, `FUN_801D362C` at `0x801D42A8`) and a
/// follower's whole loop loads them back scaled (`2F 28 slot sy sz`,
/// `0x801D42D8`), an optional `2D` offset and a `09 0` wait.
///
/// A part uploads its cell before its program runs, so the displayed frame
/// painted the run [`DISPLAY_LAG_FRAMES`]` + 1` passes behind the RAM's. A
/// follower copies on every pass: the leader's run of that pass when it ticks
/// after the leader, the run before when it ticks ahead of it. `koin3`'s
/// leader `(16, 507)` strobes V by `100`s and `50`s a pass under
/// `koin3_disco_king_points_box`, and its hall walls `(128, 508)` carry a
/// quarter of it: `-13` in the RAM, `-50` on screen.
fn slot_cell_displayed(
    ram: &[u8],
    n: u32,
    step: u8,
    fx: legaia_engine_field::clut_cell_fx::ClutCellFx,
) -> Option<legaia_engine_field::clut_cell_fx::ClutCellFx> {
    let program = |node: u32| -> Vec<i16> {
        let buf = game_anchors::u32_at(ram, node + 0x48);
        if (buf & 0xFFE0_0000) != 0x8000_0000 {
            return Vec::new();
        }
        (0..CYCLER_PROGRAM_WORDS)
            .map(|i| game_anchors::i16_at(ram, buf + i * 2))
            .collect()
    };
    let pc = |node: u32| usize::try_from(game_anchors::i16_at(ram, node + 0x70)).ok();
    let painted = DISPLAY_LAG_FRAMES + 1;
    let own = program(n);
    let follower = slot_follower(&own, pc(n)?);
    let slot = match &follower {
        Some(f) => f.slot,
        None => slot_leader(&own)?,
    };
    let nodes = crate::retail_compare_script::actor_nodes(ram);
    let is_leader = |&m: &u32| {
        game_anchors::u32_at(ram, m + 0x0C) == PART_TICK
            && game_anchors::i16_at(ram, m + 0x5A) == 3
            && slot_leader(&program(m)) == Some(slot)
    };
    let mut leaders = nodes.iter().enumerate().filter(|(_, m)| is_leader(m));
    let (leader_at, &leader) = leaders.next()?;
    // Two writers of one slot: which run a follower read is not in the state.
    if leaders.next().is_some() {
        return None;
    }
    let run_back = match &follower {
        None => painted,
        Some(f) => {
            let ahead = nodes.iter().position(|&m| m == n)? < leader_at;
            f.copy.copy_at_or_before(painted) + i32::from(ahead)
        }
    };
    let words = program(leader);
    let (mut syn, at) = dance_leader_strobe(&words, pc(leader)?)?;
    // The loop counter `+0x8C` at its set value: the strobe's first round, so
    // a walk past its first row lands in the outer loop's round before.
    let count = game_anchors::i16_at(ram, leader + 0x8C);
    if let Some(d) = outer_hue_step(&words, count) {
        syn[STROBE_HEAD.len() + 1] += d;
    }
    let k = cell_fx_idle_ticks(ram, leader, step)?;
    let adds = [0x90, 0x92, 0x94].map(|o| game_anchors::i16_at(ram, leader + o));
    // The walk's lag `l` lands on the adds after the run `l + 1` passes back.
    let adds = cycler_displayed_adds(&syn, at, k, adds, [0; 3], step, run_back - 1)?;
    let [h_add, s_add, v_add] = follower.map_or(adds, |f| f.load(adds));
    Some(legaia_engine_field::clut_cell_fx::ClutCellFx {
        h_add,
        s_add,
        v_add,
        ..fx
    })
}

/// A follower of a slot leader, read off its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct SlotFollower {
    /// The actor slot it loads.
    pub slot: i16,
    /// The S and V scales of its load, `0x1000` = one.
    pub scale: [i16; 2],
    /// Its offset and its copy's cadence.
    pub copy: DanceFollower,
}

impl SlotFollower {
    /// Its adds off the leader's: `2F 28`'s scale and clamp, then the offset.
    pub(super) fn load(&self, [h, s, v]: [i16; 3]) -> [i16; 3] {
        let scaled =
            |x: i16, k: i16| (((i32::from(x) * i32::from(k)) >> 12) as i16).clamp(-0xFF, 0xFF);
        let o = self.copy.offset;
        [
            h.wrapping_add(o[0]),
            scaled(s, self.scale[0]).wrapping_add(o[1]),
            scaled(v, self.scale[1]).wrapping_add(o[2]),
        ]
    }
}

/// Read a slot follower: its loop opens on `2F 28 slot sy sz`, then an optional
/// `2D h s v` and its `09 0` waits. `None` for any other program, or a PC past
/// none of its waits.
pub(super) fn slot_follower(words: &[i16], pc: usize) -> Option<SlotFollower> {
    let at = cycler_after_setup(words)?;
    if words.get(at..at + 2)? != [0x2F, 0x28] {
        return None;
    }
    let args = words.get(at + 2..at + 5)?;
    Some(SlotFollower {
        slot: args[0],
        scale: [args[1], args[2]],
        copy: follower_cadence(words, at + 5, pc)?,
    })
}

/// The slot a leader's strobe loop saves its adds into (`2F 27 slot`), or
/// `None` for a program with no such loop.
pub(super) fn slot_leader(words: &[i16]) -> Option<i16> {
    let (syn, _) = strobe_loop(words)?;
    syn.windows(3)
        .find(|w| w[0] == 0x2F && w[1] == 0x27)
        .map(|w| w[2])
}

/// The hue an outer round of a leader steps ahead of its strobe, when the
/// strobe's loop counter `count` says its first round is running: the body opens
/// on `2F 1E 1 d`, which adds `d` to the hue operand of the `2B` after it.
/// Folded into the strobe's first row, the walk back over that row undoes it
/// (the strobe's rows sum to zero, so V needs nothing).
pub(super) fn outer_hue_step(words: &[i16], count: i16) -> Option<i16> {
    let at = cycler_after_setup(words)?;
    let w = words.get(at..at + 10)?;
    (w[..3] == [0x2F, 0x1E, 1] && w[4] == 0x2B && w[8] == 0x18 && w[9] == count).then_some(w[3])
}

/// The word past the setup ops of a cycler's program: the head of its body.
fn cycler_after_setup(words: &[i16]) -> Option<usize> {
    let mut i = 2;
    loop {
        match *words.get(i)? {
            0x2B | 0x2D | 0x2E => i += 4,
            0x2C => i += 5,
            0x1A => return Some(i + 2),
            _ => return None,
        }
    }
}

/// A follower of the hall's leader, read off its program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct DanceFollower {
    /// The `2D` it adds after its copy.
    pub offset: [i16; 3],
    /// Passes one round of its loop takes: its `09 0` waits.
    pub period: i32,
    /// Passes since its last copy, by which wait its PC stands past.
    pub since_copy: i32,
}

impl DanceFollower {
    /// The pass of its last copy at least `passes_back` behind the RAM's.
    pub(super) fn copy_at_or_before(&self, passes_back: i32) -> i32 {
        let mut at = self.since_copy;
        while at < passes_back {
            at += self.period;
        }
        at
    }
}

/// Read a follower: its body is `20 0 _`, an optional `2D h s v`, then `09 0`
/// waits up to the loop-back. `None` for any other program, or a PC past none of
/// its waits.
pub(super) fn dance_follower(words: &[i16], pc: usize) -> Option<DanceFollower> {
    let at = cycler_after_setup(words)?;
    if words.get(at..at + 2)? != [0x20, 0] {
        return None;
    }
    follower_cadence(words, at + 3, pc)
}

/// A follower's optional `2D` offset and its `09 0` waits, from the word past
/// its copy.
fn follower_cadence(words: &[i16], at: usize, pc: usize) -> Option<DanceFollower> {
    let (mut i, offset) = if *words.get(at)? == 0x2D {
        (at + 4, [words[at + 1], words[at + 2], words[at + 3]])
    } else {
        (at, [0; 3])
    };
    let mut period = 0;
    let mut since_copy = None;
    while words.get(i..i + 2)? == [0x09, 0] {
        i += 2;
        if i == pc {
            since_copy = Some(period);
        }
        period += 1;
    }
    (period > 0).then_some(())?;
    Some(DanceFollower {
        offset,
        period,
        since_copy: since_copy?,
    })
}

/// The leader's strobe loop (the finite `18 n .. 19` inside its body) as an
/// infinite loop [`cycler_displayed_adds`] reads, and `pc` moved onto it. `None`
/// when `pc` stands outside that loop.
pub(super) fn dance_leader_strobe(words: &[i16], pc: usize) -> Option<(Vec<i16>, usize)> {
    let (syn, body) = strobe_loop(words)?;
    let last = body + syn.len() - STROBE_HEAD.len() - 1;
    (body..=last)
        .contains(&pc)
        .then(|| (syn, pc - body + STROBE_HEAD.len()))
}

/// What [`strobe_loop`] puts ahead of a strobe's rows: the record's head pair
/// and a never-retiring loop-open.
const STROBE_HEAD: [i16; 4] = [0, 0, 0x18, 0x4000];

/// A leader's strobe loop rewritten as an infinite one, through its loop-back,
/// and the word its rows start at in `words`.
fn strobe_loop(words: &[i16]) -> Option<(Vec<i16>, usize)> {
    let mut i = cycler_after_setup(words)?;
    let open = loop {
        match *words.get(i)? {
            0x2B | 0x2D | 0x2E => i += 4,
            0x20 => i += 3,
            0x2F if *words.get(i + 1)? == 0x1E => i += 4,
            0x18 => break i,
            _ => return None,
        }
    };
    let body = open + 2;
    let mut close = body;
    while *words.get(close)? != 0x19 {
        close += match words[close] {
            0x2D => 4,
            0x09 => 2,
            0x2F if *words.get(close + 1)? == 0x27 => 3,
            _ => return None,
        };
    }
    let mut syn = STROBE_HEAD.to_vec();
    syn.extend_from_slice(&words[body..=close]);
    Some((syn, body))
}

/// How many words of a cycler's record [`cycler_displayed_adds`] reads, and of
/// a flipbook's [`retail_flipbook_rects`]: `juui2`'s sixteen-row water closes
/// its loop at word `260`.
const CYCLER_PROGRAM_WORDS: u32 = 512;

/// One decoded move-VM instruction of a cycler's loop body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CyclerOp {
    /// `0x09 v`: ends the run; the wait holds `v << 3`.
    Wait(i16),
    /// `0x2B h s v`: the three adds, absolute.
    Set([i16; 3]),
    /// `0x2D h s v`: added to the three adds.
    Add([i16; 3]),
    /// `0x2E h s v`: the three velocities, `<< 3`.
    Vel([i16; 3]),
    /// `0x2F 0x1E off d`: `d` added in place to the program word `off + 4`
    /// past the op (the move VM's ext sub-op `0x1E`), here always one of a
    /// later `0x2B`'s operands - a strobe that steps its own hue.
    Bump { target: usize, d: i16 },
    /// `0x2F 0x13 | 0x14 flag delta` on the side the state's flag falls
    /// through: a no-op the walk steps over.
    Pass,
}

/// The infinite loop a cycler idles in, decoded from its record (`words`,
/// from `+0x48`; the program starts past the `[model_sel][reserved]` pair):
/// the body between a loop-open (`0x18` / `0x1A`) whose count carries the
/// `0x4000` never-retire bit and its loop-back (`0x19` / `0x1B`), as
/// `(word index, op)`, with the loop-back's index. `None` when a word before
/// the loop-back is an op outside the cycler set
/// (`0x09 / 0x2B / 0x2C / 0x2D / 0x2E`, the loop pair, `0x08`), or the ext
/// ops [`CyclerOp::Bump`] and [`CyclerOp::Pass`]. `flag` answers a system flag
/// for the ext branches `0x2F 0x13 | 0x14`, `None` when the caller cannot; a
/// branch the flag takes is not read either.
fn cycler_loop(
    words: &[i16],
    flag: &dyn Fn(i16) -> Option<bool>,
) -> Option<(Vec<(usize, CyclerOp)>, usize)> {
    let arg3 = |i: usize| -> Option<[i16; 3]> {
        Some([*words.get(i + 1)?, *words.get(i + 2)?, *words.get(i + 3)?])
    };
    let mut i = 2;
    let mut body: Option<Vec<(usize, CyclerOp)>> = None;
    while let Some(&op) = words.get(i) {
        match op {
            0x09 => {
                if let Some(b) = body.as_mut() {
                    b.push((i, CyclerOp::Wait(*words.get(i + 1)?)));
                }
                i += 2;
            }
            0x2B | 0x2D | 0x2E => {
                let a = arg3(i)?;
                if let Some(b) = body.as_mut() {
                    b.push((
                        i,
                        match op {
                            0x2B => CyclerOp::Set(a),
                            0x2D => CyclerOp::Add(a),
                            _ => CyclerOp::Vel(a),
                        },
                    ));
                }
                i += 4;
            }
            0x2C if body.is_none() => i += 5,
            // `2F 27 slot` saves the adds for a follower; it moves none.
            0x2F if body.is_some() && *words.get(i + 1)? == 0x27 => {
                body.as_mut()?.push((i, CyclerOp::Pass));
                i += 3;
            }
            0x2F if body.is_some() => {
                let op = match *words.get(i + 1)? {
                    // `buffer[pc + off + 4] += d` (`0x801D3E18..`), size 4.
                    0x1E => CyclerOp::Bump {
                        target: i + usize::try_from(*words.get(i + 2)?).ok()? + 4,
                        d: *words.get(i + 3)?,
                    },
                    // Taken on a set flag (0x13) or a clear one (0x14).
                    sub @ (0x13 | 0x14) => {
                        let set = flag(*words.get(i + 2)?)?;
                        if set == (sub == 0x13) {
                            return None;
                        }
                        CyclerOp::Pass
                    }
                    _ => return None,
                };
                body.as_mut()?.push((i, op));
                i += 4;
            }
            0x18 | 0x1A if body.is_none() => {
                if *words.get(i + 1)? as u16 & 0x4000 == 0 {
                    return None;
                }
                body = Some(Vec::new());
                i += 2;
            }
            0x19 | 0x1B => return body.map(|b| (b, i)),
            _ => return None,
        }
    }
    None
}

/// A cycler's adds as the displayed frame uploaded them, `lag` ticks before
/// the RAM's: the RAM's adds `adds` and velocities `vel` (`+0x96..+0x9A`,
/// already `<< 3`) walked back through the part tick's order - each tick
/// integrates `(vel * frame step * 8) >> 6` into the adds, then runs the
/// program if its wait drained - undoing the runs that fell inside the lag.
/// The program sits `k` ticks past its last run ([`cell_fx_idle_ticks`]) at
/// word `pc`, and a run ending on `WAIT_SET v` is followed by the next one
/// `(v << 3) / (step * 8) + 1` ticks later. An undone velocity or absolute
/// add takes the value the program's previous op of that kind wrote, the
/// latter with the adds and the velocities' ticks since replayed onto it.
/// `None` when the program is not one [`cycler_loop`] reads, `pc` is outside its loop,
/// or an undo needs history the program does not carry.
///
/// `koin1`'s spotlight cone (`2E 0 0 -2, 09 5, 2E 0 0 2, 09 5`) one tick
/// after its `+2` run, at `v = -12`: tick `N` undoes `+6`, the run undoes
/// the velocity to `-16`, tick `N - 1` undoes `-6`, and the frame on screen
/// is back at `-12`.
///
/// The dance hall's stage lamps (`(96, 506, 64, 1)`: `2B 0 0 -96, 09 0,
/// 2E 0 0 12, 09 7, 2B 0 0 0, 2E 0 0 -8, 09 11, ..`) on the tick that set
/// V to `0`: the ramp had reached `+12`, which the newest upload holds, and
/// the frame on screen is two ticks down it, at `-60`.
pub fn cycler_displayed_adds(
    words: &[i16],
    pc: usize,
    k: i32,
    adds: [i16; 3],
    vel: [i16; 3],
    step: u8,
    lag: i32,
) -> Option<[i16; 3]> {
    cycler_displayed_adds_flagged(words, &|_| None, pc, k, adds, vel, step, lag)
}

/// [`cycler_displayed_adds`] for a program whose loop may branch on a system
/// flag (`flag`, as [`cycler_loop`] takes it) and bump its own operands.
///
/// A bump is undone on the program words the walk keeps, so a set reads the
/// operand its last run wrote: `koin3`'s laser strobe (`2F 1E 1 0x60, 2B h 0 0,
/// 09 1, 2B 0 0 -256, 09 1, 2F 13 0x4F3 -6`) steps its hue `0x60` a pass and
/// blacks the cell between, so the frame two ticks behind a dark RAM tick is
/// lit at the hue one bump below the record's.
#[allow(clippy::too_many_arguments)]
pub fn cycler_displayed_adds_flagged(
    words: &[i16],
    flag: &dyn Fn(i16) -> Option<bool>,
    pc: usize,
    k: i32,
    adds: [i16; 3],
    vel: [i16; 3],
    step: u8,
    lag: i32,
) -> Option<[i16; 3]> {
    let (body, back_at) = cycler_loop(words, flag)?;
    let mut words = words.to_vec();
    let len = body.len();
    if len == 0 || !body.iter().any(|(_, op)| matches!(op, CyclerOp::Wait(_))) {
        return None;
    }
    // The run boundary at `pc`: the count of body ops before it (the
    // loop-back's own index wraps to the body start).
    let cursor = if pc == back_at {
        0
    } else {
        let at = body.iter().position(|&(i, _)| i >= pc)?;
        if body[at].0 != pc {
            return None;
        }
        at
    };
    let prev = |c: usize| (c + len - 1) % len;
    // The run that ended on the WAIT before `cursor` must end on one.
    if !matches!(body[prev(cursor)].1, CyclerOp::Wait(_)) {
        return None;
    }
    let dt = i32::from(step.max(1)) * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
    let held = |v: i16| i32::from(v).max(0) * 8 / dt + 1;
    let mut a = adds.map(i32::from);
    let mut v = vel.map(i32::from);
    let mut cur = cursor;
    let mut run_ago = k;
    for tick in 0..=lag {
        if tick == run_ago {
            // Undo the run ending at `cur`: back over its WAIT, then every
            // op to the previous WAIT.
            let mut c = prev(cur);
            let mut steps = 0;
            loop {
                c = prev(c);
                steps += 1;
                if steps > len {
                    return None;
                }
                match body[c].1 {
                    CyclerOp::Wait(w) => {
                        run_ago += held(w);
                        cur = (c + 1) % len;
                        break;
                    }
                    CyclerOp::Add(d) => {
                        for ch in 0..3 {
                            a[ch] -= i32::from(d[ch]);
                        }
                    }
                    CyclerOp::Bump { target, d } => {
                        let w = words.get_mut(target)?;
                        *w = w.wrapping_sub(d);
                    }
                    CyclerOp::Pass => {}
                    CyclerOp::Vel(_) => {
                        // The velocity before: the previous op that set it.
                        let mut p = prev(c);
                        while !matches!(body[p].1, CyclerOp::Vel(_)) {
                            p = prev(p);
                        }
                        let CyclerOp::Vel(old) = body[p].1 else {
                            unreachable!()
                        };
                        v = old.map(|x| i32::from(x) << 3);
                    }
                    CyclerOp::Set(_) => {
                        // Each channel before the set: the previous set's
                        // value, plus the adds and the velocities' ticks
                        // between, replayed forward from it.
                        let mut p = prev(c);
                        // Bumps run since that set, on its own operands.
                        let mut bumped: Vec<(usize, i16)> = Vec::new();
                        loop {
                            match body[p].1 {
                                CyclerOp::Set(_) => break,
                                CyclerOp::Bump { target, d } => bumped.push((target, d)),
                                _ => {}
                            }
                            p = prev(p);
                        }
                        // The velocity in force at that set: the last one
                        // set before it round the loop.
                        let mut rate = (1..=len)
                            .map(|back| body[(p + 2 * len - back) % len].1)
                            .find_map(|op| match op {
                                CyclerOp::Vel(r) => Some(r.map(|x| i32::from(x) << 3)),
                                _ => None,
                            })
                            .unwrap_or([0; 3]);
                        let mut between = [0i32; 3];
                        let mut q = (p + 1) % len;
                        while q != c {
                            match body[q].1 {
                                CyclerOp::Add(d) => {
                                    for ch in 0..3 {
                                        between[ch] += i32::from(d[ch]);
                                    }
                                }
                                CyclerOp::Vel(r) => rate = r.map(|x| i32::from(x) << 3),
                                CyclerOp::Wait(w) => {
                                    for ch in 0..3 {
                                        between[ch] += held(w) * ((rate[ch] * dt) >> 6);
                                    }
                                }
                                _ => {}
                            }
                            q = (q + 1) % len;
                        }
                        let at = body[p].0;
                        for ch in 0..3 {
                            let mut old = *words.get(at + 1 + ch)?;
                            for &(t, d) in &bumped {
                                if t == at + 1 + ch {
                                    old = old.wrapping_sub(d);
                                }
                            }
                            a[ch] = i32::from(old) + between[ch];
                        }
                    }
                }
            }
        }
        if tick < lag {
            for ch in 0..3 {
                a[ch] -= (v[ch] * dt) >> 6;
            }
        }
    }
    Some(a.map(|x| x as i16))
}

/// How many part ticks have passed since cycler node `n`'s move program last
/// ran, when its program is parked on a `WAIT_SET` (op `0x09`, the two words
/// before the PC `+0x70` in the buffer `+0x48`): the op stores `v << 3` in
/// the wait `+0x54`, and each later tick drains `frame step * 8` from it
/// before the VM gate (`0x80021E40`), so a wait still at `v << 3` was set on
/// the RAM's own tick (`0`). `None` for a part not parked on a wait.
pub fn cell_fx_idle_ticks(ram: &[u8], n: u32, step: u8) -> Option<i32> {
    let buf = game_anchors::u32_at(ram, n + 0x48);
    let pc = i32::from(game_anchors::i16_at(ram, n + 0x70));
    if (buf & 0xFFE0_0000) != 0x8000_0000 || pc < 2 {
        return None;
    }
    let word = |i: i32| game_anchors::i16_at(ram, buf + (i as u32) * 2);
    if word(pc - 2) != 0x09 {
        return None;
    }
    let set = i32::from(word(pc - 1)) << 3;
    let drain = i32::from(step.max(1)) * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
    let left = i32::from(game_anchors::i16_at(ram, n + 0x54));
    (left <= set).then(|| (set - left) / drain)
}

/// `fx` taken back `lag` part ticks along its own integration: each tick
/// added `(velocity * frame step * 8) >> 6` to an add (`+0x96/98/9A` onto
/// `+0x90/92/94`) and `(rate * frame step * 8) >> 6` to the white amount
/// (`+0x6A` onto `+0x68`, clamped at `0x100`, so a clamped amount is left
/// where it stands). Exact while the move program did not run in those
/// ticks: a velocity or add op inside them is history the state does not
/// keep.
pub fn cell_fx_displayed(
    mut fx: legaia_engine_field::clut_cell_fx::ClutCellFx,
    vel: [i16; 3],
    white_rate: i16,
    step: u8,
    lag: i32,
) -> legaia_engine_field::clut_cell_fx::ClutCellFx {
    let dt = i32::from(step.max(1)) * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
    let back = |v: i16, rate: i16| (i32::from(v) - lag * ((i32::from(rate) * dt) >> 6)) as i16;
    fx.h_add = back(fx.h_add, vel[0]);
    fx.s_add = back(fx.s_add, vel[1]);
    fx.v_add = back(fx.v_add, vel[2]);
    if fx.white < 0x100 {
        fx.white = back(fx.white, white_rate).max(0);
    }
    fx
}

/// The GPU packet buffers' bases, `DAT_8007B728[2]`, indexed by the buffer
/// index `gp+0x434` (`FUN_80016444` prints the bytes used as
/// `_DAT_1F8003A0 - DAT_8007B728[gp+0x434]`, `0x80016890..0x800168B4`).
const PACKET_BUFFER_BASES: u32 = 0x8007_B728;
/// The buffer index `gp+0x434` (`gp = 0x8007B318`): the buffer the frame
/// last built allocated from.
const PACKET_BUFFER_INDEX: u32 = 0x8007_B74C;
/// The packet buffer's size `_DAT_8007B9CC` (the bound the same print
/// subtracts the used bytes from).
const PACKET_BUFFER_SIZE: u32 = 0x8007_B9CC;

/// The CLUT-cell texels of the **older** frame a state still holds, one rect
/// per live mode-3 cycler ([`retail_cell_fx`]): one game frame newer than
/// the frame on screen, and the nearest record of it left in RAM.
///
/// `FUN_80019D50` does not write VRAM directly: it builds the repacked row as
/// a `[x, y, w, h]` rect followed by the texels at the packet cursor
/// `*(0x1F8003A0)`, bumps the cursor past them (`0x80019DA0..0x80019DD4`)
/// and hands the block to `LoadImage` (`0x8001A004..0x8001A030`). The cursor
/// allocates from the frame's own packet buffer, so the two built frames a
/// state holds keep their cell uploads beside their primitives: the newest
/// in buffer `gp+0x434`, which VRAM matches, and the one before it in the
/// other buffer, the first copy of each rect from that buffer's base (that
/// frame allocated contiguously from there and overwrote anything older
/// below its end). The frame on screen is one older again - the summon law
/// of [`crate::retail_compare_battle::display_lag_vsyncs`] - and its buffer
/// has been reused, so its own uploads are gone.
///
/// The RAM's adds are the newest frame's or, where the move program re-keys
/// them after the upload, the next one's: `koin3`'s dance-floor and cone rows
/// re-key `+0x90..+0x94` between frames, so seeding the RAM's adds draws a
/// phase two or three frames from the one on screen. A cycler is taken only
/// when it had armed (`+0x9C > 1`) by the older frame, and only when the
/// displayed phase cannot be derived ([`cell_fx_displayed_phase`]): this
/// record is one tick off by construction, the derived phase is not.
pub fn retail_older_buffer_cell_rects(ram: &[u8]) -> Vec<SeededVramRect> {
    let index = game_anchors::i16_at(ram, PACKET_BUFFER_INDEX);
    if !(0..=1).contains(&index) {
        return Vec::new();
    }
    let base = game_anchors::u32_at(ram, PACKET_BUFFER_BASES + 4 * (index as u32 ^ 1));
    let size = game_anchors::u32_at(ram, PACKET_BUFFER_SIZE).min(0x8_0000);
    if !(0x8000_0000..0x8020_0000).contains(&base) {
        return Vec::new();
    }
    let lo = (base & 0x1F_FFFF) as usize;
    let hi = (lo + size as usize).min(ram.len());
    let window = &ram[lo.min(hi)..hi];
    let step = crate::retail_compare_battle::frame_step(ram);
    let mut out: Vec<SeededVramRect> = Vec::new();
    for n in crate::retail_compare_script::actor_nodes(ram) {
        if game_anchors::u32_at(ram, n + 0x0C) != PART_TICK
            || game_anchors::i16_at(ram, n + 0x5A) != 3
            || i32::from(game_anchors::i16_at(ram, n + 0x9C)) <= 1 + DISPLAY_LAG_FRAMES
            || cell_fx_displayed_phase(
                ram,
                n,
                step,
                legaia_engine_field::clut_cell_fx::ClutCellFx {
                    rect: (0, 0, 0, 0),
                    h_add: 0,
                    s_add: 0,
                    v_add: 0,
                    mode: 0,
                    white: 0,
                },
            )
            .is_some()
        {
            continue;
        }
        let rect = (
            game_anchors::u16_at(ram, n + 0xA0),
            game_anchors::u16_at(ram, n + 0xA2),
            game_anchors::u16_at(ram, n + 0xA4),
            game_anchors::u16_at(ram, n + 0xA6),
        );
        let (_, _, w, h) = rect;
        if w == 0 || h == 0 || w > 256 || h > 64 || out.iter().any(|(r, _)| *r == rect) {
            continue;
        }
        let header: Vec<u8> = [rect.0, rect.1, rect.2, rect.3]
            .iter()
            .flat_map(|v| v.to_le_bytes())
            .collect();
        let count = usize::from(w) * usize::from(h);
        let Some(at) = window
            .windows(header.len())
            .enumerate()
            .find(|(i, win)| i % 2 == 0 && *win == header.as_slice())
            .map(|(i, _)| i)
        else {
            continue;
        };
        let Some(bytes) = window.get(at + 8..at + 8 + count * 2) else {
            continue;
        };
        let texels = bytes
            .as_chunks::<2>()
            .0
            .iter()
            .map(|c| u16::from_le_bytes(*c))
            .collect();
        out.push((rect, texels));
    }
    out
}

/// A menu-class capture the seed can reproduce: a pause-menu screen, named
/// by the root row whose confirm opens it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RetailMenu {
    /// `DAT_801E46A4`.
    pub subscreen: u8,
    /// The root row whose confirm reaches it.
    pub row: legaia_engine_menus::field_menu::FieldMenuRow,
    /// For an Equip-row screen, how many confirms past the root row it sits
    /// (`0` character picker, `1` slot browse, `2` candidate list).
    pub equip_depth: u8,
    /// The card screen holds its grid ([`CARD_SCREEN_SUBMODE`] reads
    /// [`CARD_SUBMODE_GRID`]): a Load / Save screen one confirm past its pill
    /// row, showing a memory card's contents.
    pub card_grid: bool,
    /// The title's Continue screen on its grid - sub-screen clear, the card
    /// screen up over the title. Reached from the title, not from a field.
    pub title_continue: bool,
    /// A title front-end screen short of the card grid (sub-screen clear,
    /// [`CARD_SCREEN_SUBMODE`] on the live title menu or the pill row over
    /// it). Reached from the title, not from a field.
    pub title_screen: Option<TitleScreen>,
    /// The casino prize counter: the op `49 07` operand's block, armed
    /// directly since no root row reaches it.
    pub prize_block: Option<u8>,
    /// A gold shop's sub-screen: the op `49 00` instruction bytes off the
    /// entry-context pointer `_DAT_8007B450`, armed directly since no root
    /// row reaches it.
    pub shop_instr: Option<Vec<u8>>,
    /// The presses past the root row's confirm (or past the shop's arm) that
    /// reach this screen: a list behind a command window, a Status page.
    pub path: Vec<legaia_engine_system::input::PadButton>,
    /// The world map's map display (game mode `0x0D`): `L1` over a world-map
    /// field, not a menu-overlay screen at all.
    pub map_display: bool,
}

/// A title front-end screen the seed drives the boot front end to, read off
/// the title overlay's sub-mode word ([`CARD_SCREEN_SUBMODE`],
/// `engine-title::title_overlay`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TitleScreen {
    /// `0x10` `AttractIdle`, the live title menu, with its row counter
    /// `_DAT_8007B820` (`0` NEW GAME, `1` CONTINUE).
    Menu { row: u8 },
    /// `0x14` `MainMenu`, the `SLOT 1` / `SLOT 2` pill row CONTINUE opens
    /// over the title, before any card is read.
    Pill,
    /// `0x15`, a pill committed: the card read under "Now checking", the
    /// pill parked under the Load tab and, once the card answers, its
    /// block grid. `port` is the committed card (`_DAT_8007B834`), and
    /// `frames` the screen's frame count since the commit
    /// (`_DAT_801EF124`), which says how far the read has got.
    CardCheck { port: u8, frames: u16 },
}

/// [`CARD_SCREEN_SUBMODE`] on the live title menu (`AttractIdle`).
pub const TITLE_SUBMODE_MENU: u32 = 0x10;
/// [`CARD_SCREEN_SUBMODE`] on the title's pill row (`MainMenu`).
pub const TITLE_SUBMODE_PILL: u32 = 0x14;
/// [`CARD_SCREEN_SUBMODE`] once a pill is committed (the card read).
pub const TITLE_SUBMODE_CARD_CHECK: u32 = 0x15;
/// `_DAT_8007B834`, the committed card port (`0` SLOT 1, `1` SLOT 2).
pub const TITLE_CARD_PORT: u32 = 0x8007_B834;
/// `_DAT_801EF124`, the card screen's frame count since the commit.
pub const TITLE_CARD_FRAMES: u32 = 0x801E_F124;
/// `_DAT_8007B820`, the title menu's row counter (`AttractIdle` steps it on
/// `Up | Down` and wraps it with `andi 1`, `0x801DDB9C`).
pub const TITLE_ROW: u32 = 0x8007_B820;

impl RetailMenu {
    /// Classify a menu-class capture's sub-screen id. The pause menu runs
    /// over a walkable scene with the id set; the title / boot family (the
    /// attract loop, the title picker, the card-boot save select) holds it
    /// clear, and the casino prize exchange (`0x20`) is entered by script,
    /// no root row's.
    pub(super) fn from_ram(ram: &[u8], scene: &str) -> std::result::Result<Self, String> {
        use legaia_engine_menus::field_menu::FieldMenuRow;
        if game_anchors::u8_at(ram, GAME_MODE) == GAME_MODE_MAP_DISPLAY {
            return Ok(Self {
                subscreen: 0,
                row: FieldMenuRow::Items,
                equip_depth: 0,
                card_grid: false,
                title_continue: false,
                title_screen: None,
                prize_block: None,
                shop_instr: None,
                path: Vec::new(),
                map_display: true,
            });
        }
        let subscreen = game_anchors::u8_at(ram, MENU_SUBSCREEN);
        let card_grid = game_anchors::u32_at(ram, CARD_SCREEN_SUBMODE) == CARD_SUBMODE_GRID;
        if subscreen == 0 && card_grid {
            return Ok(Self {
                subscreen,
                row: FieldMenuRow::Load,
                equip_depth: 0,
                card_grid,
                title_continue: true,
                title_screen: None,
                prize_block: None,
                shop_instr: None,
                path: Vec::new(),
                map_display: false,
            });
        }
        let title_screen = match game_anchors::u32_at(ram, CARD_SCREEN_SUBMODE) {
            TITLE_SUBMODE_MENU => Some(TitleScreen::Menu {
                row: game_anchors::u8_at(ram, TITLE_ROW) & 1,
            }),
            TITLE_SUBMODE_PILL => Some(TitleScreen::Pill),
            TITLE_SUBMODE_CARD_CHECK => Some(TitleScreen::CardCheck {
                port: game_anchors::u8_at(ram, TITLE_CARD_PORT) & 1,
                frames: game_anchors::u32_at(ram, TITLE_CARD_FRAMES).min(0x7FFF) as u16,
            }),
            _ => None,
        };
        if subscreen == 0
            && let Some(screen) = title_screen
        {
            return Ok(Self {
                subscreen,
                row: FieldMenuRow::Load,
                equip_depth: 0,
                card_grid: false,
                title_continue: false,
                title_screen: Some(screen),
                prize_block: None,
                shop_instr: None,
                path: Vec::new(),
                map_display: false,
            });
        }
        if subscreen == 0 {
            return Err(format!(
                "title / boot screen on {scene} (sub-screen 0x00, title sub-mode 0x{:02X}); \
                 not a title screen the seed drives to",
                game_anchors::u32_at(ram, CARD_SCREEN_SUBMODE)
            ));
        }
        if subscreen == MENU_ROOT {
            return Ok(Self {
                subscreen,
                row: FieldMenuRow::Items,
                equip_depth: 0,
                card_grid: false,
                title_continue: false,
                title_screen: None,
                prize_block: None,
                shop_instr: None,
                path: Vec::new(),
                map_display: false,
            });
        }
        if subscreen == MENU_PRIZE_EXCHANGE {
            return Ok(Self {
                subscreen,
                row: FieldMenuRow::Items,
                equip_depth: 0,
                card_grid: false,
                title_continue: false,
                title_screen: None,
                // The disc's one counter, `koin1`'s, is `49 07 00`.
                prize_block: Some(0),
                shop_instr: None,
                path: Vec::new(),
                map_display: false,
            });
        }
        if let Some(path) = shop_path(ram, subscreen) {
            return Ok(Self {
                subscreen,
                row: FieldMenuRow::Items,
                equip_depth: 0,
                card_grid: false,
                title_continue: false,
                title_screen: None,
                prize_block: None,
                shop_instr: Some(shop_instruction(ram).ok_or_else(|| {
                    format!(
                        "shop sub-screen 0x{subscreen:02X} with no op 0x49 at the entry context"
                    )
                })?),
                path,
                map_display: false,
            });
        }
        let (row, equip_depth) = match subscreen {
            MENU_ITEMS_USE | MENU_ITEMS_THROW => (FieldMenuRow::Items, 0),
            MENU_ITEMS_APPLY_ALL..=MENU_ITEMS_INCENSE => (FieldMenuRow::Items, 0),
            MENU_SPELL_LIST | MENU_SPELL_GROUP | MENU_SPELL_TARGET => (FieldMenuRow::Magic, 0),
            MENU_EQUIP_PICK => (FieldMenuRow::Equip, 0),
            MENU_EQUIP_SLOTS => (FieldMenuRow::Equip, 1),
            MENU_EQUIP_CANDIDATES => (FieldMenuRow::Equip, 2),
            _ => {
                let row = FieldMenuRow::from_retail_subscreen(subscreen).ok_or_else(|| {
                    format!("sub-screen 0x{subscreen:02X} is no pause-menu row's (script-entered)")
                })?;
                (row, 0)
            }
        };
        Ok(Self {
            subscreen,
            row,
            equip_depth,
            // Only the Load / Save rows open a card screen; the word is the
            // menu overlay's, and holds whatever it last held elsewhere.
            card_grid: card_grid && matches!(row, FieldMenuRow::Load | FieldMenuRow::Save),
            title_continue: false,
            title_screen: None,
            prize_block: None,
            shop_instr: None,
            path: pause_path(ram, subscreen),
            map_display: false,
        })
    }
}

/// The presses past a pause-menu row's confirm that reach `subscreen`.
fn pause_path(ram: &[u8], subscreen: u8) -> Vec<legaia_engine_system::input::PadButton> {
    use legaia_engine_system::input::PadButton as P;
    match subscreen {
        MENU_ITEMS_USE => vec![P::Cross],
        MENU_ITEMS_THROW => vec![P::Down, P::Cross],
        MENU_SPELL_LIST => vec![P::Cross],
        // Past the Use command: the hand walks the list to the row the state
        // confirmed. Retail's selected payload `_DAT_8007BB88` is the row's bag
        // slot, except where a special route has reused the word.
        MENU_ITEMS_APPLY_ALL | MENU_ITEMS_APPLY_ONE => {
            let mut path = vec![P::Cross];
            path.extend(list_walk(
                game_anchors::u32_at(ram, MENU_SELECTED) as usize,
                12,
            ));
            path.push(P::Cross);
            path
        }
        MENU_ITEMS_DOOR_LIGHT | MENU_ITEMS_DOOR_WIND | MENU_ITEMS_INCENSE => {
            let id = 0x88 + (subscreen - MENU_ITEMS_DOOR_LIGHT);
            let slot = (0..256u32)
                .find(|i| game_anchors::u8_at(ram, BAG + i * 2) == id)
                .unwrap_or(0);
            let mut path = vec![P::Cross];
            path.extend(list_walk(slot as usize, 12));
            path.push(P::Cross);
            path
        }
        // The caster picker's cursor, then the spell's row in that member's
        // learned list (`record[+0x13C]` count, the ids from `+0x13D`).
        MENU_SPELL_GROUP | MENU_SPELL_TARGET => {
            let member = game_anchors::u32_at(ram, MENU_CURSOR_B) & 0xFFF;
            let spell = game_anchors::u8_at(ram, MENU_SELECTED);
            let char_id = game_anchors::u8_at(ram, PARTY_LIST + member);
            let record = CHAR_RECORDS + u32::from(char_id.max(1) - 1) * CHAR_RECORD_STRIDE;
            let count = u32::from(game_anchors::u8_at(ram, record + 0x13C));
            let row = (0..count)
                .find(|i| game_anchors::u8_at(ram, record + 0x13D + i) == spell)
                .unwrap_or(0);
            let mut path = vec![P::Down; member as usize];
            path.push(P::Cross);
            path.extend(list_walk(row as usize, 12));
            path.push(P::Cross);
            path
        }
        MENU_STATUS => {
            // `FUN_801DA2A0`: the party cursor `DAT_801E46C4`, the page cursor
            // `DAT_801E46C0` in its two columns of four (fold `5..=8` to
            // `0..=3`), and steps `3..=7` with the page's list holding the pad.
            let mut path = Vec::new();
            let member = game_anchors::u32_at(ram, MENU_CURSOR_B) & 0xFFF;
            path.extend(std::iter::repeat_n(P::Down, member as usize));
            let page = match game_anchors::u32_at(ram, MENU_CURSOR_A) & 0xFFF {
                c @ 5..=8 => c - 5,
                c => c,
            };
            path.extend(std::iter::repeat_n(P::Right, page as usize));
            if game_anchors::u32_at(ram, MENU_STEP) >= 3 {
                path.push(P::Cross);
            }
            path
        }
        _ => Vec::new(),
    }
}

/// The presses that walk a paged list's hand from its first row to `row`:
/// `Right` turns a page and keeps the row, `Down` steps the row.
fn list_walk(row: usize, page: usize) -> Vec<legaia_engine_system::input::PadButton> {
    use legaia_engine_system::input::PadButton as P;
    let mut path = vec![P::Right; row / page];
    path.extend(std::iter::repeat_n(P::Down, row % page));
    path
}

/// The buy list's row a quantity state confirmed, off the op `49 00` record
/// and retail's row builder: `_DAT_8007BB88` holds the row's item id there.
fn shop_buy_row(ram: &[u8]) -> Option<usize> {
    let instr = shop_instruction(ram)?;
    let record = legaia_scene_formats::shop_stock::parse_record(&instr, 0, None)?;
    let count = usize::from(*instr.get(record.count_off)?);
    let ids = instr.get(record.count_off + 1..record.count_off + 1 + count)?;
    let card = legaia_engine_menus::menu_list_rows::SHOP_TAIL_CARD_ID;
    let tail = (0..256u32).any(|i| game_anchors::u8_at(ram, BAG + i * 2) == card);
    let inv = legaia_engine_menus::shop::ShopInventory::from_stock_record(0, ids, tail, |_| 1);
    let id = game_anchors::u8_at(ram, MENU_SELECTED);
    inv.items.iter().position(|row| row.item_id == id)
}

/// The presses from a gold shop's root window to `subscreen`; `None` when it
/// is no shop screen (`0x801E4F40` ids `0x1A..=0x1F`,
/// [shop](../../../docs/subsystems/shop.md)). The buy lists' hand starts on
/// the first row, which is the row the probe that made the state confirms.
fn shop_path(ram: &[u8], subscreen: u8) -> Option<Vec<legaia_engine_system::input::PadButton>> {
    use legaia_engine_system::input::PadButton as P;
    Some(match subscreen {
        0x1A => vec![],
        0x1B => vec![P::Cross],
        0x1C => vec![P::Cross, P::Cross],
        0x1D => {
            let mut path = vec![P::Cross];
            path.extend(list_walk(shop_buy_row(ram).unwrap_or(0), SHOP_LIST_PAGE));
            path.push(P::Cross);
            path
        }
        0x1E => vec![P::Down, P::Cross],
        0x1F => vec![P::Down, P::Cross, P::Cross],
        _ => return None,
    })
}

/// The op `0x49` sub-`0` instruction a shop session opened on, from the
/// opcode byte: `_DAT_8007B450` points past the opcode at the record whose
/// `+2` is the id count.
fn shop_instruction(ram: &[u8]) -> Option<Vec<u8>> {
    let record = game_anchors::u32_at(ram, SHOP_ENTRY_CONTEXT);
    let opcode = (1..=2).map(|back| record.wrapping_sub(back)).find(|&va| {
        (0x8000_0000..0x8020_0000).contains(&va) && game_anchors::u8_at(ram, va) == 0x49
    })?;
    let start = (opcode & 0x1F_FFFF) as usize;
    ram.get(start..(start + 0x100).min(ram.len()))
        .map(<[u8]>::to_vec)
}

/// The game-mode word `_DAT_8007B83C`.
const GAME_MODE: u32 = 0x8007_B83C;
/// The map display's game mode ([world-map](../../../docs/subsystems/world-map.md)).
pub const GAME_MODE_MAP_DISPLAY: u8 = 0x0D;

/// Items screen's Use list (`FUN_801D7E50`).
pub const MENU_ITEMS_USE: u8 = 0x06;
/// Items screen's Throw Out list (`FUN_801D8734`).
pub const MENU_ITEMS_THROW: u8 = 0x07;
/// The Use flow's all-party apply (`FUN_801D7FF8`).
pub const MENU_ITEMS_APPLY_ALL: u8 = 0x09;
/// The Use flow's single-target apply (`FUN_801D8308`).
pub const MENU_ITEMS_APPLY_ONE: u8 = 0x0A;
/// Door of Light's Yes / No (`FUN_801D8A58`).
pub const MENU_ITEMS_DOOR_LIGHT: u8 = 0x0B;
/// Door of Wind's destination list (`FUN_801D8B90`).
pub const MENU_ITEMS_DOOR_WIND: u8 = 0x0C;
/// Incense's Yes / No (`FUN_801D8D94`).
pub const MENU_ITEMS_INCENSE: u8 = 0x0D;
/// Magic screen's spell list (`FUN_801D9110`).
pub const MENU_SPELL_LIST: u8 = 0x0F;
/// Magic's group cast (`FUN_801D9280`).
pub const MENU_SPELL_GROUP: u8 = 0x10;
/// Magic's target cast (`FUN_801D9594`).
pub const MENU_SPELL_TARGET: u8 = 0x11;
/// `_DAT_8007BB88`, the menu's selected payload.
const MENU_SELECTED: u32 = 0x8007_BB88;
/// The bag, `[id][count]` per slot.
const BAG: u32 = 0x8008_5958;
/// The present party's character ids.
const PARTY_LIST: u32 = 0x8008_4598;
/// The character records.
const CHAR_RECORDS: u32 = 0x8008_4708;
/// One character record.
const CHAR_RECORD_STRIDE: u32 = 0x414;
/// Rows on a page of the shop's buy list.
const SHOP_LIST_PAGE: usize = 7;
/// The Status row's screen (`FUN_801DA2A0`).
pub const MENU_STATUS: u8 = 0x15;
/// The sub-screen's step counter `DAT_801E46AC`.
const MENU_STEP: u32 = 0x801E_46AC;
/// `DAT_801E46C0`, the menu's second cursor word.
const MENU_CURSOR_A: u32 = 0x801E_46C0;
/// `DAT_801E46C4`, the menu's party cursor word.
const MENU_CURSOR_B: u32 = 0x801E_46C4;
/// `_DAT_8007B450`, the entry context a script-opened menu screen reads.
const SHOP_ENTRY_CONTEXT: u32 = 0x8007_B450;

/// The root list's own sub-screen id: the pause menu with no row open.
pub const MENU_ROOT: u8 = 0x01;

/// The casino prize counter's sub-screen id, script-entered through op `49 07`.
pub const MENU_PRIZE_EXCHANGE: u8 = 0x20;

/// Prefix of the reason a menu-class state carries when it is not a
/// pause-menu screen the seed can drive to.
pub const MENU_NOT_SEEDABLE: &str = "menu not seedable: ";

/// The two staging descriptors the composer `FUN_801DAB90` writes: the
/// follow ease's (`FUN_801DB510`) and op `0x45` APPLY's.
pub(super) const CAMERA_STAGINGS: [u32; 2] = [0x801F_3580, 0x801C_6EA8];

/// Whether retail's camera has composed from `block` since it was loaded:
/// a staging descriptor carries the block's `H` (`+0x26`, copied in every
/// mode). A loader that ran after the last compose - a walk-on band the
/// player arrived on and has not moved from (`kor5_field_card_boot`
/// stands on `P2[0]`'s tile) - leaves the live camera on the previous
/// block, which the seat's tile re-query reproduces.
pub(super) fn camera_block_composed(
    ram: &[u8],
    block: &legaia_engine_field::camera_zone::CameraZoneConfig,
) -> bool {
    CAMERA_STAGINGS
        .iter()
        .any(|&st| i32::from(rd16(ram, st + 0x26)) == block.h)
}

/// The 40 bytes from [`CAMERA_BLOCK`].
pub(super) fn camera_block_bytes(ram: &[u8]) -> Option<Vec<u8>> {
    let lo = (CAMERA_BLOCK & 0x1F_FFFF) as usize;
    ram.get(lo..lo + 0x28).map(<[u8]>::to_vec)
}

pub(super) fn rd16(ram: &[u8], va: u32) -> i16 {
    game_anchors::i16_at(ram, va)
}

pub(super) fn rd32(ram: &[u8], va: u32) -> i32 {
    game_anchors::u32_at(ram, va) as i32
}

#[cfg(test)]
mod cue_clut_source_tests {
    use super::retail_cue_clut_source;

    fn vram_with_row(src_x: usize, word: u16) -> Vec<u8> {
        let mut v = vec![0u8; 1024 * 512 * 2];
        for x in [src_x, 224] {
            let o = (476 * 1024 + x) * 2;
            v[o..o + 2].copy_from_slice(&word.to_le_bytes());
        }
        v
    }

    /// The effect row names the parked palette it was copied from, and a row
    /// matching none of them names nothing.
    #[test]
    fn the_effect_row_names_its_parked_source() {
        assert_eq!(
            retail_cue_clut_source(&vram_with_row(0xD0, 0xA33F)),
            Some(0xD0)
        );
        let mut none = vram_with_row(0xD0, 0xA33F);
        none[(476 * 1024 + 0xD0) * 2] = 1;
        assert_eq!(retail_cue_clut_source(&none), None);
        assert_eq!(retail_cue_clut_source(&[]), None);
    }
}

#[cfg(test)]
mod displayed_stream_model_tests {
    use super::displayed_stream_model;

    const NODE: u32 = 0x8001_0000;
    const STREAM: u32 = 0x8002_0000;

    /// A RAM with a default-variant stream of three swaps on `12`-vsync
    /// waits (`koin3`'s video-wall shape), the node parked `pc` into it with
    /// wait cursor `cursor`.
    fn ram(pc: u16, cursor: u8) -> Vec<u8> {
        let mut r = vec![0u8; 0x20_0000];
        let code: &[u8] = &[
            0xFF, 0xFF, 0x13, 0x00, // default variant
            0x0E, 0x14, 0x00, 0x05, 0x0C, // 4
            0x0E, 0x16, 0x00, 0x05, 0x0C, // 9
            0x0E, 0x1C, 0x00, 0x05, 0x0C, // 14
            0x01,
        ];
        let s = (STREAM & 0x1F_FFFF) as usize;
        r[s..s + code.len()].copy_from_slice(code);
        let n = (NODE & 0x1F_FFFF) as usize;
        r[n + 0x80..n + 0x84].copy_from_slice(&STREAM.to_le_bytes());
        r[n + 0x84..n + 0x86].copy_from_slice(&pc.to_le_bytes());
        r[n + 0x8B] = cursor;
        r
    }

    /// A swap one or two ticks old is newer than the frame on screen, which
    /// still shows the swap before it (the last one, across the restart, for
    /// the first); an older swap, or a cursor parked on a swap op, leaves the
    /// RAM's model.
    #[test]
    fn a_swap_inside_the_display_lag_shows_the_one_before() {
        let steps = [3u8; 16];
        assert_eq!(
            displayed_stream_model(&ram(12, 6), NODE, 0x16, &steps),
            Some(0x14)
        );
        assert_eq!(
            displayed_stream_model(&ram(12, 3), NODE, 0x16, &steps),
            Some(0x14)
        );
        assert_eq!(
            displayed_stream_model(&ram(7, 3), NODE, 0x14, &steps),
            Some(0x1C)
        );
        assert_eq!(
            displayed_stream_model(&ram(12, 9), NODE, 0x16, &steps),
            None
        );
        assert_eq!(displayed_stream_model(&ram(9, 0), NODE, 0x14, &steps), None);
        // A model the cursor's swap did not set is left alone.
        assert_eq!(
            displayed_stream_model(&ram(12, 6), NODE, 0x1C, &steps),
            None
        );
    }
}

#[cfg(test)]
mod object_tilt_tests {
    use super::retail_object_tilts;

    const NODE: u32 = 0x8001_0000;

    fn put(r: &mut [u8], va: u32, bytes: &[u8]) {
        let o = (va & 0x1F_FFFF) as usize;
        r[o..o + bytes.len()].copy_from_slice(bytes);
    }

    /// One field placement (flat `11`) at roll `roll`, under a frame step of
    /// `3`, with a roll ramp `-20 -> 0` over `60` holding `left` when
    /// `Some` (`juui1_vortex_tunnel`'s Gala, `54` left).
    fn ram(roll: i16, left: Option<i32>) -> Vec<u8> {
        let mut r = vec![0u8; 0x20_0000];
        put(&mut r, 0x8007_B8F0, &3u32.to_le_bytes());
        put(&mut r, 0x8007_C34C, &NODE.to_le_bytes());
        put(&mut r, NODE + 0x0C, &0x8003_BC08u32.to_le_bytes());
        put(&mut r, NODE + 0x50, &11u16.to_le_bytes());
        put(&mut r, NODE + 0x28, &roll.to_le_bytes());
        if let Some(left) = left {
            let s = 0x801C_66A0 + 3 * 0x20;
            put(&mut r, s, &NODE.to_le_bytes());
            put(&mut r, s + 4, &(NODE + 0x28).to_le_bytes());
            put(&mut r, s + 8, &(-20i32).to_le_bytes());
            put(&mut r, s + 0x10, &60i32.to_le_bytes());
            put(&mut r, s + 0x14, &left.to_le_bytes());
            put(&mut r, s + 0x18, &2u16.to_le_bytes());
            put(&mut r, s + 0x1E, &1u16.to_le_bytes());
        }
        r
    }

    /// A ramped word is taken back two passes on the slot's own lerp, to the
    /// install's start at most; a word no slot drives is the RAM's.
    #[test]
    fn a_ramped_angle_draws_the_displayed_frames_value() {
        assert_eq!(retail_object_tilts(&ram(-18, Some(54))), vec![(11, 0, -20)]);
        assert_eq!(retail_object_tilts(&ram(-2, Some(6))), vec![(11, 0, -4)]);
        assert_eq!(retail_object_tilts(&ram(-19, Some(57))), vec![(11, 0, -20)]);
        assert_eq!(retail_object_tilts(&ram(-7, None)), vec![(11, 0, -7)]);
    }

    /// Slot `slot` of the ramp pool: `[dest, start, end, total, left, busy]`.
    fn slot(r: &mut [u8], slot: u32, dest: u32, words: [i32; 4], busy: u16) {
        let s = 0x801C_66A0 + slot * 0x20;
        put(r, s + 4, &dest.to_le_bytes());
        for (k, w) in words.iter().enumerate() {
            put(r, s + 8 + 4 * k as u32, &w.to_le_bytes());
        }
        put(r, s + 0x18, &2u16.to_le_bytes());
        put(r, s + 0x1E, &busy.to_le_bytes());
    }

    /// A stream's roll tween that ended inside the lag is dated by the wait
    /// behind it (`juui1_vortex_noa_close`: `90 -> 60` over `30`, `33` vsyncs
    /// of wait spent, the displayed pass on `66`); one over by the displayed
    /// pass leaves the RAM's word.
    #[test]
    fn a_tween_that_ended_inside_the_lag_draws_its_last_steps() {
        let stream = 0x8002_0000u32;
        let at = |spent: u8| {
            let mut r = ram(60, None);
            put(&mut r, NODE + 0x80, &stream.to_le_bytes());
            put(&mut r, NODE + 0x84, &5u16.to_le_bytes());
            put(&mut r, NODE + 0x8B, &[spent]);
            put(&mut r, stream, &[0x16, 60, 0, 30, 0, 0x05]);
            slot(&mut r, 9, NODE + 0x28, [90, 60, 30, 0], 0);
            retail_object_tilts(&r)
        };
        assert_eq!(at(33), vec![(11, 0, 66)]);
        assert_eq!(at(39), vec![(11, 0, 60)]);
    }

    /// A look angle whose ramp was installed over a running one inside the lag
    /// draws the older ramp (`koin3_disco_king_talk_open`: `0 -> 300` over
    /// `14`, cut at `258` by `258 -> 0` over `12`).
    #[test]
    fn a_look_ramp_cut_into_another_draws_the_older_one() {
        let list = 0x8003_0000u32;
        let mut r = ram(0, None);
        put(&mut r, NODE + 0x44, &list.to_le_bytes());
        put(&mut r, NODE + 0x4C, &0x8004_0000u32.to_le_bytes());
        put(&mut r, list, &4u32.to_le_bytes());
        put(&mut r, list + 0x9A, &2i16.to_le_bytes());
        put(&mut r, list + 0x94, &193i16.to_le_bytes());
        assert_eq!(super::retail_looks(&r), vec![(11, 2, [193, 0, 0])]);
        slot(&mut r, 9, list + 0x94, [258, 0, 12, 9], 1);
        slot(&mut r, 10, list + 0x94, [0, 300, 14, 2], 0);
        assert_eq!(super::retail_looks(&r), vec![(11, 2, [193, 0, 0])]);
        // Without the older slot the install's start is as far back as it goes.
        slot(&mut r, 10, 0, [0; 4], 0);
        assert_eq!(super::retail_looks(&r), vec![(11, 2, [258, 0, 0])]);
        // A turn that has run out does not date itself.
        slot(&mut r, 9, list + 0x94, [0, 193, 40, 0], 0);
        assert!(super::retail_looks(&r).is_empty());
        // No object named: no look.
        put(&mut r, list + 0x9A, &(-1i16).to_le_bytes());
        assert!(super::retail_looks(&r).is_empty());
    }

    /// The pacer's two step bytes name the pass the RAM is inside: equal, the
    /// next step's; apart, saved inside the wait, the older one's.
    #[test]
    fn the_fog_passes_run_on_the_pacers_bytes() {
        let r = ram(0, None);
        let steps = |b| super::fog_pass_steps(&r, b);
        assert_eq!(steps(None), [3, 3, 3]);
        assert_eq!(steps(Some((4, 4))), [4, 3, 3]);
        assert_eq!(steps(Some((3, 2))), [3, 3, 3]);
    }

    /// A pulsing stream's fade back down, installed on the state's own pass:
    /// two passes of `2` back the climb before it stood at `256`.
    #[test]
    fn a_fade_installed_inside_the_lag_reads_the_one_before_it() {
        use super::{RAMP_POOL, STREAM_BODY, stream_fade_before};
        const NODE: u32 = 0x8008_077C;
        const STREAM: u32 = 0x8013_9382;
        let slot = RAMP_POOL + 3 * 0x20;
        let mut r = vec![0u8; 0x20_0000];
        let mut put = |va: u32, b: &[u8]| {
            let at = (va & 0x1F_FFFF) as usize;
            r[at..at + b.len()].copy_from_slice(b);
        };
        put(NODE + 0x80, &STREAM.to_le_bytes());
        put(
            STREAM + STREAM_BODY,
            &[
                0x0C, 0, 0, 0, 0, 0, 6, 0, 5, 6, 0x0C, 0, 0, 0, 0, 3, 6, 0, 5, 6, 1, 4,
            ],
        );
        for (o, v) in [(4, NODE + 0x78), (8, 768), (0xC, 0), (0x10, 6), (0x14, 6)] {
            put(slot + o, &u32::to_le_bytes(v));
        }
        assert_eq!(stream_fade_before(&r, NODE, slot, 4), Some(256));
        // Past the install the slot's own lerp holds.
        r[((slot + 0x14) & 0x1F_FFFF) as usize] = 2;
        assert_eq!(stream_fade_before(&r, NODE, slot, 4), None);
    }

    /// A live word short of the records up is a walk under way, and only once
    /// the table holds a sheet.
    #[test]
    fn a_fog_walk_under_way_names_its_cursor() {
        let pool = 0x8010_0000u32;
        let mut r = ram(0, None);
        put(&mut r, super::FOG_POOL_PTR, &pool.to_le_bytes());
        put(&mut r, pool, &0xFFFFu16.to_le_bytes());
        for slot in 0..3u32 {
            put(&mut r, pool + 0xA4 + slot * 0x18, &1000u16.to_le_bytes());
            put(&mut r, pool + 0xA6 + slot * 0x18, &4u16.to_le_bytes());
            put(&mut r, pool + 0xA8 + slot * 0x18, &[slot as u8, 1]);
        }
        let up = super::retail_fog_live(&r).len();
        assert_eq!(up, 3);
        put(&mut r, 0x8007_BCA8, &3u16.to_le_bytes());
        assert_eq!(super::fog_walk_cursor(&r, 5), None);
        put(&mut r, 0x8007_BCA8, &1u16.to_le_bytes());
        assert_eq!(super::fog_walk_cursor(&r, 0), None);
        assert!(super::fog_walk_cursor(&r, 5).is_some_and(|c| c < up));
    }
}

#[cfg(test)]
mod displayed_ramp_heading_tests {
    use super::{displayed_ramp_heading, displayed_wander_heading};

    const NODE: u32 = 0x8001_0000;
    const STREAM: u32 = 0x8002_0000;

    /// A RAM with `conc3`'s Mist-ring stream (`04 04 0C` / `04 00 0C`, loop),
    /// the node on the leg at `pc` with ramp cursor `cursor` and `+0x26`
    /// `heading`.
    fn ram(pc: u16, cursor: u8, heading: u16) -> Vec<u8> {
        let mut r = vec![0u8; 0x20_0000];
        let code: &[u8] = &[
            0xFF, 0xFF, 0x0B, 0x00, // default variant
            0x04, 0x04, 0x0C, // 4: toward 0x800
            0x04, 0x00, 0x0C, // 7: toward 0
            0x01,
        ];
        let s = (STREAM & 0x1F_FFFF) as usize;
        r[s..s + code.len()].copy_from_slice(code);
        let n = (NODE & 0x1F_FFFF) as usize;
        r[n + 0x10..n + 0x14].copy_from_slice(&0x80u32.to_le_bytes());
        r[n + 0x26..n + 0x28].copy_from_slice(&heading.to_le_bytes());
        r[n + 0x80..n + 0x84].copy_from_slice(&STREAM.to_le_bytes());
        r[n + 0x84..n + 0x86].copy_from_slice(&pc.to_le_bytes());
        r[n + 0x8B] = cursor;
        r
    }

    /// `izumi_hunters_field`'s hunter: a wander (`18 15 0E 97 91`, pace `3`)
    /// turning on `0` from below stood two steps back on `3712`. Turning the
    /// other way, past the last cardinal, or off the turn phase keeps the
    /// rule or the RAM's word.
    #[test]
    fn the_displayed_pass_takes_a_wanders_turn_back() {
        let wander = |heading: u16, dir: u8, phase: u8| {
            let mut r = ram(4, 1, heading);
            let s = (STREAM & 0x1F_FFFF) as usize;
            r[s + 4..s + 10].copy_from_slice(&[0x18, 0x15, 0x0E, 0x97, 0x91, 0x01]);
            let n = (NODE & 0x1F_FFFF) as usize;
            r[n + 0x50] = 11;
            r[n + 0x86..n + 0x88].copy_from_slice(&(u16::from(dir) << 11 | 0xFFF).to_le_bytes());
            r[0x1C_6470 + 11 * 4 + 2] = phase;
            displayed_wander_heading(&r, NODE, 2)
        };
        assert_eq!(wander(3968, 0, 1), Some(3712));
        assert_eq!(wander(1408, 2, 1), Some(1664));
        assert_eq!(wander(3200, 0, 1), None);
        assert_eq!(wander(3968, 0, 3), None);
    }

    /// `conc3_ceremony_mist_monsters_displayed`'s ring: four steps from
    /// `0x800` toward `0` hold `2728`, and two passes back it stood on
    /// `2388`. A leg one step old was two passes back on the leg before it,
    /// a step short of that leg's end; a `+0x26` the leg cannot reach, or a
    /// PC off a ramp, keeps the RAM's word.
    #[test]
    fn the_displayed_pass_replays_the_leg_from_its_start() {
        assert_eq!(
            displayed_ramp_heading(&ram(7, 4, 2728), NODE, 2),
            Some(2388)
        );
        assert_eq!(
            displayed_ramp_heading(&ram(7, 4, 2728), NODE, 0),
            Some(2728)
        );
        assert_eq!(
            displayed_ramp_heading(&ram(7, 1, 2218), NODE, 2),
            Some(1877)
        );
        assert_eq!(displayed_ramp_heading(&ram(7, 4, 2729), NODE, 2), None);
        assert_eq!(displayed_ramp_heading(&ram(10, 4, 2728), NODE, 2), None);
    }
}

#[cfg(test)]
mod map_pointer_tests {
    use super::*;

    /// The display's pointer is read off its own word, its yaw taken back a
    /// turn step per vsync of lag; a halted or absent node seats nothing.
    #[test]
    fn the_pointer_is_read_off_the_displays_own_word() {
        const NODE: u32 = 0x8008_1A0C;
        let mut ram = vec![0u8; 0x20_0000];
        let mut put = |a: u32, b: &[u8]| {
            let o = (a & 0x1F_FFFF) as usize;
            ram[o..o + b.len()].copy_from_slice(b);
        };
        put(MAP_POINTER_NODE, &NODE.to_le_bytes());
        put(NODE + 0x0C, &PART_TICK.to_le_bytes());
        put(NODE + 0x5A, &1i16.to_le_bytes());
        put(NODE + 0x26, &6528i16.to_le_bytes());
        put(NODE + 0x82, &256i16.to_le_bytes());
        let seats = retail_map_pointer(&ram, 0);
        assert_eq!(seats.len(), 1);
        assert_eq!(seats[0].rot, [0, 6528, 0]);
        assert!(retail_map_pointer(&ram, 4)[0].rot[1] < 6528);
        ram[(NODE as usize & 0x1F_FFFF) + 0x10] = 8;
        assert!(retail_map_pointer(&ram, 0).is_empty());
        assert!(retail_map_pointer(&vec![0u8; 0x20_0000], 0).is_empty());
    }
}
