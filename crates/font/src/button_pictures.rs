//! Which maker's buttons the `0xCE` button escapes draw.
//!
//! Operands `0..=7` of the escape table are the pad's eight action buttons,
//! drawn from the disc's own sprites (Cross, Circle, Square, Triangle, R1,
//! R2, L1, L2). A host that knows the player holds another maker's pad names
//! the picture each one shows instead ([`set_button_pictures`]); the disc's
//! sprite is the default, and the pictures drawn here share its cell size
//! and advance, so a line's layout does not move.
//!
//! The pictures of the other makers are drawn by this module, from the
//! letter shapes below: nothing of them comes off the disc.

use crate::escape_icons::EscapeIcon;
use std::cell::Cell;

/// Escape operands that draw a pad button.
pub const BUTTON_ESCAPES: usize = 8;

/// The PlayStation button each operand draws, by name.
pub const BUTTON_ESCAPE_NAMES: [&str; BUTTON_ESCAPES] = [
    "Cross", "Circle", "Square", "Triangle", "R1", "R2", "L1", "L2",
];

/// One button's picture: whose, and which of the first eight buttons of the
/// standard layout (bottom, right, left and top face button, left and right
/// shoulder, left and right trigger).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ButtonPicture {
    /// The sprite the operand names on the disc.
    #[default]
    Disc,
    /// The disc's sprite of the button at this standard position.
    DiscAt(u8),
    Xbox(u8),
    Nintendo(u8),
}

/// Escape operand of the button at each standard position.
const OPERAND_AT: [u8; BUTTON_ESCAPES] = [0, 1, 2, 3, 6, 4, 7, 5];

thread_local! {
    static PICTURES: Cell<[ButtonPicture; BUTTON_ESCAPES]> =
        const { Cell::new([ButtonPicture::Disc; BUTTON_ESCAPES]) };
}

/// Name the picture of each button operand from here on (per thread: the
/// hosts lay their text out on one).
pub fn set_button_pictures(pictures: [ButtonPicture; BUTTON_ESCAPES]) {
    PICTURES.set(pictures);
}

/// The picture cells: the disc's own button sprites by operand, then the
/// Xbox pictures and the Nintendo ones by standard position.
pub const PICTURE_CELLS: usize = 3 * BUTTON_ESCAPES;

/// Which of the [`PICTURE_CELLS`] the button `name` (`Triangle`) is drawn
/// from now, for a screen that draws a pad button outside the disc's text.
/// Below [`BUTTON_ESCAPES`] it is the disc's sprite of that operand; from
/// there on [`picture_rgba`] has the picture.
pub fn picture_cell(name: &str) -> Option<usize> {
    let op = BUTTON_ESCAPE_NAMES.iter().position(|n| *n == name)?;
    Some(cell_index(op as u8, BUTTON_ESCAPES))
}

/// The 16x16 RGBA picture of cell `cell` of another maker's pad; `None` for
/// the disc's own.
pub fn picture_rgba(cell: usize) -> Option<Vec<u8>> {
    let i = cell
        .checked_sub(BUTTON_ESCAPES)
        .filter(|_| cell < PICTURE_CELLS)?;
    let (label, ink) = LABELS[i];
    Some(draw(16, 16, i % BUTTON_ESCAPES < 4, label, ink))
}

/// The cell index operand `op` draws from: itself, or one of the cells
/// [`drawn_icons`] appends after the disc's.
pub(crate) fn cell_index(op: u8, disc_cells: usize) -> usize {
    let own = usize::from(op);
    let Some(picture) = PICTURES.with(Cell::get).get(own).copied() else {
        return own;
    };
    let at = |i: u8| usize::from(i) % BUTTON_ESCAPES;
    match picture {
        ButtonPicture::Disc => own,
        ButtonPicture::DiscAt(i) => usize::from(OPERAND_AT[at(i)]),
        ButtonPicture::Xbox(i) => disc_cells + at(i),
        ButtonPicture::Nintendo(i) => disc_cells + BUTTON_ESCAPES + at(i),
    }
}

const PALE: [u8; 3] = [214, 214, 214];

/// Letter and ink of the Xbox pictures, then of the Nintendo ones, each by
/// standard position.
const LABELS: [(&str, [u8; 3]); 2 * BUTTON_ESCAPES] = [
    ("A", [96, 208, 96]),
    ("B", [232, 88, 80]),
    ("X", [104, 152, 248]),
    ("Y", [240, 200, 64]),
    ("LB", PALE),
    ("RB", PALE),
    ("LT", PALE),
    ("RT", PALE),
    ("B", PALE),
    ("A", PALE),
    ("Y", PALE),
    ("X", PALE),
    ("L", PALE),
    ("R", PALE),
    ("ZL", PALE),
    ("ZR", PALE),
];

/// The Xbox pictures, then the Nintendo ones, by standard position, each in
/// the cell of the disc's sprite `like` (its size, seat and advance).
pub(crate) fn drawn_icons(like: &EscapeIcon) -> Vec<EscapeIcon> {
    LABELS
        .iter()
        .enumerate()
        .map(|(i, (label, ink))| EscapeIcon {
            rgba: draw(like.w, like.h, i % BUTTON_ESCAPES < 4, label, *ink),
            ..like.clone()
        })
        .collect()
}

/// A dark round button (or a shoulder's plate) with `label` in `ink`.
fn draw(w: u32, h: u32, round: bool, label: &str, ink: [u8; 3]) -> Vec<u8> {
    const FACE: [u8; 3] = [64, 64, 72];
    const RIM: [u8; 3] = [88, 88, 96];
    let (w, h) = (w as i32, h as i32);
    let mut out = vec![0u8; (w * h * 4) as usize];
    let mut put = |x: i32, y: i32, c: [u8; 3]| {
        if (0..w).contains(&x) && (0..h).contains(&y) {
            let o = ((y * w + x) * 4) as usize;
            out[o..o + 4].copy_from_slice(&[c[0], c[1], c[2], 255]);
        }
    };
    // The disc's own places in the 16x16 cell: a button is 14x14 from (1, 1),
    // a shoulder's plate 16x12 from (0, 2).
    let (bw, bh): (i32, i32) = if round { (14, 14) } else { (16, 12) };
    let (x0, y0) = if round { (1, 1) } else { (0, 2) };
    for y in 0..bh {
        for x in 0..bw {
            if round {
                let d = (2 * x - (bw - 1)).pow(2) + (2 * y - (bh - 1)).pow(2);
                if d <= 190 {
                    put(x0 + x, y0 + y, if d > 134 { RIM } else { FACE });
                }
            } else {
                let edge = x == 0 || y == 0 || x == bw - 1 || y == bh - 1;
                put(x0 + x, y0 + y, if edge { RIM } else { FACE });
            }
        }
    }
    let n = label.len() as i32;
    let mut x = x0 + (bw - (n * 6 - 1)) / 2;
    for letter in label.bytes() {
        for (row, bits) in letter_rows(letter).into_iter().enumerate() {
            for col in 0..5 {
                if bits >> (4 - col) & 1 != 0 {
                    put(x + col, y0 + (bh - 7) / 2 + row as i32, ink);
                }
            }
        }
        x += 6;
    }
    out
}

/// A letter as seven rows of five bits.
fn letter_rows(c: u8) -> [u8; 7] {
    match c {
        b'A' => [0x0E, 0x11, 0x11, 0x1F, 0x11, 0x11, 0x11],
        b'B' => [0x1E, 0x11, 0x11, 0x1E, 0x11, 0x11, 0x1E],
        b'L' => [0x10, 0x10, 0x10, 0x10, 0x10, 0x10, 0x1F],
        b'R' => [0x1E, 0x11, 0x11, 0x1E, 0x14, 0x12, 0x11],
        b'T' => [0x1F, 0x04, 0x04, 0x04, 0x04, 0x04, 0x04],
        b'X' => [0x11, 0x11, 0x0A, 0x04, 0x0A, 0x11, 0x11],
        b'Y' => [0x11, 0x11, 0x0A, 0x04, 0x04, 0x04, 0x04],
        b'Z' => [0x1F, 0x01, 0x02, 0x04, 0x08, 0x10, 0x1F],
        _ => [0; 7],
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_operand_draws_the_picture_the_host_names() {
        let like = EscapeIcon {
            index: 3,
            w: 16,
            h: 16,
            y_offset: -2,
            advance: 16,
            rgba: vec![255; 16 * 16 * 4],
        };
        let mut icons = vec![None; crate::escape_icons::ESCAPE_COUNT];
        for (i, slot) in icons.iter_mut().enumerate().take(9) {
            *slot = Some(EscapeIcon {
                index: i as u8,
                ..like.clone()
            });
        }
        let font = crate::synthetic_for_tests()
            .with_escape_icons(&crate::escape_icons::EscapeIcons { icons });
        let retail: Vec<_> = (0..9).map(|op| font.escape_cell(op).unwrap()).collect();
        let place = |c: crate::EscapeCell| (c.atlas_x, c.atlas_y);
        let mut pictures = [ButtonPicture::Disc; BUTTON_ESCAPES];
        pictures[3] = ButtonPicture::Xbox(3);
        pictures[4] = ButtonPicture::Nintendo(5);
        pictures[0] = ButtonPicture::DiscAt(1);
        set_button_pictures(pictures);
        let y = font.escape_cell(3).unwrap();
        assert!(retail.iter().all(|c| place(*c) != place(y)));
        assert_eq!((y.w, y.h, y.y_offset, y.advance), (16, 16, -2, 16));
        assert_ne!(place(font.escape_cell(4).unwrap()), place(y));
        assert_eq!(font.escape_cell(0), Some(retail[1]));
        assert_eq!(font.escape_cell(1), Some(retail[1]));
        assert_eq!(font.escape_cell(8), Some(retail[8]), "not a button");
        // A screen that draws the button itself gets the same picture.
        assert_eq!(picture_cell("Triangle"), Some(BUTTON_ESCAPES + 3));
        assert_eq!(picture_cell("Cross"), Some(1));
        assert_eq!(picture_cell("Start"), None);
        assert_eq!(
            picture_rgba(BUTTON_ESCAPES + 3).unwrap(),
            drawn_icons(&like)[3].rgba
        );
        assert_eq!((picture_rgba(3), picture_rgba(PICTURE_CELLS)), (None, None));
        // The letter is drawn, in its ink, inside the button.
        let (rgba, aw) = (font.atlas_rgba(), font.atlas_dimensions().0);
        let px = |x: u32, y: u32| {
            let o = ((y * aw + x) * 4) as usize;
            [rgba[o], rgba[o + 1], rgba[o + 2], rgba[o + 3]]
        };
        let ink = (0..16)
            .flat_map(|r| (0..16).map(move |c| (c, r)))
            .filter(|(c, r)| px(y.atlas_x + c, y.atlas_y + r) == [240, 200, 64, 255])
            .count();
        assert_eq!(ink, 10, "a Y is ten dots");
        set_button_pictures(Default::default());
        assert_eq!(font.escape_cell(3), Some(retail[3]));
    }
}
