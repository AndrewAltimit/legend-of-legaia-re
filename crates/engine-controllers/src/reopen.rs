//! When the controller library is opened again.
//!
//! After a fault ([`Retry`]): a few times, with a longer pause each time.
//!
//! For a controller that Windows classed too early ([`Reclass`]). gilrs asks
//! once, as a controller appears, whether `Windows.Gaming.Input` has a gamepad
//! for it. A Microsoft controller always should have one; asked too soon,
//! Windows can say no, and gilrs then numbers its buttons one way and reads
//! them another. Opening the library again asks again. That this happens on a
//! player's computer is read from gilrs' source and has not been seen.

use std::collections::HashMap;
use std::time::{Duration, Instant};

/// The pauses before each try to open the library again after a fault.
const PAUSES: [Duration; 3] = [
    Duration::from_secs(1),
    Duration::from_secs(4),
    Duration::from_secs(15),
];

/// A library that has run this long without a fault has all its tries again.
const HEALTHY: Duration = Duration::from_secs(120);

#[cfg_attr(not(gilrs), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct Retry {
    used: usize,
    opened: Option<Instant>,
}

#[cfg_attr(not(gilrs), allow(dead_code))]
impl Retry {
    pub(crate) fn opened(&mut self, now: Instant) {
        self.opened = Some(now);
    }

    /// The library failed: when to open it again, `None` to give up.
    pub(crate) fn failed(&mut self, now: Instant) -> Option<Instant> {
        if (self.opened.take()).is_some_and(|at| now.duration_since(at) >= HEALTHY) {
            self.used = 0;
        }
        let pause = PAUSES.get(self.used)?;
        self.used += 1;
        Some(now + *pause)
    }
}

/// How long after a controller came in the wrong class the library is opened
/// again, the first and the second time.
const CLASS_AGAIN: [Duration; 2] = [Duration::from_secs(1), Duration::from_secs(4)];

/// A controller as it is recognised after the library was opened again.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct Device {
    /// The name the driver gives it.
    pub name: String,
    pub vendor: Option<u16>,
    pub product: Option<u16>,
}

#[cfg_attr(not(gilrs), allow(dead_code))]
#[derive(Debug, Default)]
pub(crate) struct Reclass {
    /// Tries each controller has had since it was connected.
    tries: HashMap<Device, usize>,
    due: Option<Instant>,
}

#[cfg_attr(not(gilrs), allow(dead_code))]
impl Reclass {
    /// `pad` came, or came back, in the wrong class.
    pub(crate) fn misread(&mut self, pad: Device, now: Instant) {
        let tries = self.tries.entry(pad).or_default();
        if let Some(pause) = CLASS_AGAIN.get(*tries) {
            *tries += 1;
            let at = now + *pause;
            self.due = Some(self.due.map_or(at, |d| d.max(at)));
        }
    }

    /// The player disconnected `pad`: the next connect starts anew.
    pub(crate) fn left(&mut self, pad: &Device) {
        self.tries.remove(pad);
    }

    /// Whether to open the library again now. Waits while a button is held,
    /// which would otherwise be let go in the middle of a press.
    pub(crate) fn due(&mut self, now: Instant, button_held: bool) -> bool {
        let due = !button_held && self.due.is_some_and(|at| now >= at);
        if due {
            self.due = None;
        }
        due
    }

    /// The library was opened again for another reason.
    pub(crate) fn reopened(&mut self) {
        self.due = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const S: Duration = Duration::from_secs(1);

    #[test]
    fn a_failing_library_is_opened_three_times_with_growing_pauses() {
        let t = Instant::now();
        let mut r = Retry::default();
        r.opened(t);
        assert_eq!(r.failed(t + S), Some(t + S * 2));
        r.opened(t + S * 2);
        assert_eq!(r.failed(t + S * 3), Some(t + S * 7));
        assert_eq!(r.failed(t + S * 7), Some(t + S * 22), "did not even open");
        r.opened(t + S * 22);
        assert_eq!(r.failed(t + S * 30), None);
        // A long good run in between forgets the old faults.
        r.opened(t + S * 30);
        assert_eq!(r.failed(t + S * 150), Some(t + S * 151));
    }

    #[test]
    fn a_misread_pad_is_classed_again_twice_per_connect_and_never_mid_press() {
        let t = Instant::now();
        let pad = Device {
            name: "Xbox".into(),
            vendor: Some(0x045E),
            product: Some(0x0B13),
        };
        let mut c = Reclass::default();
        assert!(!c.due(t + S * 9, false), "nothing is wrong");
        c.misread(pad.clone(), t);
        assert!(!c.due(t, false));
        assert!(!c.due(t + S, true), "a button is held");
        assert!(c.due(t + S * 2, false));
        assert!(!c.due(t + S * 3, false), "once");
        c.misread(pad.clone(), t + S * 3);
        assert!(c.due(t + S * 7, false));
        c.misread(pad.clone(), t + S * 8);
        assert!(!c.due(t + S * 99, false), "the third time it stays");
        c.left(&pad);
        c.misread(pad, t + S * 100);
        assert!(c.due(t + S * 101, false), "plugged in again");
    }
}
