//! Which battle-HUD piece stands over which, where two cross.
//!
//! Retail's pieces are text actors on one list sorted by a key byte
//! (`FUN_8003541C` inserts ahead of the first larger key), and the walker
//! `FUN_80031D00` links every piece's glyphs and frame into one ordering-table
//! slot, head of the list first. The slot draws its last link first, so the
//! piece with the **lower key is on top**, words and plate alike.
//!
//! The hosts draw every sprite and then every glyph, so a list in drawing
//! order cannot say it: [`stack`] reorders the sprites by key and cuts each
//! piece's glyphs where a lower key's plate stands. It runs on the lists as
//! the UI layout placed them, and does nothing while no two pieces cross.

use crate::pause_menu::clip_quad_outside;
use crate::{SpriteDraw, TextDraw};

/// A run of one list's draws that are one piece's.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StackRun {
    /// The piece's key on retail's list: lower is on top.
    pub key: u8,
    /// The run is an opaque plate or window, so its whole bounding box hides
    /// the glyphs under it: two plates apart are two runs.
    pub covers: bool,
    pub start: u32,
    pub end: u32,
}

impl StackRun {
    pub fn new(key: u8, covers: bool, range: std::ops::Range<usize>) -> Self {
        Self {
            key,
            covers,
            start: range.start as u32,
            end: range.end as u32,
        }
    }

    fn range(&self, len: usize) -> std::ops::Range<usize> {
        let end = (self.end as usize).min(len);
        (self.start as usize).min(end)..end
    }
}

/// One of a builder's pieces: the placement record it is and its draws in the
/// builder's two lists. The host side resolves the record to a key
/// (`engine-battle::RecordKeys`).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HudPiece {
    pub record: u8,
    pub covers: bool,
    pub sprites: (u32, u32),
    pub text: (u32, u32),
}

impl HudPiece {
    /// The piece drawn since the lists were `from` `(text, sprites)` long.
    pub fn since(record: u8, from: (usize, usize), text: usize, sprites: usize) -> Self {
        Self {
            record,
            covers: true,
            sprites: (from.1 as u32, sprites as u32),
            text: (from.0 as u32, text as u32),
        }
    }
}

/// A frame's pieces or runs, held in place: a frame builds them anew and
/// allocates nothing for it. A list past its end keeps what it has, so the
/// pieces over it stay where the builder drew them.
#[derive(Debug, Clone)]
pub struct InlineList<T, const N: usize> {
    items: [T; N],
    len: usize,
}

/// One list's runs: [`StackRun`]s in draw order.
pub type StackRuns = InlineList<StackRun, 64>;
/// The battle HUD builder's pieces; its fullest frame holds twenty-seven.
pub type HudPieces = InlineList<HudPiece, 32>;

impl<T: Copy + Default, const N: usize> Default for InlineList<T, N> {
    fn default() -> Self {
        Self {
            items: [T::default(); N],
            len: 0,
        }
    }
}

impl<T: Copy, const N: usize> InlineList<T, N> {
    pub fn push(&mut self, item: T) {
        debug_assert!(self.len < N, "more than {N} pieces in a frame");
        if let Some(slot) = self.items.get_mut(self.len) {
            *slot = item;
            self.len += 1;
        }
    }

    pub fn clear(&mut self) {
        self.len = 0;
    }
}

impl<T, const N: usize> std::ops::Deref for InlineList<T, N> {
    type Target = [T];
    fn deref(&self) -> &[T] {
        &self.items[..self.len]
    }
}

impl<T, const N: usize> std::ops::DerefMut for InlineList<T, N> {
    fn deref_mut(&mut self) -> &mut [T] {
        &mut self.items[..self.len]
    }
}

impl<T: Copy, const N: usize> Extend<T> for InlineList<T, N> {
    fn extend<I: IntoIterator<Item = T>>(&mut self, iter: I) {
        iter.into_iter().for_each(|t| self.push(t));
    }
}

impl<T: Copy + Default, const N: usize> FromIterator<T> for InlineList<T, N> {
    fn from_iter<I: IntoIterator<Item = T>>(iter: I) -> Self {
        let mut out = Self::default();
        out.extend(iter);
        out
    }
}

/// Runs of `draws` (starting at index `at` of its list) by `key_of`'s
/// `(key, covers)`, pushed onto `out`.
pub fn push_runs(
    out: &mut StackRuns,
    draws: &[TextDraw],
    at: usize,
    key_of: impl Fn(&TextDraw) -> (u8, bool),
) {
    let first = out.len();
    for (i, d) in draws.iter().enumerate() {
        let (key, covers) = key_of(d);
        let i = (at + i) as u32;
        match out[first..].last_mut() {
            Some(r) if (r.key, r.covers, r.end) == (key, covers, i) => r.end = i + 1,
            _ => out.push(StackRun {
                key,
                covers,
                start: i,
                end: i + 1,
            }),
        }
    }
}

/// `(x0, y0, x1, y1)`, surface pixels.
type Box4 = (i32, i32, i32, i32);

fn bounds(draws: &[TextDraw]) -> Option<Box4> {
    draws
        .iter()
        .filter(|d| d.dst.2 > 0 && d.dst.3 > 0)
        .map(|d| {
            let (x, y, w, h) = d.dst;
            (x, y, x + w as i32, y + h as i32)
        })
        .reduce(|a, b| (a.0.min(b.0), a.1.min(b.1), a.2.max(b.2), a.3.max(b.3)))
}

fn cross(a: Box4, b: Box4) -> bool {
    a.0 < b.2 && b.0 < a.2 && a.1 < b.3 && b.1 < a.3
}

/// Stack the battle screens' pieces by key: `sprites` reordered, the lowest
/// key last, and `texts` cut where a lower key's plate covers them. A draw in
/// no run goes with the run before it; a glyph in none is never cut. A glyph
/// a plate would split keeps its larger part.
pub fn stack(
    sprites: &mut [SpriteDraw],
    sprite_runs: &[StackRun],
    texts: &mut [TextDraw],
    text_runs: &[StackRun],
) {
    let mut boxes = [(0u8, false, (0, 0, 0, 0)); 64];
    let mut n = 0;
    for r in sprite_runs {
        if let Some(b) = bounds(&sprites[r.range(sprites.len())])
            && n < boxes.len()
        {
            boxes[n] = (r.key, r.covers, b);
            n += 1;
        }
    }
    let boxes = &boxes[..n];
    let out_of_order = boxes
        .iter()
        .enumerate()
        .any(|(i, a)| boxes[i + 1..].iter().any(|b| b.0 > a.0 && cross(a.2, b.2)));
    if out_of_order {
        let mut keyed: Vec<(u8, SpriteDraw)> = Vec::with_capacity(sprites.len());
        let mut key = u8::MAX;
        let mut runs = sprite_runs.iter().peekable();
        for (i, d) in sprites.iter().enumerate() {
            while let Some(r) = runs.next_if(|r| r.start as usize <= i) {
                key = r.key;
            }
            keyed.push((key, *d));
        }
        keyed.sort_by_key(|k| std::cmp::Reverse(k.0));
        for (d, (_, s)) in sprites.iter_mut().zip(keyed) {
            *d = s;
        }
    }
    for r in text_runs {
        let range = r.range(texts.len());
        let run = &mut texts[range];
        let Some(all) = bounds(run) else { continue };
        for &(_, _, (x0, y0, x1, y1)) in boxes
            .iter()
            .filter(|(k, covers, b)| *covers && *k < r.key && cross(*b, all))
        {
            for d in run.iter_mut() {
                let (x, y, w, h) = d.dst;
                if !cross((x, y, x + w as i32, y + h as i32), (x0, y0, x1, y1)) {
                    continue;
                }
                let mut parts = Vec::with_capacity(4);
                clip_quad_outside(*d, (x0, y0, x1 - x0, y1 - y0), &mut parts);
                *d = parts
                    .into_iter()
                    .max_by_key(|p| u64::from(p.dst.2) * u64::from(p.dst.3))
                    .unwrap_or(TextDraw {
                        dst: (x, y, 0, 0),
                        ..*d
                    });
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn q(x: i32, w: u32, tint: f32) -> TextDraw {
        TextDraw {
            dst: (x, 10, w, 10),
            src: (0, 0, w, 10),
            color: [tint; 4],
        }
    }

    /// The lower key's plate draws last and its words stay whole; the higher
    /// key's words go under it.
    #[test]
    fn the_lower_key_is_on_top_words_and_plate() {
        let mut sprites = vec![q(0, 40, 1.0), q(30, 40, 2.0)];
        let mut texts = vec![q(5, 8, 1.0), q(34, 8, 2.0), q(60, 8, 2.0)];
        let runs = [StackRun::new(16, true, 0..1), StackRun::new(29, true, 1..2)];
        let words = [
            StackRun::new(16, false, 0..1),
            StackRun::new(29, false, 1..3),
        ];
        stack(&mut sprites, &runs, &mut texts, &words);
        assert_eq!(sprites[1].color[0], 1.0);
        assert_eq!(
            texts.iter().map(|t| (t.dst.0, t.dst.2)).collect::<Vec<_>>(),
            vec![(5, 8), (40, 2), (60, 8)]
        );
    }

    /// Pieces apart are left as they are, whatever their keys.
    #[test]
    fn pieces_that_do_not_cross_keep_their_order() {
        let mut sprites = vec![q(0, 20, 1.0), q(30, 20, 2.0)];
        let mut texts = vec![q(34, 8, 2.0)];
        let runs = [StackRun::new(1, true, 0..1), StackRun::new(9, true, 1..2)];
        stack(
            &mut sprites,
            &runs,
            &mut texts,
            &[StackRun::new(9, false, 0..1)],
        );
        assert_eq!(sprites[0].color[0], 1.0);
        assert_eq!(texts[0].dst, (34, 10, 8, 10));
    }
}
