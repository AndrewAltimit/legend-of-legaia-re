//! The camera walker's own history: every tween arm spawns a fresh walker
//! task and kills the last one, and a killed task keeps its table and its
//! remaining arcs in the actor pool until the slot is reused. Chained back
//! from the live task, those tasks name the pose of each pass the display
//! lag walks back, which no ease law over the RAM's table can: undoing a
//! re-armed pass has two exact roots, and the arm before it may have been
//! another table's.
//!
//! `FUN_80021248` (the tween's spawn, called from the builder `FUN_801D829C`
//! at `0x801D84A8`) sets the old task's kill bit (`ori v0,v0,0x8` on
//! `gp+0x750`'s flags, `0x80021278..0x8002128C`) and spawns a new task off
//! the template at `0x8007071C` (`jal 0x80020DE0`), copying the table's
//! twenty halfwords to `+0x80` (`0x800212E8..0x800212FC`) and its table
//! pointer to `+0x4C`. For the three angles it stores the remaining arc
//! `|end - live|` (12-bit, the short way) at `+0x24 + 2k` and signs each
//! increment by its direction (`0x80021318..0x800213A4`); the eye and focus
//! increments take the sign of their gap (`0x800213B4..0x8002144C`).
//!
//! The walker `FUN_8002149C` adds `increment * step` (`0x1F800393`) to each
//! angle and takes `|increment * step|` off its arc, landing the angle on its
//! endpoint once the arc goes negative (`0x800214C0..0x80021534`); it steps
//! the eye and focus words and lands them past the endpoint
//! (`0x8002156C..0x80021664`). So a task's angle stood `end - sign * arc` when
//! it last ran, and the pass before it `step * |increment|` further back.
//!
//! The actor-list walk `FUN_8002519C` skips a node whose halt bit `8` is
//! set, marks it `0x0200_0000` the first time it finds it
//! (`0x80025298..0x800252A8`) and tears it down the next; the pool allocator
//! `FUN_80020454` pops a slot pointer off the stack at `0x8007C370` and
//! touches only the link words, so a dead task's table and arcs survive until
//! the slot is handed out again.

use super::*;

/// The walker task's tick, `FUN_8002149C`, at the node's `+0x0C`.
const WALKER_TICK: u32 = 0x8002_149C;
/// The actor pool's first slot and its stride; the allocator's slot stack
/// `0x8007C370` lists every slot in this span.
const POOL_BASE: u32 = 0x8007_C5AC;
const POOL_STRIDE: u32 = 0xD8;
const POOL_SLOTS: u32 = 136;
/// The mark the actor-list walk raises on a halted node.
const MARKED: u32 = 0x0200_0000;
/// The longest walk one task runs between its arm and its successor's, in
/// vsyncs: a pass and a stale pass after it, at step `4` each.
const MAX_WALK: i32 = 8;

/// One walker task out of the pool: the table it copied at `+0x80` (signed
/// increments, endpoints) in the builder's record order - pitch, yaw, roll,
/// the eye trio, the focus trio - and the angles' remaining arcs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Task {
    inc: [i32; 9],
    end: [i32; 9],
    arc: [i32; 3],
    marked: bool,
}

impl Task {
    fn read(ram: &[u8], at: u32) -> Self {
        let hw = |off: u32| i32::from(game_anchors::i16_at(ram, at + off));
        Self {
            inc: std::array::from_fn(|k| hw(0x80 + k as u32 * 4)),
            end: std::array::from_fn(|k| hw(0x82 + k as u32 * 4)),
            arc: std::array::from_fn(|k| hw(0x24 + k as u32 * 2)),
            marked: game_anchors::u32_at(ram, at + 0x10) & MARKED != 0,
        }
    }

    /// Where the task left angle `k` when it last ran.
    fn angle_after(&self, k: usize) -> i32 {
        (self.end[k] - self.inc[k].signum() * self.arc[k]).rem_euclid(4096)
    }

    /// Where angle `k` stood before the task's last pass at `step`: exact
    /// while the arc is open, `None` once the pass landed it.
    fn angle_before(&self, k: usize, step: i32) -> Option<i32> {
        match (self.inc[k], self.arc[k]) {
            (0, _) => Some(self.end[k].rem_euclid(4096)),
            (_, 0) => None,
            (inc, arc) => {
                Some((self.end[k] - inc.signum() * (arc + step * inc.abs())).rem_euclid(4096))
            }
        }
    }

    /// The divisors the builder could have armed this table with from
    /// `before` (`inc = ceil(|gap| / d)`, `0x801D845C..0x801D8474`), over the
    /// components whose arm-time position is known; `None` when none fits.
    fn divisors(&self, before: &[Option<i32>; 9]) -> Option<(i32, i32)> {
        let mut range = (1, i32::MAX);
        for k in (0..9).filter(|&k| k != 2) {
            let Some(p) = before[k] else { continue };
            let gap = if k < 3 {
                (self.end[k] - p + 2048).rem_euclid(4096) - 2048
            } else {
                self.end[k] - p
            };
            let inc = self.inc[k];
            if inc == 0 || gap == 0 {
                if inc != gap {
                    return None;
                }
                continue;
            }
            if inc.signum() != gap.signum() {
                return None;
            }
            let (g, i) = (gap.abs(), inc.abs());
            let lo = (g + i - 1) / i;
            let hi = if i == 1 {
                i32::MAX
            } else {
                (g + i - 2) / (i - 1) - 1
            };
            range = (range.0.max(lo), range.1.min(hi));
            if range.0 > range.1 {
                return None;
            }
        }
        Some(range)
    }
}

/// Every walker task of the battle camera's tween table in the pool.
fn tasks(ram: &[u8], ctx: u32) -> Vec<Task> {
    let table = ctx + camera_align::TWEEN_TABLE;
    (0..POOL_SLOTS)
        .map(|i| POOL_BASE + i * POOL_STRIDE)
        .filter(|&at| {
            game_anchors::u32_at(ram, at + 0x0C) == WALKER_TICK
                && game_anchors::u32_at(ram, at + 0x4C) == table
        })
        .map(|at| Task::read(ram, at))
        .collect()
}

/// The live walker task's signed increments, in the table's order, where
/// the pool holds exactly one live task on the RAM's table. The tween table
/// keeps each increment's size; the spawn signs the task's copy by the way
/// the component walks (`0x80021318..0x8002144C`), which is the only place a
/// component already on its endpoint still says which side it came from.
pub(super) fn live_task_increments(ram: &[u8], ctx: u32) -> Option<[i32; 9]> {
    let all = tasks(ram, ctx);
    let rec = |k: u32| {
        let at = ctx + camera_align::TWEEN_TABLE + k * 4;
        (
            i32::from(game_anchors::i16_at(ram, at)).abs(),
            i32::from(game_anchors::i16_at(ram, at + 2)),
        )
    };
    let mut live = all.iter().filter(|t| {
        !t.marked && (0..9u32).all(|k| (t.inc[k as usize].abs(), t.end[k as usize]) == rec(k))
    });
    let task = live.next()?;
    live.next().is_none().then_some(task.inc)
}

/// The pose the walker tasks put on screen `steps.len()` passes before the
/// RAM's, newest pass first, in the walker's raw space (angles 12-bit, the
/// eye and the stored focus words); a component is `None` where the chain
/// cannot name it (a pass that landed it). `None` where the chain breaks:
/// no live task, or a pass back whose predecessor is missing or ambiguous.
///
/// Task `S` walked some vsyncs since it set out; the task before it is the
/// dead one whose angles stand where `S` set out from (`angle_before`), and
/// the vsyncs are the ones that make them meet. They span one pass, or a pass
/// and the stale pass after it that re-armed nothing (the `0x2A` terminator,
/// `0x801E4774..0x801E479C`), so a walk ends on a pass boundary of the lag or
/// runs past it, and where the displayed pass falls inside it the pose is the
/// arm walked on by what `S` ran before the lag. An angle `S` landed only
/// bounds its predecessor (within its walk); there the walk is the frame
/// history's pass, and a cut (`d = 1`, every increment its whole gap) names
/// every word it set out from. Of several predecessors the nearest walk wins,
/// then the task armed on the same divisor. The oldest pass back may have no
/// predecessor left (its slot handed out again): its angles come off its own
/// arc on the history's step, whether or not that pass re-armed it (the Done
/// arm's pass before walks the strike band's stale increments).
#[cfg(test)]
pub(super) fn displayed_raw_pose(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<[Option<i32>; 9]> {
    displayed_raw_pose_on(ram, ctx, steps, None)
}

/// The displayed pose `displayed_raw_pose` names, with the builder's
/// divisor where the caller knows the arm that armed the table (`divisor`: a capture module's shot re-armed
/// every pass, `0xC`), which the landed words' pins read
/// ([`pin_landed_words`]); the angles' arcs alone leave a range of divisors.
pub(super) fn displayed_raw_pose_on(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    divisor: Option<i32>,
) -> Option<[Option<i32>; 9]> {
    FLOOR_PROVEN.with(|c| c.set(false));
    FLOOR_OPEN.with(|c| c.borrow_mut().clear());
    let all = tasks(ram, ctx);
    let rec = |k: u32| {
        let at = ctx + camera_align::TWEEN_TABLE + k * 4;
        (
            i32::from(game_anchors::i16_at(ram, at)).abs(),
            i32::from(game_anchors::i16_at(ram, at + 2)),
        )
    };
    let mut live = all.iter().filter(|t| {
        !t.marked && (0..9u32).all(|k| (t.inc[k as usize].abs(), t.end[k as usize]) == rec(k))
    });
    let mut task = *live.next()?;
    if live.next().is_some() {
        return None;
    }
    let word = |va: u32| game_anchors::u32_at(ram, va) as i32;
    let mut pose: [Option<i32>; 9] = [
        Some(i32::from(game_anchors::u16_at(ram, 0x8007_B790) & 0xFFF)),
        Some(i32::from(game_anchors::u16_at(ram, 0x8007_B792) & 0xFFF)),
        None,
        Some(word(0x8008_40B8)),
        Some(word(0x8008_40BC)),
        Some(word(0x8008_40C0)),
        Some(word(0x8008_9118)),
        Some(word(0x8008_911C)),
        Some(word(0x8008_9120)),
    ];
    // The live task must be what left the RAM's angles.
    if (0..2).any(|k| pose[k] != Some(task.angle_after(k))) {
        return None;
    }
    let dead: Vec<&Task> = all.iter().filter(|t| **t != task).collect();
    let steps: Vec<i32> = steps.iter().map(|&s| i32::from(s.max(1))).collect();
    // The pose before `task` walked `t` vsyncs.
    let before = |task: &Task, pose: &[Option<i32>; 9], t: i32| {
        let mut b = [None; 9];
        b[0] = task.angle_before(0, t);
        b[1] = task.angle_before(1, t);
        for k in 3..9 {
            b[k] = pose[k].and_then(|p| {
                let gap = i32::from(task.end[k] as i16) - i32::from(p as i16);
                // A word past the endpoint the way the task walks is not one
                // its walk left: the walker stores the endpoint over any word
                // it steps beyond it (`0x80021598..0x800215C8`), so something
                // else wrote this one after the walker ran, and it stood.
                if task.inc[k] != 0 && gap != 0 && gap.signum() != task.inc[k].signum() {
                    return Some(p);
                }
                // A word on its endpoint may have landed there.
                (task.inc[k] == 0 || gap != 0).then(|| p - t * task.inc[k])
            });
        }
        b
    };
    // An angle the task landed: its predecessor stood within its walk.
    let lands_from = |task: &Task, prior: &Task, t: i32| {
        (0..2).all(|k| {
            if task.inc[k] == 0 || task.arc[k] != 0 {
                return true;
            }
            let gap = (task.end[k] - prior.angle_after(k) + 2048).rem_euclid(4096) - 2048;
            gap.signum() == task.inc[k].signum() && gap.abs() <= t * task.inc[k].abs()
        })
    };
    // The tasks the chain walked back across, newest first, each with the
    // vsyncs it walked and the divisors it was armed on.
    let mut chain: Vec<(Task, i32, (i32, i32))> = Vec::new();
    let mut consumed = 0;
    while consumed < steps.len() {
        // The vsyncs the display lag still walks back.
        let rest: i32 = steps[consumed..].iter().sum();
        // Every predecessor and the vsyncs `task` walked since it set out
        // from where that predecessor left the angles: one pass, or a stale
        // pass after it that re-armed nothing (the `0x2A` terminator).
        let mut found: Vec<Found> = Vec::new();
        for t in 1..=MAX_WALK {
            let b0 = before(&task, &pose, t);
            for &prior in &dead {
                if *prior == task {
                    continue;
                }
                let meets = (0..2).all(|k| b0[k].is_none_or(|a| prior.angle_after(k) == a));
                if !meets || !lands_from(&task, prior, t) {
                    continue;
                }
                let mut b = b0;
                b[0] = Some(prior.angle_after(0));
                b[1] = Some(prior.angle_after(1));
                let Some(d) = task.divisors(&b) else { continue };
                // A cut (`d = 1`, every increment its whole gap) names the
                // words it landed too.
                if d.1 == 1 {
                    for (k, w) in b.iter_mut().enumerate().skip(3) {
                        *w = w.or(Some(task.end[k] - task.inc[k]));
                    }
                }
                found.push((t, prior, b, d));
            }
        }
        // A task that landed its angles meets its predecessor at any walk
        // long enough: the history's pass.
        let landed = (0..2).any(|k| task.inc[k] != 0 && task.arc[k] == 0);
        if landed {
            found.retain(|f| f.0 == steps[consumed]);
        }
        // A walk ends on a pass boundary of the lag, or past it.
        let bounds: Vec<i32> = steps[consumed..]
            .iter()
            .scan(0, |acc, &s| {
                *acc += s;
                Some(*acc)
            })
            .collect();
        found.retain(|f| f.0 >= rest || bounds.contains(&f.0));
        // The nearest predecessor: older tasks stand further back on the walk.
        if let Some(t) = found.iter().map(|f| f.0).min() {
            found.retain(|f| f.0 == t);
        }
        // Several tasks: the one the same arm armed (a shared divisor).
        if found.iter().any(|f| f.1 != found[0].1) {
            let older = steps.get(consumed + 1).copied().unwrap_or(steps[consumed]);
            found.retain(|(_, prior, b, _)| {
                let (Some(own), Some(theirs)) =
                    (task.divisors(b), prior.divisors(&before(prior, b, older)))
                else {
                    return false;
                };
                theirs.0.max(own.0) <= theirs.1.min(own.1)
            });
        }
        // Still several, all left standing on the same angles: one walked
        // there and the rest were armed from it and halted inside the same
        // pass, before the walker ran (a wipe's last action pass arms its
        // case 6 and the results frame behind it arms the results table,
        // `0x8004FC80..0x8004FC90`). The one that walked set out from where
        // yet another task stood; a task that never walked has no such
        // predecessor at the arc it still holds.
        if found.iter().any(|f| f.1 != found[0].1) {
            let older = steps.get(consumed + 1).copied().unwrap_or(steps[consumed]);
            let walked = |prior: &Task| {
                dead.iter().any(|z| {
                    **z != *prior
                        && (0..2).any(|k| prior.inc[k] != 0)
                        && (0..2).all(|k| {
                            prior
                                .angle_before(k, older)
                                .is_some_and(|a| z.angle_after(k) == a)
                        })
                })
            };
            let n = found.iter().filter(|f| walked(f.1)).count();
            let first = found.iter().find(|f| walked(f.1)).map(|f| f.1);
            if first.is_some_and(|p| found.iter().filter(|f| walked(f.1)).all(|f| f.1 == p))
                && n > 0
            {
                found.retain(|f| walked(f.1));
            }
        }
        // Still several under a framing that turns nothing (every angle
        // increment `0` on the task and on each candidate): the arcs say
        // nothing, and the eye and focus endpoints do. A framing re-armed
        // every pass on a moving shot steps its endpoints a little each pass,
        // so the task armed just before is the one whose endpoints stand
        // nearest this task's. `battle_jou_noa_finisher_hold_retail`: the
        // win-pose script's TR `(1273, 1649)`, `(1276, 1644)`, `(1279,
        // 1640)` on three tasks.
        if found.iter().any(|f| f.1 != found[0].1)
            && (0..2).all(|k| task.inc[k] == 0)
            && found.iter().all(|f| (0..2).all(|k| f.1.inc[k] == 0))
        {
            let far = |prior: &Task| -> i32 {
                (3..9)
                    .map(|k| (i32::from(prior.end[k] as i16) - i32::from(task.end[k] as i16)).abs())
                    .sum()
            };
            if let Some(near) = found.iter().map(|f| far(f.1)).min()
                && found
                    .iter()
                    .filter(|f| far(f.1) == near)
                    .all(|f| f.1 == found.iter().find(|g| far(g.1) == near).unwrap().1)
            {
                found.retain(|f| far(f.1) == near);
            }
        }
        let Some(&(t, prior, b, d)) = found.first() else {
            // The oldest pass back with its predecessor gone: its own arcs.
            return (consumed + 1 == steps.len()).then(|| before(&task, &pose, rest));
        };
        // An older pass's step is a floor: the history entry it read its
        // step off may be the one the newest pass overwrote
        // ([`super::frame_step::recent_pass_steps`]). So a walk of the oldest
        // pass that runs past the lag by less than a pass of that floor is
        // no pass and a part of another: it is that one pass on a longer
        // step, and the frame stands where it set out.
        // `nivora_duel_pre_plasma_strike`: a history of step `2`, the RAM's
        // task two vsyncs from yaw `2324`, and the task before it three from
        // `2318`, which is the frame on screen.
        let rest = if consumed > 0
            && consumed + 1 == steps.len()
            && t > rest
            && t <= 4
            && t - rest < steps[consumed].min(rest)
        {
            t
        } else {
            rest
        };
        if t >= rest {
            // The displayed pass is inside this task's walk: its arm, walked
            // on by what it ran before the lag. Every predecessor left must
            // agree on it.
            let shown = |b: &[Option<i32>; 9]| {
                let mut out = before(&task, &pose, rest);
                for k in 0..2 {
                    out[k] = b[k].map(|a| (a + task.inc[k] * (t - rest)).rem_euclid(4096));
                }
                for k in 3..9 {
                    if out[k].is_none() && t == rest {
                        out[k] = b[k];
                    }
                }
                out
            };
            let mut out = shown(&b);
            if !found.iter().all(|f| shown(&f.2) == out) {
                return None;
            }
            // On the boundary the displayed pass is `prior`'s last: the
            // chain reaches it through `task`'s own walk.
            if t == rest && found.iter().all(|f| f.1 == prior) {
                chain.push((task, t, d));
                pin_landed_words(&mut out, &word, &chain, prior, divisor, &all, (ram, &steps));
            }
            return Some(out);
        }
        if found.iter().any(|f| f.1 != prior) {
            return None;
        }
        // The task's walk must end on a pass boundary of the lag.
        let mut walked = 0;
        let mut passes = 0;
        while walked < t && consumed + passes < steps.len() {
            walked += steps[consumed + passes];
            passes += 1;
        }
        if walked != t {
            return None;
        }
        consumed += passes;
        chain.push((task, t, d));
        pose = b;
        task = *prior;
    }
    pin_landed_words(
        &mut pose,
        &word,
        &chain,
        &task,
        divisor,
        &all,
        (ram, &steps),
    );
    Some(pose)
}

thread_local! {
    /// Whether the last [`displayed_raw_pose_on`] chain leads onto the floor
    /// the pass before the RAM's drew, to the last corner
    /// ([`floor_proven`]).
    static FLOOR_PROVEN: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
    /// The eye and focus words that floor leaves several values, off the
    /// table's order, with the values ([`floor_open_words`]).
    static FLOOR_OPEN: std::cell::RefCell<Vec<(usize, Vec<i32>)>> =
        const { std::cell::RefCell::new(Vec::new()) };
    /// The camera words of a state of the same run saved on the displayed
    /// pass ([`with_displayed_words`]).
    static DISPLAYED_WORDS: std::cell::Cell<Option<[i32; 9]>> = const { std::cell::Cell::new(None) };
}

/// The heading a strike-loop attacker was drawn on, `back` passes before the
/// RAM's, as the camera's own tasks name it.
///
/// Every pass of `0x1E` arms case 7 on yaw `ctx[+0x6DA] + 0x900 - heading`
/// (a half turn off on an odd style) and then re-faces the attacker
/// (`0x801E36E8`, `0x801E36F0..0x801E371C`), so a pass's endpoint holds the
/// heading the pass before it stored and drew. The actor keeps no heading
/// ring; the pool keeps the endpoints. `battle_jou_party_gala_chain_mid`'s
/// Gala: RAM `157`, the task a pass back ends on `2816` under counter `642`,
/// so the frame on screen drew him on `130`.
///
/// `steps` are the lag's passes, newest first. The counter is the RAM's less
/// the prologue's drift, `max(1, 4 * step / 3)` a pass. `None` off the strike
/// loop, where the chain is not one task a pass, or where the newest endpoint
/// reads more than [`HEADING_SLACK`] off the RAM's heading or the older off
/// the newest: a pass of another state armed it (the approach poll's case 6),
/// or a commit re-seeded the counter.
// REF: FUN_801E295C, FUN_801D5854
pub(super) fn strike_heading_back(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<u16> {
    const CASE7_YAW: i32 = 0x900;
    if game_anchors::u8_at(ram, ctx + 7) != 0x1E {
        return None;
    }
    let seat = u32::from(game_anchors::u8_at(ram, ctx + 0x13));
    let actor = game_anchors::u32_at(ram, ACTOR_TABLE + seat.min(7) * 4);
    if !in_ram(actor) {
        return None;
    }
    let turn = |a: i32, b: i32| (a - b + 2048).rem_euclid(4096) - 2048;
    let facing = i32::from(game_anchors::u16_at(ram, actor + 0x46) & 0xFFF);
    let yaw = i32::from(game_anchors::u16_at(ram, 0x8007_B792) & 0xFFF);
    let all = tasks(ram, ctx);
    let mut live = all.iter().filter(|t| !t.marked);
    let mut task = *live.next().filter(|_| live.next().is_none())?;
    if task.angle_after(1) != yaw {
        return None;
    }
    let mut counter = i32::from(game_anchors::i16_at(ram, ctx + 0x6DA));
    let mut near = facing;
    let mut seen = vec![task];
    for (n, &step) in steps.iter().enumerate() {
        let step = i32::from(step.max(1));
        let read = [CASE7_YAW, CASE7_YAW + 0x800]
            .map(|base| (counter + base - task.end[1]).rem_euclid(4096))
            .into_iter()
            .min_by_key(|h| turn(*h, near).abs())?;
        if turn(read, near).abs() > HEADING_SLACK {
            return None;
        }
        near = read;
        if n + 1 == steps.len() {
            break;
        }
        let from = task.angle_before(1, step)?;
        let mut priors = all
            .iter()
            .filter(|t| !seen.contains(t) && t.angle_after(1) == from);
        let prior = *priors.next()?;
        if priors.any(|t| t.end[1] != prior.end[1]) {
            return None;
        }
        counter -= (4 * step / 3).max(1);
        task = prior;
        seen.push(prior);
    }
    Some(near as u16)
}

/// The widest turn [`strike_heading_back`] reads between two passes' headings
/// as the re-face's own.
const HEADING_SLACK: i32 = 0x80;

/// The battle camera's words in a RAM image, in the walker's raw space and
/// the table's order: pitch, yaw, roll (`0`, the walker never rolls), the eye
/// trio `0x800840B8` and the stored (negated) focus trio `0x80089118`.
pub fn camera_words(ram: &[u8]) -> [i32; 9] {
    let word = |va: u32| game_anchors::u32_at(ram, va) as i32;
    let mut w = [0; 9];
    w[0] = i32::from(game_anchors::u16_at(ram, 0x8007_B790) & 0xFFF);
    w[1] = i32::from(game_anchors::u16_at(ram, 0x8007_B792) & 0xFFF);
    for (k, &va) in EYE_WORDS.iter().enumerate() {
        w[3 + k] = word(va);
    }
    w
}

/// Read a capture's observables with the camera words of a state of the same
/// run saved on the pass the capture displays in scope: the scenario's
/// `displayed_source`. An eye or focus word a pass landed on its endpoint
/// leaves the walker chain only the range its tasks' arms admit
/// ([`pinned_word`]); the source holds the word the screen stood on.
pub fn with_displayed_words<R>(words: Option<[i32; 9]>, read: impl FnOnce() -> R) -> R {
    let before = DISPLAYED_WORDS.with(|c| c.replace(words));
    let out = read();
    DISPLAYED_WORDS.with(|c| c.set(before));
    out
}

/// Whether the pose the last [`displayed_pose_over`] named walks on, by its own
/// tasks, to the camera the pass before the RAM's drew its floor with: the RAM
/// then proves the chain, whatever armed its shots.
pub(super) fn floor_proven() -> bool {
    FLOOR_PROVEN.with(|c| c.get())
}

/// The words the last [`displayed_pose_over`]'s floor proves only to a few
/// values: `(component, values)`, in the table's order and the walker's raw
/// space (the focus stored negated).
pub(super) fn floor_open_words() -> Vec<(usize, Vec<i32>)> {
    FLOOR_OPEN.with(|c| c.borrow().clone())
}

/// Fill every word `pose` leaves open off a `displayed_source` in scope
/// ([`with_displayed_words`]), where the source names every word the chain
/// does: it then stands on the displayed pass, and its words are the
/// screen's. Returns whether it filled; a source on another pass never moves
/// a still.
///
/// `battle_jou_orb_v3_grand_beam_mid_cast`: the chain names pitch `60`, yaw
/// `47`, TR `(0, 1052, 5982)` and leaves focus z in `-818..=-816`; the run's
/// state on that pass holds `-818`. `battle_jou_nova_v3_scythe_wind_mid_cast`:
/// the chain names pitch `62` and yaw `885` and leaves TR z and the focus
/// open; the state on that pass holds `2849` and `(-346, 421)`.
fn fill_from_displayed_source(pose: &mut [Option<i32>; 9]) -> bool {
    let Some(w) = DISPLAYED_WORDS.with(|c| c.get()) else {
        return false;
    };
    let open = (3..9).any(|k| pose[k].is_none());
    let agrees = (0..9).filter(|&k| k != 2).all(|k| {
        pose[k].is_none_or(|v| {
            if k < 2 {
                v.rem_euclid(4096) == w[k]
            } else {
                v == w[k]
            }
        })
    });
    if !open || !agrees || pose[0].is_none() || pose[1].is_none() {
        return false;
    }
    for k in 3..9 {
        pose[k] = pose[k].or(Some(w[k]));
    }
    true
}

/// A predecessor the chain may step back to: the vsyncs the task walked,
/// the predecessor, the pose it set out from, the divisors it was armed on.
type Found<'a> = (i32, &'a Task, [Option<i32>; 9], (i32, i32));

/// Every eye or focus word `pose` leaves open, pinned by the chained tasks'
/// arms ([`pinned_word`]); all of them or none: the walk back stands the open
/// ones on their endpoints, and a pose with some words on the displayed pass
/// and the rest on the RAM's is neither pass's
/// (`battle_jou_nova_v3_scythe_wind_mid_cast`: TR z pinned at `2849` with
/// the focus left on its endpoint reads `.650` against the endpoints'
/// `.732`).
fn pin_landed_words(
    pose: &mut [Option<i32>; 9],
    word: &impl Fn(u32) -> i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
    divisor: Option<i32>,
    pool: &[Task],
    (ram, steps): (&[u8], &[i32]),
) {
    if fill_from_displayed_source(pose) {
        return;
    }
    let chained = *pose;
    guess_landed_words(pose, word, chain, oldest, divisor, pool);
    stand_open_words_on_floor(pose, &chained, ram, steps, chain, oldest, divisor);
}

/// The words `chained` leaves open, read off the floor the pass before the
/// RAM's drew.
///
/// The display shows the pass two back, and its successor's ordering table is
/// still whole in the RAM beside the newest one: static ground, so its
/// corners hold the camera that pass stood on
/// ([`super::camera_pool::floor_hits`]). Each displayed value the arms admit
/// ([`admitted_words`]) is walked on to that pass by the chain's own tasks,
/// and only the ones whose floor is the table's stay. Where several do (an
/// eye word and a focus word that move the view alike, the focus height,
/// which the grid never takes, a word that very pass landed), the one nearest
/// the endpoint it landed on: nine stills hold the word one unit off it five
/// times (`battle_stone_zenoir_v2_strike`'s TR z `5733` under `5734`,
/// `battle_jou_freed_v3_strike`'s focus x `53` under `54`) and three off it
/// three times (`battle_retona_hells_rat_strike`,
/// `battle_map02_high_gomboo_strike`, `battle_geremi_kabuki_rat_strike`), and
/// one, at step `2`, two off it (`rim_elm_gimard_victory`'s TR y).
/// Grade capture: nothing in the RAM parts those.
/// `cort_evil_seru_magic_mid_cast`'s focus x, admitted `60..=62`, stands on
/// `62`: 21 differing pixels, 4317 on the middle.
fn stand_open_words_on_floor(
    pose: &mut [Option<i32>; 9],
    chained: &[Option<i32>; 9],
    ram: &[u8],
    steps: &[i32],
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
    divisor: Option<i32>,
) {
    const MOST: usize = 1 << 14;
    if std::env::var_os("LEGAIA_DIAG_S2C_NO_FLOOR_PIN").is_some() || chain.is_empty() {
        return;
    }
    let words = camera_words(ram);
    let Some(corners) = super::camera_pool::older_floor_corners(ram, &words) else {
        return;
    };
    let chain: Vec<(Task, i32, (i32, i32))> = chain
        .iter()
        .map(|c| match divisor {
            Some(d) if (c.2.0..=c.2.1).contains(&d) => (c.0, c.1, (d, d)),
            _ => *c,
        })
        .collect();
    let sets: Vec<Vec<i32>> = (3..9)
        .map(|k| match chained[k] {
            Some(v) => vec![v],
            None => admitted_words(k, words[k], &chain, oldest),
        })
        .collect();
    let total: usize = sets.iter().map(Vec::len).product();
    if total == 0 || total > MOST {
        return;
    }
    // The pass before the RAM's, along the chain from the displayed one.
    let on = chain.iter().map(|c| c.1).sum::<i32>() - steps.first().copied().unwrap_or(0);
    if on < 0 {
        return;
    }
    let mut angles = [oldest.angle_after(0), oldest.angle_after(1)];
    let mut legs: Vec<(Task, i32)> = Vec::new();
    let mut left = on;
    for (task, t, _) in chain.iter().rev() {
        let run = left.min(*t);
        if run == 0 {
            break;
        }
        for (k, a) in angles.iter_mut().enumerate() {
            match task.angle_before(k, t - run) {
                Some(v) if run < *t => *a = v,
                _ if run == *t => *a = task.angle_after(k),
                _ => return,
            }
        }
        legs.push((*task, run));
        left -= run;
    }
    let mut seen: std::collections::HashMap<[i32; 9], usize> = std::collections::HashMap::new();
    let mut best = (0, Vec::new());
    for n in 0..total {
        let mut at = n;
        let shown: [i32; 6] = std::array::from_fn(|i| {
            let v = sets[i][at % sets[i].len()];
            at /= sets[i].len();
            v
        });
        let mut w = [angles[0], angles[1], 0, 0, 0, 0, 0, 0, 0];
        for (i, v) in shown.iter().enumerate() {
            w[3 + i] = legs.iter().fold(*v, |v, (task, t)| {
                walks(task.inc[3 + i], task.end[3 + i], v, *t)
            });
        }
        w[7] = 0;
        let hits = *seen
            .entry(w)
            .or_insert_with(|| super::camera_pool::floor_hits(&w, &corners));
        match hits.cmp(&best.0) {
            std::cmp::Ordering::Greater => best = (hits, vec![shown]),
            std::cmp::Ordering::Equal => best.1.push(shown),
            std::cmp::Ordering::Less => {}
        }
    }
    if std::env::var_os("LEGAIA_DIAG_ROOT_PICK").is_some() {
        eprintln!(
            "floor pin: {}/{} of {total}, {} left {:?}, guess {pose:?}",
            best.0,
            corners.len(),
            best.1.len(),
            best.1.first()
        );
    }
    // Every corner, or the pose before the RAM's is not the chain's.
    if best.0 < corners.len() {
        return;
    }
    FLOOR_PROVEN.with(|c| c.set(true));
    let several: Vec<(usize, Vec<i32>)> = (0..6)
        .filter_map(|i| {
            let mut v: Vec<i32> = best.1.iter().map(|s| s[i]).collect();
            v.sort_unstable();
            v.dedup();
            (v.len() > 1).then_some((3 + i, v))
        })
        .collect();
    FLOOR_OPEN.with(|c| *c.borrow_mut() = several);
    let landing = chain.last().map_or(*oldest, |c| c.0);
    let far = |s: &[i32; 6]| -> i32 { (0..6).map(|i| (landing.end[3 + i] - s[i]).abs()).sum() };
    if let Some(s) = best.1.iter().min_by_key(|s| far(s)) {
        for i in 0..6 {
            pose[3 + i] = Some(s[i]);
        }
    }
}

/// The open words' guess where nothing holds them: the arms' pins, else the
/// laws below.
fn guess_landed_words(
    pose: &mut [Option<i32>; 9],
    word: &impl Fn(u32) -> i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
    divisor: Option<i32>,
    pool: &[Task],
) {
    // Without the arm's divisor the arcs' range would leave the pins open.
    let Some(dv) = divisor else {
        if std::env::var_os("LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT").is_none() {
            stand_open_words_on_endpoint(pose, word, chain, oldest);
        }
        stand_open_words_mid_range(pose, word, chain, oldest, pool);
        return;
    };
    if chain.iter().any(|c| !(c.2.0..=c.2.1).contains(&dv)) {
        return;
    }
    let chain: Vec<(Task, i32, (i32, i32))> = chain.iter().map(|c| (c.0, c.1, (dv, dv))).collect();
    let chain = &chain[..];
    let pinned: Vec<(usize, Option<i32>)> = (3..9)
        .filter(|&k| pose[k].is_none())
        .map(|k| (k, pinned_word(k, word(EYE_WORDS[k - 3]), chain, oldest)))
        .collect();
    if pinned.iter().all(|p| p.1.is_some()) {
        for (k, w) in pinned {
            pose[k] = w;
        }
    }
    stand_open_words_mid_range(pose, word, chain, oldest, pool);
}

/// Every word still open that the live task landed on its own pass, stood
/// on the middle of the values the chain admits ([`admitted_words`]): all of
/// those or none, whatever the words an older task landed do, and none where
/// the chain's arms bound no divisor or an admitted set is not one run. An even run has two middles, and the word stands on the one further
/// from the endpoint (`player_steal_skeleton_pre`'s TR y, admitted
/// `1020..=1021` under `1024`: `.9573` on `1020`, `.9157` on `1021`, `.8252`
/// on the endpoint; `battle_garmel_zenoir_fire_claw_mid_cast`'s TR y and
/// focus x, six values each, `.8415` to `.9066`).
///
/// A word the live task armed off its endpoint (a nonzero increment) and
/// landed inside the lag walked `step * |increment|` a pass until its last,
/// which the endpoint cut short; the RAM keeps only the endpoint, so the
/// chain admits one value a unit apart for each place the landing pass could
/// have set out from. The frame on screen stands on the middle one.
/// `battle_deroa_jette_shadow_break_mid_cast`'s focus x (`+1` a vsync at
/// step 3 toward `-665`, admitted `-671..=-669`) stands on `-670`
/// (`image` `.7261` to `1.0000`), and a run of the same fight resumed from
/// `battle_deroa_jette_strike` holds `-670` in RAM on its displayed pass;
/// `battle_map03_speed_wolf_terror_scream_mid_cast`'s focus z (`53..=55`)
/// on `54` (`.8065` to `.9995`). Over the battle stills it moves nineteen,
/// all up. A word an older task landed is left as it was, whether the live
/// task then held it (increment `0`) or walked it on: the landing pass is
/// further back, and the middle loses as often as it wins there
/// (`battle_stone_zenoir_v2_strike`'s TR z reads `.9904` on the RAM's
/// endpoint and `.9721` on the middle;
/// `battle_doman_killer_wolf_terror_scream_mid_cast`'s TR z, landed on
/// `4838` by the task before the live one, which walks it `-7` a vsync,
/// reads `.9930` on the walk back's `4838`, `.9902` on the middle `4836`,
/// `.9991` on `4837`). `LEGAIA_DIAG_S4_NO_MID_RANGE` turns it off. Grade capture: the RAM
/// bounds the word, the stills pick the middle.
fn stand_open_words_mid_range(
    pose: &mut [Option<i32>; 9],
    word: &impl Fn(u32) -> i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
    pool: &[Task],
) {
    if std::env::var_os("LEGAIA_DIAG_S4_NO_MID_RANGE").is_some() {
        return;
    }
    let open: Vec<usize> = (3..9).filter(|&k| pose[k].is_none()).collect();
    let Some(live) = chain.first() else {
        return;
    };
    // The live task landed the word: armed off its endpoint, and the RAM
    // holds the endpoint.
    let landed_live =
        |k: usize| live.0.inc[k] != 0 && word(EYE_WORDS[k - 3]) as i16 == live.0.end[k] as i16;
    // Words an older task landed stay open (below); the live task's own
    // stand on their middles whatever those do.
    let open: Vec<usize> = open.into_iter().filter(|&k| landed_live(k)).collect();
    // A chain whose arms bound no divisor (a framing that turns nothing
    // leaves the arcs empty, and a cut arms on `d = 1`) admits a whole walk
    // of values, and its middle means nothing:
    // `minigame_muscle_dome_retail_skeleton_hyper_arts` cuts TR z `103` a
    // pass and stood on the cut's own origin.
    let bounded = chain.iter().map(|c| c.2.0).max().is_some_and(|lo| lo > 1);
    if open.is_empty() || !bounded {
        return;
    }
    let mids: Vec<(usize, Option<i32>)> = open
        .iter()
        .map(|&k| {
            let at = word(EYE_WORDS[k - 3]);
            let hits = admitted_words(k, at, chain, oldest);
            let run = hits.windows(2).all(|w| w[1] == w[0] + 1);
            // An even run has two middles: the one further from the
            // endpoint the word landed on.
            let mid = if hits.len() % 2 == 1 || hits.first().is_some_and(|&h| h > at) {
                hits.len() / 2
            } else {
                (hits.len() / 2).saturating_sub(1)
            };
            // The walk from the word's last rest names one of them where
            // the pool still holds that rest ([`rest_walk_word`]).
            let walked = rest_walk_word(k, at, chain, pool).filter(|w| hits.contains(w));
            (
                k,
                (run && !hits.is_empty()).then(|| walked.unwrap_or(hits[mid])),
            )
        })
        .collect();
    if mids.iter().all(|m| m.1.is_some()) {
        for (k, w) in mids {
            pose[k] = w;
        }
    }
}

/// The displayed value of a word the live task landed, walked forward from
/// the word's last rest: a framing re-armed every pass on the shots' divisor
/// (`inc = ceil(gap / 0xC)`, `step * inc` a pass) closes on its endpoint
/// along one sequence of gaps from where it set out, and only one value of
/// that sequence lies the chain's passes short of the landing. The rest is
/// the endpoint of the pool's older tasks that held the word still
/// (increment `0`) on another endpoint, where they all name one.
///
/// `battle_deene_ironman_strike`'s TR z landed on `5120` at `1` a vsync, two
/// step-3 passes inside the lag, which admits `5114..=5116`; seven older
/// tasks hold it at rest on `4915`. From a gap of `205` the walk reads
/// `151, 112, 82, 61, 43, 31, 22, 16, 10, 7, 4, 1, 0`, and the gap two passes
/// before the landing is `4`: `5116`. The still reads `.9866` there, `.9597`
/// on the middle `5115`.
///
/// `battle_rugi_berserker_3_strike`'s TR y walks from `1024` the same way
/// (`.9783` to `.9909`).
///
/// `None` on a focus word, where the pool holds no single rest, the chain's passes are not all
/// one step, or its arms do not admit the shots' divisor. It assumes that
/// step for the whole walk, which the RAM does not hold; the admitted range
/// bounds what a wrong guess can do.
fn rest_walk_word(
    k: usize,
    at: i32,
    chain: &[(Task, i32, (i32, i32))],
    pool: &[Task],
) -> Option<i32> {
    const D: i32 = 0xC;
    // The eye's words only: a framing's eye endpoints are its own constants,
    // so an older task's names where the eye stood, while a focus endpoint
    // is a body's position and an idle table's is the formation's
    // (`battle_garmel_zenoir_fire_claw_mid_cast`'s focus x reads `.9066` on
    // the middle and `.8875` walked from the idle table's `-829`).
    if !(3..=5).contains(&k) {
        return None;
    }
    let live = chain.first()?;
    let step = live.1;
    if step <= 0
        || chain
            .iter()
            .any(|c| c.1 != step || !(c.2.0..=c.2.1).contains(&D))
        || chain.iter().any(|c| c.0.end[k] as i16 != at as i16)
    {
        return None;
    }
    let mut rests = pool
        .iter()
        .filter(|t| t.inc[k] == 0 && t.end[k] as i16 != at as i16)
        .map(|t| t.end[k]);
    let rest = rests.next()?;
    if rests.any(|r| r != rest) {
        return None;
    }
    // The gaps the walk leaves, pass by pass, down to the landing.
    let mut gaps = vec![(at - rest).abs()];
    while let Some(&g) = gaps.last().filter(|&&g| g > 0) {
        gaps.push((g - step * ((g + D - 1) / D)).max(0));
        if gaps.len() > 64 {
            return None;
        }
    }
    let back = gaps.len().checked_sub(1 + chain.len())?;
    Some(at - (at - rest).signum() * gaps[back])
}

/// Every eye or focus word `pose` leaves open stood on the endpoint of the
/// task that walked the displayed pass, where the chained tasks' arms admit
/// it: all of them or none. Without the arm's divisor the arms bound such a
/// word to a range rather than a value (`chitei2_kemaro_v2_pre_lava_breath`'s
/// focus x: `-296..=-293` under case 8's tasks walking `-1` toward `-296`,
/// `-297`, `-299`), and the frame on screen stands on the displayed task's
/// endpoint: a word whose increment is a small gap's share lands inside the
/// pass the task walks. Over the battle stills this names eleven frames
/// (`image` `.6814` to `.9997` there, `battle_kor_gaza_166_strike` `.7522` to
/// `.9979`) and moves no other. `LEGAIA_DIAG_S4_NO_OPEN_WORD_ENDPOINT` turns
/// it off.
fn stand_open_words_on_endpoint(
    pose: &mut [Option<i32>; 9],
    word: &impl Fn(u32) -> i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
) {
    if chain.is_empty() {
        return;
    }
    let open: Vec<usize> = (3..9).filter(|&k| pose[k].is_none()).collect();
    let fits = |k: usize, x: i32| {
        let mut v = x;
        for (task, t, d) in chain.iter().rev() {
            if !arms(task.inc[k], task.end[k], v, *d) {
                return false;
            }
            v = walks(task.inc[k], task.end[k], v, *t);
        }
        v == word(EYE_WORDS[k - 3])
    };
    if open.iter().all(|&k| fits(k, oldest.end[k])) {
        for k in open {
            pose[k] = Some(oldest.end[k]);
        }
    }
}

/// The displayed pose under a table built **once**, `vsyncs` before the RAM's
/// (`newest` of them on the RAM's own pass), where the pool still holds the
/// task the table was armed over.
///
/// Such a table walks every word `increment * t` from where that task left it,
/// so its age `t` dates the words that have landed since. The bounds on `t`:
/// an angle's origin is the older task's own, exact; an eye or focus word's is
/// that task's endpoint, short of it by no more than the vsyncs its slowest
/// angle still had to run; a word landed on the pass before the RAM's (what
/// the floor of that pass shows) took no longer than `t - newest`; and one
/// divisor arms every increment. `None` unless every age left names one pose.
///
/// `battle_taiku_thermo_void_accessories_mid_cast` (arm 2): pitch `4064` to
/// `3936` on `-1`, landed a pass back, so `t >= 132`; TR z `1647` on `-7` from
/// a task one vsync short of `2380` on `-192`, so `t <= 132`. The frame on
/// screen stood on pitch `3940`: every pixel identical, `15437` off on `3936`.
pub(super) fn once_built_pose(ram: &[u8], ctx: u32, vsyncs: i32, newest: i32) -> Option<[i32; 9]> {
    const MOST_AGE: i32 = 0x100;
    let all = tasks(ram, ctx);
    let words = camera_words(ram);
    let mut live = all.iter().filter(|t| !t.marked);
    let task = *live.next().filter(|_| live.next().is_none())?;
    let gap = |k: usize, from: i32, to: i32| {
        if k < 2 {
            (to - from + 2048).rem_euclid(4096) - 2048
        } else {
            to - from
        }
    };
    let mut shown: Option<[i32; 9]> = None;
    for prior in all.iter().filter(|t| t.marked) {
        // What the older task still had to run, by its slowest angle.
        let short = (0..2)
            .filter(|&k| prior.inc[k] != 0)
            .map(|k| (prior.arc[k] + prior.inc[k].abs() - 1) / prior.inc[k].abs())
            .max()
            .unwrap_or(0);
        for t in newest.max(1)..=MOST_AGE {
            let mut d = (1, i32::MAX);
            let fits = (0..9).filter(|&k| k != 2).all(|k| {
                let (inc, end, now) = (task.inc[k], task.end[k], words[k]);
                let left = gap(k, now, end);
                // Where the word set out: the two ends of what the older task
                // and this one's own walk admit.
                let from = if k < 2 {
                    (prior.angle_after(k), prior.angle_after(k))
                } else {
                    let (a, b) = (prior.end[k] - prior.inc[k] * short, prior.end[k]);
                    (a.min(b), a.max(b))
                };
                let from = if left != 0 {
                    let at = now - inc * t;
                    let at = if k < 2 { at.rem_euclid(4096) } else { at };
                    if at < from.0 || at > from.1 {
                        return false;
                    }
                    (at, at)
                } else {
                    from
                };
                let (a, b) = (gap(k, from.0, end), gap(k, from.1, end));
                if inc == 0 {
                    return a.signum() != b.signum() || a == 0 || b == 0;
                }
                let (lo, hi) = if inc > 0 {
                    (a.min(b).max(1), a.max(b))
                } else {
                    ((-a).min(-b).max(1), (-a).max(-b))
                };
                if hi < 1 || (left == 0 && lo > inc.abs() * (t - newest)) {
                    return false;
                }
                // `inc = ceil(gap / d)` for some gap of the range.
                let i = inc.abs();
                d.0 = d.0.max((lo + i - 1) / i);
                if i > 1 {
                    d.1 = d.1.min((hi + i - 2) / (i - 1) - 1);
                }
                d.0 <= d.1
            });
            if !fits {
                continue;
            }
            let pose: Option<Vec<i32>> = (0..9)
                .map(|k| {
                    let (inc, end, now) = (task.inc[k], task.end[k], words[k]);
                    if k == 2 || inc == 0 {
                        return Some(now);
                    }
                    if gap(k, now, end) != 0 {
                        return Some(now - inc * vsyncs);
                    }
                    let walked = inc * (t - vsyncs);
                    if k < 2 {
                        let from = prior.angle_after(k);
                        let all = gap(k, from, end);
                        return Some(if walked.abs() >= all.abs() {
                            now
                        } else {
                            from + walked
                        });
                    }
                    // An eye or focus word is named only where its whole range
                    // had landed by then.
                    let far = prior.end[k] - prior.inc[k] * short;
                    let most = gap(k, far, end).abs().max(gap(k, prior.end[k], end).abs());
                    (walked.abs() >= most).then_some(now)
                })
                .collect();
            let pose: [i32; 9] = pose?.try_into().ok()?;
            if shown.is_some_and(|s| s != pose) {
                return None;
            }
            shown = Some(pose);
        }
    }
    shown
}

/// The eye and focus words' addresses, in the table's order.
const EYE_WORDS: [u32; 6] = [
    0x8008_40B8,
    0x8008_40BC,
    0x8008_40C0,
    0x8008_9118,
    0x8008_911C,
    0x8008_9120,
];

/// Whether the builder arms increment `inc` toward `end` from `from` on a
/// divisor in `d`: `ceil(|gap| / d)` signed by the gap, over the halfwords
/// (`lh` / `subu` / `divu`, `0x801D8438..0x801D8474`).
fn arms(inc: i32, end: i32, from: i32, d: (i32, i32)) -> bool {
    let gap = i32::from(end as i16) - i32::from(from as i16);
    if inc == 0 || gap == 0 {
        return inc == gap;
    }
    if inc.signum() != gap.signum() {
        return false;
    }
    let (g, i) = (gap.abs(), inc.abs());
    (d.0..=d.1.min(0x100)).any(|d| (g + d - 1) / d == i)
}

/// The walker's step of an eye or focus word: `increment * vsyncs` on, and
/// onto the endpoint once it passes it (`0x8002156C..0x80021664`).
fn walks(inc: i32, end: i32, from: i32, t: i32) -> i32 {
    let to = from + inc * t;
    if inc != 0 && (end - to).signum() == -inc.signum() {
        end
    } else {
        to
    }
}

/// An eye or focus word the chain could not name (a pass landed it on its
/// endpoint), where the tasks' own arms pin it: the one displayed value from
/// which every chained task, armed on the builder's rule ([`arms`]) and
/// walked its vsyncs ([`walks`]), leaves the RAM's `ram`, and from which the
/// oldest task (`oldest`, whose walk ended on the displayed pass) could have
/// set out on some walk of at most [`MAX_WALK`]. `None` where several values
/// (or none) fit: the word then stays on the ease laws' walk back.
///
/// `battle_jou_nova_v3_scythe_wind_mid_cast`'s TR z: the tasks carry `-1`,
/// `-8`, `-17` toward `2816`, `2764`, `2713` (arm 3's `0x700 - cd`
/// prescaled), and `2849` is the one value the three allow; its focus words
/// (`-1`, `-1`, `0`) stay open, `1..=4` off their endpoints.
fn pinned_word(
    k: usize,
    ram: i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
) -> Option<i32> {
    let hits = admitted_words(k, ram, chain, oldest);
    (hits.len() == 1).then(|| hits[0])
}

/// Every displayed value of eye or focus word `k` the chain admits
/// ([`pinned_word`]'s test), in order.
fn admitted_words(
    k: usize,
    ram: i32,
    chain: &[(Task, i32, (i32, i32))],
    oldest: &Task,
) -> Vec<i32> {
    if chain.is_empty() {
        return Vec::new();
    }
    let d = chain
        .iter()
        .fold((1, i32::MAX), |r, c| (r.0.max(c.2.0), r.1.min(c.2.1)));
    let fits = |x: i32| {
        let mut v = x;
        for (task, t, d) in chain.iter().rev() {
            if !arms(task.inc[k], task.end[k], v, *d) {
                return false;
            }
            v = walks(task.inc[k], task.end[k], v, *t);
        }
        if v != ram {
            return false;
        }
        let (inc, end) = (oldest.inc[k], oldest.end[k]);
        x as i16 == end as i16
            || d.0 > d.1
            || (inc != 0 && (1..=MAX_WALK).any(|t| arms(inc, end, x - inc * t, d)))
    };
    (ram - 0x800..=ram + 0x800).filter(|&x| fits(x)).collect()
}

/// The pose on screen when the RAM's live task has not walked yet: the
/// results frame arms its table (`0x8004FC80..0x8004FC90`) on a pass the
/// state was saved inside, before the walker ran, so the live words are
/// where the pass before left them and the display shows the pass before
/// that, one walk further back. A win's results arm comes off the load
/// window's case-8 stand-off, which re-arms every load pass on a yaw the
/// counter's drift moves (`battle_jou_gala_finisher_results_retail`: the
/// stand-off tasks land the yaw on `3100`, then `3101`; the results table's
/// arc is its whole `369`).
///
/// `step` is that pass's frame step. The task `P` that left the live words
/// is the dead one whose angles stand on the RAM's and whose moving words
/// sit on its endpoints (it landed them; the live task stepped nothing).
/// Its predecessor `Q` stood within `P`'s walk of `P`'s endpoints: on an
/// angle `P` landed, inside `step * |inc|` on `P`'s side; on one still open,
/// exactly `P`'s arc plus that walk back. A word `Q` holds at increment `0`
/// stood on `Q`'s endpoint (the builder's `ceil(gap / d)` is `0` only on a
/// gap of `0`, `0x801D8438..0x801D8474`), and `P` armed toward its own from
/// there. `None` unless exactly one `P` and one `Q` fit.
pub(super) fn displayed_raw_pose_unwalked(
    ram: &[u8],
    ctx: u32,
    step: u8,
) -> Option<[Option<i32>; 9]> {
    let all = tasks(ram, ctx);
    let step = i32::from(step.max(1));
    let word = |va: u32| game_anchors::u32_at(ram, va) as i32;
    let angles = [
        i32::from(game_anchors::u16_at(ram, 0x8007_B790) & 0xFFF),
        i32::from(game_anchors::u16_at(ram, 0x8007_B792) & 0xFFF),
    ];
    let words: [i32; 6] = EYE_WORDS.map(word);
    let rec = |k: u32| {
        let at = ctx + camera_align::TWEEN_TABLE + k * 4;
        (
            i32::from(game_anchors::i16_at(ram, at)).abs(),
            i32::from(game_anchors::i16_at(ram, at + 2)),
        )
    };
    let mut live = all.iter().filter(|t| {
        !t.marked && (0..9u32).all(|k| (t.inc[k as usize].abs(), t.end[k as usize]) == rec(k))
    });
    let live = *live.next().filter(|_| live.next().is_none())?;
    if (0..2).any(|k| live.angle_after(k) != angles[k]) {
        return None;
    }
    let on_end = |t: &Task, k: usize| (words[k - 3] as i16) == (t.end[k] as i16);
    let left_live = |t: &Task| {
        *t != live
            && (0..2).all(|k| t.angle_after(k) == angles[k])
            && (3..9).all(|k| t.inc[k] == 0 || on_end(t, k))
    };
    let mut ps = all.iter().filter(|t| left_live(t));
    let p = *ps.next().filter(|_| ps.next().is_none())?;
    let angle_from = |q: &Task, k: usize| {
        let from = q.angle_after(k);
        if p.inc[k] == 0 {
            return from == p.end[k].rem_euclid(4096);
        }
        if p.arc[k] != 0 {
            return p.angle_before(k, step) == Some(from);
        }
        let gap = (p.end[k] - from + 2048).rem_euclid(4096) - 2048;
        gap.signum() == p.inc[k].signum() && gap.abs() <= step * p.inc[k].abs()
    };
    let mut qs = all
        .iter()
        .filter(|q| **q != live && **q != p && (0..2).all(|k| angle_from(q, k)));
    let q = *qs.next().filter(|_| qs.next().is_none())?;
    let angle = |k: usize| {
        if p.inc[k] != 0 && p.arc[k] != 0 {
            p.angle_before(k, step)
        } else {
            Some(q.angle_after(k))
        }
    };
    let eye = |k: usize| {
        if p.inc[k] == 0 {
            Some(words[k - 3])
        } else if q.inc[k] == 0 && arms(p.inc[k], p.end[k], q.end[k], (1, 0x100)) {
            Some(q.end[k])
        } else {
            None
        }
    };
    Some(std::array::from_fn(|k| match k {
        0 | 1 => angle(k),
        2 => None,
        _ => eye(k),
    }))
    .filter(|pose: &[Option<i32>; 9]| pose[0].is_some() && pose[1].is_some())
}

/// [`displayed_raw_pose_unwalked`] laid over `shown`, as
/// [`displayed_pose_over`] lays the chain.
pub(super) fn displayed_pose_unwalked_over(
    ram: &[u8],
    ctx: u32,
    step: u8,
    shown: legaia_engine_camera::projection::BattleCamPose,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    Some(lay_raw_pose(
        displayed_raw_pose_unwalked(ram, ctx, step)?,
        shown,
    ))
}

pub(super) fn lay_raw_pose(
    raw: [Option<i32>; 9],
    shown: legaia_engine_camera::projection::BattleCamPose,
) -> legaia_engine_camera::projection::BattleCamPose {
    let mut p = shown;
    let set = |dst: &mut f32, v: Option<i32>| {
        if let Some(v) = v {
            *dst = v as f32;
        }
    };
    set(&mut p.pitch, raw[0]);
    set(&mut p.yaw, raw[1]);
    for k in 0..3 {
        set(&mut p.tr[k], raw[3 + k]);
        // Engine focus is the stored word negated.
        set(&mut p.focus[k], raw[6 + k].map(|v| -v));
    }
    p
}

/// [`displayed_raw_pose_on`] laid over `shown`, the pose the ease laws walked
/// back to: every component the chain names replaces the walk back's.
pub(super) fn displayed_pose_over(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    shown: legaia_engine_camera::projection::BattleCamPose,
    divisor: Option<i32>,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    Some(lay_raw_pose(
        displayed_raw_pose_on(ram, ctx, steps, divisor)?,
        shown,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn task(inc: i32, end: i32) -> Task {
        let mut t = Task {
            inc: [0; 9],
            end: [0; 9],
            arc: [0; 3],
            marked: true,
        };
        t.inc[5] = inc;
        t.end[5] = end;
        t
    }

    /// `battle_jou_nova_v3_scythe_wind_mid_cast`'s TR z: three re-armed
    /// tasks at step 4 leave one displayed value.
    #[test]
    fn the_tasks_arms_pin_a_landed_eye_word() {
        let chain = [
            (task(-1, 2816), 4, (0xC, 0xC)),
            (task(-8, 2764), 4, (0xC, 0xC)),
        ];
        assert_eq!(pinned_word(5, 2816, &chain, &task(-17, 2713)), Some(2849));
    }

    /// An open word stands on the displayed task's endpoint where the newer
    /// tasks' arms admit it (`chitei2_kemaro_v2_pre_lava_breath`'s focus x,
    /// laid on TR z here), and stays open where they do not.
    #[test]
    fn an_open_word_stands_on_the_displayed_tasks_endpoint() {
        let chain = [
            (task(-1, -299), 3, (11, i32::MAX)),
            (task(-1, -297), 3, (11, i32::MAX)),
        ];
        let word = |_va: u32| -299;
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_on_endpoint(&mut pose, &word, &chain, &task(-1, -296));
        assert_eq!(pose[5], Some(-296));
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_on_endpoint(&mut pose, &word, &chain, &task(-1, -280));
        assert_eq!(pose[5], None, "-280 is past the newer arm's reach");
    }

    /// An open word the live task landed stands on the middle of the
    /// values the chain admits (`battle_deroa_jette_shadow_break_mid_cast`'s
    /// focus x, laid on TR z here: `+1` a vsync at step 3 toward `-665`,
    /// admitted `-671..=-669`), and stays open where the live task held it.
    #[test]
    fn a_word_the_live_task_landed_stands_mid_range() {
        let chain = [(task(1, -665), 3, (12, 12)), (task(1, -665), 3, (12, 12))];
        let word = |_va: u32| -665;
        assert_eq!(
            admitted_words(5, -665, &chain, &task(1, -665)),
            vec![-671, -670, -669]
        );
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &chain, &task(1, -665), &[]);
        assert_eq!(pose[5], Some(-670));
        let held = [(task(0, -665), 3, (12, 12)), (task(1, -665), 3, (12, 12))];
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &held, &task(1, -665), &[]);
        assert_eq!(pose[5], None, "the live task held the word on its endpoint");
        // An even run has two middles; the word stands on the one further
        // from its endpoint (`player_steal_skeleton_pre`'s TR y: `+1` a
        // vsync at step 2 toward `1024`, admitted `1020..=1021`).
        let even = [(task(1, 1024), 2, (12, 12)), (task(1, 1024), 2, (12, 12))];
        let word = |_va: u32| 1024;
        assert_eq!(
            admitted_words(5, 1024, &even, &task(1, 1024)),
            vec![1020, 1021]
        );
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &even, &task(1, 1024), &[]);
        assert_eq!(pose[5], Some(1020));
        let down = [(task(-1, 1024), 2, (12, 12)), (task(-1, 1024), 2, (12, 12))];
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &down, &task(-1, 1024), &[]);
        assert_eq!(pose[5], Some(1028));
        // The live task walks the word on, off its own endpoint: an older
        // task landed it (`battle_doman_killer_wolf_terror_scream_mid_cast`).
        let walked = [(task(-7, 4761), 3, (12, 12)), (task(1, 4838), 3, (12, 12))];
        let word = |_va: u32| 4817;
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &walked, &task(1, 4838), &[]);
        assert_eq!(pose[5], None, "an older task landed the word");
    }

    /// A displayed-pass source fills the words the chain leaves open where
    /// it names every word the chain does
    /// (`battle_jou_orb_v3_grand_beam_mid_cast`'s focus z), and moves
    /// nothing from another pass.
    #[test]
    fn a_displayed_source_fills_the_open_words() {
        let words = [60, 47, 0, 0, 1052, 5982, 600, 0, -818];
        let mut pose = [
            Some(60),
            Some(47),
            None,
            Some(0),
            Some(1052),
            Some(5982),
            Some(600),
            Some(0),
            None,
        ];
        assert!(with_displayed_words(Some(words), || {
            fill_from_displayed_source(&mut pose)
        }));
        assert_eq!(pose[8], Some(-818));
        let mut other = [
            Some(63),
            Some(59),
            None,
            Some(0),
            Some(1037),
            Some(6063),
            Some(600),
            Some(0),
            None,
        ];
        assert!(!with_displayed_words(Some(words), || {
            fill_from_displayed_source(&mut other)
        }));
        assert_eq!(other[8], None);
        let mut none = [
            Some(60),
            Some(47),
            None,
            Some(0),
            Some(1052),
            Some(5982),
            Some(600),
            Some(0),
            None,
        ];
        assert!(!fill_from_displayed_source(&mut none));
    }

    /// A word the tasks walk at `-1` and `0` stays open.
    #[test]
    fn a_word_the_arms_leave_open_stays_unpinned() {
        let chain = [
            (task(0, -350), 4, (0xC, 0xC)),
            (task(-1, -350), 4, (0xC, 0xC)),
        ];
        assert_eq!(pinned_word(5, -350, &chain, &task(-1, -350)), None);
    }

    /// `battle_deene_ironman_strike`'s TR z: landed on `5120` two step-3
    /// passes inside the lag, at rest on `4915` before the strike framing.
    #[test]
    fn a_landed_word_stands_on_the_walk_from_its_rest() {
        let chain = [(task(1, 5120), 3, (12, 12)), (task(1, 5120), 3, (12, 12))];
        let pool = [task(0, 4915), task(0, 4915), task(1, 5120)];
        assert_eq!(rest_walk_word(5, 5120, &chain, &pool), Some(5116));
        let word = |_va: u32| 5120;
        let mut pose = [Some(0); 9];
        pose[5] = None;
        stand_open_words_mid_range(&mut pose, &word, &chain, &task(1, 5120), &pool);
        assert_eq!(pose[5], Some(5116));
        // Two rests name none, and neither does a chain of mixed steps.
        let two = [task(0, 4915), task(0, 4800)];
        assert_eq!(rest_walk_word(5, 5120, &chain, &two), None);
        let mixed = [(task(1, 5120), 3, (12, 12)), (task(1, 5120), 2, (12, 12))];
        assert_eq!(rest_walk_word(5, 5120, &mixed, &pool), None);
    }
}
