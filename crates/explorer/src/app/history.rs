//! Back and Forward: what the window showed before, and the way there again.
//!
//! The views link into each other (a search in Browse opens a monster, a song
//! opens its archive entry), and a link leaves the list the reader was in.
//! Every frame notes the [`Spot`] on screen, so no link needs an arm here.

use std::time::{Duration, Instant};

use eframe::egui;

use super::actors_ui::Pick;
use super::{App, Mode, Tab};

/// How many steps back are kept.
const KEPT: usize = 100;
/// A spot left sooner than this was passed over (a list walked with the
/// arrows, a selection still settling) and is no step of its own.
const PASSED_OVER: Duration = Duration::from_millis(900);

/// What the window shows: the view, and what is open in it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Spot {
    /// An archive entry (none: the first look) on a preview tab.
    Browse(Option<usize>, Tab),
    Actors(Option<Pick>),
    Media(Option<String>),
    /// Extract or Randomize.
    Tool(Mode),
}

impl Spot {
    /// The same thing on screen; another preview tab of one entry is.
    fn same_place(&self, other: &Spot) -> bool {
        match (self, other) {
            (Spot::Browse(a, _), Spot::Browse(b, _)) => a == b,
            _ => self == other,
        }
    }

    fn same_view(&self, other: &Spot) -> bool {
        match (self, other) {
            (Spot::Tool(a), Spot::Tool(b)) => a == b,
            _ => std::mem::discriminant(self) == std::mem::discriminant(other),
        }
    }
}

#[derive(Default)]
pub(super) struct History {
    back: Vec<Spot>,
    forward: Vec<Spot>,
    /// The spot on screen, and since when.
    now: Option<(Spot, Instant)>,
}

impl History {
    /// The window shows `spot` at `at`.
    fn note(&mut self, spot: Spot, at: Instant) {
        let Some((cur, since)) = &mut self.now else {
            self.now = Some((spot, at));
            return;
        };
        if cur.same_place(&spot) {
            *cur = spot;
            return;
        }
        let passed_over = cur.same_view(&spot) && at.duration_since(*since) < PASSED_OVER;
        let left = std::mem::replace(cur, spot);
        *since = at;
        self.forward.clear();
        if passed_over {
            return;
        }
        self.back.push(left);
        if self.back.len() > KEPT {
            self.back.remove(0);
        }
    }

    /// The spot to show for one step back (or forward), which is the current
    /// one from here on.
    fn step(&mut self, back: bool, at: Instant) -> Option<Spot> {
        let (from, to) = if back {
            (&mut self.back, &mut self.forward)
        } else {
            (&mut self.forward, &mut self.back)
        };
        let spot = from.pop()?;
        if let Some((left, _)) = self.now.replace((spot.clone(), at)) {
            to.push(left);
        }
        Some(spot)
    }
}

impl App {
    fn spot(&self) -> Spot {
        match self.mode {
            Mode::Browse => Spot::Browse(self.explorer.selected, self.tab),
            Mode::Actors => Spot::Actors(self.actors.pick),
            Mode::Media => Spot::Media(self.media.selected().map(str::to_string)),
            m @ (Mode::Extract | Mode::Randomize) => Spot::Tool(m),
        }
    }

    /// Keep what this frame showed. Nothing counts before a disc is open.
    pub(super) fn note_spot(&mut self) {
        if self.explorer.library.is_some() {
            self.history.note(self.spot(), Instant::now());
        }
    }

    /// Another disc: its entries are not the old one's.
    pub(super) fn forget_history(&mut self) {
        self.history = History::default();
    }

    /// One step back or forward, if there is one.
    pub(super) fn go_history(&mut self, back: bool) {
        // Anything that changed since the last frame is part of the way.
        self.note_spot();
        let Some(spot) = self.history.step(back, Instant::now()) else {
            return;
        };
        match spot {
            Spot::Browse(entry, tab) => {
                self.mode = Mode::Browse;
                self.tab = tab;
                match entry {
                    Some(pos) => {
                        self.select(pos);
                        self.reveal = Some(pos);
                    }
                    None => self.explorer.selected = None,
                }
            }
            Spot::Actors(pick) => {
                self.mode = Mode::Actors;
                self.actors.go_to(pick);
            }
            Spot::Media(key) => {
                self.mode = Mode::Media;
                self.open_media(key);
            }
            Spot::Tool(mode) => self.mode = mode,
        }
    }

    /// Alt + Left / Right and a mouse's side buttons.
    pub(super) fn history_keys(&mut self, ctx: &egui::Context) {
        let typing = ctx.egui_wants_keyboard_input();
        let (back, forward) = ctx.input_mut(|i| {
            let mut key = |k| !typing && i.consume_key(egui::Modifiers::ALT, k);
            let (left, right) = (key(egui::Key::ArrowLeft), key(egui::Key::ArrowRight));
            (
                left || i.pointer.button_pressed(egui::PointerButton::Extra1),
                right || i.pointer.button_pressed(egui::PointerButton::Extra2),
            )
        });
        if back {
            self.go_history(true);
        } else if forward {
            self.go_history(false);
        }
    }

    /// The two buttons ahead of the disc line.
    pub(super) fn history_buttons(&mut self, ui: &mut egui::Ui) {
        let mut go = None;
        for (sign, name, back, any) in [
            (
                "\u{25C0}",
                "Back (Alt+Left)",
                true,
                !self.history.back.is_empty(),
            ),
            (
                "\u{25B6}",
                "Forward (Alt+Right)",
                false,
                !self.history.forward.is_empty(),
            ),
        ] {
            let b = ui.add_enabled(any, egui::Button::new(sign).small());
            if b.on_hover_text(name).on_disabled_hover_text(name).clicked() {
                go = Some(back);
            }
        }
        if let Some(back) = go {
            self.go_history(back);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn entry(n: usize) -> Spot {
        Spot::Browse(Some(n), Tab::Overview)
    }

    #[test]
    fn back_and_forward_walk_what_was_shown() {
        let t = Instant::now();
        let s = |n| t + Duration::from_secs(n);
        let mut h = History::default();
        let song = Spot::Media(Some("music:3".into()));
        h.note(entry(1), s(0));
        h.note(song.clone(), s(5));
        h.note(entry(9), s(10));
        // Another tab of the entry is no step, but Forward returns to it.
        let on_hex = Spot::Browse(Some(9), Tab::Hex);
        h.note(on_hex.clone(), s(12));
        assert_eq!(h.step(true, s(20)), Some(song.clone()));
        h.note(song.clone(), s(20));
        assert_eq!(h.step(true, s(21)), Some(entry(1)));
        assert_eq!(h.step(true, s(22)), None, "the first spot is the end");
        assert_eq!(h.step(false, s(23)), Some(song));
        assert_eq!(h.step(false, s(24)), Some(on_hex));
        assert!(h.step(true, s(25)).is_some());
        h.note(entry(4), s(30));
        assert_eq!(h.step(false, s(31)), None, "a new spot drops the way on");
    }

    /// Rows an arrow key ran over are no steps; the one it stopped on is.
    #[test]
    fn a_walked_list_leaves_one_step() {
        let t = Instant::now();
        let ms = |n| t + Duration::from_millis(n);
        let mut h = History::default();
        h.note(entry(1), ms(0));
        for i in 0..10u64 {
            h.note(entry(2 + i as usize), ms(5000 + i * 100));
        }
        assert_eq!(h.step(true, ms(9000)), Some(entry(1)));
        // A link into another view always is a step.
        let mut h = History::default();
        h.note(entry(1), ms(0));
        h.note(Spot::Actors(None), ms(50));
        assert_eq!(h.step(true, ms(100)), Some(entry(1)));
    }
}
