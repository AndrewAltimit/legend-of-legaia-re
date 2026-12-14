//! Retail's frame-step word and display lag at the capture instant.

use super::*;

/// Retail's per-frame duration history (`0x80084098`, sixteen halfwords in
/// hsync units, `gp = 0x8007B318`): the frame driver at `0x80017098` stores
/// each frame's duration there (clamped to `0x2BC`) and derives the frame
/// step from the largest of the sixteen.
pub(super) const FRAME_HISTORY: u32 = 0x8008_4098;
/// A forced frame step (`gp+0x5D8`); non-zero skips the history.
pub(super) const FORCED_STEP: u32 = 0x8007_B8F0;
/// The frame-rate mode word (`gp+0x4CE`); only mode `0x10` steps adaptively,
/// every other mode stores step `1`.
pub(super) const STEP_MODE: u32 = 0x8007_B7E6;
/// The step floor (`0x8007B9D8`, read at `0x80017178`).
pub(super) const STEP_FLOOR: u32 = 0x8007_B9D8;

/// The adaptive frame step `*(0x1F800393)` - vsyncs per game frame - rebuilt
/// from main RAM, since the scratchpad byte itself is not in a main-RAM
/// image. The thresholds are the frame driver's (`0x80017108..0x80017198`):
/// under `0xF1` hsyncs step `1`, under `0x1FF` step `2`, under `0x2D1` step
/// `3`, else `4`, then raised to the floor.
///
/// The newest history entry reading the clamp `0x2BC` is a step-`4` pass
/// whatever the rest of the history says: the history stores a duration of
/// `0x2D0` hsyncs or more as `0x2BC` (`li s0,0x2bc` at `0x800170A8`), while
/// the step is taken off the **raw** duration where it reaches `0x2D0`
/// (`slti v0,a2,0x2d0` / `move s0,a2` at `0x800170F8..0x80017104`). A
/// history of clamps alone reads `0x2BC` at most, under the `0x2D1` rung,
/// and so read `3` for a scene that runs at `4` throughout
/// (`credits_edstati3_fullscreen_pcsx`, `map01_tree_revival_cutscene`: every
/// entry the clamp, scratchpad step bytes `4` / `4`). Of the library states
/// whose newest entry is the clamp, all but one hold step byte `4`; the
/// other (`field_walled_collision_pin`) is a raw `700` or `0x2D0`, which the
/// RAM cannot tell apart from a long frame.
///
/// A battle state (game mode `0x14` / `0x15`) keeps the history's longest
/// entry: its display lag is confirmed against the older ordering table's
/// floor or the pacer's step bytes ([`display_pass_steps`]). Taken off the
/// newest entry here instead, it parts `nivora_duel_pre_megaton_press`
/// (`1.000` to `0.958`) without moving a single pass step: that capture's
/// passes are step `4` either way, but the camera walk-back takes the case-6
/// shot divisor `0xC` only for steps that differ from this rung
/// (`ram_read`'s `confirmed`), and with the rung at `4` the walk fell back on
/// the largest increment's own estimate. Its yaw increment `2` with `5` to
/// go admits divisors `7..=12` at step `4`; the estimate reads `7` and walks
/// the yaw back `28` where retail's frame stands `16` back (`2258` against
/// `2270`).
pub fn frame_step(ram: &[u8]) -> u8 {
    let forced = game_anchors::u32_at(ram, FORCED_STEP);
    if forced != 0 {
        return forced as u8;
    }
    if game_anchors::i16_at(ram, STEP_MODE) != 0x10 {
        return 1;
    }
    let longest = (0..16)
        .map(|i| game_anchors::i16_at(ram, FRAME_HISTORY + i * 2))
        .max()
        .unwrap_or(0);
    let cursor = game_anchors::u32_at(ram, FRAME_HISTORY_CURSOR);
    let newest = game_anchors::i16_at(ram, FRAME_HISTORY + (cursor.wrapping_sub(1) & 0xF) * 2);
    let battle = matches!(game_anchors::game_mode(ram), 0x14 | 0x15);
    let step = if (newest == FRAME_HISTORY_CLAMP && !battle) || longest >= 0x2D1 {
        4
    } else if longest < 0xF1 {
        1
    } else if longest < 0x1FF {
        2
    } else {
        3
    };
    let floor = game_anchors::u32_at(ram, STEP_FLOOR).min(4) as u8;
    step.max(floor)
}

/// The frame driver's write cursor into [`FRAME_HISTORY`] (`gp+0x440`): the
/// pass stores its duration at `cursor & 0xF` and leaves `cursor + 1`
/// (`0x80017044..0x800170CC`), so the newest entry sits one below it.
pub(super) const FRAME_HISTORY_CURSOR: u32 = 0x8007_B758;
/// The clamp the history stores a long frame as (`li s0,0x2bc` at
/// `0x800170A8`, for a duration of `0x2D0` or more).
const FRAME_HISTORY_CLAMP: i16 = 0x2BC;

/// The frame steps of the capture's last two passes: `[0]` the pass the RAM
/// holds (the table being built), `[1]` the one before it (the older table).
///
/// [`frame_step`] reads the step off the history's largest entry, which is
/// the rule for every frame but a long one: the history stores a duration of
/// `0x2D0` hsyncs or more as `0x2BC`, while the step is taken off the
/// **raw** duration (`slti v0,a2,0x2d0` / `move s0,a2` at
/// `0x800170F8..0x80017104`), which lands past `0x2D1` on step `4`. So an
/// entry reading the clamp is a step-`4` pass whatever the rest of the
/// history says. The pass before reads its own entry the same way, against
/// the history less the newest entry (the one it overwrote is gone).
/// `delilas_gi_spirit_artifact`'s history reads `0x2CF` at most, so
/// [`frame_step`] says `3`; its newest entry is the clamp, and the older
/// ordering table's ground grid stands one step-`4` pass behind the RAM's
/// camera, not one step-`3` pass.
pub fn pass_steps(ram: &[u8]) -> [u8; 2] {
    let steps = recent_pass_steps(ram);
    [steps[0], steps[1]]
}

/// The steps of the capture's last sixteen passes, newest first, each read
/// the way [`pass_steps`] reads the newest two: off the history entries
/// older than the pass. An older pass sees fewer entries (the ones before
/// them are overwritten), so the tail of the list is a floor on the step
/// retail ran there, not the step itself.
pub fn recent_pass_steps(ram: &[u8]) -> [u8; 16] {
    let forced = game_anchors::u32_at(ram, FORCED_STEP);
    if forced != 0 {
        return [forced as u8; 16];
    }
    if game_anchors::i16_at(ram, STEP_MODE) != 0x10 {
        return [1; 16];
    }
    let cursor = game_anchors::u32_at(ram, FRAME_HISTORY_CURSOR);
    let entry = |back: u32| {
        game_anchors::i16_at(ram, FRAME_HISTORY + (cursor.wrapping_sub(back) & 0xF) * 2)
    };
    let floor = game_anchors::u32_at(ram, STEP_FLOOR).min(4) as u8;
    let step_for = |back: u32| {
        let longest = (0..16u32)
            .filter(|&k| k >= back)
            .map(|k| entry(k + 1))
            .max()
            .unwrap_or(0);
        let step = if entry(back + 1) == FRAME_HISTORY_CLAMP {
            4
        } else if longest < 0xF1 {
            1
        } else if longest < 0x1FF {
            2
        } else if longest < 0x2D1 {
            3
        } else {
            4
        };
        step.max(floor)
    };
    std::array::from_fn(|back| step_for(back as u32))
}

/// The frame-cost ring the capture holds: [`FRAME_HISTORY`]'s sixteen entries
/// and the write cursor [`FRAME_HISTORY_CURSOR`], for a replay that stands the
/// engine's `FrameCostRing` where retail's stood. `None` where the history
/// does not set the step (a forced step, a mode other than `0x10`).
pub fn frame_cost_ring(ram: &[u8]) -> Option<([u16; 16], u8)> {
    if game_anchors::u32_at(ram, FORCED_STEP) != 0 || game_anchors::i16_at(ram, STEP_MODE) != 0x10 {
        return None;
    }
    let entries = std::array::from_fn(|i| {
        game_anchors::i16_at(ram, FRAME_HISTORY + i as u32 * 2).max(0) as u16
    });
    let cursor = (game_anchors::u32_at(ram, FRAME_HISTORY_CURSOR) & 0xF) as u8;
    Some((entries, cursor))
}

/// The vsyncs the summon band's sustain word opens on (`0x34` arms it).
const SUMMON_BAND_VSYNCS: i32 = 0x78;

/// The steps a summon band's passes have run at since the band opened, off the
/// ring `entries` (oldest first) and the band's word `ctx[+0x6D8]`, oldest
/// first. `None` when the ring does not reach back to the opening.
///
/// An entry is the duration of a pass that has ended, and the next pass steps
/// by the largest of the sixteen, or by the raw duration behind a clamped one
/// ([`pass_steps`]). The pass that arms the word drains nothing of it and each
/// later one drains its step, so the opening pass is the one whose followers'
/// steps sum to what the word has lost. Every library state in the band whose
/// ring holds the opening has such a pass, to the vsync: `zenoir` (`23`),
/// `nova` (`25`) and `mushura_summon_mid_cast` (`22`) behind a drive's hold,
/// `gilium` (`7`) and `barra` (`10`) without one.
pub fn summon_band_steps(entries: &[i16; 16], word: i16) -> Option<Vec<u8>> {
    let spent = SUMMON_BAND_VSYNCS - i32::from(word);
    if word <= 0 || spent <= 0 {
        return None;
    }
    let step = |pass: usize| -> u8 {
        if entries[pass - 1] == FRAME_HISTORY_CLAMP {
            return 4;
        }
        match entries[..pass].iter().copied().max().unwrap_or(0) {
            ..0xF1 => 1,
            0xF1..0x1FF => 2,
            0x1FF..0x2D1 => 3,
            _ => 4,
        }
    };
    (1..15).rev().find_map(|open| {
        let steps: Vec<u8> = (open + 1..16).map(step).collect();
        (steps.iter().map(|&s| i32::from(s)).sum::<i32>() == spent).then_some(steps)
    })
}

#[cfg(test)]
mod band_step_tests {
    use super::summon_band_steps;

    #[test]
    fn the_ring_and_the_word_name_the_bands_passes() {
        // Two passes ahead of the hold's, the hold's own, the raw step once,
        // then the clamp's.
        let zenoir = [
            88, 90, 89, 89, 88, 85, 148, 267, 264, 246, 700, 242, 241, 238, 237, 268,
        ];
        assert_eq!(
            summon_band_steps(&zenoir, 97),
            Some(vec![1, 2, 2, 2, 4, 3, 3, 3, 3])
        );
        let mushura = [
            96, 96, 96, 93, 92, 92, 94, 154, 242, 700, 270, 270, 273, 270, 269, 270,
        ];
        assert_eq!(
            summon_band_steps(&mushura, 98),
            Some(vec![1, 2, 4, 3, 3, 3, 3, 3])
        );
        let gilium = [
            92, 99, 92, 99, 92, 93, 93, 93, 92, 92, 94, 160, 248, 230, 229, 229,
        ];
        assert_eq!(summon_band_steps(&gilium, 113), Some(vec![1, 2, 2, 2]));
        // A ring the band has outrun names no opening.
        let slippery = [
            700, 236, 238, 238, 239, 238, 239, 240, 239, 239, 239, 240, 239, 261, 239, 239,
        ];
        assert_eq!(summon_band_steps(&slippery, 72), None);
    }
}

/// How many of the capture's newest passes ran at the newest pass's step
/// ([`recent_pass_steps`]): `(step, passes)`, `passes == 16` for a history
/// that never left it.
pub fn newest_step_run(ram: &[u8]) -> (u8, usize) {
    let steps = recent_pass_steps(ram);
    let n = steps.iter().take_while(|&&s| s == steps[0]).count();
    (steps[0], n)
}

/// [`newest_step_run`] over the passes that ran: the run the replay up to
/// the capture walked, for [`RetailBattle::replay_keeps_default_step`].
/// A capture saved inside the frame's `VSync` wait holds the newest entry
/// for the pass to come: the driver has stored it and read its step into
/// `0x1F800393`, and copies that to `0x1F800392` only after the wait
/// (`0x80017170..0x800171D8`). Step bytes that disagree, the newer naming
/// the newest entry's step, therefore say the newest entry ran no pass yet,
/// and the run is counted from the entry before it; the pass to come counts
/// as one of the run's, so a history that never left the step still reads
/// `16`. `battle_ropeway_party_gala_flying_knee_late` holds a clamp
/// `0x2BC` (a step-`4` duration, `0x800170A8`) as its newest entry under
/// bytes `3` / `4`, with fifteen step-`3` entries before it: its passes ran
/// on `3`, as the cursor rings' `24` a pass say.
pub fn ran_step_run(ram: &[u8]) -> (u8, usize) {
    let steps = recent_pass_steps(ram);
    let pass_to_come = CAPTURE_STEP_BYTES
        .with(|c| c.get())
        .is_some_and(|(wait, next)| wait != next && next == steps[0])
        && std::env::var_os("LEGAIA_DIAG_S17_NO_PASS_TO_COME").is_none();
    if pass_to_come {
        let n = steps[1..].iter().take_while(|&&s| s == steps[1]).count();
        return (steps[1], n + 1);
    }
    newest_step_run(ram)
}

/// How many passes the displayed frame lags the RAM a capture holds: the
/// double buffer's two ([`display_lag_vsyncs`]).
pub const DISPLAY_LAG_PASSES: u16 = 2;

/// The steps of the two passes the displayed frame lags by, newest first:
/// [`pass_steps`] where they differ from [`frame_step`] and the older
/// ordering table's battle floor confirms the newest
/// (`camera_pool::older_table_step`), `frame_step` for both otherwise.
///
/// The history alone cannot settle a clamped entry: `0x2BC` is also a raw
/// duration of exactly `700` hsyncs, stored unclamped and stepped `3`. The
/// floor can, wherever the camera moved on the newest pass, and so can the
/// pacer's step bytes where the state holds the scratchpad
/// ([`with_step_bytes`]): the frame driver stores the step it read off the
/// newest entry in `0x1F800393` and copies it to `0x1F800392` after the
/// frame's `VSync` (`0x80017170..0x800171D8`), so both bytes reading the step
/// the clamp names say the newest entry was a long frame, not a raw `700`.
/// Bytes that disagree name a capture saved inside that `VSync` wait, whose
/// newest entry is the pass to come; they confirm nothing.
///
/// The floor is the weaker witness on such a history: on the library's
/// clamped battle states whose bytes read `4` / `4` it reads `1`, `2` or `3`
/// as often as `4`. `battle_jou_party_vahn_chain_late` (two clamps, bytes
/// `4` / `4`) walks its camera back two step-`4` passes this way, yaw `3203`
/// where the history's rung put `3198` (`image` `.944` to `.957`).
pub fn display_pass_steps(ram: &[u8]) -> [u8; 2] {
    let fs = frame_step(ram);
    let steps = pass_steps(ram);
    if steps == [fs; 2] {
        return steps;
    }
    // Bytes that disagree name a capture saved inside the `VSync` wait: the
    // newest entry is the pass to come (`0x1F800393`), and the pass the RAM
    // holds ran the step the wait byte `0x1F800392` still reads. Where the
    // history less that entry agrees, the two passes on screen are its two
    // newest (`battle_map01_lippian_kiss_of_death_mid_cast`: bytes `2` / `4`
    // over a clamped newest entry, and the state's record 0 ground grid
    // stands one step-`2` pass of the module shot behind the RAM's pose).
    // The wait byte is the step the RAM's pass ran whatever the floor fits:
    // the walker reads `0x1F800393` and the copy to `0x1F800392` waits for
    // the `VSync` (`battle_uru2_nurga_heal_mid_cast`: bytes `2` / `4`, a floor
    // that fits `4`, and walker tasks two vsyncs apart).
    if let Some((wait, next)) = CAPTURE_STEP_BYTES.with(|c| c.get())
        && wait != next
    {
        let recent = recent_pass_steps(ram);
        if recent[1] == wait {
            return [recent[1], recent[2]];
        }
    }
    let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
    if in_ram(ctx) && older_table_step(ram, ctx) == Some(steps[0]) {
        return steps;
    }
    if step_bytes_confirm(steps[0]) {
        return steps;
    }
    [fs; 2]
}

thread_local! {
    /// The capture's step bytes `(0x1F800392, 0x1F800393)` while its battle
    /// observables are read ([`with_step_bytes`]).
    static CAPTURE_STEP_BYTES: std::cell::Cell<Option<(u8, u8)>> =
        const { std::cell::Cell::new(None) };
}

/// Read a capture's observables with its pacer step bytes
/// `(0x1F800392, 0x1F800393)` in scope, for [`display_pass_steps`]. The
/// scratchpad is not part of a main-RAM image, so the readers that take only
/// the RAM see the bytes this way; outside the scope (a bare RAM image, a
/// unit test) they read as absent and the history's own rules stand.
pub fn with_step_bytes<R>(bytes: Option<(u8, u8)>, read: impl FnOnce() -> R) -> R {
    let before = CAPTURE_STEP_BYTES.with(|c| c.replace(bytes));
    let out = read();
    CAPTURE_STEP_BYTES.with(|c| c.set(before));
    out
}

/// The step a clamped battle history's passes ran at where the pacer's step
/// bytes vouch for it: both bytes equal and the newest entry the clamp
/// `0x2BC` ([`display_pass_steps`]'s reading of the bytes). `None` off the
/// battle half, without the bytes, or where they do not settle the clamp.
pub fn byte_confirmed_step(ram: &[u8]) -> Option<u8> {
    if !matches!(game_anchors::game_mode(ram), 0x14 | 0x15) {
        return None;
    }
    let cursor = game_anchors::u32_at(ram, FRAME_HISTORY_CURSOR);
    let newest = game_anchors::i16_at(ram, FRAME_HISTORY + (cursor.wrapping_sub(1) & 0xF) * 2);
    let (wait, next) = CAPTURE_STEP_BYTES.with(|c| c.get())?;
    (newest == FRAME_HISTORY_CLAMP && wait == next && (1..=4).contains(&next)).then_some(next)
}

/// The vsyncs a battle capture's displayed frame is retaken behind its gate
/// (`RetailBattle::display_lag`: the retake, the displayed phase gate, the
/// dimmed ambient base). A monster's action (acting seat `ctx[+0x13] >= 3`)
/// takes two passes of the step the bytes confirm ([`byte_confirmed_step`]);
/// everything else keeps two of the history's rung ([`display_lag_vsyncs`]).
///
/// The split is measured, not derived. On the clamped battle states under
/// bytes `4` / `4`, eight vsyncs land the monster casts
/// (`battle_noaru_songi_genocidal_cannon_mid_cast` `.973` to `1.000`,
/// `battle_jou_aluru_v3_aluru_cannon_mid_cast` `.938` to `.950`, its ambient
/// base `112` to `128`), and the same eight drop the party chain
/// `battle_jou_party_vahn_chain_late` (`.957` to `.939`), whose film ran its
/// two displayed passes `4, 3`, seven vsyncs: neither two-pass product fits
/// it. The party's hit-spark and clut walk-backs (`retail_action_fx_parts`)
/// keep the history's lag too (`battle_jou_cort_181_strike` `.963` to `.961`
/// on the bytes).
pub fn retake_lag_vsyncs(ram: &[u8], ctx: u32) -> u16 {
    match byte_confirmed_step(ram) {
        Some(step) if game_anchors::u8_at(ram, ctx + 0x13) >= 3 => {
            DISPLAY_LAG_PASSES * u16::from(step)
        }
        _ => display_lag_vsyncs(ram),
    }
}

/// Whether the capture's step bytes agree with each other and read `step`.
fn step_bytes_confirm(step: u8) -> bool {
    CAPTURE_STEP_BYTES
        .with(|c| c.get())
        .is_some_and(|(wait, next)| wait == next && next == step)
}

/// The steps of the two passes a magic-band `0x2B` capture's display lags,
/// where the close-up accumulator `ctx[+0x87C]` reads the history one entry
/// older than [`recent_pass_steps`] does. Each `0x2B` pass adds `8 * step`
/// of its own step (`0x801D5900..0x801D5914`), so the passes since the clip
/// commit sum to the accumulator. When they sum to it only on the entries
/// past the newest, the newest names the step of the pass to come, and the
/// passes on screen ran on the older ones: `battle_garmel_songi_hyper_wave_mid_cast`
/// holds `48` over steps `3, 2, 2, 2` (newest first), three step-`2` passes,
/// and its frame fits the RAM's table walked back two step-`2` passes (yaw
/// `3971`, TR z about `5060`) where two step-`3` passes overshoot onto the
/// shot's origin. `None` when the newest reading adds up, or neither does.
pub fn magic_band_older_steps(ram: &[u8]) -> Option<[u8; 2]> {
    let ctx = game_anchors::u32_at(ram, BATTLE_CTX);
    if !in_ram(ctx) || game_anchors::u8_at(ram, ctx + 7) != 0x2B {
        return None;
    }
    let accum = game_anchors::u32_at(ram, ctx + 0x87C);
    let steps = recent_pass_steps(ram);
    let sums_to = |from: usize| {
        let mut sum = 0u32;
        for &s in &steps[from..] {
            if sum >= accum {
                break;
            }
            sum += 8 * u32::from(s);
        }
        sum == accum
    };
    (accum > 0 && steps[0] != steps[1] && !sums_to(0) && sums_to(1)).then(|| [steps[1], steps[2]])
}

/// How far the displayed frame lags the RAM a capture holds: **two** game
/// frames. Retail double-buffers - the CPU builds frame `N` while the GPU
/// draws `N - 1` and the display scans out `N - 2` - so the VRAM display
/// area a capture's frame is cropped from shows the state two ticks before
/// the RAM's. The fade actor steps `*(0x1F800393)` vsyncs a tick
/// (`FUN_80020C14`, `lbu v0,0x393(v0)` at `0x80020C34`), so the flash
/// visible in the frame is `2 * step` vsyncs younger than the block says.
/// Measured on the summon captures: the two packet pools each hold the
/// flash's full-screen `POLY_F4` - one at the block's value (the frame
/// being built), the other one step behind - and the displayed frame is one
/// step older still. A flash-in block at `178` (packets `178` / `153`)
/// shows `123` on screen, one at `255` shows `206`, one at `102` shows
/// `49`, and a block `6` vsyncs past its delay on a step-`3` frame shows no
/// flash at all.
///
/// The two passes need not share a step, and the duration history cannot
/// name it: it stores a step-`4` pass as the clamp `0x2BC`, under the `3`
/// rung. The bodies can ([`body_ring_steps`]): in a battle the lag is the sum
/// of the two steps their cursor rings hold, and two of [`frame_step`] where
/// no ring answers. `battle_menu_rugi_barra_retail`'s history reads step `3`
/// and every body's ring `4`, `4`: on six vsyncs its heal pillars stood two
/// ahead of the screen's.
pub fn display_lag_vsyncs(ram: &[u8]) -> u16 {
    if let Some([a, b]) = body_ring_steps(ram) {
        return u16::from(a) + u16::from(b);
    }
    DISPLAY_LAG_PASSES * u16::from(frame_step(ram))
}

/// The steps of the capture's last two passes as its bodies' anim-cursor
/// rings name them, newest first: slot `k` less slot `k + 1` is one pass of
/// the clip, `(step * speed * rate) >> 1` with the entry's speed `+0x78` and
/// the body's rate `+0x21D` (`0x80047A08..`). A slot that changed record,
/// wrapped or stood still says nothing; every body that says something has
/// to say the same. `None` outside a battle or where no body plays.
pub fn body_ring_steps(ram: &[u8]) -> Option<[u8; 2]> {
    Some([body_ring_step(ram, 0)?, body_ring_step(ram, 1)?])
}

/// The step of the pass ring slot `k` was pushed on ([`body_ring_steps`]).
pub fn body_ring_step(ram: &[u8], k: u32) -> Option<u8> {
    if !matches!(game_anchors::game_mode(ram), 0x14 | 0x15) {
        return None;
    }
    let mut named: Option<u8> = None;
    for seat in 0..7u32 {
        let p = game_anchors::u32_at(ram, ACTOR_TABLE + seat * 4);
        if !in_ram(p) {
            continue;
        }
        let entry = game_anchors::u32_at(ram, p + 0x234 + k * 4);
        if !in_ram(entry) || entry != game_anchors::u32_at(ram, p + 0x238 + k * 4) {
            continue;
        }
        let cursor = |s: u32| i32::from(game_anchors::u16_at(ram, p + 0x17A + s * 2));
        let moved = cursor(k) - cursor(k + 1);
        let pace = i32::from(game_anchors::u8_at(ram, entry + 0x78))
            * i32::from(game_anchors::u8_at(ram, p + 0x21D));
        if moved <= 0 {
            continue;
        }
        let mut fits = (1..=4u8).filter(|&s| (i32::from(s) * pace) >> 1 == moved);
        let (Some(step), None) = (fits.next(), fits.next()) else {
            continue;
        };
        if named.is_some_and(|n| n != step) {
            return None;
        }
        named = Some(step);
    }
    named
}
