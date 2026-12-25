//! The battle command surfaces' glides on the smooth battle camera's phase.
//!
//! Retail steps every HUD glide once a battle pass (`FUN_801D9BBC`), three
//! vsyncs apart in most fights, so a command plaque crosses the screen in
//! steps of forty pixels while the smooth camera moves the fight behind it on
//! every vsync. [`HudPresent`] draws the finished HUD lists the way the camera
//! and the bodies are drawn (`legaia_engine_core::world::BattlePresent`): one
//! battle pass behind, stepped by the share of the pass already shown.
//!
//! It works on the placed lists, so every glide is covered whoever steps it,
//! and tells the pieces apart by their runs ([`StackRun`], retail's key byte).
//! A piece moves when all its runs stood on the last pass too, each as long as
//! now and each shifted whole, and its words went with its plate. A piece that
//! opens, closes, changes its text length or jumps further than a glide steps
//! draws where the live list has it, as does every draw in no run.
//!
//! The hosts run it on the round prompt and the command surfaces
//! (`legaia_engine_battle_hud::command_glide_frame`): an action's own plates
//! carry the phase in their seats.
//!
//! Presentation only, and nothing at all with a zero lag.

use crate::TextDraw;
use crate::hud_stack::StackRun;

/// A draw's place, surface pixels.
type At = (i32, i32);

/// One pass's runs of one list.
#[derive(Debug, Clone, Default)]
struct Placed {
    runs: Vec<StackRun>,
    at: Vec<At>,
}

impl Placed {
    fn take(&mut self, draws: &[TextDraw], runs: &[StackRun]) {
        self.at.clear();
        self.at.extend(draws.iter().map(|d| (d.dst.0, d.dst.1)));
        self.runs.clear();
        let len = draws.len() as u32;
        self.runs
            .extend(runs.iter().filter(|r| r.start < r.end && r.end <= len));
    }

    fn of(&self, key: u8) -> impl Iterator<Item = &[At]> {
        self.runs
            .iter()
            .filter(move |r| r.key == key)
            .map(|r| &self.at[r.start as usize..r.end as usize])
    }

    /// Each of piece `key`'s runs' step since `prev`, `None` when one has no
    /// whole step.
    fn steps(&self, prev: &Self, key: u8) -> Option<Vec<At>> {
        if self.of(key).count() != prev.of(key).count() {
            return None;
        }
        let run = |(p, c): (&[At], &[At])| {
            let step = (c[0].0 - p[0].0, c[0].1 - p[0].1);
            let whole = p.len() == c.len()
                && (p.iter().zip(c)).all(|(p, c)| near((c.0 - p.0, c.1 - p.1), step));
            whole.then_some(step)
        };
        prev.of(key).zip(self.of(key)).map(run).collect()
    }
}

/// The layout rounds each draw's place on its own.
fn near(a: At, b: At) -> bool {
    (a.0 - b.0).abs() <= 1 && (a.1 - b.1).abs() <= 1
}

/// The longest step a glide takes in a pass, as a share of the surface: its
/// quickest crosses the picture in five.
const LONGEST_STEP: i32 = 4;

/// The last two battle passes' HUD lists, sprites and texts.
#[derive(Debug, Clone, Default)]
pub struct HudPresent {
    prev: [Placed; 2],
    cur: [Placed; 2],
    /// The battle pass and the surface [`Self::cur`] belongs to.
    at: Option<(u64, (u32, u32))>,
}

impl HudPresent {
    /// Move `sprites` and `texts` (surface pixels, `surface` in size) to where
    /// this vsync draws them. `pass` is the battle pass on screen, `None`
    /// where nothing is to be carried, and `lag` the share of its step still
    /// to show.
    pub fn draw(
        &mut self,
        pass: Option<u64>,
        lag: f32,
        surface: (u32, u32),
        sprites: (&mut [TextDraw], &[StackRun]),
        texts: (&mut [TextDraw], &[StackRun]),
    ) {
        let Some(pass) = pass else {
            *self = Self::default();
            return;
        };
        match self.at {
            Some((p, s)) if s == surface && p == pass => {}
            Some((p, s)) if s == surface && p + 1 == pass => {
                std::mem::swap(&mut self.prev, &mut self.cur);
            }
            _ => self.prev = Default::default(),
        }
        self.at = Some((pass, surface));
        self.cur[0].take(sprites.0, sprites.1);
        self.cur[1].take(texts.0, texts.1);
        if lag <= 0.0 {
            return;
        }
        let mut keys: Vec<u8> = (self.cur.iter())
            .flat_map(|l| l.runs.iter().map(|r| r.key))
            .collect();
        keys.sort_unstable();
        keys.dedup();
        let mut layers = [sprites.0, texts.0];
        let mut taken: Vec<At> = vec![(0, 0)];
        for key in keys {
            let Some(plates) = self.cur[0].steps(&self.prev[0], key) else {
                continue;
            };
            let Some(words) = self.cur[1].steps(&self.prev[1], key) else {
                continue;
            };
            // Pieces drawn edge to edge go by one step: the layout's rounding
            // sets their own a pixel apart, which would open a seam.
            let [plates, words] = [plates, words].map(|mut steps| {
                for s in &mut steps {
                    match taken.iter().find(|t| near(**t, *s)) {
                        Some(t) => *s = *t,
                        None => taken.push(*s),
                    }
                }
                steps
            });
            let apart =
                !plates.is_empty() && words.iter().any(|w| !plates.iter().any(|p| near(*p, *w)));
            let jumps = plates.iter().chain(&words).any(|s| {
                s.0.abs() > surface.0 as i32 / LONGEST_STEP
                    || s.1.abs() > surface.1 as i32 / LONGEST_STEP
            });
            if apart || jumps {
                continue;
            }
            for ((layer, list), steps) in layers.iter_mut().zip(&self.cur).zip([plates, words]) {
                let runs = list.runs.iter().filter(|r| r.key == key);
                for (r, (dx, dy)) in runs.zip(steps) {
                    for d in &mut layer[r.start as usize..r.end as usize] {
                        d.dst.0 -= (dx as f32 * lag).round() as i32;
                        d.dst.1 -= (dy as f32 * lag).round() as i32;
                    }
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Plaques of three cells and three glyphs, each `(key, x of the plate,
    /// x of the words)`.
    fn lists(pieces: &[(u8, i32, i32)]) -> ([Vec<TextDraw>; 2], Vec<StackRun>) {
        let row = |at: fn(&(u8, i32, i32)) -> i32| {
            let quad = |x| TextDraw {
                dst: (x, 40, 8, 8),
                src: (0, 0, 8, 8),
                color: [1.0; 4],
            };
            (pieces.iter())
                .flat_map(|p| (0..3).map(move |k| quad(at(p) + 8 * k)))
                .collect()
        };
        let runs = (pieces.iter().enumerate())
            .map(|(i, p)| StackRun::new(p.0, true, 3 * i..3 * i + 3))
            .collect();
        ([row(|p| p.1), row(|p| p.2)], runs)
    }

    /// Where each piece's plate and words draw.
    fn shown(
        h: &mut HudPresent,
        pass: u64,
        lag: f32,
        surface: (u32, u32),
        pieces: &[(u8, i32, i32)],
    ) -> Vec<(i32, i32)> {
        let ([mut s, mut t], runs) = lists(pieces);
        h.draw(Some(pass), lag, surface, (&mut s, &runs), (&mut t, &runs));
        for l in [&s, &t] {
            for p in l.chunks(3) {
                assert_eq!((p[1].dst.0 - p[0].dst.0, p[2].dst.0 - p[0].dst.0), (8, 16));
            }
        }
        (s.chunks(3).zip(t.chunks(3)))
            .map(|(s, t)| (s[0].dst.0, t[0].dst.0))
            .collect()
    }

    const HD: (u32, u32) = (1280, 720);

    /// A plaque that steps 30 pixels a pass draws 10 a vsync, one pass
    /// behind, and the piece that stands still stays.
    #[test]
    fn a_gliding_plaque_draws_every_vsync() {
        let mut h = HudPresent::default();
        let live = |x| [(1, x, x + 4), (2, 500, 504)];
        shown(&mut h, 1, 1.0, HD, &live(100));
        for (lag, x) in [(1.0, 100), (2.0 / 3.0, 110), (1.0 / 3.0, 120), (0.0, 130)] {
            assert_eq!(
                shown(&mut h, 2, lag, HD, &live(130)),
                [(x, x + 4), (500, 504)]
            );
        }
        assert_eq!(shown(&mut h, 3, 1.0, HD, &live(160))[0], (130, 134));
    }

    /// Plaques share their cells: one that opens or closes ahead of a
    /// gliding one is not taken for it.
    #[test]
    fn a_new_piece_does_not_break_the_glide() {
        let mut h = HudPresent::default();
        shown(&mut h, 1, 1.0, HD, &[(9, 40, 44), (3, 100, 104)]);
        assert_eq!(
            shown(&mut h, 2, 0.5, HD, &[(5, 300, 304), (3, 130, 134)]),
            [(300, 304), (115, 119)]
        );
    }

    /// Two plates that touch, whose steps the layout rounded a pixel apart,
    /// slide edge to edge: two pieces' or two halves of one.
    #[test]
    fn plates_that_touch_open_no_seam() {
        let quad = |x| TextDraw {
            dst: (x, 40, 8, 8),
            src: (0, 0, 8, 8),
            color: [1.0; 4],
        };
        for keys in [[1, 1], [1, 2]] {
            let runs = [0, 1].map(|i| StackRun::new(keys[i], true, i..i + 1));
            let mut h = HudPresent::default();
            let mut gap = |n, lag, at: [i32; 2]| {
                let mut s = at.map(quad);
                h.draw(Some(n), lag, HD, (&mut s, &runs), (&mut [], &[]));
                s[1].dst.0 - s[0].dst.0
            };
            gap(1, 1.0, [100, 109]);
            assert_eq!(gap(2, 1.0, [130, 138]), 8);
            assert_eq!(gap(2, 0.5, [130, 138]), 8);
        }
    }

    /// A piece re-seated across the screen lands, and so does one whose words
    /// did not go with its plate.
    #[test]
    fn a_jump_lands() {
        let mut h = HudPresent::default();
        shown(&mut h, 1, 1.0, HD, &[(1, 0, 4), (2, 500, 504)]);
        assert_eq!(
            shown(&mut h, 2, 1.0, HD, &[(1, 900, 904), (2, 530, 504)]),
            [(900, 904), (530, 504)]
        );
    }

    /// Off, across a gap of passes and on a resized surface the live list
    /// draws.
    #[test]
    fn nothing_moves_without_a_last_pass() {
        let mut h = HudPresent::default();
        let live = |x| [(1, x, x)];
        shown(&mut h, 1, 1.0, HD, &live(100));
        assert_eq!(shown(&mut h, 4, 1.0, HD, &live(130)), [(130, 130)]);
        assert_eq!(shown(&mut h, 5, 0.0, HD, &live(160)), [(160, 160)]);
        assert_eq!(shown(&mut h, 6, 1.0, (640, 480), &live(190)), [(190, 190)]);
        let ([mut s, mut t], runs) = lists(&live(220));
        h.draw(None, 1.0, HD, (&mut s, &runs), (&mut t, &runs));
        assert_eq!((s[0].dst.0, t[0].dst.0), (220, 220));
    }
}
