//! A controller works the browser as the keyboard does: each button stands
//! for the key a keyboard user presses.

use legaia_engine_controllers::{PadEvent, Reader};
use legaia_engine_system::gamepad::GamepadMapping;
use legaia_engine_system::pad::PadButton;
use winit::keyboard::KeyCode;

/// How far the left stick goes before it counts as the D-pad, and how far
/// back it comes before it counts again.
const PUSHED: f32 = 0.6;
const LET_GO: f32 = 0.3;

pub(crate) struct Pad {
    reader: Option<Reader>,
    /// The game's default table, which has a guess for a controller nobody
    /// names.
    table: GamepadMapping,
    /// The direction the stick is held in.
    held: Option<KeyCode>,
}

/// The key a button stands for.
fn key_of(b: PadButton) -> Option<KeyCode> {
    Some(match b {
        PadButton::Up => KeyCode::ArrowUp,
        PadButton::Down => KeyCode::ArrowDown,
        PadButton::Left => KeyCode::ArrowLeft,
        PadButton::Right => KeyCode::ArrowRight,
        PadButton::Cross => KeyCode::Enter,
        PadButton::Circle => KeyCode::Escape,
        PadButton::Triangle => KeyCode::KeyH,
        PadButton::Start => KeyCode::KeyO,
        PadButton::L1 => KeyCode::PageUp,
        PadButton::R1 => KeyCode::PageDown,
        _ => return None,
    })
}

impl Pad {
    pub(crate) fn new() -> Self {
        Self::with(Reader::open())
    }

    fn with(reader: Option<Reader>) -> Self {
        Self {
            reader,
            table: GamepadMapping::default(),
            held: None,
        }
    }

    /// The keys pressed since the last call.
    pub(crate) fn pressed(&mut self) -> Vec<KeyCode> {
        let Some(reader) = &mut self.reader else {
            return Vec::new();
        };
        let mut out: Vec<KeyCode> = (reader.poll().into_iter())
            .filter_map(|ev| match ev {
                PadEvent::Pressed { space, index, .. } => self.table.button_for(space, index),
                _ => None,
            })
            .filter_map(key_of)
            .collect();
        let far = |(x, y): (f32, f32)| x.abs().max(y.abs());
        let stick = (reader.pads().map(|p| p.stick))
            .max_by(|a, b| far(*a).total_cmp(&far(*b)))
            .unwrap_or_default();
        out.extend(self.stick(stick));
        out
    }

    /// The left stick at `(x, y)`, down-positive.
    fn stick(&mut self, (x, y): (f32, f32)) -> Option<KeyCode> {
        use KeyCode::{ArrowDown, ArrowLeft, ArrowRight, ArrowUp};
        let (v, less, more) = if x.abs() > y.abs() {
            (x, ArrowLeft, ArrowRight)
        } else {
            (y, ArrowUp, ArrowDown)
        };
        if v.abs() < LET_GO {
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
        let mut p = Pad::with(None);
        assert_eq!(p.stick((0.0, 0.7)), Some(KeyCode::ArrowDown));
        assert_eq!(p.stick((0.0, 1.0)), None);
        assert_eq!(p.stick((0.9, 0.5)), None, "still held over");
        assert_eq!(p.stick((0.0, 0.1)), None);
        assert_eq!(p.stick((0.9, 0.1)), Some(KeyCode::ArrowRight));
        assert_eq!(p.stick((0.0, 0.0)), None);
        assert_eq!(p.stick((0.0, -0.9)), Some(KeyCode::ArrowUp));
    }
}
