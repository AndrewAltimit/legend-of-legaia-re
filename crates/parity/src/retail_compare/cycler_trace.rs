//! The displayed phase of a CLUT-cell cycler whose program the loop walker
//! ([`super::cycler_displayed_adds_flagged`]) does not read: counted loops
//! (`0x18 n .. 0x19`, `0x1A n .. 0x1B`) inside the never-retiring one, and
//! `2F 05`, which writes `rand() % m + a` into a later operand (a loop count
//! or a wait).
//!
//! The walk steps the program back op by op along the path it executed,
//! from the PC `+0x70` and the two loop registers the move VM keeps on the
//! part (`+0x88` / `+0x8C` for `0x18` / `0x19`, `+0x8A` / `+0x8E` for
//! `0x1A` / `0x1B`: the open's PC and the count left, `0x4000` for a loop that
//! never retires; `legaia_engine_vm::move_vm` `0x18..0x1B`). A loop's body
//! start was reached from its close while the count left is below the
//! operand (a count of `N` runs the body `N + 1` times), and from the open on
//! the first pass; stepping back over a close that fell through takes the
//! register back to that loop with nothing left. A word `2F 05` wrote is
//! unknown before the op that wrote it: the walk gives up where it needs one.
//!
//! The run and tick arithmetic is the loop walker's: the part tick drains the
//! wait, integrates the velocities, uploads, and only then runs the program,
//! so the displayed frame's adds are the RAM's with the runs inside the lag
//! undone.
//!
//! `koin1b_field_route_walk`'s lamp cell `(160, 507)` runs
//! `1A 4000, 2F 05 4 24 1, 18 n, 2B v=-16, 09 1, 2B v=0, 09 1, 19,
//! 2F 05 0 2 1, 18 n, 2B v=-16, 09 1, 2B v=48, 09 1, .., 2B v=0, 09 1, 19`,
//! parked at `+56` (`v = 48`) on the second loop's second pass: three runs
//! back, through that loop's close, it stands on `v = -16`, the frame on
//! screen's.
// REF: FUN_80021DF4, FUN_80023070

/// One decoded op of a cycler program.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Op {
    Wait,
    Set([i16; 3]),
    Add([i16; 3]),
    Vel([i16; 3]),
    /// `2F 1E off d`: `d` added to word `target`.
    Bump {
        target: usize,
        d: i16,
    },
    /// `2F 05 a m off`: word `target` takes `a + rand() % m`.
    Rand {
        target: usize,
    },
    /// `2F 27 slot`: saves the adds; moves none.
    Pass,
    /// `0x18` (pair 0) / `0x1A` (pair 1) with its count operand at `+1`.
    Open(usize),
    /// `0x19` / `0x1B`.
    Close(usize),
}

/// The program decoded from word `2` to the first op outside the set:
/// `(index, op, size)`.
fn decode(words: &[i16]) -> Vec<(usize, Op, usize)> {
    let mut out = Vec::new();
    let mut i = 2;
    let arg3 = |i: usize| -> Option<[i16; 3]> {
        Some([*words.get(i + 1)?, *words.get(i + 2)?, *words.get(i + 3)?])
    };
    while let Some(&w) = words.get(i) {
        let (op, size) = match w {
            0x09 => (Op::Wait, 2),
            0x2B => match arg3(i) {
                Some(a) => (Op::Set(a), 4),
                None => break,
            },
            0x2D => match arg3(i) {
                Some(a) => (Op::Add(a), 4),
                None => break,
            },
            0x2E => match arg3(i) {
                Some(a) => (Op::Vel(a), 4),
                None => break,
            },
            // The capture's StoreImage: a setup op the loops never repeat.
            0x2C => (Op::Pass, 5),
            0x18 => (Op::Open(0), 2),
            0x1A => (Op::Open(1), 2),
            0x19 => (Op::Close(0), 1),
            0x1B => (Op::Close(1), 1),
            0x2F => match words.get(i + 1).copied() {
                Some(0x1E) => match (words.get(i + 2), words.get(i + 3)) {
                    (Some(&off), Some(&d)) if off >= 0 => (
                        Op::Bump {
                            target: i + off as usize + 4,
                            d,
                        },
                        4,
                    ),
                    _ => break,
                },
                Some(0x05) => match words.get(i + 4) {
                    Some(&off) if off >= 0 => (
                        Op::Rand {
                            target: i + off as usize + 5,
                        },
                        5,
                    ),
                    _ => break,
                },
                Some(0x27) => (Op::Pass, 3),
                _ => break,
            },
            _ => break,
        };
        out.push((i, op, size));
        i += size;
    }
    out
}

/// A loop register: the open's PC and the count left, or a loop the walk has
/// stepped back out of whose open it does not know.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Reg {
    Live { open: usize, left: u16 },
    Unknown,
}

/// Where the walk stands: before op `pos` (an index into the decoded ops),
/// with the loop registers and the program words as they stood there.
#[derive(Debug, Clone)]
struct Cursor {
    pos: usize,
    regs: [Reg; 2],
    words: Vec<Option<i16>>,
}

struct Program {
    ops: Vec<(usize, Op, usize)>,
}

impl Program {
    fn at(&self, word: usize) -> Option<usize> {
        self.ops.iter().position(|&(i, _, _)| i == word)
    }

    /// The close matching the open at op index `o`.
    fn close_of(&self, o: usize) -> Option<usize> {
        let Op::Open(pair) = self.ops[o].1 else {
            return None;
        };
        (o + 1..self.ops.len()).find(|&j| self.ops[j].1 == Op::Close(pair))
    }

    /// The open matching the close at op index `c`.
    fn open_of(&self, c: usize) -> Option<usize> {
        let Op::Close(pair) = self.ops[c].1 else {
            return None;
        };
        (0..c).rev().find(|&j| self.ops[j].1 == Op::Open(pair))
    }

    /// Step `cur` back over the op executed before it; returns that op's
    /// index, with `cur` now standing before it. `None` where the path back
    /// is not known.
    fn step_back(&self, cur: &mut Cursor) -> Option<usize> {
        let pos = cur.pos;
        // A loop body's first op: reached from the close on a later pass.
        if pos > 0
            && let Op::Open(pair) = self.ops[pos - 1].1
        {
            let open = pos - 1;
            let open_word = self.ops[open].0;
            match cur.regs[pair] {
                Reg::Live { open: o, left } if o == open_word => {
                    let close = self.close_of(open)?;
                    if left & 0x4000 != 0 {
                        cur.pos = close;
                        return Some(close);
                    }
                    let n = (*cur.words.get(open_word + 1)?)? as u16;
                    if left < n {
                        cur.regs[pair] = Reg::Live {
                            open: o,
                            left: left + 1,
                        };
                        cur.pos = close;
                        return Some(close);
                    }
                    // The first pass: back over the open itself.
                    cur.regs[pair] = Reg::Unknown;
                    cur.pos = open;
                    return Some(open);
                }
                _ => return None,
            }
        }
        if pos == 0 {
            return None;
        }
        let prev = pos - 1;
        match self.ops[prev].1 {
            // A close the walk meets in straight order fell through: its
            // count ran out.
            Op::Close(pair) => {
                let open = self.open_of(prev)?;
                let n = (*cur.words.get(self.ops[open].0 + 1)?)? as u16;
                if n & 0x4000 != 0 {
                    return None;
                }
                cur.regs[pair] = Reg::Live {
                    open: self.ops[open].0,
                    left: 0,
                };
            }
            Op::Open(_) => return None,
            _ => {}
        }
        cur.pos = prev;
        Some(prev)
    }
}

/// [`super::cycler_displayed_adds`] for a program with counted loops and
/// `2F 05` writes, walked along its executed path: `regs` are the part's
/// `+0x88 / +0x8C` and `+0x8A / +0x8E`. `None` where the path or an
/// overwritten word is not known, a set needs an earlier value on a channel a
/// velocity moves, or the op before `pc` is not a wait.
#[allow(clippy::too_many_arguments)]
pub fn cycler_traced_adds(
    words: &[i16],
    regs: [(u16, u16); 2],
    pc: usize,
    k: i32,
    adds: [i16; 3],
    vel: [i16; 3],
    step: u8,
    lag: i32,
) -> Option<[i16; 3]> {
    let prog = Program { ops: decode(words) };
    if !prog
        .ops
        .iter()
        .any(|&(_, op, _)| matches!(op, Op::Rand { .. }))
    {
        return None;
    }
    let mut cur = Cursor {
        pos: prog.at(pc).or_else(|| {
            // The PC past the last decoded op.
            let &(i, _, s) = prog.ops.last()?;
            (i + s == pc).then_some(prog.ops.len())
        })?,
        regs: regs.map(|(open, left)| Reg::Live {
            open: usize::from(open),
            left,
        }),
        words: words.iter().map(|&w| Some(w)).collect(),
    };
    let dt = i32::from(step.max(1)) * legaia_engine_field::clut_cell_fx::SPEED_SCALAR as i32;
    let held = |v: i16| i32::from(v).max(0) * 8 / dt + 1;
    let mut a = adds.map(i32::from);
    let mut v = vel.map(i32::from);
    let channel_moves = |ch: usize, v: &[i32; 3], prog: &Program| {
        v[ch] != 0
            || prog
                .ops
                .iter()
                .any(|(_, op, _)| matches!(op, Op::Vel(x) if x[ch] != 0))
    };
    // The run that ended before `pc` ended on a wait.
    if !matches!(prog.ops.get(cur.pos.checked_sub(1)?)?.1, Op::Wait) {
        return None;
    }
    let mut run_ago = k;
    for tick in 0..=lag {
        if tick == run_ago {
            // Back over the run's closing wait, then each op to the wait
            // before it.
            let w = prog.step_back(&mut cur)?;
            if !matches!(prog.ops[w].1, Op::Wait) {
                return None;
            }
            loop {
                let mut probe = cur.clone();
                let q = prog.step_back(&mut probe)?;
                let (qi, op, _) = prog.ops[q];
                if matches!(op, Op::Wait) {
                    let wv = (*probe.words.get(qi + 1)?)?;
                    run_ago += held(wv);
                    break;
                }
                cur = probe;
                match op {
                    Op::Add(d) => {
                        for ch in 0..3 {
                            a[ch] -= i32::from(d[ch]);
                        }
                    }
                    Op::Bump { target, d } => {
                        let w = cur.words.get_mut(target)?;
                        *w = Some((*w)?.wrapping_sub(d));
                    }
                    Op::Rand { target } => {
                        *cur.words.get_mut(target)? = None;
                    }
                    Op::Pass | Op::Open(_) | Op::Close(_) => {}
                    Op::Vel(_) | Op::Set(_) => {
                        // The value before: the previous op of the kind along
                        // the path, plus the adds between for a set.
                        let mut back = cur.clone();
                        let mut between = [0i32; 3];
                        let found = loop {
                            let p = prog.step_back(&mut back)?;
                            match (prog.ops[p].1, op) {
                                (Op::Vel(x), Op::Vel(_)) | (Op::Set(x), Op::Set(_)) => break x,
                                (Op::Add(d), Op::Set(_)) => {
                                    for ch in 0..3 {
                                        between[ch] += i32::from(d[ch]);
                                    }
                                }
                                (Op::Bump { .. }, _) => return None,
                                _ => {}
                            }
                        };
                        if matches!(op, Op::Vel(_)) {
                            v = found.map(|x| i32::from(x) << 3);
                        } else {
                            for ch in 0..3 {
                                if channel_moves(ch, &v, &prog) {
                                    return None;
                                }
                                a[ch] = i32::from(found[ch]) + between[ch];
                            }
                        }
                    }
                    Op::Wait => unreachable!(),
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

#[cfg(test)]
mod tests {
    use super::*;

    /// `koin1b`'s lamp cell `(160, 507)` at `+56`, on the second loop's
    /// second pass (count `1`, nothing left): three runs back it stands on
    /// the first pass's `v = -16`.
    #[test]
    fn koin1b_lamp_cell_walks_back_through_its_counted_loops() {
        let words: Vec<i16> = vec![
            16384, 0, 43, 0, 0, 0, 46, 0, 0, 0, 44, 160, 507, 16, 1, 26, 16384, 47, 5, 4, 24, 1,
            24, 5, 43, 0, 0, -16, 9, 1, 43, 0, 0, 0, 9, 1, 25, 47, 5, 0, 2, 1, 24, 1, 43, 0, 0,
            -16, 9, 1, 43, 0, 0, 48, 9, 1, 43, 0, 0, -72, 9, 11, 43, 0, 0, 0, 9, 1, 43, 0, 0, -16,
            9, 1, 43, 0, 0, 0, 9, 1, 25, 27, 8,
        ];
        // Registers: `0x18` at word 42 with nothing left, `0x1A` at 15.
        let got = cycler_traced_adds(
            &words,
            [(42, 0), (15, 0x4000)],
            56,
            0,
            [0, 0, 48],
            [0; 3],
            2,
            2,
        );
        assert_eq!(got, Some([0, 0, -16]));
        // The newest upload (no lag): the run that made the RAM's adds undone.
        let newest = cycler_traced_adds(
            &words,
            [(42, 0), (15, 0x4000)],
            56,
            0,
            [0, 0, 48],
            [0; 3],
            2,
            0,
        );
        assert_eq!(newest, Some([0, 0, -16]));
    }

    /// A program without a `2F 05` is the loop walker's.
    #[test]
    fn a_program_with_no_rand_write_is_left_to_the_loop_walker() {
        let words = [0x4000i16, 0, 0x1A, 0x4000, 0x2B, 0, 0, 5, 0x09, 1, 0x1B];
        assert_eq!(
            cycler_traced_adds(
                &words,
                [(0, 0), (2, 0x4000)],
                10,
                0,
                [0, 0, 5],
                [0; 3],
                2,
                2
            ),
            None
        );
    }
}
