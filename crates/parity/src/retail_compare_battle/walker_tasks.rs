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
/// The steps a pass can take (`0x2BC` and longer read `4`).
const STEPS: std::ops::RangeInclusive<i32> = 1..=4;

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

/// The pose the walker tasks put on screen `steps.len()` passes before the
/// RAM's, newest pass first, in the walker's raw space (angles 12-bit, the
/// eye and the stored focus words); a component is `None` where the chain
/// cannot name it (a pass that landed it). `None` where the chain breaks:
/// no live task, or a pass back whose predecessor is missing or ambiguous.
///
/// Pass `n` back ran task `S`; the task before it is the dead one whose
/// angles stand where `S` set out from (`angle_before`), and its step is the
/// one that makes them meet. An angle `S` landed only bounds its predecessor
/// (within one step of the endpoint); where that leaves several steps or
/// tasks, the step is the frame history's and the task the one armed on the
/// same divisor. The oldest pass back may have no predecessor left (its slot
/// handed out again): its angles come off its own arc on the history's step,
/// whether or not that pass re-armed it (the Done arm's pass before walks the
/// strike band's stale increments).
pub(super) fn displayed_raw_pose(ram: &[u8], ctx: u32, steps: &[u8]) -> Option<[Option<i32>; 9]> {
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
    for n in 0..steps.len() {
        let history = i32::from(steps[n].max(1));
        // The pose before `task`'s pass at `step`.
        let before = |task: &Task, pose: &[Option<i32>; 9], step: i32| {
            let mut b = [None; 9];
            b[0] = task.angle_before(0, step);
            b[1] = task.angle_before(1, step);
            for k in 3..9 {
                b[k] = pose[k].and_then(|p| {
                    // A word on its endpoint may have landed there.
                    (task.inc[k] == 0 || (p as i16) != (task.end[k] as i16))
                        .then(|| p - step * task.inc[k])
                });
            }
            b
        };
        // An angle the pass landed: its predecessor stood within a step.
        let lands_from = |task: &Task, prior: &Task, step: i32| {
            (0..2).all(|k| {
                if task.inc[k] == 0 || task.arc[k] != 0 {
                    return true;
                }
                let gap = (task.end[k] - prior.angle_after(k) + 2048).rem_euclid(4096) - 2048;
                gap.signum() == task.inc[k].signum() && gap.abs() <= step * task.inc[k].abs()
            })
        };
        let mut found: Vec<(i32, &Task, [Option<i32>; 9])> = Vec::new();
        for step in STEPS {
            let b = before(&task, &pose, step);
            if task.divisors(&b).is_none() {
                continue;
            }
            for &prior in &dead {
                if *prior == task {
                    continue;
                }
                let meets = (0..2).all(|k| b[k].is_none_or(|a| prior.angle_after(k) == a));
                if meets && lands_from(&task, prior, step) {
                    let mut b = b;
                    b[0] = Some(prior.angle_after(0));
                    b[1] = Some(prior.angle_after(1));
                    found.push((step, prior, b));
                }
            }
        }
        // Several steps meet only where the angles landed: the history's.
        if found.iter().any(|f| f.0 != found[0].0) {
            found.retain(|f| f.0 == history);
        }
        // Several tasks: the one the same arm re-armed (a shared divisor).
        let distinct =
            |found: &[(i32, &Task, [Option<i32>; 9])]| found.iter().any(|f| f.1 != found[0].1);
        if distinct(&found) {
            let older = steps.get(n + 1).map_or(history, |&s| i32::from(s.max(1)));
            found.retain(|(step, prior, b)| {
                let (Some(own), Some(theirs)) = (
                    task.divisors(&before(&task, &pose, *step)),
                    // The prior's own arm, one more pass back.
                    prior.divisors(&before(prior, b, older)),
                ) else {
                    return false;
                };
                theirs.0.max(own.0) <= theirs.1.min(own.1)
            });
        }
        match found.first() {
            Some(&(_, prior, b)) if !distinct(&found) => {
                pose = b;
                task = *prior;
            }
            // The oldest pass back with its predecessor gone: its own arcs.
            None if n + 1 == steps.len() => return Some(before(&task, &pose, history)),
            _ => return None,
        }
    }
    Some(pose)
}

/// [`displayed_raw_pose`] laid over `shown`, the pose the ease laws walked
/// back to: every component the chain names replaces the walk back's.
pub(super) fn displayed_pose_over(
    ram: &[u8],
    ctx: u32,
    steps: &[u8],
    shown: legaia_engine_camera::projection::BattleCamPose,
) -> Option<legaia_engine_camera::projection::BattleCamPose> {
    let raw = displayed_raw_pose(ram, ctx, steps)?;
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
    Some(p)
}
