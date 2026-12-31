//! A controller works the browser as the keyboard does: each button stands
//! for the key a keyboard user presses.

use gilrs::{Axis, Button, EventType, Gilrs};
use winit::keyboard::KeyCode;

/// How far the left stick goes before it counts as the D-pad, and how far
/// back it comes before it counts again.
const PUSHED: f32 = 0.6;
const LET_GO: f32 = 0.3;

pub(crate) struct Pad {
    gilrs: Option<Gilrs>,
    /// The direction the stick is held in.
    held: Option<KeyCode>,
}

/// The key a button stands for, by its place on the controller.
fn key_of(b: Button) -> Option<KeyCode> {
    Some(match b {
        Button::DPadUp => KeyCode::ArrowUp,
        Button::DPadDown => KeyCode::ArrowDown,
        Button::DPadLeft => KeyCode::ArrowLeft,
        Button::DPadRight => KeyCode::ArrowRight,
        Button::South => KeyCode::Enter,
        Button::East => KeyCode::Escape,
        Button::North => KeyCode::KeyH,
        Button::Start => KeyCode::KeyO,
        Button::LeftTrigger => KeyCode::PageUp,
        Button::RightTrigger => KeyCode::PageDown,
        _ => return None,
    })
}

impl Pad {
    pub(crate) fn new() -> Self {
        // No rumble here, and gilrs' writes to an idle controller 20 times a
        // second.
        let gilrs = gilrs::GilrsBuilder::new()
            .with_force_feedback(false)
            .build()
            .map_err(|e| log::warn!("controllers are not read: {e}"))
            .ok();
        Self { gilrs, held: None }
    }

    /// The keys pressed since the last call.
    pub(crate) fn pressed(&mut self) -> Vec<KeyCode> {
        let mut out = Vec::new();
        while let Some(e) = self.gilrs.as_mut().and_then(Gilrs::next_event) {
            match e.event {
                EventType::ButtonPressed(b, _) => out.extend(key_of(b)),
                EventType::AxisChanged(axis, v, _) => out.extend(self.stick(axis, v)),
                _ => {}
            }
        }
        out
    }

    fn stick(&mut self, axis: Axis, v: f32) -> Option<KeyCode> {
        use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let (less, more) = match axis {
            Axis::LeftStickX => (ArrowLeft, ArrowRight),
            Axis::LeftStickY => (ArrowDown, ArrowUp),
            _ => return None,
        };
        if self.held.is_some_and(|h| h == less || h == more) && v.abs() < LET_GO {
            self.held = None;
        }
        if self.held.is_some() || v.abs() < PUSHED {
            return None;
        }
        self.held = Some(if v > 0.0 { more } else { less });
        self.held
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_held_stick_is_one_press() {
        let mut p = Pad {
            gilrs: None,
            held: None,
        };
        assert_eq!(p.stick(Axis::LeftStickY, -0.7), Some(KeyCode::ArrowDown));
        assert_eq!(p.stick(Axis::LeftStickY, -1.0), None);
        assert_eq!(p.stick(Axis::LeftStickX, 0.9), None);
        assert_eq!(p.stick(Axis::LeftStickY, 0.1), None);
        assert_eq!(p.stick(Axis::LeftStickX, 0.9), Some(KeyCode::ArrowRight));
        assert_eq!(p.stick(Axis::RightStickX, 0.9), None);
    }
}
