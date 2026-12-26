//! The texture cell a flipbook sheet showed on the displayed frame.
//!
//! A sprite-arm sheet (`+0x56 == 4`, `+0x9E & 0x4000`) reads its cell off the
//! four halfwords `+0xA8..+0xAE`, and a torch or a brazier turns its pages by
//! op `0x24` / `0x26` between waits, in a loop that never retires. `dolk2`'s
//! torch record steps `0x20` along a row of eight cells and then to the other
//! row, one cell a pass. Which cell a pass drew is time since the entry, and a
//! seed that settles on its own clock stands on another.
//!
//! The record is replayed on the engine's own move VM from its first op until
//! it stands where the RAM's part does (the PC, both loop registers and the
//! cell alike), and the displayed cell is read off the runs before that one.
// REF: FUN_80021DF4, FUN_80023070

use legaia_engine_vm::move_vm::{ActorState, FrameStep, MoveHost, StepResult};

/// The four cell halfwords a sheet's draw reads.
const CELL: [usize; 4] = [0xA8, 0xAA, 0xAC, 0xAE];

/// Runs the replay takes at most: past the longest loop the scenes hold twice
/// over.
const MAX_RUNS: usize = 1024;

/// Ops one run takes at most, against a stream that never waits.
const MAX_OPS: usize = 256;

/// The word the overlay's `2F 0A` / `2F 0B` branch on
/// ([`MoveHost::move_global_predicate_get`]): a torch's record halts with it
/// down.
pub(super) const PREDICATE: u32 = 0x801F_22F4;

/// The host the replay runs on: a cell program reads the predicate and calls
/// nothing.
struct Host {
    predicate: u32,
}
impl MoveHost for Host {
    fn move_global_predicate_get(&self) -> u32 {
        self.predicate
    }
}

/// Where a part's program stands between two runs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct ProgramStand {
    /// `+0x70`.
    pub pc: i16,
    /// `+0x88..+0x8E`: the two loops' PCs and counts.
    pub loops: [u16; 4],
    /// `+0xA8..+0xAE`.
    pub cell: [i16; 4],
}

impl ProgramStand {
    fn of(st: &ActorState) -> Self {
        Self {
            pc: st.pc,
            loops: [st.field_88, st.field_8a, st.field_8c, st.field_8e],
            cell: CELL.map(|o| st.actor_u16(o) as i16),
        }
    }
}

/// The cell the pass `steps.len()` before the RAM's drew, `steps` those
/// passes' frame steps, newest first. `record` is the part's stager record
/// from its `model_sel`, `now` where the RAM's program stands, `wait` its wait
/// timer `+0x54` and `predicate` the RAM's [`PREDICATE`].
///
/// `None` where the replay never stands there (a program that draws a random
/// number, say), or stands there with too few runs behind it.
pub(super) fn displayed_cell(
    record: &[u16],
    now: ProgramStand,
    wait: i16,
    steps: &[u8],
    predicate: u32,
) -> Option<[i16; 4]> {
    let mut host = Host { predicate };
    let mut st = ActorState {
        pc: 2,
        wait_timer: -1,
        ..ActorState::default()
    };
    // One entry a run: where it left the program, and the wait it set.
    let mut runs: Vec<(ProgramStand, i32)> = Vec::new();
    let mut at = None;
    for _ in 0..MAX_RUNS {
        let mut frame = FrameStep::default();
        let ended = (0..MAX_OPS).find_map(|_| match frame.step(&mut host, &mut st, record) {
            None | Some(StepResult::Advance) => None,
            Some(r) => Some(r),
        });
        if ended != Some(StepResult::Wait) {
            break;
        }
        runs.push((ProgramStand::of(&st), i32::from(st.wait_timer)));
        if runs.last().is_some_and(|r| r.0 == now) {
            // The second time round where there is one: the runs before the
            // first are the program's opening.
            let first = at.is_none();
            at = Some(runs.len() - 1);
            if !first {
                break;
            }
        }
    }
    let mut i = at?;
    let mut timer = i32::from(wait);
    for &step in steps {
        let drain = i32::from(step.max(1)) * 8;
        if timer + drain <= runs[i].1 {
            timer += drain;
            continue;
        }
        // The program ran on this pass: the pass before it stood on the run
        // before, its wait drained as far as it goes without running.
        i = i.checked_sub(1)?;
        timer = runs[i].1.rem_euclid(drain);
    }
    Some(runs[i].0.cell)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Two rows of four cells, one a pass, for ever: the shape of `dolk2`'s
    /// torch record.
    fn flipbook(wait: u16) -> Vec<u16> {
        vec![
            0xFFFF, 0, 0x26, 0, 0, 0x1F, 0x1F, 0x1A, 0x4000, // head
            0x18, 3, 0x09, wait, 0x24, 0x20, 0, 0x19, 0x24, 0xFF80, 0x20, // row 0
            0x18, 3, 0x09, wait, 0x24, 0x20, 0, 0x19, 0x24, 0xFF80, 0xFFE0, // row 1
            0x1B, 0x08,
        ]
    }

    fn stand(cell: [i16; 4], row: usize, left: u16) -> ProgramStand {
        let open = [9, 20][row];
        ProgramStand {
            pc: open + 4,
            loops: [open as u16, 7, left, 0x4000],
            cell,
        }
    }

    #[test]
    fn a_page_a_pass_goes_back_a_page_for_each() {
        // Row 1's second cell, two passes on from row 0's last.
        let now = stand([0x20, 0x20, 0x3F, 0x3F], 1, 2);
        let record = flipbook(0);
        assert_eq!(
            displayed_cell(&record, now, 0, &[2, 2], 0),
            Some([0x60, 0, 0x7F, 0x1F])
        );
        // The first cell of the loop: back into the last lap's second row.
        let head = stand([0, 0, 0x1F, 0x1F], 0, 3);
        assert_eq!(
            displayed_cell(&record, head, 0, &[2], 0),
            Some([0x60, 0x20, 0x7F, 0x3F])
        );
    }

    #[test]
    fn a_page_held_through_the_lag_stays() {
        // A wait of six vsyncs, two of them drained.
        let now = stand([0x20, 0, 0x3F, 0x1F], 0, 2);
        let record = flipbook(6);
        assert_eq!(displayed_cell(&record, now, 0, &[2, 2], 0), Some(now.cell));
        assert_eq!(
            displayed_cell(&record, now, 32, &[2, 2], 0),
            Some([0, 0, 0x1F, 0x1F])
        );
    }

    #[test]
    fn a_stand_the_program_never_takes_is_not_seated() {
        let now = stand([0x21, 0, 0x3F, 0x1F], 0, 2);
        assert_eq!(displayed_cell(&flipbook(0), now, 0, &[2, 2], 0), None);
    }
}
