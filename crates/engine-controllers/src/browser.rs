//! A controller as a browser's Gamepad API gives it, read into the index
//! spaces of [`legaia_engine_system::gamepad`].
//!
//! A pad the browser knows has the `standard` mapping and its buttons are
//! W3C standard indices. Any other pad is a list of numbered buttons and
//! axes: the buttons are [`ButtonSpace::Raw`] indices, and what stands on
//! axes is found by watching them ([`PadReader::read`]):
//!
//! - the d-pad, on a hat ([`RawHat::watch`]) or, on a pad without a stick, on
//!   the two halves of the first two axes, which are read as the left stick;
//! - triggers, on an axis each or both on one: by the pad's row of the
//!   controller database where it needs one, and otherwise on axes 2 and 5
//!   of a pad with too few buttons to have them as buttons.
//!
//! Firefox on Linux gives a pad `standard` whose analog triggers it leaves on
//! the axes past the fourth.

use crate::watch::{Os, Part, triggers_by_ids};
use legaia_engine_system::gamepad::{
    BUTTON_PRESS_THRESHOLD, ButtonSpace, RawHat, capture_name, parse_capture_name,
};
use legaia_engine_system::pad::PadButton;
use legaia_engine_system::pad_identity::ids_in_browser_id;

/// A trigger's value past which it is held. A browser gives `0` for an axis
/// that has not moved yet, which is half a trigger; this is well past it.
const TRIGGER_HELD: f32 = 0.6;

/// One controller, from its first reading to the last.
#[derive(Debug, Clone, Default)]
pub struct PadReader {
    standard: bool,
    hat: RawHat,
    /// The left and the right trigger's axis.
    triggers: Option<[(usize, Part); 2]>,
}

impl PadReader {
    /// A pad seen for the first time. `id` is its `Gamepad.id`, `user_agent`
    /// the browser's, `buttons` how many it has and `axes` what they read.
    pub fn new(standard: bool, id: &str, user_agent: &str, buttons: usize, axes: &[f32]) -> Self {
        let whole = |l, r| Some([(l, Part::Whole), (r, Part::Whole)]);
        let triggers = if standard {
            // X, Y, RX, RY, then the rest in code order: Z and RZ, or GAS
            // (the right one) and BRAKE after them.
            match axes.len() {
                6 if firefox_id(id) => whole(4, 5),
                8 if firefox_id(id) => whole(7, 6),
                _ => None,
            }
        } else {
            let row =
                ids_in_browser_id(id).and_then(|(v, p)| triggers_by_ids(os_of(user_agent), v, p));
            // An unknown pad's axes 2 and 5 are triggers if they rest at the
            // low end. They can be the right stick, which rests in the middle.
            let low = |i: usize| axes.get(i).is_some_and(|v| *v < -0.9);
            row.or_else(|| {
                (buttons <= 11 && low(2) && low(5))
                    .then(|| whole(2, 5))
                    .flatten()
            })
        };
        Self {
            standard,
            hat: RawHat::default(),
            triggers,
        }
    }

    /// The buttons held in one reading, a standard index for the d-pad and
    /// the triggers whichever way the pad has them.
    pub fn read(&mut self, buttons: &[f32], axes: &[f32]) -> Vec<(ButtonSpace, usize)> {
        let space = if self.standard {
            ButtonSpace::Standard
        } else {
            self.hat.watch(axes);
            ButtonSpace::Raw
        };
        let mut held: Vec<_> = (buttons.iter().enumerate())
            .filter(|(_, v)| **v > BUTTON_PRESS_THRESHOLD)
            .map(|(i, _)| (space, i))
            .collect();
        let dpad = self.hat.dpad(axes);
        let dirs = [
            PadButton::Up,
            PadButton::Down,
            PadButton::Left,
            PadButton::Right,
        ];
        for (i, b) in dirs.iter().enumerate() {
            if dpad & b.mask() != 0 {
                held.push((ButtonSpace::Standard, 12 + i));
            }
        }
        for (i, (axis, part)) in self.triggers.into_iter().flatten().enumerate() {
            let trigger = (ButtonSpace::Standard, 6 + i);
            let value = axes.get(axis).map_or(0.0, |v| part.value((v + 1.0) / 2.0));
            if value > TRIGGER_HELD && !held.contains(&trigger) {
                held.push(trigger);
            }
        }
        held
    }
}

/// `054c-09cc-Wireless Controller`, as Firefox writes an id.
fn firefox_id(id: &str) -> bool {
    !id.to_ascii_lowercase().contains("vendor:") && ids_in_browser_id(id).is_some()
}

fn os_of(user_agent: &str) -> Os {
    if user_agent.contains("Windows") {
        Os::Windows
    } else if user_agent.contains("Mac OS") {
        Os::Mac
    } else {
        Os::Linux
    }
}

/// `held` as one string of capture names (`"Raw3,Pad12"`), which is how the
/// pages keep it. A button no table has a slot for is left out.
pub fn held_names(held: &[(ButtonSpace, usize)]) -> String {
    let names: Vec<&str> = (held.iter())
        .filter_map(|(space, i)| capture_name(*space, *i))
        .collect();
    names.join(",")
}

/// [`held_names`] taken apart.
pub fn parse_held_names(names: &str) -> impl Iterator<Item = (ButtonSpace, usize)> + '_ {
    names.split(',').filter_map(parse_capture_name)
}

#[cfg(test)]
mod tests {
    use super::*;

    const LINUX: &str = "Mozilla/5.0 (X11; Linux x86_64) Chrome/140.0";
    const WINDOWS: &str = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) Chrome/140.0";

    fn names(pad: &mut PadReader, buttons: &[f32], axes: &[f32]) -> String {
        held_names(&pad.read(buttons, axes))
    }

    #[test]
    fn a_raw_pads_buttons_hat_and_triggers_are_read() {
        // An Xbox-like pad nobody lists, in Chromium on Linux.
        let id = "Gamepad (Vendor: 1234 Product: 5678)";
        let mut axes = [0.0, 0.0, -1.0, 0.0, 0.0, -1.0, 0.0, 0.0];
        let mut pad = PadReader::new(false, id, LINUX, 11, &axes);
        assert_eq!(names(&mut pad, &[0.0; 11], &axes), "");
        axes[2] = 1.0;
        axes[7] = -1.0;
        assert_eq!(names(&mut pad, &[0.0, 1.0], &axes), "Raw1,Pad12,Pad6");
        // The right stick on the same axes is no trigger.
        let mut axes = [0.0; 6];
        let mut pad = PadReader::new(false, id, WINDOWS, 10, &axes);
        (axes[2], axes[5]) = (1.0, 0.5);
        assert_eq!(names(&mut pad, &[], &axes), "");
    }

    #[test]
    fn both_triggers_on_one_axis_are_read_by_the_pads_row() {
        let id = "Cyborg V.3 (Vendor: 06a3 Product: f622)";
        let mut axes = [0.0; 10];
        axes[9] = 1.2857;
        let mut pad = PadReader::new(false, id, WINDOWS, 12, &axes);
        assert_eq!(names(&mut pad, &[], &axes), "", "at rest");
        axes[3] = 1.0;
        assert_eq!(names(&mut pad, &[], &axes), "Pad6");
        axes[3] = -1.0;
        axes[9] = -1.0;
        assert_eq!(names(&mut pad, &[], &axes), "Pad12,Pad7");
        // The same ids have another row off Windows, or none.
        assert!(triggers_by_ids(Os::Linux, 0x06A3, 0xF622).is_some());
        assert!(triggers_by_ids(Os::Windows, 0x054C, 0x0268).is_some());
        assert_eq!(triggers_by_ids(Os::Linux, 0x054C, 0x0268), None);
    }

    #[test]
    fn firefox_leaves_a_standard_pads_triggers_on_axes() {
        let id = "054c-09cc-Wireless Controller";
        let mut axes = [0.0; 6];
        let mut pad = PadReader::new(true, id, LINUX, 17, &axes);
        assert_eq!(names(&mut pad, &[1.0], &axes), "Pad0", "never moved");
        axes[4] = -1.0;
        axes[5] = 1.0;
        assert_eq!(names(&mut pad, &[1.0], &axes), "Pad0,Pad7");
        // The pad has the button too: held once.
        let mut buttons = [0.0; 17];
        buttons[7] = 1.0;
        assert_eq!(names(&mut pad, &buttons, &axes), "Pad7");
        let mut pad = PadReader::new(true, id, LINUX, 17, &[0.0; 8]);
        let axes = [0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 1.0, 0.0];
        assert_eq!(names(&mut pad, &[], &axes), "Pad7", "the gas pedal");
        // Chromium's own standard pads have them as buttons.
        let id = "Pad (STANDARD GAMEPAD Vendor: 054c Product: 09cc)";
        let mut pad = PadReader::new(true, id, LINUX, 17, &[0.0; 6]);
        assert_eq!(names(&mut pad, &[], &[1.0; 6]), "");
    }

    #[test]
    fn held_names_go_there_and_back() {
        let held = [(ButtonSpace::Raw, 3), (ButtonSpace::Standard, 12)];
        assert_eq!(held_names(&held), "Raw3,Pad12");
        assert!(parse_held_names("Raw3,Pad12").eq(held));
        assert_eq!(parse_held_names("").count(), 0);
        assert_eq!(held_names(&[(ButtonSpace::Raw, 40)]), "");
    }
}
