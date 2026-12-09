//! Which controls the fingers hold.

use crate::layout::{Control, Layout};
use crate::{Phase, TouchEvent};
use legaia_engine_system::pad::PadButton;
use std::collections::BTreeMap;

/// Inside this fraction of the d-pad's radius nothing is held, so a thumb
/// resting on the centre does not walk.
const DEAD: f32 = 0.22;
/// A direction counts while its share of the offset is above this: each
/// diagonal gets a 45-degree wedge (`sin 22.5`).
const AXIS: f32 = 0.38;

/// How long three fingers rest before [`Recovery`] answers, and how far one
/// may drift meanwhile, in window heights.
const RECOVERY_MS: u64 = 900;
const RECOVERY_DRIFT: f32 = 0.06;

/// What an event meant.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    /// Not on a control: it belongs to the screen under them.
    Pass,
    /// A control took it; `true` when a button newly went down.
    Taken(bool),
    Menu,
}

/// The fingers on the controls.
#[derive(Debug, Clone, Default)]
pub struct TouchPad {
    /// Each finger that landed on a control, and the buttons it holds.
    fingers: BTreeMap<i32, (Control, u16)>,
    taps: u16,
}

impl TouchPad {
    /// Take one event against `layout`.
    ///
    /// A finger that lands on the d-pad keeps it until it lifts, wherever it
    /// goes. One that lands on a button presses whichever button it slides
    /// onto, so Square to Cross is a roll of the thumb. One that lands beside
    /// the controls never presses them.
    pub fn event(&mut self, e: TouchEvent, layout: &Layout) -> Outcome {
        match e.phase {
            Phase::Down => {
                let Some(c) = layout.hit(e.x, e.y) else {
                    return Outcome::Pass;
                };
                if c == Control::Menu {
                    return Outcome::Menu;
                }
                let before = self.held();
                let word = word_of(c, e.x, e.y, layout);
                self.fingers.insert(e.id, (c, word));
                self.taken(before)
            }
            Phase::Move => {
                let Some((c, _)) = self.fingers.get(&e.id).copied() else {
                    return Outcome::Pass;
                };
                let before = self.held();
                let c = match (c, layout.hit(e.x, e.y)) {
                    (Control::Button(_), Some(n @ Control::Button(_))) => n,
                    _ => c,
                };
                let word = word_of(c, e.x, e.y, layout);
                self.fingers.insert(e.id, (c, word));
                self.taken(before)
            }
            Phase::Up | Phase::Cancel => match self.fingers.remove(&e.id) {
                Some(_) => Outcome::Taken(false),
                None => Outcome::Pass,
            },
        }
    }

    fn taken(&mut self, before: u16) -> Outcome {
        let new = self.held() & !before;
        self.taps |= new;
        Outcome::Taken(new != 0)
    }

    /// The PSX buttons held now.
    pub fn held(&self) -> u16 {
        self.fingers.values().fold(0, |w, (_, b)| w | b)
    }

    /// Every button pressed since the last call, one already let go included.
    pub fn take_taps(&mut self) -> u16 {
        std::mem::take(&mut self.taps)
    }

    /// Let everything go: the controls left the screen or the app did.
    pub fn clear(&mut self) {
        self.fingers.clear();
        self.taps = 0;
    }
}

fn word_of(c: Control, x: f32, y: f32, layout: &Layout) -> u16 {
    match c {
        Control::Button(b) => b.mask(),
        Control::Menu => 0,
        Control::Dpad => {
            let Some(r) = layout.rect(Control::Dpad) else {
                return 0;
            };
            let (cx, cy) = r.center();
            let (dx, dy) = (x - cx, y - cy);
            let len = dx.hypot(dy);
            if len < DEAD * r.w / 2.0 {
                return 0;
            }
            let mut w = 0;
            let mut dir = |on: bool, b: PadButton| {
                if on {
                    w |= b.mask();
                }
            };
            dir(dx / len > AXIS, PadButton::Right);
            dir(dx / len < -AXIS, PadButton::Left);
            dir(dy / len > AXIS, PadButton::Down);
            dir(dy / len < -AXIS, PadButton::Up);
            w
        }
    }
}

/// The way back when the controls are switched off: three fingers resting on
/// the screen together. Nothing in the game uses three fingers, and a palm
/// or a grip does not hold still that long in three places.
#[derive(Debug, Clone, Default)]
pub struct Recovery {
    down: BTreeMap<i32, (f32, f32)>,
    since: Option<u64>,
}

impl Recovery {
    /// Feed every touch, whatever else takes it.
    pub fn event(&mut self, e: TouchEvent, window_height: f32, now_ms: u64) {
        match e.phase {
            Phase::Down => {
                self.down.insert(e.id, (e.x, e.y));
                self.since = (self.down.len() == 3).then_some(now_ms);
            }
            Phase::Move => {
                if let Some((x, y)) = self.down.get(&e.id)
                    && (e.x - x).hypot(e.y - y) > RECOVERY_DRIFT * window_height
                {
                    self.since = None;
                }
            }
            Phase::Up | Phase::Cancel => {
                self.down.remove(&e.id);
                self.since = None;
            }
        }
    }

    /// Whether the hold just completed. Answers once per hold.
    pub fn poll(&mut self, now_ms: u64) -> bool {
        let done = self
            .since
            .is_some_and(|s| now_ms.saturating_sub(s) >= RECOVERY_MS);
        if done {
            self.since = None;
        }
        done
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Insets;

    fn layout() -> Layout {
        Layout::new(1920.0, 1080.0, Insets::default(), 2.5, 100)
    }

    fn at(id: i32, phase: Phase, (x, y): (f32, f32)) -> TouchEvent {
        TouchEvent { id, phase, x, y }
    }

    fn center(l: &Layout, b: PadButton) -> (f32, f32) {
        l.rect(Control::Button(b)).unwrap().center()
    }

    #[test]
    fn a_direction_is_held_while_another_finger_presses() {
        let l = layout();
        let mut p = TouchPad::default();
        let r = l.rect(Control::Dpad).unwrap();
        let (cx, cy) = r.center();
        assert_eq!(
            p.event(at(0, Phase::Down, (cx + r.w * 0.4, cy)), &l),
            Outcome::Taken(true)
        );
        assert_eq!(p.held(), PadButton::Right.mask());
        p.event(at(1, Phase::Down, center(&l, PadButton::Cross)), &l);
        assert_eq!(p.held(), PadButton::Right.mask() | PadButton::Cross.mask());
        p.event(at(1, Phase::Up, (0.0, 0.0)), &l);
        assert_eq!(p.held(), PadButton::Right.mask());
        // Off the picture, the thumb still steers.
        p.event(at(0, Phase::Move, (cx, cy - r.h * 2.0)), &l);
        assert_eq!(p.held(), PadButton::Up.mask());
        p.event(at(0, Phase::Up, (cx, cy)), &l);
        assert_eq!(p.held(), 0);
    }

    #[test]
    fn the_dpad_reads_eight_ways_and_rests_at_its_centre() {
        let l = layout();
        let r = l.rect(Control::Dpad).unwrap();
        let (cx, cy) = r.center();
        let want = [
            PadButton::Right.mask(),
            PadButton::Right.mask() | PadButton::Down.mask(),
            PadButton::Down.mask(),
            PadButton::Down.mask() | PadButton::Left.mask(),
            PadButton::Left.mask(),
            PadButton::Left.mask() | PadButton::Up.mask(),
            PadButton::Up.mask(),
            PadButton::Up.mask() | PadButton::Right.mask(),
        ];
        for (i, want) in want.into_iter().enumerate() {
            let a = i as f32 * std::f32::consts::FRAC_PI_4;
            let p = (cx + a.cos() * r.w * 0.4, cy + a.sin() * r.w * 0.4);
            assert_eq!(word_of(Control::Dpad, p.0, p.1, &l), want, "{i}");
        }
        assert_eq!(word_of(Control::Dpad, cx + 5.0, cy, &l), 0);
    }

    #[test]
    fn a_thumb_rolls_between_face_buttons_and_a_tap_survives_a_frame() {
        let l = layout();
        let mut p = TouchPad::default();
        p.event(at(4, Phase::Down, center(&l, PadButton::Square)), &l);
        p.event(at(4, Phase::Move, center(&l, PadButton::Cross)), &l);
        assert_eq!(p.held(), PadButton::Cross.mask());
        p.event(at(4, Phase::Up, (0.0, 0.0)), &l);
        assert_eq!(
            p.take_taps(),
            PadButton::Square.mask() | PadButton::Cross.mask()
        );
        assert_eq!(p.take_taps(), 0);
    }

    #[test]
    fn a_finger_that_starts_on_the_picture_never_presses() {
        let l = layout();
        let mut p = TouchPad::default();
        assert_eq!(
            p.event(at(0, Phase::Down, (960.0, 540.0)), &l),
            Outcome::Pass
        );
        let on = center(&l, PadButton::Cross);
        assert_eq!(p.event(at(0, Phase::Move, on), &l), Outcome::Pass);
        assert_eq!(p.held(), 0);
    }

    #[test]
    fn three_resting_fingers_call_the_settings_once() {
        let mut r = Recovery::default();
        for id in 0..3 {
            r.event(at(id, Phase::Down, (300.0 * id as f32, 500.0)), 1080.0, 10);
        }
        assert!(!r.poll(500));
        assert!(r.poll(10 + RECOVERY_MS));
        assert!(!r.poll(5000), "once per hold");
        r.event(at(0, Phase::Up, (0.0, 0.0)), 1080.0, 5000);
        assert!(!r.poll(9000), "two fingers are not three");
        r.event(at(0, Phase::Down, (0.0, 500.0)), 1080.0, 6000);
        r.event(at(0, Phase::Move, (400.0, 500.0)), 1080.0, 6100);
        assert!(!r.poll(9000), "a swipe is not a hold");
    }
}
