//! The battle camera's tween at the capture instant: whether it has landed,
//! the tween read out of the context, and its environment hand-off.

use super::*;

/// The tween table `FUN_801D829C` builds (`ctx[+0x118C]`, nine
/// `{u16 step, u16 endpoint}` records: pitch / yaw / roll, the translation
/// trio, the focus trio).
pub(super) const TWEEN_TABLE: u32 = 0x118C;

/// Whether retail's camera sits on its framing: every tweened component with
/// a step reads its endpoint. The yaw is left out - the idle orbit writes it
/// beside the walker. The rotation pair and the translation / focus words
/// compare as the low halfwords the walker steps.
pub(super) fn camera_landed(ram: &[u8], ctx: u32) -> bool {
    let live = [
        game_anchors::u16_at(ram, 0x8007_B790),
        0,
        game_anchors::u16_at(ram, 0x8007_B794),
        game_anchors::u16_at(ram, 0x8008_40B8),
        game_anchors::u16_at(ram, 0x8008_40BC),
        game_anchors::u16_at(ram, 0x8008_40C0),
        game_anchors::u16_at(ram, 0x8008_9118),
        game_anchors::u16_at(ram, 0x8008_911C),
        game_anchors::u16_at(ram, 0x8008_9120),
    ];
    (0..9u32).filter(|&k| k != 1).all(|k| {
        let rec = ctx + TWEEN_TABLE + k * 4;
        let end = game_anchors::u16_at(ram, rec + 2);
        let mask = if k < 3 { 0xFFF } else { 0xFFFF };
        live[k as usize] & mask == end & mask
    })
}

/// The actor whose framing a capture ahead of the seed pass holds: the seat
/// `ctx[+0x13]` that ran last, when its initiative key reads spent. The action
/// seed zeroes the key (`sh zero,0x16c(s3)` at `0x801E2CDC`) and the round's
/// seeder rolls a new one, so a live key means this actor belongs to the last
/// round, and the prompt's case `9` has framed since (`taiku_topaz_pre_hyper_heal`).
/// A spent key means no framing call ran since `0x5A` armed that actor's shot
/// (`0x801E6428..0x801E6470`).
pub(super) fn prior_framing(
    ram: &[u8],
    ctx: u32,
) -> Option<legaia_engine_capture::battle_drive::PriorFraming> {
    if game_anchors::u8_at(ram, ctx + 6) != 0xFF
        || !PRE_SEED_STATES.contains(&game_anchors::u8_at(ram, ctx + 7))
        || !camera_landed(ram, ctx)
    {
        return None;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) || game_anchors::u16_at(ram, actor + 0x16C) != 0 {
        return None;
    }
    Some(legaia_engine_capture::battle_drive::PriorFraming {
        seat,
        category: game_anchors::u8_at(ram, actor + 0x1DE),
        target: game_anchors::u8_at(ram, actor + 0x1DD),
        style: game_anchors::u8_at(ram, ctx + 0xD),
        depth: game_anchors::u16_at(ram, ctx + 0x6D0),
    })
}

/// Retail's live camera pose and its tween endpoints, in the engine's pose
/// space: the 12-bit angles, the eye translation `0x800840B8/BC/C0`, and the
/// focus `0x80089118/1C/20` un-negated (retail stores it negated, and so do
/// the focus records of the table). The walker steps the low halfwords, so
/// the endpoints are halfwords too.
pub(super) fn retail_cam_tween(
    ram: &[u8],
    ctx: u32,
) -> (
    legaia_engine_camera::projection::BattleCamPose,
    legaia_engine_camera::projection::BattleCamPose,
) {
    use legaia_engine_camera::projection::BattleCamPose;
    let word = |va: u32| game_anchors::u32_at(ram, va) as i32 as f32;
    let live = BattleCamPose {
        pitch: f32::from(game_anchors::u16_at(ram, 0x8007_B790) & 0xFFF),
        yaw: f32::from(game_anchors::u16_at(ram, 0x8007_B792) & 0xFFF),
        tr: [word(0x8008_40B8), word(0x8008_40BC), word(0x8008_40C0)],
        focus: [-word(0x8008_9118), -word(0x8008_911C), -word(0x8008_9120)],
        // The roll global `0x8007B794` the camera build reads as its third
        // angle (`FUN_800172C0`); only PROT 0928's sweep stores it, and the
        // tween table carries no roll record, so both ends stand on it.
        roll: f32::from(game_anchors::u16_at(ram, 0x8007_B794) as i16),
    };
    let end_at = |k: u32| game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16;
    let end = BattleCamPose {
        pitch: f32::from(end_at(0) as u16 & 0xFFF),
        yaw: f32::from(end_at(1) as u16 & 0xFFF),
        tr: [3, 4, 5].map(|k| f32::from(end_at(k))),
        focus: [6, 7, 8].map(|k| -f32::from(end_at(k))),
        roll: live.roll,
    };
    (live, end)
}

/// The display frames a round prompt's far framing had left on the frame
/// the display showed, while it was still walking; `None` once it has
/// landed, or off the two case-9 surfaces (`ctx[+0x06]` `0x1E` / `0x6E`).
///
/// Case 9 arms its table once (`FUN_801D829C` with `a3 = 0xE`,
/// `0x801D712C`): each component's increment is `ceil(|gap| / 0xE)` per
/// frame, and the walker `FUN_8002149C` adds it once a frame, so a
/// component still short of its endpoint has `gap / inc` frames to go.
/// `gaza2_card_first_menu` reads TR z `6750` on `7800` at `353` a frame
/// (TR y `1327` on `1280` at `19`, pitch landed at `3`): eleven frames of
/// an arm that set out from the case-2 close-up the entry sweep ended on,
/// three to go. The display shows the frame `lag` vsyncs older
/// ([`pass_steps`]), which adds those frames back.
pub(super) fn displayed_menu_glide_left(ram: &[u8], ctx: u32, lag: u16) -> Option<f32> {
    if !matches!(game_anchors::u8_at(ram, ctx + 6), 0x1E | 0x6E) {
        return None;
    }
    let live: [i32; 9] = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) as i16),
        0,
        0,
        game_anchors::u32_at(ram, 0x8008_40B8) as i32,
        game_anchors::u32_at(ram, 0x8008_40BC) as i32,
        game_anchors::u32_at(ram, 0x8008_40C0) as i32,
        game_anchors::u32_at(ram, 0x8008_9118) as i32,
        game_anchors::u32_at(ram, 0x8008_911C) as i32,
        game_anchors::u32_at(ram, 0x8008_9120) as i32,
    ];
    // Yaw belongs to the idle orbit and roll is never driven.
    let left = [0u32, 3, 4, 5, 6, 7, 8]
        .into_iter()
        .filter_map(|k| {
            let at = ctx + TWEEN_TABLE + k * 4;
            let inc = i32::from(game_anchors::u16_at(ram, at) as i16).abs();
            let end = game_anchors::u16_at(ram, at + 2) as i16;
            let gap = i32::from(end.wrapping_sub(live[k as usize] as i16)).abs();
            (inc > 0 && gap > 0).then(|| gap as f32 / inc as f32)
        })
        .fold(None, |m: Option<f32>, l| Some(m.map_or(l, |m| m.max(l))))?;
    Some(left + f32::from(lag))
}

/// The tween divisor of the action shots (`nivora_duel_mid_blazing_slash`
/// reads yaw `59` with `589` to go at step `2`: `(589 + 2 * 59) / 59 = 12`).
const SHOT_TWEEN_DIVISOR: i32 = 0xC;

/// How many passes back along the live tween table the displayed frame
/// stands: the display lag's `passes`, but never past the pass that armed
/// the table. Before that the camera was walking the previous framing's
/// table, which the RAM no longer holds.
///
/// The action seed `0x0C` arms case 6 on the yaw counter's `0x800` rung
/// (`0x801E2CF8`, `jal 0x801D5854` at `0x801E2D50`) and then, on the Attack
/// arm, stores state `0x14` and the `0x200` rung (`0x801E2F20`); every SM pass
/// after it drifts the counter in the prologue (`0x801E29E4..0x801E2A24`)
/// before `0x14` re-arms. A capture reading `0x14` with the counter still on
/// `0x200` is the walker pass right after the seed's arm
/// (`super_queue_replace_*`: yaw `3205` walking to `4062`, the `0x800`-rung
/// endpoint, not the `0x200` one `0x14` aims at), so the frame two passes
/// back was the commit's framing, one pass behind the arm.
pub(super) fn tween_passes_back(action_state: u8, yaw_counter: u16, passes: u16) -> u16 {
    if action_state == 0x14 && yaw_counter == 0x200 {
        passes.min(1)
    } else {
        passes
    }
}

/// On a results-frame capture (phase word `5`, `ctx[+0x6CE] == 1`), how
/// many passes the displayed frame stands back along the RAM's table, given
/// the `passes` the display lag walks elsewhere. `None` off a results frame.
///
/// The results frame zeroes the hold `gp+0xA54` and adds its own pass's
/// vsync delta (`0x8004F738..0x8004F76C`), so `hold / step` counts the
/// results passes, the arming one included, and the table the RAM holds is
/// the one that pass's case 6 armed (`0x8004FC80..0x8004FC90`). The framing
/// before it stood still, so the walk back stops on the arming pass's
/// origin and goes no further:
///
/// - **A win** comes off the load window's case-8 stand-off, re-armed on the
///   same ground every load pass. `battle_jou_gala_finisher_results_retail`
///   (hold `3`, step `3`) holds that stand-off itself, `TR (0, 0x400,
///   0xA00)` under the results table's endpoint, so its live pose had not
///   yet walked the table: `image` `.653` walked back two passes, `.976` on
///   the live pose. The pass before it walked the stand-off on, and the
///   walker tasks name that walk
///   ([`super::walker_tasks::displayed_raw_pose_unwalked`]).
/// - **A wipe** comes off the wiping action's own landed framing. On
///   `battle_jou_party_wipe_results_retail` (hold `3`, yaw `792`, results
///   table to `484`) the live pose had walked one pass: a yaw sweep of the
///   frame's sky reads best one pass back, at `897` (sky error `3.2`,
///   against `7.9` at `875`, `9.5` at `920`, and the two-pass `1035`). The
///   pass behind that origin was the action's own, which the walker tasks
///   name (`894`; the chain runs the whole lag on a wipe).
///
/// Whether the live pose has walked the arming pass is read off the outcome,
/// one capture each; a mid-pass save of the win's heavier results pass is the
/// likely reason they part, and a third capture would test it.
pub(super) fn results_passes_back(ram: &[u8], ctx: u32, passes: u16) -> Option<u16> {
    if game_anchors::u32_at(ram, END_PHASE_WORD) != 5 || game_anchors::u16_at(ram, ctx + 0x6CE) != 1
    {
        return None;
    }
    let hold = game_anchors::u32_at(ram, END_RESULTS_HOLD);
    let step = u32::from(frame_step(ram).max(1));
    let results_passes = (hold / step).min(u32::from(u16::MAX)) as u16;
    let walked = if game_anchors::u8_at(ram, ctx + 0x13) >= 3 {
        results_passes
    } else {
        results_passes.saturating_sub(1)
    };
    Some(passes.min(walked))
}

/// What a turning shot adds to the live yaw per vsync of frame step
/// (`FUN_801DC0A0` cases `3`, `5`, `0xE`, `0x10`; `0x801DCB18` for `0xE`).
pub(super) fn turning_shot_rate(case: u8) -> Option<i32> {
    match case {
        0x03 => Some(-8),
        0x05 => Some(16),
        0x0E => Some(4),
        0x10 => Some(-16),
        _ => None,
    }
}

/// The Done tail's countdown `ctx[+0x6D8]` and the two values the Done arm
/// `0x50` seeds it with (`li v0,0x3c` / `sh v0,0x2(s7)` at `0x801E5F24..28`,
/// `0x96` when `ctx[+0x15]` is set, `0x801E5F38..3C`).
const DONE_TIMER: u32 = 0x6D8;

/// Case 7's eye height `TR.y` (`li v0,0x500` / `sh v0,0x1a(sp)` at
/// `0x801D65E4..0x801D65E8`).
const CASE7_TR_Y: f32 = 1280.0;
const DONE_TIMER_SEEDS: [u16; 2] = [0x3C, 0x96];

/// Whether a `0x51` capture holds the Done arm's own pass: the arm `0x50`
/// frames the tail (`jal 0x801D5854` at `0x801E5EDC` / `0x801E5EF0`), seeds
/// the countdown and stores `0x51` in the same pass (`0x801E5F5C`), and every
/// `0x51` pass after it steps the countdown down by the frame step unless
/// the HP-bar settle gate `FUN_801E7250` holds it (`0x801E604C`; a live HP
/// `+0x14C` still apart from its bar `+0x172`). A countdown on its seed with
/// every bar settled is therefore the arm's pass, the first that walked the
/// Done table: the pass before walked the strike band's own framing, so the
/// displayed frame stands one pass back along the table and no further
/// ([`tween_passes_back`]'s rule). `koru_pre_*` (Gala's Lightning Storm
/// tail, countdown `60`) reads `image` `.667` two passes back and `.740` one.
pub(super) fn done_arm_pass(ram: &[u8], ctx: u32, action_state: u8) -> bool {
    action_state == 0x51
        && DONE_TIMER_SEEDS.contains(&game_anchors::u16_at(ram, ctx + DONE_TIMER))
        && (0..8u32).all(|slot| {
            let p = game_anchors::u32_at(ram, ACTOR_TABLE + slot * 4);
            !in_ram(p)
                || game_anchors::u16_at(ram, p + 0x14C) == game_anchors::u16_at(ram, p + 0x172)
        })
}

/// The displayed pose of a Done-arm capture ([`done_arm_pass`]) after an
/// Attack: `one_back` (the pose the Done arm set out from, one pass back along
/// its own table) walked one more pass back along the **case-7** table the
/// strike band left.
///
/// The return state `0x20` arms case 7 on each held pass (`li a1,0x7` at
/// `0x801E56BC`), case 8 instead when the target's anim `+0x1D9` is its
/// knockdown `+0x1F1` or non-zero get-up `+0x1F2`, or a party seat faces a
/// target on anim `7` / `8` (`0x801E5660..0x801E56B4`). Its exit pass stores
/// `0x50` (`0x801E5590`) and jumps to the state tail at `0x801E5F64` without
/// calling `FUN_801D5854`, so that pass re-arms nothing: the walker task
/// `FUN_8002149C` steps the case-7 increments the last held pass armed, and
/// the Done arm re-arms case 8 one pass later. The frame on screen two passes
/// back is therefore the held pass's pose, and the exit pass moved it by the
/// same increment `ceil(G / 0xC)` that pass armed off its gap `G`, which two
/// walks of it narrowed to the gap the Done arm saw:
/// `G - (fs1 + fs2) * ceil(G / 0xC) = |end7 - one_back|`.
///
/// Case 7's endpoints are its base (`0x801D65DC..0x801D6694`): the yaw is case
/// 8's (both reduce to `ctx[+0x6DA] - actor[+0x46] - 0x700`, `0x801D6708` /
/// `0x801D67EC` + `0x801D693C`), `TR = (0, 0x500, prescale(ctx[+0x6D0]))`, the
/// focus the midpoint `(a + b) >> 1` of the actor's and the target's body
/// pairs `+0x3C` / `+0x40` (live `+0x36` for Y), and the pitch `0`: the
/// prologue zeroes the pose (`sh zero,0x10(sp)` at `0x801D58B4`) and the case-7
/// base below a style `2` never writes it. Case 8 on an idle monster then
/// holds the pitch and `TR.y` the exit pass left (`0x801D6BFC`), so the
/// Done-arm RAM reads them on the held pass's table one exit step on, and the
/// walk takes that step back as it does the rest. A retail film from
/// `koru_strip_forced` through Gala's Lightning Storm reads the held pass at
/// pitch `4058` on case 7's table `{5, 0}`, and the exit pass at `4073`; the
/// image child seats a held component whatever the two holds read
/// (`BattleCamera::framing_held_components`).
///
/// The increment the walk recovers is not always unique: `G - 6 * ceil(G / 12)`
/// takes most values twice, `6` units of gap apart, and the walk takes the
/// smaller (`koru_pre_*`: pitch `4061` beside the film's `4058`, depth `5998`
/// beside `5995`; TR x `-113` on the film's own value).
///
/// `None` (the one-pass pose stands) off an Attack, on case 8, on a framing
/// style `2` / `3` and on a monster's pull-in (`ctx[+0x243]`), none of which
/// this walk models. `koru_pre_*` (Gala's art tail, step `3`): the RAM's yaw
/// `3445` walks back to `3496` on case 8 and to `3595` on case 7, depth `6730`
/// to `5998`, focus z `-342` to `-399`; `image` `.735` one pass back and
/// `.904` two. `cort_evolved_card_pre_doomsday` (Gala's ten-hit art on the
/// evolved Cort): depth `6270` to `5922`, `.820` to `.965`.
pub(super) fn done_arm_strike_walk_back(
    ram: &[u8],
    ctx: u32,
    one_back: legaia_engine_camera::projection::BattleCamPose,
    steps: [u8; 2],
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if seat > 7 || !in_ram(actor) || game_anchors::u8_at(ram, actor + 0x1DE) != 3 {
        return None;
    }
    let style = game_anchors::u8_at(ram, ctx + 0xD);
    if style >= 2 || (seat >= 3 && game_anchors::u8_at(ram, ctx + 0x243) != 0) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    // `0x801E5660..0x801E56B4`: the fork to case 8.
    let anim = game_anchors::u8_at(ram, target + 0x1D9);
    let getup = game_anchors::u8_at(ram, target + 0x1F2);
    if anim == game_anchors::u8_at(ram, target + 0x1F1)
        || (anim == getup && anim != 0)
        || (seat < 3 && matches!(anim, 7 | 8))
    {
        return None;
    }
    let (_, end8) = retail_cam_tween(ram, ctx);
    let body = |p: u32| {
        [
            i32::from(game_anchors::u16_at(ram, p + 0x3C) as i16),
            i32::from(game_anchors::u16_at(ram, p + 0x36) as i16),
            i32::from(game_anchors::u16_at(ram, p + 0x40) as i16),
        ]
    };
    let (a, t) = (body(actor), body(target));
    let mid = |k: usize| ((a[k] + t[k]) >> 1) as f32;
    let depth = i32::from(game_anchors::u16_at(ram, ctx + 0x6D0) as i16);
    let tr_z = legaia_engine_battle_vm::battle_cam_script::prescale_tr_z(depth);
    let (fs1, fs2) = (i32::from(steps[0].max(1)), i32::from(steps[1].max(1)));
    let d = SHOT_TWEEN_DIVISOR;
    if d <= fs1 + fs2 {
        return None;
    }
    // One component: `v` stood `gap` short of `end` after the exit pass.
    let back = |v: f32, gap: f32| -> f32 {
        let g1 = gap.round() as i32;
        if g1 == 0 {
            return v;
        }
        let mut big = g1.abs();
        loop {
            let next = g1.abs() + (fs1 + fs2) * ((big + d - 1) / d);
            if next == big {
                break;
            }
            big = next;
        }
        v - (g1.signum() * fs1 * ((big + d - 1) / d)) as f32
    };
    let wrapped = |gap: f32| (gap + 2048.0).rem_euclid(4096.0) - 2048.0;
    Some(legaia_engine_camera::projection::BattleCamPose {
        pitch: back(one_back.pitch, wrapped(-one_back.pitch)).rem_euclid(4096.0),
        yaw: back(one_back.yaw, wrapped(end8.yaw - one_back.yaw)).rem_euclid(4096.0),
        tr: [
            back(one_back.tr[0], -one_back.tr[0]),
            back(one_back.tr[1], CASE7_TR_Y - one_back.tr[1]),
            back(one_back.tr[2], tr_z - one_back.tr[2]),
        ],
        focus: [
            back(one_back.focus[0], mid(0) - one_back.focus[0]),
            back(one_back.focus[1], mid(1) - one_back.focus[1]),
            back(one_back.focus[2], mid(2) - one_back.focus[2]),
        ],
        roll: 0.0,
    })
}

/// The eye depth the case-6 table chased before a `0x32` capture's table was
/// armed, as [`displayed_cam_live`]'s `prior_end` (component 5, the eye
/// translation's Z).
///
/// The summon route arm stores the close-up depth `ctx[+0x6D0] = 0x600`
/// (`0x801E4604`) and state `0x32` on the pass it leaves `0x29`, and every
/// `0x32` pass re-arms case 6 on it. Until that pass case 6 framed the cast on
/// the depth the action seed's `FUN_801F0348` stored (`0x801E2D2C`), so a
/// capture on the route's first pass holds a table one pass old: the frame on
/// screen two passes back was still closing on the seed's depth.
/// `flute_spikefish_midcast` holds TR z `4279` walking to `prescale(0x600)` at
/// `183` a vsync; two passes back along that table read `5083`, beyond the
/// `0x29` endpoint `prescale(0xC00) = 4915` the camera climbed toward, and its
/// frame matches at about `4600`, one pass back and one `0x29` step short.
pub(super) fn summon_route_prior_end(ram: &[u8], ctx: u32, action_state: u8) -> [Option<i32>; 9] {
    let mut prior = [None; 9];
    if action_state != 0x32 {
        return prior;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) {
        return prior;
    }
    let target = game_anchors::u8_at(ram, actor + 0x1DD);
    let depth = legaia_engine_battle_vm::battle_formulas::camera_height_for_frame(
        seat,
        target,
        legaia_engine_battle_vm::battle_formulas::RETAIL_MONSTER_SLOT_BASE,
        |slot| {
            let rec =
                game_anchors::u32_at(ram, 0x801C_9348 + u32::from(slot.saturating_sub(3)) * 4);
            if in_ram(rec) {
                game_anchors::u8_at(ram, rec + 0x1F)
            } else {
                0
            }
        },
    );
    prior[5] =
        Some(legaia_engine_battle_vm::battle_cam_script::prescale_tr_z(i32::from(depth)) as i32);
    prior
}

/// Where case 7 held the eye before its pull-in, as [`displayed_cam_live`]'s
/// `prior_end` (the translation's Y and Z).
///
/// The pull-in (`0x801D6780`: `TR.y += 0x40`, `TR.z = 3z/5`) is gated for a
/// monster on `ctx[+0x243]`, which the strike clip's commit stores after that
/// pass's arm, so a capture one pass past the commit holds the pull-in's first
/// table: the pass before it stood on the depth the shot had already landed on.
/// `battle_map01_frog_strike` reads TR z `4587` walking to `2948` by `164`; one
/// pass back is `4915`, `prescale(ctx[+0x6D0])`, and the frame on screen is
/// still there.
pub(super) fn strike_pull_in_prior_end(ram: &[u8], ctx: u32) -> [Option<i32>; 9] {
    let mut prior = [None; 9];
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    if game_anchors::u8_at(ram, ctx + 7) != STRIKE_LOOP_STATE
        || seat < 3
        || game_anchors::u8_at(ram, ctx + 0x243) == 0
    {
        return prior;
    }
    let depth = i32::from(game_anchors::u16_at(ram, ctx + 0x6D0) as i16);
    let far = legaia_engine_battle_vm::battle_cam_script::prescale_tr_z(depth) as i32;
    let near = legaia_engine_battle_vm::battle_cam_script::prescale_tr_z(depth * 3 / 5) as i32;
    let end_z = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 5 * 4 + 2) as i16);
    if (end_z - near).abs() <= 2 {
        prior[5] = Some(far);
        let end_y = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 * 4 + 2) as i16);
        prior[4] = Some(end_y - 0x40);
    }
    prior
}

/// Where case 6 aimed on the pass before the strike loop's first, as
/// [`displayed_cam_live_steps`]'s `prior_end`, when that first pass is the one
/// before the RAM's. The walk's arm chased the walker, and the displayed frame
/// is that pass.
///
/// A monster's walk ends in `0x19`. The next pass's anim tick commits the
/// arrival's idle stage at cursor `0` and its walker step still runs on case
/// 6's table, then its SM pass arms case 7 for the first time
/// (`jal 0x801D5854` with `a1 = 7` at `0x801E36E8`). So a capture holding
/// that stage on the commit's next cursor (clip-record ring slots `0` and `1`
/// alike, slot `2` the walk) walked one pass on case 7's table and no more:
/// the frame on screen, two passes back, was drawn before case 7 was armed,
/// on the pose case 6's last table carried on from.
///
/// Case 6 arms ahead of the pass's own re-face, so its yaw subtracts the
/// heading the pass before stored (position-ring slot `4`'s bearing onto the
/// target's live pair, [`walk_heading`]'s rule) from the counter as the walk's
/// last pass left it, with the style byte's half turn; its focus is the live
/// pair of that pass (slot `2`), negated (`0x801D64C4`).
/// `battle_map01_gomboo_strike` reads yaw `3927` under endpoint `2523`: one
/// pass back is `302`, case 6 aimed at `326`, and a sweep of the child reads
/// `.965` at yaw `280..300` with the focus at `(232, 561)` (`.563` walked back
/// along case 7's table to yaw `896`).
///
/// `None` elsewhere: on any later pass the two passes back stay on case 7's
/// table, which [`displayed_cam_live_steps`] walks by its own re-arm law.
pub(super) fn walk_arm_prior_end(ram: &[u8], ctx: u32) -> Option<[Option<i32>; 9]> {
    if game_anchors::u8_at(ram, ctx + 7) != STRIKE_LOOP_STATE
        || game_anchors::u8_at(ram, ctx + 0x15) != 1
    {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if !(3..=7).contains(&seat) || !in_ram(actor) || game_anchors::u8_at(ram, actor + 0x1DE) != 3 {
        return None;
    }
    let record = |k: u32| game_anchors::u32_at(ram, actor + RING_RECORD + k * 4);
    let on_idle_stage = record(0) == record(1)
        && record(1) != record(2)
        && game_anchors::u16_at(ram, actor + CURSOR_RING + 2) == 0;
    // A walk the `+0x76` lock keeps running has no such commit; the arrival is
    // the walker's nearest slot instead ([`walk_heading`]), and that alone
    // also holds a pass later (`battle_korb2_warhalf_strike`), checked below.
    let on_walk =
        game_anchors::u8_at(ram, actor + 0x1D9) == WALK_CLIP && walk_heading(ram, ctx).is_some();
    if !on_idle_stage && !on_walk {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    let ring = |a: u32, k: u32| {
        let at = a + POSITION_RING + k * 8;
        [
            i32::from(game_anchors::u32_at(ram, at) as i32 as i16),
            i32::from(game_anchors::u32_at(ram, at + 4) as i32 as i16),
        ]
    };
    let (a, t) = (ring(actor, 4), ring(target, 4));
    let heading = walk_bearing(a, t);
    // The counter climbs ahead of the arm, so the walk's last arm read it
    // short of the RAM's by this pass's rung and the one before.
    let rungs: i32 = pass_steps(ram)
        .iter()
        .map(|&s| {
            i32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(s))
        })
        .sum();
    let counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA)) - rungs;
    let half_turn = if game_anchors::u8_at(ram, ctx + 0xD) & 1 != 0 {
        0x800
    } else {
        0
    };
    let aim = (counter - heading + half_turn).rem_euclid(4096);
    if !on_idle_stage {
        // One pass back along case 7's table, the camera still stands on case
        // 6's aim if that pass was the first arm; had it armed earlier, that
        // pass would already be a table step or more off the aim.
        // `battle_nilboa_warfish_strike` stands `2` off with a step of `300`,
        // `battle_korb2_warhalf_strike` about `566` off with one of `309`.
        let inc = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4) as i16);
        let end = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 6) as i16);
        let live = i32::from(game_anchors::u16_at(ram, 0x8007_B792) as i16);
        let step = i32::from(pass_steps(ram)[0].max(1)) * inc.abs();
        let one_back = live - (end - live).signum() * step;
        if ((one_back - aim + 2048).rem_euclid(4096) - 2048).abs() >= step {
            return None;
        }
    }
    let mut prior = [None; 9];
    prior[1] = Some(aim);
    let walker = ring(actor, 2);
    prior[6] = Some(-walker[0]);
    prior[8] = Some(-walker[1]);
    Some(prior)
}

/// The live pose the **displayed** frame was drawn at: retail's live camera
/// walked back `passes` passes along its tween table.
///
/// The walker `FUN_8002149C` steps each component's low halfword toward its
/// endpoint by `increment * frame_step` a pass, and every pass re-arms the
/// table with `ceil((gap + frame_step * increment) / d)` (`d = 0xC` for the
/// action shots: `nivora_duel_mid_blazing_slash` reads yaw `59` with `589`
/// to go, `(589 + 2 * 59) / 59 = 12`). So the pass before stood
/// `frame_step * increment` further back, and each earlier pass a step of
/// `gap / (d - frame_step)` further again. The display shows the frame two
/// passes older than the RAM ([`display_lag_vsyncs`]), so a camera still
/// closing on its framing - the ease is fast at its start - draws that frame
/// well short of the RAM's pose: a far backdrop object swings across the
/// screen while the framed bodies hold still.
///
/// `d` is read off the table's largest increment, `0xC` when every
/// component has landed.
///
/// `prior_end` names, per component, the endpoint the walker chased before
/// the table the RAM holds was armed, where that arm moved it. A component
/// walked back past it was on the earlier table by then, and walks back from
/// there along that table instead ([`summon_route_prior_end`]).
#[cfg(test)]
pub(super) fn displayed_cam_live(
    ram: &[u8],
    ctx: u32,
    passes: u16,
    frame_step: u8,
    prior_end: [Option<i32>; 9],
) -> legaia_engine_camera::projection::BattleCamPose {
    displayed_cam_live_steps(
        ram,
        ctx,
        &vec![frame_step; usize::from(passes)],
        false,
        prior_end,
        [0; 9],
        false,
    )
}

/// [`displayed_cam_live`] with each pass walked back on its own frame step,
/// newest first ([`pass_steps`]): the pass the RAM holds moved its
/// components `step * increment`, and each pass before it the re-arm's share
/// of the wider gap on that pass's own step.
///
/// `shot_divisor` takes the re-arm divisor as the action shots' `0xC`
/// wherever every moving component admits it, which a small increment pins
/// only loosely off its own gap (yaw `2` with `5` to go at step `4` admits
/// `7..=12`; `nivora_duel_pre_megaton_press` reads `0.922` on `7` and `0.954`
/// on `12`). It goes with steps the floor confirmed
/// ([`older_table_step`]); the history-max steps keep the largest
/// increment's own estimate, which they were measured with.
///
/// `end_shift` is how far each component's endpoint stood from the RAM's on
/// the pass before it, in the walker's raw space ([`walker_end_shift`]): a
/// framing re-armed on a body still walking chased an endpoint that moved
/// with it. Pass `n` back walks against `n` such shifts.
///
/// `armed_last_pass` says the RAM's table was first armed on the pass before
/// the RAM's, so every pass further back ran on the earlier table, whatever
/// its distance from `prior_end` ([`walk_arm_prior_end`]).
pub(super) fn displayed_cam_live_steps(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    shot_divisor: bool,
    prior_end: [Option<i32>; 9],
    end_shift: [i32; 9],
    armed_last_pass: bool,
) -> legaia_engine_camera::projection::BattleCamPose {
    walk_back_pose(
        ram,
        ctx,
        steps,
        shot_divisor,
        prior_end,
        end_shift,
        armed_last_pass,
        false,
    )
}

/// [`displayed_cam_live_steps`] on the other root of the oldest pass's
/// re-arm, where it has one. Walking a pass back undoes `inc = ceil(g / d)`
/// with the move `step * inc` taken out of the gap: the gap `w` the pass
/// left admits every `inc` in `ceil(w / (d - step)) ..= floor((w + d - 1) /
/// (d - step))`, so the oldest pass of a re-armed framing has two exact
/// predecessors where that range holds two (the walk takes the lower). Each
/// component picks its own, and nothing the RAM holds tells them apart:
/// `battle_rugi_caruban_2_fire_breath_mid_cast`'s yaw admits `3562` or
/// `3565`, its pitch `22` or `19`. `None` where no component has a second
/// root.
pub(super) fn displayed_cam_live_alt(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    shot_divisor: bool,
    prior_end: [Option<i32>; 9],
    end_shift: [i32; 9],
    armed_last_pass: bool,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    let low = walk_back_pose(
        ram,
        ctx,
        steps,
        shot_divisor,
        prior_end,
        end_shift,
        armed_last_pass,
        false,
    );
    let high = walk_back_pose(
        ram,
        ctx,
        steps,
        shot_divisor,
        prior_end,
        end_shift,
        armed_last_pass,
        true,
    );
    (high != low).then_some(high)
}

#[allow(clippy::too_many_arguments)]
fn walk_back_pose(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    shot_divisor: bool,
    prior_end: [Option<i32>; 9],
    end_shift: [i32; 9],
    armed_last_pass: bool,
    upper_root: bool,
) -> legaia_engine_camera::projection::BattleCamPose {
    let (live, _) = retail_cam_tween(ram, ctx);
    let passes = steps.len();
    let step_of = |n: usize| i32::from(steps.get(n).copied().unwrap_or(1).max(1));
    let fs = step_of(0);
    // The raw words the walker steps: pitch / yaw (12-bit), the eye
    // translation, the focus (stored negated).
    let raw_live: [i32; 9] = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) as i16),
        i32::from(game_anchors::u16_at(ram, 0x8007_B792) as i16),
        0,
        game_anchors::u32_at(ram, 0x8008_40B8) as i32,
        game_anchors::u32_at(ram, 0x8008_40BC) as i32,
        game_anchors::u32_at(ram, 0x8008_40C0) as i32,
        game_anchors::u32_at(ram, 0x8008_9118) as i32,
        game_anchors::u32_at(ram, 0x8008_911C) as i32,
        game_anchors::u32_at(ram, 0x8008_9120) as i32,
    ];
    let rec = |k: u32| {
        let at = ctx + TWEEN_TABLE + k * 4;
        (
            i32::from(game_anchors::u16_at(ram, at) as i16),
            i32::from(game_anchors::u16_at(ram, at + 2) as i16),
        )
    };
    // The gap to the endpoint in the walker's halfword space.
    let gap = |k: u32| {
        let (_, end) = rec(k);
        i32::from((end as i16).wrapping_sub(raw_live[k as usize] as i16))
    };
    // The divisor the walker re-arms by: `inc = ceil(gap_before / d)` with
    // `gap_before = gap + fs * inc`, so each moving component admits
    // `ceil(gap_before / inc) ..= ceil(gap_before / (inc - 1)) - 1`.
    let admits = |d: i32| {
        (0..9u32).filter(|&k| k != 2).all(|k| {
            let inc = rec(k).0.abs();
            let g = gap(k).abs();
            if inc == 0 || g == 0 {
                return true;
            }
            let before = g + fs * inc;
            (inc - 1) * d < before && before <= inc * d
        })
    };
    let d = if shot_divisor && admits(SHOT_TWEEN_DIVISOR) {
        SHOT_TWEEN_DIVISOR
    } else {
        (0..9u32)
            .filter(|&k| k != 2)
            .map(|k| (rec(k).0.abs(), gap(k).abs()))
            .max()
            .filter(|&(inc, _)| inc > 0)
            .map_or(SHOT_TWEEN_DIVISOR, |(inc, g)| {
                // The rounded quotient, held to the divisors whose
                // `ceil(before / d)` is the increment the table holds.
                let before = g + fs * inc;
                let estimate = (before + inc / 2) / inc;
                let lo = (before + inc - 1) / inc;
                let hi = if inc > 1 {
                    (before + inc - 2) / (inc - 1) - 1
                } else {
                    0x40
                };
                let estimate = if lo <= hi {
                    estimate.clamp(lo, hi)
                } else {
                    estimate
                };
                estimate.clamp(fs + 1, 0x40)
            })
    };
    // A component whose increment is set but whose gap reads `0` landed on
    // the RAM's own pass: the magic band's framings re-arm the table every
    // pass (`FUN_801DC0A0` case `0xA`, `0x801DC8F4` -> `0x801D829C` with
    // `d = 6`), and a component armed already home gets increment `0`. It
    // stood short of its endpoint on the displayed frame, so it walks back
    // too ([`landed_first_pass`]). Only while some other component still
    // walks: a turning shot's yaw lands inside every pass with the rest of
    // the table idle, and the turn rule below walks it.
    let landed_walks = (0x29..=0x2E).contains(&game_anchors::u8_at(ram, ctx + 7))
        && (0..9u32)
            .filter(|&k| k != 2)
            .any(|k| rec(k).0 != 0 && gap(k) != 0);
    // Where each earlier pass's endpoint stood off the RAM's: `end_shift` a
    // pass, and on the yaw of a case-6 framing re-armed every pass the
    // counter's own drift, pass by pass ([`case6_counter_yaw_drift`]).
    let drift = case6_counter_yaw_drift(ram, ctx, steps);
    let shift_at = |k: u32, n: usize| {
        let base = end_shift[k as usize] * n as i32;
        match &drift {
            Some(d) if k == 1 => base + d.get(n).copied().unwrap_or(0),
            _ => base,
        }
    };
    let results_drift = results_counter_yaw_drift(ram, ctx, steps);
    let signed = walker_tasks::live_task_increments(ram, ctx);
    let mut back = [0i32; 9];
    for k in (0..9u32).filter(|&k| k != 2) {
        let (inc, _) = rec(k);
        let g = gap(k);
        if k == 1
            && let Some(turned) = results_drift
        {
            back[1] = turned;
            continue;
        }
        let landed = g == 0 && inc != 0 && landed_walks;
        if passes == 0 || inc == 0 || (g == 0 && !landed) {
            continue;
        }
        // A landed component's side is the live task's signed increment
        // where the pool holds it: the table keeps only the size
        // (`battle_balden_devil_pump_multi_cutter_mid_cast`'s focus x walked
        // `-1` a vsync onto `-683`, from above it).
        let dir = if landed {
            signed.map_or(inc.signum(), |s| s[k as usize].signum())
        } else {
            g.signum()
        };
        // One pass back is the table's own increment...
        let mut moved = if landed {
            landed_first_pass(inc.abs(), fs, d)
        } else {
            fs * inc.abs()
        };
        // ...and each pass before it the re-arm's share of the wider gap.
        // Once a pass back would carry the component past the endpoint the
        // earlier table chased, that pass ran on the earlier table: the
        // walker closed on that endpoint and never stood beyond it, so the
        // pass before it stood the earlier re-arm's step short of it.
        let mut prior = None;
        for n in 1..passes {
            let fs_n = step_of(n).min(d - 1);
            let pos = raw_live[k as usize] - dir * moved;
            // A pass back on the earlier table steps away from its endpoint.
            let earlier = |p: i32| {
                let to = p - pos;
                to.signum() * dir * fs_n * ((to.abs() + (d - fs_n) - 1) / (d - fs_n))
            };
            if let Some(p) = prior {
                moved += earlier(p);
                continue;
            }
            if armed_last_pass && let Some(p) = prior_end[k as usize] {
                // The yaw is 12-bit: the endpoint nearest this pass's.
                let p = if k == 1 {
                    pos + ((p - pos + 2048).rem_euclid(4096) - 2048)
                } else {
                    p
                };
                prior = Some(p);
                moved += earlier(p);
                continue;
            }
            // The gap pass `n` armed, to the endpoint it chased.
            // An endpoint that moved past the pose (the attacker turning
            // across the yaw it frames) was chased from the other side: that
            // pass stepped toward `-dir`, and the pose stood further on.
            let wide = g.abs() + moved + dir * shift_at(k, n);
            let mut step = wide.signum() * ((wide.abs() + (d - fs_n) - 1) / (d - fs_n));
            // The oldest pass's upper root (`displayed_cam_live_alt`).
            if upper_root && n + 1 == passes && wide != 0 {
                let hi = (wide.abs() + d - 1) / (d - fs_n);
                step = wide.signum() * step.abs().max(hi);
            }
            // `p` behind `pos` (further from the endpoint), and the step back
            // on this table would land behind `p` too.
            if let Some(p) = prior_end[k as usize]
                && (pos - p) * dir >= 0
                && (pos - dir * fs_n * step - p) * dir < 0
            {
                prior = Some(p);
                moved += earlier(p);
                continue;
            }
            moved += fs_n * step;
        }
        back[k as usize] = dir * moved;
    }
    if passes > 0
        && let Some(z) = spell_close_up_tr_z_back(ram, ctx, steps)
    {
        back[5] = live.tr[2] as i32 - z;
    }
    let ang = |v: f32, k: usize| (v - back[k] as f32).rem_euclid(4096.0);
    legaia_engine_camera::projection::BattleCamPose {
        pitch: ang(live.pitch, 0),
        yaw: ang(live.yaw, 1),
        tr: [
            live.tr[0] - back[3] as f32,
            live.tr[1] - back[4] as f32,
            live.tr[2] - back[5] as f32,
        ],
        // Engine focus is the stored word negated.
        focus: [
            live.focus[0] + back[6] as f32,
            live.focus[1] + back[7] as f32,
            live.focus[2] + back[8] as f32,
        ],
        roll: 0.0,
    }
}

/// The TR.z a spell caster close-up stood on `steps.len()` passes back.
///
/// `FUN_801DC0A0` cases `7` (`0x801DC6F0`) and `0x13` (`0x801DCDA0`) re-arm
/// the shot on every pass of the magic band with `TR.z = ctx[+0x87C] +
/// ctx[+0x6D0] * 2 / 3` and a one-frame tween, so the walker lands on it
/// within the pass and the table holds no gap to walk back. The accumulator
/// is the clock: the routine's prologue adds `8 * step` to it on every pass
/// before the case reads it, so the frame on screen stood the lag passes'
/// `8 * step` apiece nearer. Only where the RAM's TR.z is that law over the
/// RAM's own words (the case still current, the depth unchanged).
/// `battle_cave01_theeder_thunderbolt_mid_cast` holds accumulator `64` over
/// depth `3072`, `TR.z = 2112` (`3379` prescaled); its displayed frame stood
/// on `2080` (`3328`), which is where the near-camera Vahn draws.
pub(super) fn spell_close_up_tr_z_back(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<i32> {
    use legaia_engine_battle_vm::battle_cam_script::prescale_tr_z;
    if !(0x2A..=0x2E).contains(&game_anchors::u8_at(ram, ctx + 7)) {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13).min(7));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat * 4);
    if !in_ram(actor) {
        return None;
    }
    let cursor = u32::from(game_anchors::u8_at(ram, ctx + 0x15));
    if !matches!(
        game_anchors::u8_at(ram, actor + 0x1DF + cursor),
        0x07 | 0x13
    ) {
        return None;
    }
    let accum = game_anchors::u32_at(ram, ctx + 0x87C) as i32;
    let depth = i32::from(game_anchors::u16_at(ram, ctx + 0x6D0) as i16) * 2 / 3;
    let raw = i32::from(accum as u16) + depth;
    if prescale_tr_z(raw) as i32 != game_anchors::u32_at(ram, 0x8008_40C0) as i32 {
        return None;
    }
    let back: i32 = steps.iter().map(|&s| 8 * i32::from(s.max(1))).sum();
    (accum >= back).then(|| prescale_tr_z(raw - back) as i32)
}

/// The action states that arm case 6 on every pass before anything else
/// (`FUN_801D5854(seat, 6)`; `0x3E` at `0x801E3E14..0x801E3E1C`), so the
/// table the RAM holds is the last of a re-armed chase.
const CASE6_EVERY_PASS: [std::ops::RangeInclusive<u8>; 6] = [
    0x14..=0x19,
    0x32..=0x32,
    0x37..=0x37,
    0x3C..=0x40,
    0x46..=0x46,
    0x47..=0x47,
];

/// Whether a capture reading `0x70` is the magic-capture fade's last pass:
/// `0x6F` ramps the depth, re-arms case 6 and, once the load is done, stores
/// `0x70` and module arm `0` in the same pass (`0x801E4FFC..0x801E5048`), so a
/// RAM saved before the first `0x70` pass holds `0x70` over a table `0x6F`
/// armed. Every `0x70` pass pins the style `ctx[+0xD] = 1` ahead of the module
/// tick (`sb v0,0xd(v1)` in the delay slot at `0x801E50CC`), so a style other
/// than `1` under arm `0`, with the table's yaw increment the re-arm's on the
/// RAM's own pass, says no `0x70` pass has run. `battle_stone_gizam_v2_water_column_mid_cast`
/// (style `0`, yaw `15` with `130` to go at step `3`) is one.
pub(super) fn capture_fade_exit_pass(ram: &[u8], ctx: u32) -> bool {
    if game_anchors::u8_at(ram, ctx + 7) != 0x70
        || game_anchors::u8_at(ram, ctx + 0x279) != 0
        || game_anchors::u8_at(ram, ctx + 0xD) == 1
    {
        return false;
    }
    let step = i32::from(super::frame_step::pass_steps(ram)[0].max(1));
    let inc = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4) as i16).abs();
    let end = game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 + 2) as i16;
    let gap = i32::from(end.wrapping_sub(game_anchors::u16_at(ram, 0x8007_B792) as i16)).abs();
    inc > 0 && inc == (gap + step * inc + SHOT_TWEEN_DIVISOR - 1) / SHOT_TWEEN_DIVISOR
}

/// Case 7's yaw over the counter less the heading: `+0x900`, the base's
/// `-0x700` pre-rotation (`0x801D6700`).
const CASE7_YAW_BIAS: i32 = 0x900;

/// How far the RAM's heading may stand off the one case 7's arm subtracted:
/// the strike loop re-faces the attacker after the arm (`0x801E371C`), by a
/// few units a pass on a first swing (the library's monster first swings read
/// `0..=5`).
const CASE7_REFACE_TOLERANCE: i32 = 8;

/// The camera option word (`0x800846C0`): option `2` skips the prologue's
/// yaw-counter drift (`beq v1,2` at `0x801E29DC`).
const CAMERA_OPTION: u32 = 0x8008_46C0;

/// The yaw drift of a case-6 framing re-armed every pass: where pass `n`
/// back's yaw endpoint stood off the RAM's, for `n` in `0..steps.len()`
/// (`[0]` is `0`), in the walker's raw space.
///
/// Case 6's in-fight arm aims the yaw at `ctx[+0x6DA] - actor[+0x46]`, half
/// a turn on for an odd style `ctx[+0xD]` (`0x801D64C4`), and every action-SM pass drifts that counter in its
/// prologue, ahead of the state's arm: `+= step * 4 / 3`, `+1` where that
/// reads `0` (`0x801E29E4..0x801E2A24`, `0x1F800393` the pass's step). So the
/// pass before the RAM's chased an endpoint its own pass's drift short, and
/// each pass further back the drift of the pass after it shorter again:
/// `battle_taiku_topaz_hyper_heal_mid_cast` arms `4042` on counter `2093` at
/// step `4`, so the two passes behind it chased `4037` and `4033`.
///
/// The magic-capture fade `0x6F` re-arms case 6 the same way
/// (`0x801E501C`), and so does a `0x70` capture on its last pass
/// ([`capture_fade_exit_pass`]).
///
/// So does the strike loop `0x1E`, on case 7: it re-arms every pass
/// (`li a1,0x7` at `0x801E36EC`) with the yaw `ctx[+0x6DA] + 0x900 - heading`,
/// half a turn on for an odd style, and the same prologue has drifted the
/// counter first. Its arm reads the heading the pass before stored and the
/// pass then re-faces the attacker (`0x801E371C`), so the RAM's heading may
/// stand a few units off the one the endpoint subtracted
/// ([`CASE7_REFACE_TOLERANCE`]). On a monster's first swing the sweep onto the
/// two-shot is still fast, and the drift alone decides which of two exact
/// walk-back roots the displayed frame stood on:
/// `battle_dohaty_dohati_strike`'s yaw `2617` on the RAM's endpoint against
/// `2620` on the drifted one (`image` `.992` to `.997`), where a sweep of the
/// displayed yaw scores best on `2620`. A walker whose turn
/// [`walk_heading`] reads, and a party seat ([`party_strike_end_shift`]),
/// already carry the drift in their own shift.
///
/// `None` off those states, under camera option `2`, on the battle-over arm
/// (`0x8007BD71 == 0xFE` on a party seat, which aims off the heading alone),
/// or when the RAM's yaw endpoint is not the counter less the facing of the
/// seat or its target (another framing owns the table).
pub(super) fn case6_counter_yaw_drift(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<Vec<i32>> {
    let state = game_anchors::u8_at(ram, ctx + 7);
    let strike = state == STRIKE_LOOP_STATE;
    let every_pass = CASE6_EVERY_PASS.iter().any(|r| r.contains(&state))
        || state == 0x6F
        || capture_fade_exit_pass(ram, ctx)
        || strike;
    if !every_pass
        || game_anchors::u32_at(ram, CAMERA_OPTION) == 2
        || (strike && walk_heading(ram, ctx).is_some())
    {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if seat > 7 || (game_anchors::u8_at(ram, RUN_STATE) == 0xFE && seat < 3) {
        return None;
    }
    // A party seat's strike loop walks its yaw on `party_strike_end_shift`,
    // which carries the drift with the turn.
    if strike && seat < 3 {
        return None;
    }
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat * 4);
    if !in_ram(actor) {
        return None;
    }
    // An odd style `ctx[+0xD]` adds the half turn.
    let half = if game_anchors::u8_at(ram, ctx + 0xD) & 1 == 1 {
        0x800
    } else {
        0
    };
    let counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA)) + half;
    let end = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 + 2));
    let fits = |a: u32| {
        if !in_ram(a) {
            return false;
        }
        let off = counter - i32::from(game_anchors::u16_at(ram, a + 0x46)) - end;
        if strike {
            ((off + CASE7_YAW_BIAS + 2048).rem_euclid(4096) - 2048).abs() <= CASE7_REFACE_TOLERANCE
        } else {
            off & 0xFFF == 0
        }
    };
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target =
        (target_slot <= 7).then(|| game_anchors::u32_at(ram, ACTOR_TABLE + target_slot * 4));
    // Case 7 subtracts the attacker's heading alone.
    if !fits(actor) && (strike || !target.is_some_and(fits)) {
        return None;
    }
    let drift = |s: u8| (i32::from(s.max(1)) * 4 / 3).max(1);
    let mut at = 0;
    Some(
        (0..steps.len())
            .map(|n| {
                if n > 0 {
                    at -= drift(steps[n - 1]);
                }
                at
            })
            .collect(),
    )
}

/// How far the yaw of a wipe's results hold has turned over the passes of
/// `steps`, or `None` off that hold.
///
/// From the end signal on the sequencer steps the yaw counter `ctx[+0x6DA]`
/// itself, `max(1, step >> 1)` a pass (`0x8004E728..0x8004E758`), and the
/// results frame's tail re-arms case 6 on the pose seat every pass
/// (`0x8004FC80..0x8004FC90`). A wipe's pose seat is the killing monster,
/// which takes the in-fight arm: yaw `counter - heading`. Once the results
/// table's own sweep has landed, each pass arms a gap of that one drift,
/// whose `ceil(gap / 12)` a vsync the walker closes inside the pass, so the
/// live yaw stands on its endpoint with the increment still in the table and
/// the frame a pass back stood the drift short of it.
/// `battle_jou_party_wipe_hold_retail` holds yaw `544` on the table `(1,
/// 544)` under counter `2044` at step `2`; the frame on screen stands on
/// `542` (a sweep of the seated yaw reads `.6764` / `.7878` / `.9219` /
/// `.9999` / `.7743` / `.6828` at `539` / `540` / `541` / `542` / `543` /
/// `544`).
///
/// `None` off a results frame, on a party pose seat (the battle-over arm's
/// script owns that yaw), while the yaw still walks its table, or where the
/// endpoint is not the counter less the seat's heading.
pub(super) fn results_counter_yaw_drift(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<i32> {
    if game_anchors::u32_at(ram, END_PHASE_WORD) != 5 || game_anchors::u16_at(ram, ctx + 0x6CE) != 1
    {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    if !(3..=7).contains(&seat) || game_anchors::u32_at(ram, CAMERA_OPTION) == 2 {
        return None;
    }
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat * 4);
    if !in_ram(actor) {
        return None;
    }
    let at = ctx + TWEEN_TABLE + 4;
    let inc = game_anchors::u16_at(ram, at) as i16;
    let end = game_anchors::u16_at(ram, at + 2);
    let live = game_anchors::u16_at(ram, 0x8007_B792);
    let law = game_anchors::u16_at(ram, ctx + 0x6DA)
        .wrapping_sub(game_anchors::u16_at(ram, actor + 0x46));
    if inc == 0 || live != end || (law.wrapping_sub(end)) & 0xFFF != 0 {
        return None;
    }
    // Only passes of the hold: the arming pass swept in from the fight's
    // framing ([`results_passes_back`] bounds the walk).
    Some(
        steps
            .iter()
            .map(|&s| i32::from(inc.signum()) * i32::from((s >> 1).max(1)))
            .sum(),
    )
}

/// The displayed pose of a walk-in body's capture one pass past arm 0, once
/// per style arm 0 may have rolled (`ctx[+0xD] = rand() % 4`, styles `0..=3`
/// in order), or `None` where the RAM does not hold that shape.
///
/// A walk-in body's arm 0 (PROT 0952 `0x801F71D0..0x801F72E8` on Bloody
/// Horns) stores the counter's `0x200` rung, turns the caster onto the
/// victim's body pair (`FUN_80019B28(victim[+0x40], victim[+0x3C],
/// caster[+0x38], caster[+0x34]) + 0x800`) and arms case 6 on it, ahead of
/// the pass's root motion; arm 1 does the same on every later pass on style
/// `1`. So a capture whose counter still stands within a rung of `0x200`
/// holds arm 1's first table, and the pass before it re-armed case 6 from the
/// caster's ring slot `2` on arm 0's style: yaw `0x200 - heading`, half a turn
/// on for an odd style, pitch `0x80` over TR y `0x400` for styles `2` and
/// `3` (`0` over `0x500` otherwise), the RAM's TR z, the focus that pair. The
/// walk back undoes the RAM's pass on its own increments and arm 0's on the
/// re-arm law to each style's endpoints (`d = 0xC`, the lower root).
///
/// `battle_tunnelc_xain_bloody_horns_2_mid_cast`'s film stands its displayed
/// frame on yaw `3105`, which the even styles land on exactly (arm 0 toward
/// `1612`); the RAM does not say which style, and the image child takes the
/// candidate nearest its own replay's pose (`LEGAIA_BATTLE_CAM_WALK_ENTRY`).
///
/// `None` off `0x70`, off module arm `1`, with the counter past the first
/// rung, or where the RAM's pass does not read as arm 1's case 6 (the
/// caster's heading off the bearing from ring slot `1`, or the yaw endpoint
/// off `0x200 + drift - heading` on style `1`).
pub(super) fn walk_entry_poses(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
) -> Option<[legaia_engine_camera::projection::BattleCamPose; 4]> {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    const RUNG: i32 = 0x200;
    if game_anchors::u8_at(ram, ctx + 7) != 0x70
        || game_anchors::u8_at(ram, ctx + 0x279) != 1
        || game_anchors::u8_at(ram, ctx + 0xD) != 1
        || steps.len() < 2
    {
        return None;
    }
    let step0 = steps[0].max(1);
    let drift =
        i32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(step0));
    let counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA));
    if counter != RUNG + drift {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let caster = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if seat > 7 || !in_ram(caster) {
        return None;
    }
    let victim_slot = u32::from(game_anchors::u8_at(ram, caster + 0x1DD));
    let victim = game_anchors::u32_at(ram, ACTOR_TABLE + victim_slot.min(7) * 4);
    if victim_slot > 7 || !in_ram(victim) {
        return None;
    }
    let ring = |k: u32| {
        let at = caster + POSITION_RING + k * 8;
        (
            game_anchors::u32_at(ram, at) as i32 as i16,
            game_anchors::u32_at(ram, at + 4) as i32 as i16,
        )
    };
    let (vx, vz) = (
        game_anchors::i16_at(ram, victim + 0x3C),
        game_anchors::i16_at(ram, victim + 0x40),
    );
    let heading = |k: u32| {
        let (x, z) = ring(k);
        i32::from(bearing_12bit_approx(vz, vx, z, x).wrapping_add(0x800) & 0xFFF)
    };
    let end_yaw = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 + 2));
    let facing = i32::from(game_anchors::u16_at(ram, caster + 0x46));
    if facing != heading(1) || (counter + 0x800 - facing - end_yaw) & 0xFFF != 0 {
        return None;
    }
    // The pose before the RAM's pass, then arm 0's re-arm undone per style.
    let p1 = displayed_cam_live_steps(ram, ctx, &steps[..1], false, [None; 9], [0; 9], false);
    let fs = i32::from(steps[1].max(1));
    let back = |pos: f32, end: f32, wrap: bool| {
        let w = if wrap {
            (end - pos + 2048.0).rem_euclid(4096.0) - 2048.0
        } else {
            end - pos
        } as i32;
        let inc = (w.abs() + (SHOT_TWEEN_DIVISOR - fs) - 1) / (SHOT_TWEEN_DIVISOR - fs);
        let p = pos - (w.signum() * fs * inc) as f32;
        if wrap { p.rem_euclid(4096.0) } else { p }
    };
    let (sx, sz) = ring(2);
    let h2 = heading(2);
    let tr_z = f32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 5 * 4 + 2) as i16);
    Some(std::array::from_fn(|style| {
        let tilted = style & 2 != 0;
        let half = if style & 1 != 0 { 0x800 } else { 0 };
        let yaw = ((RUNG - h2 + half).rem_euclid(4096)) as f32;
        legaia_engine_camera::projection::BattleCamPose {
            pitch: back(p1.pitch, if tilted { 128.0 } else { 0.0 }, true),
            yaw: back(p1.yaw, yaw, true),
            tr: [
                p1.tr[0],
                back(p1.tr[1], if tilted { 1024.0 } else { 1280.0 }, false),
                back(p1.tr[2], tr_z, false),
            ],
            focus: [
                back(p1.focus[0], f32::from(sx), false),
                p1.focus[1],
                back(p1.focus[2], f32::from(sz), false),
            ],
            roll: p1.roll,
        }
    }))
}

/// How far a component that landed on the RAM's pass stood from its endpoint
/// before that pass: the re-arm gave it `inc = ceil(gap / d)` and the pass's
/// `step * inc` reached the endpoint, so the gap lay in
/// `(inc - 1) * d + 1 ..= min(step * inc, inc * d)`. The table does not say
/// where in that range; the walk takes its middle. Over the retail films'
/// magic and strike bands every set increment on a zero gap had landed on
/// that pass (`0` of `~290` stood landed a pass earlier), where the middle
/// lands within a unit or two of the recorded pose and a zero walk `5` off
/// two passes back (median). `battle_balden_devil_pump_multi_cutter_mid_cast`:
/// pitch `64` on increment `1` stood at `59` on the displayed frame (its
/// film's own recording).
fn landed_first_pass(inc: i32, fs: i32, d: i32) -> i32 {
    let lo = (inc - 1) * d + 1;
    let hi = (fs * inc).min(inc * d);
    if lo > hi { inc } else { (lo + hi) / 2 }
}

/// The pose the near-camera ghost pass read for the displayed frame: one pass
/// behind `shown`, the pose that frame stands on
/// ([`World::tick_battle_camera_ghost`](legaia_engine_core::world::World)).
/// `further` is the same walk with one pass more.
///
/// Case 7's yaw sits `0x700` past its endpoint on the first pass that armed it
/// (`0x801D6700`), so a walk back beyond that is a pass of the earlier framing
/// the re-arm law does not describe, and the earlier framing had all but
/// landed: `battle_korb2_aluru_strike` stands on yaw `2188` under an endpoint
/// of `395`, one unit from where case 6 was resting. Such a pass holds `shown`.
///
/// A party seat's first swing dates its strike loop the same way: the
/// accumulator `ctx[+0x87C]` climbs `8 * step` a pass from the commit that
/// opened the loop (`ctx[+0x15] == 1`, the first swing), so a walk of
/// `further_vsyncs` past it reaches a pass before case 7 armed at all, where
/// the yaw-unwrap test cannot see it because the approach's framing sat
/// within `0x700` of the strike's. That pass holds `shown` too
/// (`battle_ropeway_party_noa_sonic_javelin_open`: accumulator `48`, the
/// further walk's yaw `2108` ghosts Vahn `17` units inside the radius where
/// retail's frame draws him solid; `shown`'s `1892` clears him by `43`).
pub(super) fn displayed_ghost_pose(
    ram: &[u8],
    ctx: u32,
    action_state: u8,
    shown: legaia_engine_camera::projection::BattleCamPose,
    further: legaia_engine_camera::projection::BattleCamPose,
    further_vsyncs: u32,
) -> legaia_engine_camera::projection::BattleCamPose {
    const CASE_7_UNWRAP: f32 = 0x700 as f32;
    if action_state == STRIKE_LOOP_STATE
        && game_anchors::u8_at(ram, ctx + 0x13) < 3
        && game_anchors::u8_at(ram, ctx + 0x15) == 1
        && game_anchors::u32_at(ram, ctx + 0x87C) < 8 * further_vsyncs
    {
        return shown;
    }
    if action_state == STRIKE_LOOP_STATE {
        let (live, end) = retail_cam_tween(ram, ctx);
        let dir = (end.yaw - live.yaw + 2048.0).rem_euclid(4096.0) - 2048.0;
        // Round the way the walk goes back, away from the endpoint.
        let moved = if dir < 0.0 {
            (further.yaw - end.yaw).rem_euclid(4096.0)
        } else {
            (end.yaw - further.yaw).rem_euclid(4096.0)
        };
        if moved > CASE_7_UNWRAP {
            return shown;
        }
    }
    further
}

/// The pose the displayed frame of a walking round prompt stands on, off
/// retail's own table: the arm's table is linear, so `lag` frames back is the
/// live word less `lag` increments, on each component still short of its
/// endpoint ([`displayed_menu_glide_left`]). A component that has landed with
/// an increment still in the table reads `NaN`: the table no longer says when
/// it landed, so the engine's arm keeps it (pitch `3` a frame reaches `32`
/// well ahead of the translation). The yaw is the orbit's.
pub(super) fn displayed_menu_glide_pose(
    ram: &[u8],
    ctx: u32,
    lag: u16,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    displayed_menu_glide_left(ram, ctx, lag)?;
    let (live, end) = retail_cam_tween(ram, ctx);
    let inc = |k: u32| f32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4) as i16).abs();
    let back = |l: f32, e: f32, k: u32| {
        let gap = e - l;
        if gap == 0.0 {
            if inc(k) == 0.0 { l } else { f32::NAN }
        } else {
            l - gap.signum() * inc(k) * f32::from(lag)
        }
    };
    Some(legaia_engine_camera::projection::BattleCamPose {
        pitch: back(live.pitch, end.pitch, 0),
        yaw: live.yaw,
        tr: [3u32, 4, 5].map(|k| {
            let i = (k - 3) as usize;
            back(live.tr[i], end.tr[i], k)
        }),
        focus: [6u32, 7, 8].map(|k| {
            let i = (k - 6) as usize;
            back(live.focus[i], end.focus[i], k)
        }),
        roll: 0.0,
    })
}

/// The live pose the displayed frame was drawn at under a **module shot**:
/// retail's live camera walked back along a tween table built once.
///
/// Whether retail's camera is still walking a table on its angles or focus
/// (`0x8007B790` / `0x8007B792`, `0x80089118..0x80089120` off their tween
/// endpoints), or on its translation.
///
/// A drift can move the eye off a landed table, so an eye component off its
/// endpoint alone does not say the table walks. The walker `FUN_8002149C`
/// adds `increment * step` to each translation word and stores the endpoint
/// back once the word passes it in the increment's direction
/// (`0x80021598..0x800215C8`), so while its task lives a component short of
/// its endpoint stands on the increment's side of it. A component counts as
/// walking when it stands there more than one increment out: PROT 0946's
/// Big Wave dolly (arm 4, TR z `z / 2` to `2z` over `0x100` frames) moves the
/// eye alone, and `battle_noaru_slippery_v2_big_wave_mid_cast` holds TR z
/// `4928` on increment `28` with `4595` to go, its angles and focus home.
pub(super) fn module_shot_walking(ram: &[u8], ctx: u32) -> bool {
    let live = [
        (0u32, game_anchors::u16_at(ram, 0x8007_B790), 0xFFFu16),
        (1, game_anchors::u16_at(ram, 0x8007_B792), 0xFFF),
        (6, game_anchors::u16_at(ram, 0x8008_9118), 0xFFFF),
        (7, game_anchors::u16_at(ram, 0x8008_911C), 0xFFFF),
        (8, game_anchors::u16_at(ram, 0x8008_9120), 0xFFFF),
    ];
    let angles_or_focus = live.iter().any(|&(k, v, mask)| {
        let end = game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2);
        v & mask != end & mask
    });
    let eye = [(3u32, 0x8008_40B8u32), (4, 0x8008_40BC), (5, 0x8008_40C0)]
        .iter()
        .any(|&(k, va)| {
            let at = ctx + TWEEN_TABLE + k * 4;
            let inc = i32::from(game_anchors::u16_at(ram, at) as i16);
            let end = i32::from(game_anchors::u16_at(ram, at + 2) as i16);
            let gap = end - game_anchors::u32_at(ram, va) as i32;
            inc != 0 && gap.signum() == inc.signum() && gap.abs() > inc.abs()
        });
    angles_or_focus || eye
}

/// Whether a `0x70` capture's camera walks a shot its module built once:
/// arm 0 has run (`ctx[+0x279]` past `0`), the table still walks
/// ([`module_shot_walking`]), and the body's arm does not re-arm its shot
/// every pass (`cast_module_camera::capture_shot_rearms_every_pass`). Such a
/// table moves `increment * step` a pass, which
/// [`displayed_module_cam_live`] walks back; the re-arm law of
/// [`displayed_cam_live_steps`] does not describe it.
pub(super) fn module_shot_walks_once(ram: &[u8], ctx: u32) -> bool {
    if game_anchors::u8_at(ram, ctx + 7) != 0x70
        || game_anchors::u8_at(ram, ctx + 0x279) == 0
        || !module_shot_walking(ram, ctx)
    {
        return false;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    !(in_ram(actor)
        && legaia_engine_cast::cast_module_ticks::capture_body_for_action(game_anchors::u8_at(
            ram,
            actor + 0x1DF,
        ))
        .is_some_and(|(entry, body)| {
            legaia_engine_cast::cast_module_camera::capture_shot_rearms_every_pass(
                entry,
                body,
                game_anchors::u8_at(ram, ctx + 0x279),
            )
        }))
}

/// Whether a magic-band capture holds the animation chain's **terminator
/// pass**: the `0x2A` pass that meets the queue's `0xFF` stores `0x2B` and
/// calls neither `FUN_801DC0A0` nor `FUN_801D5854` (`0x801E4774..0x801E479C`),
/// so it re-arms no framing while the walker `FUN_8002149C` still steps the
/// table the pass before armed. Both passes of the display lag therefore
/// moved `increment * step` on the one table the RAM holds, not the widening
/// share [`displayed_cam_live_steps`] walks for a table re-armed every pass.
///
/// The RAM says which pass it is through its own table: the largest moving
/// increment `inc` is not what a re-arm on the RAM's pass would have stored
/// (`ceil((gap + step * inc) / 0xC) != inc`), and is what one stored a pass
/// earlier (`ceil((gap + 2 * step * inc) / 0xC) == inc`).
/// `battle_garmel_zenoir_fire_claw_mid_cast` holds yaw `3311` on increment
/// `12` with `70` to go at step `3`: a re-arm there stores `9`, one a pass
/// back stores `12`. Walked back on the table the frame draws at yaw `3239`
/// (`image` `.995`); the re-arm law's `3209` reads `.797`.
pub(super) fn chain_terminator_pass(ram: &[u8], ctx: u32, action_state: u8, step: u8) -> bool {
    if action_state != 0x2B {
        return false;
    }
    let raw_live = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) as i16),
        i32::from(game_anchors::u16_at(ram, 0x8007_B792) as i16),
        0,
        game_anchors::u32_at(ram, 0x8008_40B8) as i32,
        game_anchors::u32_at(ram, 0x8008_40BC) as i32,
        game_anchors::u32_at(ram, 0x8008_40C0) as i32,
        game_anchors::u32_at(ram, 0x8008_9118) as i32,
        game_anchors::u32_at(ram, 0x8008_911C) as i32,
        game_anchors::u32_at(ram, 0x8008_9120) as i32,
    ];
    let Some((inc, gap)) = (0..9u32)
        .filter(|&k| k != 2)
        .map(|k| {
            let at = ctx + TWEEN_TABLE + k * 4;
            let inc = i32::from(game_anchors::u16_at(ram, at) as i16).abs();
            let end = game_anchors::u16_at(ram, at + 2) as i16;
            (
                inc,
                i32::from(end.wrapping_sub(raw_live[k as usize] as i16)).abs(),
            )
        })
        .filter(|&(inc, gap)| inc > 0 && gap > 0)
        .max_by_key(|&(inc, _)| inc)
    else {
        return false;
    };
    let fs = i32::from(step.max(1));
    let rearm = |before: i32| (before + SHOT_TWEEN_DIVISOR - 1) / SHOT_TWEEN_DIVISOR;
    rearm(gap + fs * inc) != inc && rearm(gap + 2 * fs * inc) == inc
}

/// The tween length of the module shot a `0x70` capture's table holds, where
/// a module arm built one shot of a known length: PROT 0962's charge bodies
/// (`0xA2..=0xA4`) waiting in arm 3, whose table is the wind-up shot arm 2
/// built ([`legaia_engine_cast::cast_module_camera::WIND_UP_SHOT_FRAMES`]);
/// arm 3 only drifts it until its own pass frames through case 8. `None`
/// elsewhere: the walk back is not bounded.
///
/// `koru_blade_breath_mid_cast` holds that table two frame-step units in
/// (yaw `99` a unit with `979` to go, TR z `402` with `4009`): one pass at
/// step `2`. Walked back two passes (yaw `1970`) its frame read `image`
/// `.823`; at the shot's origin (yaw `2168`, where the doc's walk-in film
/// swings the framing) `.943`.
#[cfg(test)]
pub(super) fn module_shot_frames(ram: &[u8], ctx: u32) -> Option<i32> {
    module_shot(ram, ctx).map(|s| s.frames)
}

/// A module shot of a known length ([`module_shot_frames`]) and what the
/// framing before its arm did.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) struct KnownModuleShot {
    /// The builder's tween length (`inc = ceil(gap / frames)`).
    pub frames: i32,
    /// Whether the framing the arm cut away from was still walking on the
    /// passes before it. PROT 0962's wind-up shot sets out from the walk-in's
    /// case-6 follow, which had landed (the walk back stops at the shot's
    /// origin); Kiss of Death's arm 0 (PROT 0955, `0xC` frames,
    /// `kiss_of_death_camera`) sets out from the magic-capture fade `0x6F`,
    /// which re-arms case 6 on every pass and was still closing.
    pub prior_walks: bool,
}

/// The shot [`module_shot_frames`] names, with its prior framing.
///
/// `battle_map01_lippian_kiss_of_death_mid_cast` holds arm 0's table two
/// frame-step units in (pitch `3` a unit with `26` to go, TR z `301` with
/// `3005`): the arm built it on the RAM's pass, which ran at step `2` (the
/// history's newest entry, `0x2BC`, names the step-`4` pass to come). The
/// frame on screen stood on the fade's framing one pass earlier still. Taken
/// to the shot's origin the still read `image` `.890`, two passes on the
/// unbounded walk `.911`, and with the fade's pass walked at the table's own
/// increments on its step `.953` (a sweep of the walk back peaks there, `.942`
/// a half pass either side). The fade's own case-6 endpoint is not in the
/// RAM, so its pass walks on the shot's increments: a stand-in fit to the
/// frame, not a law.
pub(super) fn module_shot(ram: &[u8], ctx: u32) -> Option<KnownModuleShot> {
    if game_anchors::u8_at(ram, ctx + 7) != 0x70 {
        return None;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) {
        return None;
    }
    let action = game_anchors::u8_at(ram, actor + 0x1DF);
    let phase = game_anchors::u8_at(ram, ctx + 0x279);
    if phase == 3 && (0xA2..=0xA4).contains(&action) {
        return Some(KnownModuleShot {
            frames: i32::from(legaia_engine_cast::cast_module_camera::WIND_UP_SHOT_FRAMES),
            prior_walks: false,
        });
    }
    if phase == 1 && action == KISS_OF_DEATH {
        return Some(KnownModuleShot {
            frames: i32::from(
                legaia_engine_cast::cast_module_camera::KISS_OF_DEATH_ARM0_SHOT_FRAMES,
            ),
            prior_walks: true,
        });
    }
    // Glare's arm 0 (PROT 0940, `0xC` frames) sets out from the fade as Kiss
    // of Death's does. Only before arm 1's first pass, which drains the word
    // and adds its own drift to the eye ([`displayed_module_drift_live`]).
    use legaia_engine_cast::cast_module_camera as cmc;
    (phase == 1
        && action == GLARE
        && cmc::capture_countdown_va(action)
            .is_some_and(|va| game_anchors::u32_at(ram, va) as i32 == cmc::GLARE_COUNTDOWN_SEED))
    .then_some(KnownModuleShot {
        frames: i32::from(cmc::GLARE_ARM0_SHOT_FRAMES),
        prior_walks: true,
    })
}

/// Kiss of Death's action id (PROT 0955's body `0x6E`).
const KISS_OF_DEATH: u8 = 0x6E;
/// Glare's action id (PROT 0940's body `0x801F69F8`).
const GLARE: u8 = 0x3C;

/// Where the magic-capture fade `0x6F` aims each component of its case-6
/// re-arm, in the walker's raw space, for the passes a module shot's walk
/// back crosses before the arm that built it: pitch `0`, TR y `0x500`, TR z
/// the prescaled `ctx[+0x6D0]` the fade's ramp left, and the focus (stored
/// negated) on the caster's live pair `+0x34 / +0x38` - the in-fight arm's
/// style-`0` / `1` pose (`0x801D64C4`). The yaw is left out: the style the
/// fade rolled is not in the RAM (`0x70` stores `1` over it), and neither of
/// the two captures fits the style-`0` yaw.
///
/// `None` unless the shot's origin already stands on the fade's TR y and
/// pitch, which a style-`2` / `3` fade (TR y `0x400`, pitch `0x80`) does not.
fn fade_prior_ends(ram: &[u8], ctx: u32, origin: &[i32; 9]) -> Option<[Option<i32>; 9]> {
    if origin[0] & 0xFFF != 0 || origin[4] != ACTION_FADE_TR_Y {
        return None;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) {
        return None;
    }
    let depth = i32::from(game_anchors::u16_at(ram, ctx + 0x6D0));
    let mut ends = [None; 9];
    ends[0] = Some(0);
    ends[4] = Some(ACTION_FADE_TR_Y);
    ends[5] = Some((depth << 8) / 0xA0);
    ends[6] = Some(-i32::from(game_anchors::u16_at(ram, actor + 0x34) as i16));
    ends[8] = Some(-i32::from(game_anchors::u16_at(ram, actor + 0x38) as i16));
    Some(ends)
}

/// The yaw the fade's case-6 re-arm aimed at on the passes before the
/// module shot's arm: `ctx[+0x6DA] - facing` (`0x801D64C4`), half a turn
/// on for an odd style. The capture band stores style `1` over the one the
/// fade rolled, so the style is read off the pose: the fade re-armed the
/// same endpoint every pass, so the shot's origin stands near it, and of
/// the two candidates the one within a quarter turn of the origin is the
/// fade's. The yaw counter is taken back by the newest pass's drift (the
/// prologue's `max(1, 4 * step / 3)`, `0x801E29E4..0x801E2A24`).
fn fade_prior_yaw_end(ram: &[u8], ctx: u32, origin_yaw: i32, steps: &[u8]) -> Option<i32> {
    // The yaw's walk back is as long as the gap is wide, so it takes the
    // fade only on a history whose two newest passes ran at its rung.
    if pass_steps(ram) != [frame_step(ram); 2] {
        return None;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) {
        return None;
    }
    let drift: i32 = steps
        .iter()
        .take(1)
        .map(|&s| {
            i32::from(legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment(s))
        })
        .sum();
    let counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA)) - drift;
    let facing = i32::from(game_anchors::u16_at(ram, actor + 0x46));
    let base = (counter - facing).rem_euclid(4096);
    let near = |e: i32| ((e - origin_yaw + 2048).rem_euclid(4096) - 2048).abs();
    let pick = [base, (base + 0x800) & 0xFFF]
        .into_iter()
        .min_by_key(|&e| near(e))?;
    (near(pick) < 0x400).then_some(pick)
}

/// Case 6's in-fight TR y (`li v1,0x500` ahead of `0x801D64C4`).
const ACTION_FADE_TR_Y: i32 = 0x500;

/// A slot-B arm calls the builder `FUN_801D829C` on the pass it runs and
/// never again, so the table the RAM holds is the one every pass since has
/// walked: each pass moved a component `increment * frame_step` toward its
/// endpoint (`FUN_8002149C`), and the pass before stood exactly that much
/// further back - not the widening share [`displayed_cam_live_steps`] walks
/// for a table re-armed every pass. A component already on its endpoint is
/// left there: when it landed is not in the table.
///
/// `steps` are the passes to walk back, each on its own frame step, newest
/// first.
pub(super) fn displayed_module_cam_live(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
) -> legaia_engine_camera::projection::BattleCamPose {
    let (live, _) = retail_cam_tween(ram, ctx);
    let mut vsyncs: i32 = steps.iter().map(|&s| i32::from(s.max(1))).sum();
    let raw_live: [i32; 9] = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) as i16),
        i32::from(game_anchors::u16_at(ram, 0x8007_B792) as i16),
        0,
        game_anchors::u32_at(ram, 0x8008_40B8) as i32,
        game_anchors::u32_at(ram, 0x8008_40BC) as i32,
        game_anchors::u32_at(ram, 0x8008_40C0) as i32,
        game_anchors::u32_at(ram, 0x8008_9118) as i32,
        game_anchors::u32_at(ram, 0x8008_911C) as i32,
        game_anchors::u32_at(ram, 0x8008_9120) as i32,
    ];
    let table = |k: u32| {
        let at = ctx + TWEEN_TABLE + k * 4;
        let inc = i32::from(game_anchors::u16_at(ram, at) as i16).abs();
        let end = game_anchors::u16_at(ram, at + 2) as i16;
        (
            inc,
            i32::from(end.wrapping_sub(raw_live[k as usize] as i16)),
        )
    };
    // A shot whose length is known has walked `frames - ceil(gap / inc)`
    // frame-step units since its arm built it (the builder's `inc =
    // ceil(gap / frames)`, read on the component that moves furthest a
    // unit); the frame before the arm stood on the framing the shot set out
    // from, which is the table's own origin, so the walk back stops there.
    let mut fade_walked = None;
    if let Some(shot) = module_shot(ram, ctx)
        && let Some((inc, gap)) = (0..9u32)
            .filter(|&k| k != 2)
            .map(table)
            .filter(|&(inc, gap)| inc > 0 && gap != 0)
            .max_by_key(|&(inc, _)| inc)
    {
        let left = (gap.abs() + inc - 1) / inc;
        let walked = (shot.frames - left).max(0);
        if shot.prior_walks && walked > 0 && vsyncs > walked {
            fade_walked = Some(walked);
        }
        vsyncs = if shot.prior_walks && walked > 0 && vsyncs > walked {
            // The pass that armed the shot walked `walked` units on its own
            // step; the passes before it ran on the framing it cut from.
            walked
                + steps
                    .iter()
                    .skip(1)
                    .map(|&s| i32::from(s.max(1)))
                    .sum::<i32>()
        } else {
            vsyncs.min(walked)
        };
    }
    let mut back = [0i32; 9];
    for k in (0..9u32).filter(|&k| k != 2) {
        let (inc, gap) = table(k);
        if inc == 0 || gap == 0 {
            continue;
        }
        back[k as usize] = gap.signum() * inc * vsyncs;
    }
    // The passes before the arm ran on the fade's case-6 re-arm, which
    // closes a share of its own gap each pass, not the shot's increment:
    // walked back from the shot's origin, each steps `fs * ceil(gap / (0xC -
    // fs))` away from the fade's endpoint, the inverse of the re-arm
    // ([`displayed_cam_live_steps`]). `battle_map01_lippian_kiss_of_death_mid_cast`
    // reads `image` `.950` on the shot's increments and `.999` on the fade;
    // `battle_uru2_nurga_glare_mid_cast` `.957` and `.973`.
    if let Some(walked) = fade_walked {
        let origin: [i32; 9] = std::array::from_fn(|k| {
            let (inc, gap) = table(k as u32);
            raw_live[k] - gap.signum() * inc * walked
        });
        if let Some(mut ends) = fade_prior_ends(ram, ctx, &origin) {
            ends[1] = fade_prior_yaw_end(ram, ctx, origin[1], steps);
            for k in (0..9usize).filter(|&k| k != 2) {
                let Some(end) = ends[k] else { continue };
                let mut pos = origin[k];
                for &s in steps.iter().skip(1) {
                    let fs = i32::from(s.max(1)).min(SHOT_TWEEN_DIVISOR - 1);
                    // The angles are 12-bit: the endpoint nearest the pose.
                    let to = if k < 2 {
                        (end - pos + 2048).rem_euclid(4096) - 2048
                    } else {
                        end - pos
                    };
                    pos -= to.signum()
                        * fs
                        * ((to.abs() + SHOT_TWEEN_DIVISOR - fs - 1) / (SHOT_TWEEN_DIVISOR - fs));
                }
                back[k] = raw_live[k] - pos;
            }
        }
    }
    let ang = |v: f32, k: usize| (v - back[k] as f32).rem_euclid(4096.0);
    legaia_engine_camera::projection::BattleCamPose {
        pitch: ang(live.pitch, 0),
        yaw: ang(live.yaw, 1),
        tr: [
            live.tr[0] - back[3] as f32,
            live.tr[1] - back[4] as f32,
            live.tr[2] - back[5] as f32,
        ],
        focus: [
            live.focus[0] + back[6] as f32,
            live.focus[1] + back[7] as f32,
            live.focus[2] + back[8] as f32,
        ],
        roll: 0.0,
    }
}

/// Whether the RAM's tween table holds an increment for a pitch or eye word
/// that stands on its endpoint: armed off it, and not armed since (the
/// builder's `ceil(|gap| / d)` is `0` on no gap, `0x801D8438..0x801D8474`).
pub(super) fn table_holds_a_landed_word(ram: &[u8], ctx: u32) -> bool {
    [
        (0u32, game_anchors::u16_at(ram, 0x8007_B790)),
        (4, game_anchors::u32_at(ram, 0x8008_40BC) as u16),
        (5, game_anchors::u32_at(ram, 0x8008_40C0) as u16),
    ]
    .iter()
    .any(|&(k, live)| {
        let at = ctx + TWEEN_TABLE + k * 4;
        game_anchors::u16_at(ram, at) != 0 && game_anchors::u16_at(ram, at + 2) == live
    })
}

/// A capture-band `0x70` arm that writes the camera globals itself on every
/// pass, ahead of its gate, while no shot of its own walks: the frame the
/// display shows stood that drift times the vsyncs back, not on the table.
/// PROT 0963's arm 1 (`0x801F6C34..0x801F6C8C`) subtracts `step << 8` from
/// TR z, adds `step << 4` to TR y and `step << 3` off the pitch on every
/// pass; the table the RAM holds is arm 0's one-frame cut, whose increments
/// are its whole gap, and walked back on them the displayed TR z stood at
/// `-136662` (`battle_noaru_songi_genocidal_cannon_mid_cast`, a frame of
/// nothing but the HUD). `None` off a director's arm with a per-pass drift.
///
/// The drift is read off the body's camera director
/// (`cast_module_camera::capture_camera_director`) on a held pass: every
/// director computes its every-pass drift before its gate, in vsync units.
pub(super) fn displayed_module_drift_live(
    ram: &[u8],
    ctx: u32,
    action_state: u8,
    steps: &[u8],
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    use legaia_engine_cast::cast_module_camera as cam;
    if action_state != 0x70 {
        return None;
    }
    let seat = game_anchors::u8_at(ram, ctx + 0x13);
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + u32::from(seat.min(7)) * 4);
    if !in_ram(actor) {
        return None;
    }
    let (entry, body) = legaia_engine_cast::cast_module_ticks::capture_body_for_action(
        game_anchors::u8_at(ram, actor + 0x1DF),
    )?;
    let direct = cam::capture_camera_director(entry, body)?;
    let phase = game_anchors::u8_at(ram, ctx + 0x279);
    let mut st = cam::ModuleCamState {
        countdown: cam::ModuleCountdown(i32::MAX / 2, 0),
        ..Default::default()
    };
    let arm = direct(&mut st, phase, cam::ModuleCamSeats::default());
    // Only an arm the held pass leaves alone otherwise: a shot or a pose
    // store on the same pass moves the table the walk would read.
    if !arm.hold || arm.shot.is_some() || arm.pose_set.is_some() {
        return None;
    }
    let d = arm.drift?;
    // The walker still stepping a component the drift moves would have
    // pulled it onto its endpoint (it lands inside one increment): a gap
    // wider than the increment is a shot still walking under the drift
    // (PROT 0940's arm 1 drifts while arm 0's twelve-frame shot walks), which
    // the table walk-back reads.
    let step = i32::from(steps.iter().copied().max().unwrap_or(1).max(1));
    let raw = |va: u32| game_anchors::u32_at(ram, va) as i32;
    let live_raw = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) as i16),
        i32::from(game_anchors::u16_at(ram, 0x8007_B792) as i16),
        0,
        raw(0x8008_40B8),
        raw(0x8008_40BC),
        raw(0x8008_40C0),
    ];
    let moved = [d.pitch, d.yaw, 0, d.tr_x, d.tr_y, d.tr_z];
    let walking = (0..6u32).filter(|&k| moved[k as usize] != 0).any(|k| {
        let at = ctx + TWEEN_TABLE + k * 4;
        let inc = i32::from(game_anchors::u16_at(ram, at) as i16).abs();
        let end = game_anchors::u16_at(ram, at + 2) as i16;
        let gap = i32::from(end.wrapping_sub(live_raw[k as usize] as i16)).abs();
        inc != 0 && gap > inc * step
    });
    if walking {
        return None;
    }
    let (live, _) = retail_cam_tween(ram, ctx);
    let vsyncs: f32 = steps.iter().map(|&s| f32::from(s.max(1))).sum();
    Some(legaia_engine_camera::projection::BattleCamPose {
        pitch: (live.pitch - f32::from(d.pitch) * vsyncs).rem_euclid(4096.0),
        yaw: (live.yaw - f32::from(d.yaw) * vsyncs).rem_euclid(4096.0),
        tr: [
            live.tr[0] - f32::from(d.tr_x) * vsyncs,
            live.tr[1] - f32::from(d.tr_y) * vsyncs,
            live.tr[2] - f32::from(d.tr_z) * vsyncs,
        ],
        focus: live.focus,
        roll: 0.0,
    })
}

/// The strike loop's framing case (`jal 0x801D5854` with `a1 = 7` at
/// `0x801E36E8`), armed on every `0x1E` pass.
const STRIKE_LOOP_STATE: u8 = 0x1E;
/// The return state: each held pass re-arms case 7 on the attacker's and the
/// target's body pairs as the strike loop does (`li a1,0x7` at `0x801E56BC`),
/// while the attacker walks back.
pub(super) const RETURN_STATE: u8 = 0x20;
/// A monster's walk clip `+0x1D9` (the tag-`1` entry, `ActionSteer::walk_clock`).
const WALK_CLIP: u8 = 1;
/// The anim-cursor ring (`+0x17A`, one halfword a pass, slot `0` live).
const CURSOR_RING: u32 = 0x17A;
/// Case 7's focus endpoint off the midpoint the RAM's arm read, within which
/// the walker's body pair is taken as the one the framing read.
const STRIKE_FOCUS_FIT: i32 = 4;

/// The body pair the RAM's own case-7 arm framed the acting seat on, where it
/// is not the one the RAM holds: `(seat, body)`.
///
/// State `0x1E` re-arms case 7 every pass on the midpoint of the attacker's and
/// the target's body pairs, read ahead of the pass's draw, so the arm framed
/// the pair the previous pass's decode left ([`super::framing_body`]). A state
/// saved after the draw holds the new decode instead, and across a clip commit
/// the two stand far apart: `battle_garmel_party_vahn_hyper_elbow_mid` holds
/// Vahn's body `(214, -87)` on Hyper Elbow's first keyframe, where the arm read
/// `(156, -48)` on the clip before (cursor `120`, decoded on the clip-record
/// ring's own entry) - the endpoint `(44, -13)` is that pair's midpoint with
/// the target's `(-68, 24)`. Standing the image child's attacker on the RAM's
/// pair armed its framing `40` units off retail's endpoint, and the alignment
/// carried that gap into the focus.
///
/// `Some` only off the strike loop's arm when slot `1`'s decode is the pair the
/// RAM's focus endpoint names and the RAM's own pair is not.
pub(super) fn strike_framed_body(ram: &[u8], ctx: u32) -> Option<(u32, [i16; 2])> {
    if game_anchors::u8_at(ram, ctx + 7) != STRIKE_LOOP_STATE {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if seat > 7 || !in_ram(actor) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    let target_body = [
        i32::from(game_anchors::i16_at(ram, target + 0x3C)),
        i32::from(game_anchors::i16_at(ram, target + 0x40)),
    ];
    // The focus records hold the midpoint negated.
    let end = |k: u32| i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16);
    let fits = |b: [i16; 2]| {
        [(6u32, 0usize), (8, 1)].iter().all(|&(k, i)| {
            (-end(k) - (i32::from(b[i]) + target_body[i]) / 2).abs() <= STRIKE_FOCUS_FIT
        })
    };
    let held = [
        game_anchors::i16_at(ram, actor + 0x3C),
        game_anchors::i16_at(ram, actor + 0x40),
    ];
    if fits(held) {
        return None;
    }
    let framed = super::framing_body::body_pair_on_ring_slot(ram, actor, 1)?;
    fits(framed).then_some((seat, framed))
}

/// How far the strike loop's focus endpoint stood, on the pass before the
/// RAM's, from the RAM's own - [`displayed_cam_live_steps`]'s `end_shift`,
/// in the walker's raw space - while the acting seat still walks.
///
/// State `0x1E` re-arms case 7 every pass, its focus the midpoint of the
/// attacker's and the target's body pairs (`post_action::recover_framing`).
/// A pass frames the body pair the previous pass's decode left
/// ([`super::framing_body`]), so the RAM's arm read the attacker on the
/// position ring's slot `1` with the pose at the cursor ring's slot `1`,
/// and the pass before it slot `2`. A monster captured still on its walk
/// clip moves between the two, and the endpoint that pass chased stood half
/// that move from the RAM's: `battle_retona_king_frog_strike`'s Frog walked
/// `32` units of z between them, its focus endpoint `16` off.
///
/// The yaw endpoint moves too (the counter's drift, the heading the walker
/// re-faced onto) by a few units a pass: the drift is
/// [`case6_counter_yaw_drift`]'s, a turn the rings read [`walk_heading`]'s.
///
/// A party seat's strike is [`party_strike_end_shift`].
///
/// `None` off the strike loop, off a monster's walk clip, on a seat that has not moved over those
/// slots, or when the RAM's focus endpoint is not the midpoint of the body
/// pair slot `1` names and the target's (another framing owns the table).
pub(super) fn walker_end_shift(ram: &[u8], ctx: u32) -> Option<[i32; 9]> {
    let state = game_anchors::u8_at(ram, ctx + 7);
    if state != STRIKE_LOOP_STATE && state != RETURN_STATE {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    // A monster on its walk clip: a swing's own root motion moves the body
    // pair too, but the frame of a seat on its strike clip is drawn from
    // the replay's pose (`battle_map03_grude_strike` read `.982` to `.980`
    // walked back against it).
    if state == RETURN_STATE
        && let Some(shift) = return_target_end_shift(ram, ctx, actor)
    {
        return Some(shift);
    }
    if seat < 3 {
        return party_strike_end_shift(ram, ctx, actor, state == STRIKE_LOOP_STATE);
    }
    if !(3..=7).contains(&seat)
        || !in_ram(actor)
        || game_anchors::u8_at(ram, actor + 0x1D9) != WALK_CLIP
    {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    let ring = |k: u32| {
        let at = actor + POSITION_RING + k * 8;
        [
            game_anchors::u32_at(ram, at) as i32 as i16 as i32,
            game_anchors::u32_at(ram, at + 4) as i32 as i16 as i32,
        ]
    };
    if ring(1) == ring(2) {
        return None;
    }
    let live = [
        i32::from(game_anchors::i16_at(ram, actor + 0x34)),
        i32::from(game_anchors::i16_at(ram, actor + 0x38)),
    ];
    // The body pair the decode of cursor-ring slot `k` left, on the live
    // pair position-ring slot `k` holds.
    let body = |k: u32| {
        let cursor = game_anchors::u16_at(ram, actor + CURSOR_RING + k * 2);
        let b = super::framing_body::body_pair_at(ram, actor, cursor)?;
        let p = ring(k);
        Some([
            i32::from(b[0]) - live[0] + p[0],
            i32::from(b[1]) - live[1] + p[1],
        ])
    };
    let target_body = [
        i32::from(game_anchors::i16_at(ram, target + 0x3C)),
        i32::from(game_anchors::i16_at(ram, target + 0x40)),
    ];
    let (b1, b2) = (body(1)?, body(2)?);
    // The focus records hold the midpoint negated.
    let end = |k: u32| i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16);
    let fits = [(6u32, 0usize), (8, 1)]
        .iter()
        .all(|&(k, i)| (-end(k) - (b1[i] + target_body[i]) / 2).abs() <= STRIKE_FOCUS_FIT);
    if !fits {
        return None;
    }
    let mut shift = [0i32; 9];
    shift[6] = -((b2[0] - b1[0]) / 2);
    shift[8] = -((b2[1] - b1[1]) / 2);
    Some(shift)
}

/// [`walker_end_shift`] on a return pass that armed case 8: its focus is the
/// target's body pair alone (`FUN_801D5854` case 8 on a target in its
/// knockdown or get-up clip, or a dying one a party seat faces;
/// `0x801E5660..0x801E56B4`), so the endpoint the pass before the RAM's
/// chased stood where the target's knock-back had it then - the whole of its
/// move between ring slots `1` and `2`, not half of it as case 7's midpoint
/// takes. `battle_melee_hit_spark`'s Skeleton slid `35` units of z between
/// the two, `rim_elm_gimard_seru_capture_before`'s Gimard `29`.
///
/// `None` when the RAM's focus endpoint is not the target's slot-`1` pair
/// (case 7 owns the table, or another framing), or when the target did not
/// move.
fn return_target_end_shift(ram: &[u8], ctx: u32, actor: u32) -> Option<[i32; 9]> {
    if !in_ram(actor) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    if target_slot > 7 {
        return None;
    }
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot * 4);
    if !in_ram(target) {
        return None;
    }
    let body = |k: u32| {
        super::framing_body::body_pair_on_ring_slot(ram, target, k).map(|b| b.map(i32::from))
    };
    let t2 = body(2)?;
    // The focus records hold the endpoint negated.
    let end = |k: u32| i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16);
    let fits = |t: [i32; 2]| {
        [(6u32, 0usize), (8, 1)]
            .iter()
            .all(|&(k, i)| (-end(k) - t[i]).abs() <= STRIKE_FOCUS_FIT)
    };
    // Case 8 copies the target's held pair into the endpoint (`0x801D67D0`
    // on), so the endpoint is what the RAM's arm read. Slot `1` stands in for
    // it where it decodes; a slot that ran into its own loop decodes on the
    // blend toward the clip's first frame, not the pose the pass held, and
    // then a target at rest since (its held pair still the endpoint) names
    // the arm's pair by the endpoint itself
    // (`minigame_muscle_dome_retail_tornado_flame`: Red Piura's slot `1`
    // decodes `781` past its loop, the endpoint and its held pair `957`).
    let t1 = match body(1) {
        Some(t1) if fits(t1) => t1,
        _ if super::framing_body::slot_loops(ram, target, 1)
            && fits([
                i32::from(game_anchors::i16_at(ram, target + 0x3C)),
                i32::from(game_anchors::i16_at(ram, target + 0x40)),
            ]) =>
        {
            [-end(6), -end(8)]
        }
        _ => return None,
    };
    if t1 == t2 {
        return None;
    }
    let mut shift = [0i32; 9];
    shift[6] = -(t2[0] - t1[0]);
    shift[8] = -(t2[1] - t1[1]);
    Some(shift)
}

/// [`walker_end_shift`] for a party seat's strike loop: the swing's root
/// motion carries the attacker's body pair, and its hits knock the target's
/// back, so both halves of case 7's midpoint move between passes. Each comes
/// off the actor's own rings ([`super::framing_body::body_pair_on_ring_slot`]):
/// the RAM's arm read slot `1` of both, the pass before slot `2`.
/// `battle_jou_party_gala_chain_mid`'s focus endpoint z stood `19` on the
/// RAM's arm and `-10` / `-36` on the two before it (a PCSX-Redux film of the
/// same chain), the attacker carrying `-19` / `-22` of each step and the
/// target the rest.
///
/// `None` when either ring does not decode, when the RAM's focus endpoint
/// is not the midpoint of the two slot-`1` pairs (another framing owns the
/// table), or when neither body moved.
fn party_strike_end_shift(ram: &[u8], ctx: u32, actor: u32, strike_loop: bool) -> Option<[i32; 9]> {
    if !in_ram(actor) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    if target_slot > 7 {
        return None;
    }
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot * 4);
    if !in_ram(target) {
        return None;
    }
    let body = |a: u32, k: u32| {
        super::framing_body::body_pair_on_ring_slot(ram, a, k).map(|b| b.map(i32::from))
    };
    let (a1, a2) = (body(actor, 1)?, body(actor, 2)?);
    let (t1, t2) = (body(target, 1)?, body(target, 2)?);
    // The focus records hold the midpoint negated.
    let end = |k: u32| i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16);
    // The decode turns each pose by the RAM's heading, not the one its own
    // pass stood on, so the arm's pair is also taken as the RAM holds it.
    let held = |a: u32| {
        [
            i32::from(game_anchors::i16_at(ram, a + 0x3C)),
            i32::from(game_anchors::i16_at(ram, a + 0x40)),
        ]
    };
    let fits = |a: [i32; 2], t: [i32; 2]| {
        [(6u32, 0usize), (8, 1)]
            .iter()
            .all(|&(k, i)| (-end(k) - (a[i] + t[i]) / 2).abs() <= STRIKE_FOCUS_FIT)
    };
    let fits = fits(a1, t1) || fits(held(actor), t1) || fits(held(actor), held(target));
    if !fits || (a1 == a2 && t1 == t2) {
        return None;
    }
    let mut shift = [0i32; 9];
    shift[6] = -((a2[0] + t2[0]) / 2 - (a1[0] + t1[0]) / 2);
    shift[8] = -((a2[1] + t2[1]) / 2 - (a1[1] + t1[1]) / 2);
    // The yaw half rebuilds the strike loop's re-face (`0x801E36F0..0x801E371C`);
    // the return walk's held passes are left on the RAM's yaw.
    if strike_loop {
        shift[1] = party_strike_yaw_end_shift(ram, ctx, actor, target).unwrap_or(0);
    }
    Some(shift)
}

/// The yaw half of [`party_strike_end_shift`]. Case 7's yaw is
/// `ctx[+0x6DA] - actor[+0x46]` plus the style's constants, armed ahead of
/// the pass's re-face (`0x801E36E8` before `0x801E371C`), so the endpoint of
/// pass `n` back reads the counter that pass drifted to and the heading pass
/// `n + 1` back stored. Each pass stores the bearing from the attacker's live
/// pair onto the target's body pair (`0x801E36F0..0x801E371C`); the store of
/// pass `k` back reads position-ring slot `k` and the target's slot-`k + 1`
/// pose. Between the RAM's arm and the one before, the counter climbed one
/// pass of drift and the heading the arm reads moved by one pass's turn
/// (`battle_ropeway_party_gala_flying_knee_late`: endpoint `2165` on the
/// RAM's arm, `2146` on the one before, the heading read `807` then `822`).
///
/// The heading the RAM's arm read comes off the table itself; the one before
/// it is rebuilt from the rings, on the slot pairing that rebuilds both the
/// RAM's stored heading and the arm's to within [`HEADING_REBUILD_SLACK`].
///
/// Across a target clip commit inside the slots read, the shift is the
/// counter's drift alone (below). `None` where a swing commit between the two
/// arms re-seeded the counter (`FUN_8004E13C`), where no pairing rebuilds
/// both headings, or where a ring does not decode.
fn party_strike_yaw_end_shift(ram: &[u8], ctx: u32, actor: u32, target: u32) -> Option<i32> {
    use legaia_engine_battle_vm::battle_action::bearing_12bit_approx;
    use legaia_engine_battle_vm::battle_cam_script::action_yaw_pass_increment;
    let step = super::frame_step::display_pass_steps(ram)[0];
    let drift = i32::from(action_yaw_pass_increment(step));
    // A swing commit between the two arms re-seeded the counter: the anim
    // commit's re-seed is gated on the new clip's header byte `+0x87 == 2`
    // over a previous commit's other value (`0x8004BE28`), and the clip-record
    // ring `+0x234` holds each pass's committed record.
    let record = |k: u32| game_anchors::u32_at(ram, actor + super::ram_read::RING_RECORD + k * 4);
    let solo = |r: u32| in_ram(r).then(|| game_anchors::u8_at(ram, r + 0x87));
    if record(1) != record(2) && solo(record(1)) == Some(2) && solo(record(2)) != Some(2) {
        return None;
    }
    let pos = |k: u32| {
        let at = actor + POSITION_RING + k * 8;
        [
            game_anchors::u32_at(ram, at) as i32 as i16,
            game_anchors::u32_at(ram, at + 4) as i32 as i16,
        ]
    };
    // `(bearing(target body -> attacker live) + 0x800) & 0xFFF`, from
    // position-ring slot `o + k` onto the target's slot-`q + k` pose.
    let stored_on = |o: u32, q: u32, k: u32, facing: Option<i32>| {
        let a = pos(o + k);
        let t = super::framing_body::body_pair_on_ring_slot_facing(ram, target, q + k, facing)?;
        Some(i32::from(
            bearing_12bit_approx(t[1], t[0], a[1], a[0]).wrapping_add(0x800) & 0xFFF,
        ))
    };
    let stored = |o: u32, q: u32, k: u32| stored_on(o, q, k, None);
    // The heading the RAM's arm read is the table's own: case 7's yaw is
    // `ctx[+0x6DA] + 0x900 - heading`, half a turn on for an odd style
    // `ctx[+0xD]`, so the endpoint and the counter name it exactly.
    let counter = i32::from(game_anchors::u16_at(ram, ctx + 0x6DA));
    let style = i32::from(game_anchors::u8_at(ram, ctx + 0xD));
    let end_yaw = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 + 2));
    let h1 = (counter + CASE7_YAW_BASE + 0x800 * (style & 1) - end_yaw).rem_euclid(4096);
    // Whether the capture's pass had shifted the rings yet depends on where
    // in the pass the state was cut, so the pairing is the one that rebuilds
    // both the heading the RAM's pass stored and the one its arm read.
    let facing = i32::from(game_anchors::u16_at(ram, actor + 0x46));
    let off = |h: i32, want: i32| ((h - want + 2048).rem_euclid(4096) - 2048).abs();
    // The arm's heading is the table's own and exact, where the stored one
    // depends on where in the pass the state was cut, so a pairing is ranked
    // on the arm's heading first (`battle_ropeway_party_gala_flying_knee_late`:
    // `(1, 1)` rebuilds the arm's `807` exactly and the store `4` off, and
    // reads the film's `822` two passes back, where `(0, 1)`, `2` off each,
    // reads `819`).
    let ((o, q), miss) = [(0u32, 1u32), (1, 1), (0, 0), (1, 2)]
        .into_iter()
        .filter_map(|(o, q)| {
            let arm = off(stored(o, q, 1)?, h1);
            let store = off(stored(o, q, 0)?, facing);
            Some(((o, q), arm.max(store), arm))
        })
        .min_by_key(|&(_, d, arm)| (arm, d))
        .map(|(p, d, _)| (p, d))?;
    // The pose decode turns each slot by the target's heading in the RAM: a
    // clip commit between the slots (a hit reaction re-facing the target)
    // leaves the older slot's pose turned wrong, and the rings keep no
    // heading to put it right (`battle_ropeway_party_gala_flying_knee_late`:
    // the target's slot-`3` pose decodes to `(24, -14)` where a retail film
    // of the strike reads `(28, -21)`, a heading `21` off). An earlier state
    // of the same run that still holds the target on the older clip names
    // the heading that slot stood on (`strike_source`,
    // [`super::framing_body::earlier_heading`]); without one the counter's
    // drift is still exact, so that pass takes it and no turn.
    let record = |k: u32| game_anchors::u32_at(ram, target + super::ram_read::RING_RECORD + k * 4);
    if miss > HEADING_REBUILD_SLACK {
        return None;
    }
    let h2 = if record(q + 1) != record(q + 2) {
        match super::framing_body::earlier_heading(target, record(q + 2)) {
            Some(h) => stored_on(o, q, 2, Some(h))?,
            None => return Some(-drift),
        }
    } else {
        stored(o, q, 2)?
    };
    let turn = (h1 - h2 + 2048).rem_euclid(4096) - 2048;
    Some(turn - drift)
}

/// How far a rebuilt heading may stand from the RAM's and still be the same
/// store: the bearing table rounds a unit or two either way between
/// neighbouring pose decodes.
const HEADING_REBUILD_SLACK: i32 = 4;

/// Case 7's yaw over the counter less the heading (`0x801D65DC..0x801D6700`:
/// case 6's `ctx[+0x6DA] - actor[+0x46]`, the `- 0x700` unwrap, `0x1000` a
/// full turn).
pub(super) const CASE7_YAW_BASE: i32 = 0x900;

/// How far the focus endpoint stood, on each pass before the RAM's, from the
/// RAM's own - [`displayed_cam_live_steps`]'s `end_shift` - on a monster's
/// arrival pass.
///
/// The walk runs in `0x19`, which re-arms case 6 on every pass with the focus
/// on the walker's live pair (`0x801D64C4`) ahead of the pass's anim tick, so
/// the arm of pass `k` back read position-ring slot `k + 1`. The pass that
/// finds the walker in range arms case 6 one last time and moves on to the
/// strike loop, whose first case-7 arm comes a pass later; its anim tick
/// commits the arrival's idle stage. A capture on that pass - the clip-record
/// ring's slot `0` on the stage, slots `1` and `2` on the walk, the cursor
/// ring's slot `0` on the commit's `0` and no swing staged (strike cursor
/// `ctx[+0x15]` still `0`) - holds case 6's table on slot `1`'s pair
/// (`battle_map02_lip_kid_strike`: endpoint `(83, 224)`), and every pass
/// before chased the walker a ring stride further back. The walk's stride is
/// even, so pass `n` back stood `n` strides off. A walker whose anim tick has
/// not committed the stage yet - all three record slots on the walk, `+0x1D9`
/// still the walk clip - is on the same pass: the table is still case 6's on
/// slot `1`, which the endpoint test below confirms
/// (`battle_ropeway_curry_devil_strike`: endpoint `(51, 276)`, `image` `.933`
/// on the RAM's endpoint alone, `.999` on the walk's).
///
/// Walked back against the RAM's endpoint alone, the displayed frame stands
/// short of the camera that was chasing the walk: `battle_map02_lip_kid_strike`
/// draws focus `(255, 687)` and reads `image` `.890`; on the walk's endpoints
/// it draws `(243, 657)` and reads `.980`.
///
/// `None` off that pass, on a party seat, or when the RAM's focus endpoint is
/// not slot `1`'s pair.
/// [`arrival_end_shift`] where the older ordering table's floor confirms the
/// frame step the history names for the RAM's pass
/// ([`super::camera_pool::older_table_step`]). The shift walks the passes
/// back on that step, and a floor that fits another step says the passes
/// back did not run as the history reads them. The floor scores each step on
/// its best yaw within a few units of the walk back's own
/// ([`super::camera_pool::older_table_step`]): held to the walk back's yaw,
/// `battle_cave01_theeder_strike` (history `2`) read floor `3` and refused
/// the shift, `image` `.974`; confirmed on `2` it walks back to focus z `520`
/// and reads `1.000`. Without a floor fit the history stands.
pub(super) fn arrival_end_shift_confirmed(ram: &[u8], ctx: u32) -> Option<[i32; 9]> {
    let shift = arrival_end_shift(ram, ctx)?;
    match super::camera_pool::older_table_step(ram, ctx) {
        Some(s) if s != frame_step(ram) => None,
        _ => Some(shift),
    }
}

pub(super) fn arrival_end_shift(ram: &[u8], ctx: u32) -> Option<[i32; 9]> {
    if game_anchors::u8_at(ram, ctx + 7) != STRIKE_LOOP_STATE
        || game_anchors::u8_at(ram, ctx + 0x15) != 0
    {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if !(3..=7).contains(&seat) || !in_ram(actor) || game_anchors::u8_at(ram, actor + 0x1DE) != 3 {
        return None;
    }
    let record = |k: u32| game_anchors::u32_at(ram, actor + RING_RECORD + k * 4);
    let idle_committed = record(0) != record(1)
        && record(1) == record(2)
        && game_anchors::u16_at(ram, actor + CURSOR_RING) == 0;
    let still_walking = game_anchors::u8_at(ram, actor + 0x1D9) == WALK_CLIP
        && record(0) == record(1)
        && record(1) == record(2);
    if !idle_committed && !still_walking {
        return None;
    }
    let ring = |k: u32| {
        let at = actor + POSITION_RING + k * 8;
        [
            game_anchors::u32_at(ram, at) as i32 as i16 as i32,
            game_anchors::u32_at(ram, at + 4) as i32 as i16 as i32,
        ]
    };
    let (s1, s2) = (ring(1), ring(2));
    // The focus records hold the pair negated.
    let end = |k: u32| i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + k * 4 + 2) as i16);
    if end(6) != -s1[0] || end(8) != -s1[1] {
        return None;
    }
    let mut shift = [0i32; 9];
    shift[6] = s1[0] - s2[0];
    shift[8] = s1[1] - s2[1];
    Some(shift)
}

/// How far case `0xA`'s yaw endpoint stood, on the pass before the RAM's, from
/// the RAM's own - [`displayed_cam_live_steps`]'s `end_shift` for the yaw.
///
/// `FUN_801DC0A0`'s case `0xA` re-arms every pass with a yaw of
/// `node[+0x68] * 2 + 0x700 - facing` (`0x801DC8B8..0x801DC8CC`), so its
/// endpoint climbs with the clip. The RAM's arm read the cursor ring's slot `1`
/// (the anim tick runs after the arm) and the pass before it slot `2`.
/// `battle_noaru_slippery_v2_poisonous_breath_mid_cast` holds yaw `3350` under
/// an endpoint of `3368` on slot `1`'s `60`, and the walk back against the
/// `24` a pass lands on `3332` then `3320`, the yaw its frame fits best.
///
/// `None` off the cast band, or when the RAM's yaw endpoint is not the case's
/// law over slot `1` (another shot owns the table).
pub(super) fn clip_clock_end_shift(ram: &[u8], ctx: u32) -> Option<i32> {
    if !(0x2A..=0x2D).contains(&game_anchors::u8_at(ram, ctx + 7)) {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if !in_ram(actor) {
        return None;
    }
    let cursor = |k: u32| i32::from(game_anchors::u16_at(ram, actor + CURSOR_RING + k * 2) as i16);
    let facing = i32::from(game_anchors::u16_at(ram, actor + 0x46));
    let end = i32::from(game_anchors::u16_at(ram, ctx + TWEEN_TABLE + 4 + 2));
    if (cursor(1) * 2 + 0x700 - facing - end) & 0xFFF != 0 {
        return None;
    }
    // A clip younger than the walk back: the pass before read another clip.
    let step = cursor(1) - cursor(2);
    (step > 0).then_some(-2 * step)
}

/// The heading a walk stores on an attacker at `a` for a target at `t`, both
/// `[x, z]`: `(FUN_80019B28(t, a) + 0x800) & 0xFFF`. The routine truncates its
/// arctan, so a rounded one stands a unit off on half the bearings
/// (`battle_rikuroa2_vera_strike` drew `2086`, not `2087`).
fn walk_bearing(a: [i32; 2], t: [i32; 2]) -> i32 {
    let bearing = legaia_engine_battle_vm::battle_action::bearing_12bit_approx(
        t[1] as i16,
        t[0] as i16,
        a[1] as i16,
        a[0] as i16,
    );
    i32::from(bearing.wrapping_add(0x800) & 0xFFF)
}

/// The walk's last heading on a monster strike whose displayed frame **is** that
/// walk pass, read off the attacker's position ring.
///
/// Each pass of the walk or the strike loop arms its framing and then stores
/// `+0x46` from the live pair the pass before left, so ring slot `k + 1`
/// names what pass `k` back stored. The strike loop bears onto the target's
/// **body** pair `+0x3C` / `+0x40` (`0x801E36F0..0x801E371C`), the walk states
/// onto its **live** pair `+0x34` / `+0x38` (`0x801E3568..0x801E3588`).
pub(super) struct WalkHeading {
    /// What the displayed frame's pass stored: the body is drawn on it.
    pub displayed: u16,
    /// Case 7's yaw endpoint on the pass before the RAM's, off the RAM's -
    /// [`displayed_cam_live_steps`]'s `end_shift` for the yaw. Case 7
    /// subtracts the heading (`0x801D65DC..`) ahead of the pass's own re-face,
    /// so that table read what the displayed frame's pass stored.
    pub end_shift: i32,
}

/// [`WalkHeading`] on a monster's first swing: the walk's last pass stands the
/// attacker nearest the target and the loop's first moves it away again, so
/// nearest on slot `2` the displayed frame is that pass, and it drew and handed
/// on the walk's bearing. `battle_korb2_warhalf_strike`'s body stands on `1837`
/// where the RAM holds `1730`, the table the RAM's replaced chased an endpoint
/// `112` further, and the walk back lands on yaw `795` where the RAM's endpoint
/// alone gives `759`.
///
/// A walker the `+0x76` lock keeps on the walk clip into the loop is read the
/// same way when it stands nearest on slot `3`: its loop passes back it off
/// the target a ring step at a time, and the displayed frame is still the
/// walk's last pass (`battle_geremi_ogre_strike` yaw `168` to `189`, `image`
/// `.878` to `.999`; `battle_vozz_twin_tomb_strike` `.957` to `.997`). So is
/// a walker whose RAM pass has just committed its swing, when the clip-record
/// ring (`+0x234`) holds the walk's record on slots `1..=3`: the displayed
/// frame's pass still ran the walk (`battle_map03_moldy_worm_strike`, swing
/// clip `5` committed on the RAM's pass, yaw `1429` to `1438`, `image` `.941`
/// to `.999`).
///
/// `None` otherwise. An arrival off the walk clip nearest on slot `3`, its
/// record changed by slot `2`, is a pass later and the bearing is the loop's own: `12` units of this shift read
/// `battle_noaru_gilium_lv2_strike` `.904` to `.585`. Nor is a party attacker's (its first swing commit re-seeds
/// the yaw counter, `FUN_8004E13C`) or a later swing's table read this way.
pub(super) fn walk_heading(ram: &[u8], ctx: u32) -> Option<WalkHeading> {
    if game_anchors::u8_at(ram, ctx + 7) != STRIKE_LOOP_STATE
        || game_anchors::u8_at(ram, ctx + 0x15) != 1
    {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if !(3..=7).contains(&seat) || !in_ram(actor) {
        return None;
    }
    let target_slot = u32::from(game_anchors::u8_at(ram, actor + 0x1DD));
    let target = game_anchors::u32_at(ram, ACTOR_TABLE + target_slot.min(7) * 4);
    if target_slot > 7 || !in_ram(target) {
        return None;
    }
    let ring = |a: u32, k: u32| {
        let at = a + POSITION_RING + k * 8;
        [
            f64::from(game_anchors::u32_at(ram, at) as i32 as i16),
            f64::from(game_anchors::u32_at(ram, at + 4) as i32 as i16),
        ]
    };
    let dist = |k: u32| {
        let (a, t) = (ring(actor, k), ring(target, k));
        (a[0] - t[0]).hypot(a[1] - t[1])
    };
    let nearest_two = dist(2) < dist(1) && dist(2) < dist(3);
    // The walk clip's record held from slot `3` through slot `1` and the RAM's
    // pass committed the swing: the displayed frame's pass still ran the
    // walk, as a locked walker's does.
    let record = |k: u32| game_anchors::u32_at(ram, actor + RING_RECORD + k * 4);
    let walk_held = record(1) == record(2) && record(2) == record(3) && record(0) != record(1);
    let locked_walk_nearest_three = (game_anchors::u8_at(ram, actor + 0x1D9) == WALK_CLIP
        || walk_held)
        && dist(3) < dist(1)
        && dist(3) < dist(2)
        && dist(3) < dist(4);
    if !nearest_two && !locked_walk_nearest_three {
        return None;
    }
    // How far the target's body stood off its live pair.
    let body_off = [
        f64::from(game_anchors::i16_at(ram, target + 0x3C))
            - f64::from(game_anchors::i16_at(ram, target + 0x34)),
        f64::from(game_anchors::i16_at(ram, target + 0x40))
            - f64::from(game_anchors::i16_at(ram, target + 0x38)),
    ];
    // `(FUN_80019B28(..) + 0x800) & 0xFFF`: slot `k`'s live pair onto the
    // target's, shifted by `off`.
    let bearing = |k: u32, off: [f64; 2]| {
        let (a, t) = (ring(actor, k), ring(target, k));
        let at = |p: [f64; 2]| [p[0] as i32, p[1] as i32];
        walk_bearing(at(a), at([t[0] + off[0], t[1] + off[1]]))
    };
    let displayed = bearing(3, [0.0, 0.0]);
    let turn = (bearing(2, body_off) - displayed + 2048).rem_euclid(4096) - 2048;
    // The counter the endpoint adds climbs `max(1, 4 * step / 3)` a pass.
    let step = i32::from(frame_step(ram));
    Some(WalkHeading {
        displayed: displayed.rem_euclid(4096) as u16,
        end_shift: turn - (4 * step / 3).max(1),
    })
}

/// How far the TR z endpoint stood, on the pass before a `0x6F` capture's,
/// from the RAM's own - [`displayed_cam_live_steps`]'s `end_shift`, in the
/// walker's raw space.
///
/// The magic-capture fade ramps the framing depth `ctx[+0x6D0]` down by
/// `16 * step` (`lbu v1,0x393` / `sll v1,v1,0x4` / `subu` at
/// `0x801E5000..0x801E5014`) and then re-arms case 6 on the new depth
/// (`jal 0x801d5854`, `a1 = 6` at `0x801E501C`), whose TR z endpoint is the
/// depth prescaled. The pass before stood on the depth before that ramp,
/// whether it was a `0x6F` pass (which ramped from there) or the `0x6E`
/// branch the fade left (which holds the depth the ramp starts from). The
/// other components' endpoints do not move with the depth.
pub(super) fn capture_fade_end_shift(ram: &[u8], ctx: u32, steps: &[u8]) -> [i32; 9] {
    use legaia_engine_battle_vm::battle_cam_script::prescale_tr_z;
    let depth = i32::from(game_anchors::u16_at(ram, ctx + 0x6D0) as i16);
    let ramp = 16 * i32::from(steps.first().copied().unwrap_or(1).max(1));
    let mut shift = [0; 9];
    shift[5] = (prescale_tr_z(depth + ramp) - prescale_tr_z(depth)) as i32;
    shift
}
