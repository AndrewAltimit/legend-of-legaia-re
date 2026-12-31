//! Aligning one script record of two builds, so that a dialog line pairs with
//! the line the same instruction prints on the other disc.
//!
//! A localization is the same program with other strings, except where it is
//! not: the European builds add option rows to the developer menus, drop or add
//! a line of a message, and insert a page. Counting text lines from the start of
//! the record then names a different line from that point on. The alignment
//! here matches the instructions *between* the texts, which translation does
//! not touch, and pairs the texts only where the instructions around them agree.

/// One step of a record's script walk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Step {
    /// An instruction without text: its opcode bytes (with the actor prefix)
    /// and all its bytes.
    Op {
        op: (u8, Option<u8>),
        bytes: Vec<u8>,
    },
    /// A text line: the offset of its first glyph, the opcode that carries it
    /// (`0x1F` for a plain segment), and whether it is a filler row
    /// ([`is_filler_row`]).
    Text {
        off: usize,
        carrier: u8,
        filler: bool,
    },
}

/// The instruction that ends a page of a message and waits for the player.
const PAGE_BREAK: u8 = 0x24;

/// `true` for a row that a European build may carry where the USA build has
/// none: a blank row (the gap between two paragraphs of a long message), or an
/// option row of a developer menu, which opens with the two bytes `81 A6`.
/// `text` starts at the row's first glyph and may run past its end.
pub(super) fn is_filler_row(text: &[u8]) -> bool {
    text.starts_with(&[0x81, 0xA6]) || text.iter().find(|&&b| b != b' ') == Some(&0)
}

/// A step sequence with each message gathered into one unit.
enum Unit<'a> {
    Op(&'a (u8, Option<u8>), &'a [u8]),
    /// The pages of one message; a page is a list of `(offset, filler row)`.
    Message(Vec<Vec<(usize, bool)>>),
}

/// Gather consecutive texts, page breaks between them included, into messages.
fn units(steps: &[Step]) -> Vec<Unit<'_>> {
    let mut out: Vec<Unit> = Vec::new();
    for (i, s) in steps.iter().enumerate() {
        match s {
            Step::Text {
                off,
                carrier,
                filler,
            } => {
                let row = (*off, *filler);
                match out.last_mut() {
                    // A text inside another instruction's operands opens a
                    // message of its own.
                    Some(Unit::Message(pages)) if *carrier == 0x1F => {
                        pages.last_mut().expect("a message has a page").push(row)
                    }
                    _ => out.push(Unit::Message(vec![vec![row]])),
                }
            }
            Step::Op { op, bytes } => {
                let between = matches!(steps.get(i + 1), Some(Step::Text { carrier: 0x1F, .. }));
                match out.last_mut() {
                    Some(Unit::Message(pages)) if *op == (PAGE_BREAK, None) && between => {
                        pages.push(Vec::new())
                    }
                    _ => out.push(Unit::Op(op, bytes)),
                }
            }
        }
    }
    out
}

/// What pairing two units is worth, or `None` when they cannot be the same.
/// Jump distances and inline names differ between builds, so an instruction
/// matches by opcode and is worth more the more of it agrees.
fn worth(a: &Unit, b: &Unit) -> Option<i32> {
    match (a, b) {
        (Unit::Message(p), Unit::Message(q)) => Some(if p.len() == q.len() { 3 } else { 2 }),
        (Unit::Op(x, p), Unit::Op(y, q)) if x == y => Some(if p == q {
            4
        } else if p.len() == q.len() {
            2
        } else {
            1
        }),
        _ => None,
    }
}

/// The unit pairs that every best in-order alignment of the two sequences
/// contains. A unit that could equally well pair elsewhere is left out.
fn certain_pairs(a: &[Unit], b: &[Unit]) -> Vec<(usize, usize)> {
    let (n, m) = (a.len(), b.len());
    let w = m + 1;
    // fwd[i][j]: best over a[..i], b[..j]; bwd[i][j]: best over a[i..], b[j..].
    let mut fwd = vec![0i32; (n + 1) * w];
    let mut bwd = vec![0i32; (n + 1) * w];
    for i in 1..=n {
        for j in 1..=m {
            let mut best = fwd[(i - 1) * w + j].max(fwd[i * w + j - 1]);
            if let Some(v) = worth(&a[i - 1], &b[j - 1]) {
                best = best.max(fwd[(i - 1) * w + j - 1] + v);
            }
            fwd[i * w + j] = best;
        }
    }
    for i in (0..n).rev() {
        for j in (0..m).rev() {
            let mut best = bwd[(i + 1) * w + j].max(bwd[i * w + j + 1]);
            if let Some(v) = worth(&a[i], &b[j]) {
                best = best.max(bwd[(i + 1) * w + j + 1] + v);
            }
            bwd[i * w + j] = best;
        }
    }
    let total = fwd[n * w + m];
    let mut out = Vec::new();
    for i in 0..n {
        // An alignment of the same worth that leaves unit `i` out.
        if (0..=m).any(|j| fwd[i * w + j] + bwd[(i + 1) * w + j] == total) {
            continue;
        }
        let mut hits = (0..m).filter(|&j| {
            worth(&a[i], &b[j])
                .is_some_and(|v| fwd[i * w + j] + v + bwd[(i + 1) * w + j + 1] == total)
        });
        if let (Some(j), None) = (hits.next(), hits.next()) {
            out.push((i, j));
        }
    }
    out
}

/// Pair the rows of one message on two builds: `(target row, source row)`.
///
/// Filler rows pair only with each other. The rest pair in order when both
/// sides have the same number, whatever page each row falls on; otherwise a
/// page whose own row count agrees pairs by itself, when both messages have
/// the same number of pages. Anything else is a message the translator broke
/// into another number of rows, and pairs nothing.
fn pair_rows(t: &[Vec<(usize, bool)>], s: &[Vec<(usize, bool)>]) -> Vec<(usize, usize)> {
    let rows = |pages: &[Vec<(usize, bool)>], filler: bool| -> Vec<usize> {
        let of_kind = pages.iter().flatten().filter(|r| r.1 == filler);
        of_kind.map(|r| r.0).collect()
    };
    let mut out = Vec::new();
    for filler in [false, true] {
        let (a, b) = (rows(t, filler), rows(s, filler));
        if a.len() == b.len() {
            out.extend(a.into_iter().zip(b));
        } else if !filler && t.len() == s.len() {
            for (p, q) in t.iter().zip(s) {
                let (a, b) = (
                    rows(std::slice::from_ref(p), false),
                    rows(std::slice::from_ref(q), false),
                );
                if a.len() == b.len() {
                    out.extend(a.into_iter().zip(b));
                }
            }
        }
    }
    out
}

/// Pair the text lines of one record on two builds: `(target offset, source
/// offset)`, in order. A target line that cannot be decided is absent.
pub(super) fn pair_record(target: &[Step], source: &[Step]) -> Vec<(usize, usize)> {
    let (a, b) = (units(target), units(source));
    let same_program = a.len() == b.len()
        && a.iter().zip(&b).all(|(x, y)| match (x, y) {
            (Unit::Message(p), Unit::Message(q)) => {
                p.iter().map(Vec::len).sum::<usize>() == q.iter().map(Vec::len).sum::<usize>()
            }
            (Unit::Op(x, p), Unit::Op(y, q)) => x == y && p.len() == q.len(),
            _ => false,
        });
    let pairs: Vec<(usize, usize)> = if same_program {
        (0..a.len()).map(|i| (i, i)).collect()
    } else {
        let certain = certain_pairs(&a, &b);
        // A message pairs only next to an instruction (or an end of the
        // record) that pairs the same way.
        let known: std::collections::BTreeSet<(usize, usize)> = certain.iter().copied().collect();
        certain
            .into_iter()
            .filter(|&(i, j)| {
                let before = match (i, j) {
                    (0, 0) => true,
                    (0, _) | (_, 0) => false,
                    _ => known.contains(&(i - 1, j - 1)),
                };
                let after =
                    (i + 1 == a.len() && j + 1 == b.len()) || known.contains(&(i + 1, j + 1));
                before || after
            })
            .collect()
    };
    pairs
        .into_iter()
        .flat_map(|(i, j)| match (&a[i], &b[j]) {
            (Unit::Message(p), Unit::Message(q)) => pair_rows(p, q),
            _ => Vec::new(),
        })
        .collect()
}
