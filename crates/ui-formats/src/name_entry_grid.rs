//! The name-entry screen's letter grid, control row and control labels, read
//! off the field overlay (PROT 0897) by their own shape.
//!
//! The NA overlay keeps seven rows of seventeen bytes at `0x801F29F0`: six
//! glyph rows (`0x7C` marks a separator column) and a control row the
//! renderer reads two bytes on (`grid[cell + 2]`), so the row is two zero
//! bytes and then one sentinel per column: `0x66` backspace, `0x64` restore
//! the default name, `0x65` end. The French, German, Italian and Spanish
//! overlays keep the same structure with their own letters - nineteen
//! columns on the French, Italian and Spanish discs, seventeen on the German
//! one - at another address and with translated labels, so the table is
//! found by the control row's run of sentinels rather than by address.
//!
//! Behind the grid sit the three control labels (the middle one is the
//! quoted default name, `` ` `` + a name escape + `'`), the caret, and the
//! labels' `(x, y)` offsets from the screen's base pen. The column pitch and
//! the name's width cap are immediates of the screen's code and are read
//! from the instructions that hold them.

/// Glyph rows on the screen.
pub const GLYPH_ROWS: usize = 6;

/// The control row's sentinels.
pub const CTRL_BACKSPACE: u8 = 0x66;
pub const CTRL_DEFAULT: u8 = 0x64;
pub const CTRL_END: u8 = 0x65;

/// One build's name-entry tables.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct NameEntryGrid {
    /// Columns of the grid.
    pub cols: usize,
    /// The six glyph rows, `cols` bytes each; `0x7C` is a separator.
    pub rows: [Vec<u8>; GLYPH_ROWS],
    /// Columns owned by the backspace button, from column `0`.
    pub backspace_cols: usize,
    /// Columns owned by the default-name button, after the backspace ones.
    pub default_cols: usize,
    /// The backspace and end labels, as the disc's bytes.
    pub labels: [Vec<u8>; 2],
    /// The three labels' x offsets from the base pen.
    pub label_xs: [i32; 3],
    /// The labels' y offset from the base pen.
    pub label_y: i32,
    /// Pixels between grid columns.
    pub col_pitch: i32,
    /// A name is kept only while it measures below this many pixels.
    pub width_cap: u32,
}

impl NameEntryGrid {
    /// The NA screen's tables, for a disc-free build and as the fallback.
    pub fn na() -> Self {
        let rows = [
            "ABCDE|abcde|12345",
            "FGHIJ|fghij|67890",
            "KLMNO|klmno|!?#%&",
            "PQRST|pqrst|.,'<>",
            "UVWXY|uvwxy|+-*/=",
            "Z    |z    |:;()~",
        ]
        .map(|r| r.as_bytes().to_vec());
        Self {
            cols: 17,
            rows,
            backspace_cols: 6,
            default_cols: 6,
            labels: [b"BS".to_vec(), b"Select".to_vec()],
            label_xs: [0, 112, 208],
            label_y: 92,
            col_pitch: 15,
            width_cap: 0x39,
        }
    }

    /// Glyph cells on the grid.
    pub fn char_cells(&self) -> usize {
        GLYPH_ROWS * self.cols
    }

    /// Cells the cursor walks, the control row included.
    pub fn nav_cells(&self) -> usize {
        (GLYPH_ROWS + 1) * self.cols
    }

    /// The cell the screen opens on and Start jumps to: the control row's
    /// column `cols - 3` (`0x74` on the NA screen, `0x82` on the Spanish
    /// one), an end-button cell.
    pub fn open_cell(&self) -> usize {
        self.char_cells() + self.cols - 3
    }

    /// The first cell Start treats as the end button: the control row's
    /// column `12` on every build (`slti v0,v0,0x72` NA, `0x7E` Spanish).
    pub fn start_confirm_cell(&self) -> usize {
        self.char_cells() + 12
    }

    /// The sentinel under control-row column `col`.
    pub fn control_byte(&self, col: usize) -> u8 {
        if col < self.backspace_cols {
            CTRL_BACKSPACE
        } else if col < self.backspace_cols + self.default_cols {
            CTRL_DEFAULT
        } else {
            CTRL_END
        }
    }

    /// Read the tables out of a field overlay image as the disc holds it
    /// (not a re-laid view: the search is by content). `None` when the image
    /// carries no control row of this shape.
    pub fn from_field_overlay(raw: &[u8]) -> Option<Self> {
        let (ctrl, n66, n64, n65) = find_control_row(raw)?;
        let cols = n66 + n64 + n65;
        let start = ctrl.checked_sub(GLYPH_ROWS * cols)?;
        let mut rows: [Vec<u8>; GLYPH_ROWS] = Default::default();
        for (r, row) in rows.iter_mut().enumerate() {
            *row = raw.get(start + r * cols..start + (r + 1) * cols)?.to_vec();
        }
        // Every row breaks at the same columns (the French grid has no
        // separator at all: its three blocks run on), and a glyph row holds
        // no control byte.
        let seps = |row: &[u8]| -> Vec<usize> {
            row.iter()
                .enumerate()
                .filter(|(_, b)| **b == 0x7C)
                .map(|(i, _)| i)
                .collect()
        };
        let first = seps(&rows[0]);
        if rows.iter().any(|r| seps(r) != first) || rows.iter().flatten().any(|&b| b < 0x20) {
            return None;
        }
        let na = Self::na();
        let after = ctrl + cols + 2;
        let tail = raw.get(after..(after + 0x400).min(raw.len()))?;
        let (labels, label_xs, label_y) =
            read_labels(tail).unwrap_or((na.labels.clone(), na.label_xs, na.label_y));
        let col_pitch =
            find_col_pitch(raw, cols).unwrap_or(if cols == na.cols { na.col_pitch } else { 13 });
        let width_cap =
            find_width_cap(raw).unwrap_or(if cols == na.cols { na.width_cap } else { 0x2D });
        Some(Self {
            cols,
            rows,
            backspace_cols: n66,
            default_cols: n64,
            labels,
            label_xs,
            label_y,
            col_pitch,
            width_cap,
        })
    }
}

/// The control row: two zero bytes, then a run of each sentinel. Returns the
/// row's offset and the three run lengths.
fn find_control_row(raw: &[u8]) -> Option<(usize, usize, usize, usize)> {
    let run = |at: usize, b: u8| raw[at..].iter().take_while(|&&x| x == b).count();
    let mut at = 0;
    while let Some(hit) = raw[at..]
        .windows(4)
        .position(|w| w == [0, 0, CTRL_BACKSPACE, CTRL_BACKSPACE])
    {
        let ctrl = at + hit;
        let n66 = run(ctrl + 2, CTRL_BACKSPACE);
        let n64 = run(ctrl + 2 + n66, CTRL_DEFAULT);
        let n65 = run(ctrl + 2 + n66 + n64, CTRL_END);
        if (4..=10).contains(&n66) && (4..=10).contains(&n64) && (2..=8).contains(&n65) {
            return Some((ctrl, n66, n64, n65));
        }
        at = ctrl + 1;
    }
    None
}

/// The label block behind the grid: fixed-stride records `[backspace]
/// [`` ` `` C1 00 `'`] [end] [caret]`, then three `(x, y)` halfword pairs.
fn read_labels(tail: &[u8]) -> Option<([Vec<u8>; 2], [i32; 3], i32)> {
    let mid = tail
        .windows(5)
        .position(|w| w == [0x60, 0xC1, 0x00, 0x27, 0x00])?;
    let end = mid + 5 + tail[mid + 5..].iter().position(|&b| b != 0)?;
    let stride = end - mid;
    let first = mid.checked_sub(stride)?;
    let cstr = |at: usize| -> Option<Vec<u8>> {
        let s = tail.get(at..at + stride)?;
        let n = s.iter().position(|&b| b == 0)?;
        (n > 0 && s[..n].iter().all(|&b| b >= 0x20)).then(|| s[..n].to_vec())
    };
    let labels = [cstr(first)?, cstr(end)?];
    // The caret record, then the positions: the first pair's x is zero, so
    // the first non-zero byte past the caret is the first y.
    let caret = end + stride;
    if tail.get(caret) != Some(&b'_') {
        return None;
    }
    let y_at = caret + 1 + tail.get(caret + 1..)?.iter().position(|&b| b != 0)?;
    let pos = y_at.checked_sub(2)?;
    let half = |i: usize| -> Option<i32> {
        let b = tail.get(pos + i * 2..pos + i * 2 + 2)?;
        Some(i32::from(i16::from_le_bytes([b[0], b[1]])))
    };
    let (xs, ys) = (
        [half(0)?, half(2)?, half(4)?],
        [half(1)?, half(3)?, half(5)?],
    );
    (xs[0] == 0 && xs[1] > 0 && xs[2] > xs[1] && ys[0] > 0 && ys.iter().all(|&y| y == ys[0]))
        .then_some((labels, xs, ys[0]))
}

/// The grid loop's column step: `addiu rX,rX,pitch` directly ahead of the
/// loop's `sltiu v0,rY,cols`.
fn find_col_pitch(raw: &[u8], cols: usize) -> Option<i32> {
    let words = raw.as_chunks::<4>().0;
    words.windows(2).find_map(|w| {
        let (a, b) = (u32::from_le_bytes(w[0]), u32::from_le_bytes(w[1]));
        let addiu_self = a >> 26 == 0x09 && (a >> 21) & 0x1F == (a >> 16) & 0x1F;
        let sltiu_cols = b >> 26 == 0x0B && (b >> 16) & 0x1F == 2 && (b & 0xFFFF) as usize == cols;
        let pitch = (a & 0xFFFF) as i32;
        (addiu_self && sltiu_cols && (8..=24).contains(&pitch)).then_some(pitch)
    })
}

/// The append arm's width bound: the `slti v0,v0,cap` that follows its
/// nine-glyph test `slti v0,sN,9`.
fn find_width_cap(raw: &[u8]) -> Option<u32> {
    let words: Vec<u32> = raw
        .as_chunks::<4>()
        .0
        .iter()
        .map(|w| u32::from_le_bytes(*w))
        .collect();
    words.iter().enumerate().find_map(|(i, &w)| {
        let nine = w >> 26 == 0x0A
            && (w >> 16) & 0x1F == 2
            && (16..=23).contains(&((w >> 21) & 0x1F))
            && w & 0xFFFF == 9;
        if !nine {
            return None;
        }
        words[i + 1..(i + 41).min(words.len())]
            .iter()
            .find_map(|&x| {
                let cap = x & 0xFFFF;
                (x >> 16 == 0x2842 && (0x20..=0x60).contains(&cap)).then_some(cap)
            })
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A synthetic overlay in the PAL shape: nineteen columns, a twenty-byte
    /// label stride, the two code immediates.
    fn synthetic() -> Vec<u8> {
        let mut raw = vec![0u8; 0x40];
        // addiu s1,s1,13 ; sltiu v0,s0,19
        raw.extend_from_slice(&0x2631_000Du32.to_le_bytes());
        raw.extend_from_slice(&0x2E02_0013u32.to_le_bytes());
        // slti v0,s2,9 ; nop ; slti v0,v0,0x2d
        raw.extend_from_slice(&0x2A42_0009u32.to_le_bytes());
        raw.extend_from_slice(&0u32.to_le_bytes());
        raw.extend_from_slice(&0x2842_002Du32.to_le_bytes());
        for r in 0..6u8 {
            let mut row = vec![b'A' + r; 19];
            (row[6], row[13]) = (0x7C, 0x7C);
            row[2] = 0xA5;
            raw.extend_from_slice(&row);
        }
        raw.extend_from_slice(&[0, 0]);
        raw.extend(std::iter::repeat_n(CTRL_BACKSPACE, 7));
        raw.extend(std::iter::repeat_n(CTRL_DEFAULT, 7));
        raw.extend(std::iter::repeat_n(CTRL_END, 5));
        raw.extend_from_slice(&[0; 9]);
        let mut rec = |s: &[u8]| {
            let mut r = s.to_vec();
            r.resize(20, 0);
            raw.extend_from_slice(&r);
        };
        rec(b"Back");
        rec(&[0x60, 0xC1, 0x00, 0x27]);
        rec(b"Choose");
        raw.extend_from_slice(b"_\0\0\0\0\0\0\0");
        for v in [0i16, 92, 104, 92, 196, 92] {
            raw.extend_from_slice(&v.to_le_bytes());
        }
        raw.extend_from_slice(&[0; 16]);
        raw
    }

    #[test]
    fn a_pal_shaped_overlay_reads_its_own_grid() {
        let g = NameEntryGrid::from_field_overlay(&synthetic()).expect("grid");
        assert_eq!(g.cols, 19);
        assert_eq!((g.backspace_cols, g.default_cols), (7, 7));
        assert_eq!(g.rows[0][2], 0xA5);
        assert_eq!((g.rows[3][6], g.rows[3][13]), (0x7C, 0x7C));
        assert_eq!(g.labels, [b"Back".to_vec(), b"Choose".to_vec()]);
        assert_eq!((g.label_xs, g.label_y), ([0, 104, 196], 92));
        assert_eq!((g.col_pitch, g.width_cap), (13, 0x2D));
        assert_eq!((g.char_cells(), g.nav_cells()), (114, 133));
        assert_eq!((g.open_cell(), g.start_confirm_cell()), (0x82, 0x7E));
        assert_eq!(g.control_byte(6), CTRL_BACKSPACE);
        assert_eq!(g.control_byte(7), CTRL_DEFAULT);
        assert_eq!(g.control_byte(14), CTRL_END);
    }

    #[test]
    fn the_na_tables_are_the_pinned_ones() {
        let g = NameEntryGrid::na();
        assert_eq!((g.char_cells(), g.nav_cells()), (102, 119));
        assert_eq!((g.open_cell(), g.start_confirm_cell()), (0x74, 0x72));
        assert!(NameEntryGrid::from_field_overlay(&[0u8; 256]).is_none());
    }
}
