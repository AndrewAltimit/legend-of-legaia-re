//! Which maker's buttons the prompts show for a controller.
//!
//! One rule for every host and every prompt: a controller's own buttons are
//! shown only when it is clearly identified, and the PlayStation's, which
//! the game itself draws, in every other case.
//!
//! The identity is the USB / Bluetooth vendor and product id, looked up in
//! [`KNOWN_PADS`]. A row is there only when the id is the pad's own. The ids
//! a clone or an adapter borrows are left out on purpose, and the tests list
//! them with the reason: the Xbox 360 pad's `045e:028e` is what most generic
//! controllers and several drivers report, whatever is printed on the
//! buttons.
//!
//! Some hosts give no ids. Chromium on Windows names every XInput pad
//! `Xbox 360 Controller (XInput STANDARD GAMEPAD)`, Safari gives a name
//! alone, and a browser guarding against fingerprinting gives an empty one.
//! There the name has to say which pad it is ([`identify`]); "XInput",
//! "Xbox 360 Controller" and "standard gamepad" do not.
//!
//! A player who knows better picks the set ([`ButtonPictures`]).

use crate::gamepad::GlyphSet;
use serde::{Deserialize, Serialize};

/// Vendor ids.
const MICROSOFT: u16 = 0x045E;
const SONY: u16 = 0x054C;
const NINTENDO: u16 = 0x057E;

/// The pads whose id names them: `(vendor, product, buttons)`.
pub const KNOWN_PADS: &[(u16, u16, GlyphSet)] = &[
    // Xbox One, wired and wireless; Elite; One S; Elite 2; Series X|S.
    (MICROSOFT, 0x02D1, GlyphSet::Xbox),
    (MICROSOFT, 0x02DD, GlyphSet::Xbox),
    (MICROSOFT, 0x02E3, GlyphSet::Xbox),
    (MICROSOFT, 0x02EA, GlyphSet::Xbox),
    (MICROSOFT, 0x02FD, GlyphSet::Xbox),
    (MICROSOFT, 0x0B00, GlyphSet::Xbox),
    (MICROSOFT, 0x0B05, GlyphSet::Xbox),
    (MICROSOFT, 0x0B12, GlyphSet::Xbox),
    (MICROSOFT, 0x0B13, GlyphSet::Xbox),
    (MICROSOFT, 0x0B20, GlyphSet::Xbox),
    (MICROSOFT, 0x0B21, GlyphSet::Xbox),
    (MICROSOFT, 0x0B22, GlyphSet::Xbox),
    // DualShock 4 (both), its USB adapter, DualSense, DualSense Edge. A
    // DualShock 3 (0268) has the original's own SELECT and START, which is
    // the retail set.
    (SONY, 0x05C4, GlyphSet::PlayStation),
    (SONY, 0x09CC, GlyphSet::PlayStation),
    (SONY, 0x0BA0, GlyphSet::PlayStation),
    (SONY, 0x0CE6, GlyphSet::PlayStation),
    (SONY, 0x0DF2, GlyphSet::PlayStation),
    // Joy-Con left and right, Pro Controller, Charging Grip.
    (NINTENDO, 0x2006, GlyphSet::Nintendo),
    (NINTENDO, 0x2007, GlyphSet::Nintendo),
    (NINTENDO, 0x2009, GlyphSet::Nintendo),
    (NINTENDO, 0x200E, GlyphSet::Nintendo),
];

/// The buttons to show for a controller, from its ids where the platform
/// gives them and from its name where it does not. Ids that are given and
/// not in [`KNOWN_PADS`] settle it: the name is not asked.
pub fn identify(vendor: Option<u16>, product: Option<u16>, name: &str) -> GlyphSet {
    match (vendor, product) {
        (Some(v), Some(p)) if v != 0 => KNOWN_PADS
            .iter()
            .find(|(kv, kp, _)| (*kv, *kp) == (v, p))
            .map_or(GlyphSet::Retail, |(_, _, g)| *g),
        _ => identify_name(name),
    }
}

/// [`identify`] for a browser's `Gamepad.id`, which carries the ids as text:
/// `... (STANDARD GAMEPAD Vendor: 054c Product: 09cc)` in Chromium,
/// `054c-09cc-Wireless Controller` in Firefox (leading zeros dropped on some
/// systems), a bare name in Safari.
pub fn identify_browser_id(id: &str) -> GlyphSet {
    match ids_in_browser_id(id) {
        Some((v, p)) => identify(Some(v), Some(p), id),
        None => identify(None, None, id),
    }
}

/// The vendor and product id in a browser's `Gamepad.id`.
pub fn ids_in_browser_id(id: &str) -> Option<(u16, u16)> {
    let hex = |s: &str| {
        let s = s.trim_start();
        let end = s.find(|c: char| !c.is_ascii_hexdigit()).unwrap_or(s.len());
        ((1..=4).contains(&end))
            .then(|| u16::from_str_radix(&s[..end], 16).ok())
            .flatten()
    };
    let lower = id.to_ascii_lowercase();
    if let (Some(v), Some(p)) = (
        lower.split_once("vendor:").and_then(|(_, r)| hex(r)),
        lower.split_once("product:").and_then(|(_, r)| hex(r)),
    ) {
        return Some((v, p));
    }
    let mut parts = lower.splitn(3, '-');
    let (v, p) = (parts.next()?, parts.next()?);
    parts.next()?;
    let whole = |s: &str| (1..=4).contains(&s.len()) && s.bytes().all(|b| b.is_ascii_hexdigit());
    (whole(v) && whole(p)).then(|| Some((hex(v)?, hex(p)?)))?
}

/// A pad known by name alone. Only the names no other maker's pad carries.
/// `Xbox Wireless Controller` is not one: pads that borrow `045e:02e0` use
/// it too.
fn identify_name(name: &str) -> GlyphSet {
    let n = name.to_ascii_lowercase();
    let has = |w: &str| n.contains(w);
    if has("dualsense") || has("dualshock 4") || has("dualshock4") {
        GlyphSet::PlayStation
    } else if has("joy-con") || has("nintendo switch pro") {
        GlyphSet::Nintendo
    } else if has("xbox one") || has("xbox series") || has("xbox elite") {
        GlyphSet::Xbox
    } else {
        GlyphSet::Retail
    }
}

/// The player's choice of button set (the *Controller buttons* row).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum ButtonPictures {
    /// The pad's own when it is clearly identified, else the PlayStation's.
    #[default]
    Automatic,
    PlayStation,
    Xbox,
    Nintendo,
}

impl ButtonPictures {
    pub const ALL: [Self; 4] = [
        Self::Automatic,
        Self::PlayStation,
        Self::Xbox,
        Self::Nintendo,
    ];

    /// The word a settings row shows.
    pub fn label(self) -> &'static str {
        match self {
            Self::Automatic => "Automatic",
            Self::PlayStation => "PlayStation",
            Self::Xbox => "Xbox",
            Self::Nintendo => "Nintendo",
        }
    }

    /// [`Self::label`] read back, in any case.
    pub fn from_label(s: &str) -> Option<Self> {
        Self::ALL
            .into_iter()
            .find(|c| c.label().eq_ignore_ascii_case(s.trim()))
    }

    /// The next choice in direction `dir`, wrapping.
    pub fn stepped(self, dir: i8) -> Self {
        let i = Self::ALL.iter().position(|c| *c == self).unwrap_or(0) as i32;
        Self::ALL[(i + i32::from(dir)).rem_euclid(Self::ALL.len() as i32) as usize]
    }

    /// The set to show for a pad identified as `pad`. The choice wins over
    /// the identity; the on-screen controls keep the buttons drawn on them,
    /// and a DualShock 4 or DualSense keeps its Share and Options under
    /// *PlayStation*.
    pub fn resolve(self, pad: GlyphSet) -> GlyphSet {
        match (self, pad) {
            (_, GlyphSet::Touch) | (Self::Automatic, _) => pad,
            (Self::PlayStation, GlyphSet::PlayStation) => pad,
            (Self::PlayStation, _) => GlyphSet::Retail,
            (Self::Xbox, _) => GlyphSet::Xbox,
            (Self::Nintendo, _) => GlyphSet::Nintendo,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use GlyphSet::*;

    /// Ids that look like a maker's and are not proof of one, with the reason.
    const BORROWED_IDS: &[(u16, u16, &str)] = &[
        (
            MICROSOFT,
            0x028E,
            "Xbox 360 wired: what generic XInput pads report",
        ),
        (MICROSOFT, 0x028F, "Xbox 360 wireless on its charge cable"),
        (
            MICROSOFT,
            0x0291,
            "Xbox 360 wireless receiver, widely copied",
        ),
        (
            MICROSOFT,
            0x02A1,
            "Xbox 360 wireless pad behind any receiver",
        ),
        (MICROSOFT, 0x02A9, "copy of the Xbox 360 wireless receiver"),
        (
            MICROSOFT,
            0x0719,
            "Xbox 360 wireless receiver, widely copied",
        ),
        (
            MICROSOFT,
            0x02E0,
            "Xbox One S over Bluetooth, borrowed by other makers' pads",
        ),
        (
            0x28DE,
            0x11FF,
            "Steam Input's virtual pad, whatever is behind it",
        ),
    ];

    #[test]
    fn a_pad_is_known_by_its_ids() {
        // (vendor, product, name the backend gives, buttons)
        let cases = [
            (0x045E, 0x0B12, "Microsoft Xbox Controller", Xbox),
            (0x045E, 0x02EA, "Xbox One S Controller", Xbox),
            (0x045E, 0x0B13, "Xbox Wireless Controller", Xbox),
            (0x054C, 0x09CC, "Wireless Controller", PlayStation),
            (0x054C, 0x0CE6, "DualSense Wireless Controller", PlayStation),
            (0x054C, 0x0268, "PLAYSTATION(R)3 Controller", Retail),
            (0x057E, 0x2009, "Pro Controller", Nintendo),
            // The borrowed identities, whatever they are called.
            (0x045E, 0x028E, "Microsoft X-Box 360 pad", Retail),
            (0x045E, 0x028E, "Xbox One Controller", Retail),
            (0x045E, 0x02E0, "Xbox Wireless Controller", Retail),
            (0x28DE, 0x11FF, "Microsoft X-Box 360 pad 0", Retail),
            // Other makers' pads, with either set printed on them.
            (0x2DC8, 0x6101, "8BitDo SN30 Pro", Retail),
            (0x0079, 0x0006, "DragonRise Generic USB Joystick", Retail),
            (0x24C6, 0x581A, "PowerA Xbox One wired", Retail),
        ];
        for (v, p, name, want) in cases {
            assert_eq!(
                identify(Some(v), Some(p), name),
                want,
                "{v:04x}:{p:04x} {name}"
            );
        }
    }

    #[test]
    fn a_borrowed_id_is_not_in_the_table_and_no_row_repeats() {
        let mut seen = std::collections::HashSet::new();
        for (v, p, _) in KNOWN_PADS {
            assert!(seen.insert((*v, *p)), "{v:04x}:{p:04x} twice");
        }
        for (v, p, why) in BORROWED_IDS {
            assert!(!seen.contains(&(*v, *p)), "{v:04x}:{p:04x}: {why}");
        }
    }

    #[test]
    fn a_browser_id_is_read_in_every_browsers_shape() {
        let cases = [
            (
                "Wireless Controller (STANDARD GAMEPAD Vendor: 054c Product: 09cc)",
                PlayStation,
            ),
            ("54c-9cc-Wireless Controller", PlayStation),
            ("054c-0ce6-Wireless Controller", PlayStation),
            (
                "Xbox Series X Controller (STANDARD GAMEPAD Vendor: 045e Product: 0b12)",
                Xbox,
            ),
            ("45e-b13-Xbox Wireless Controller", Xbox),
            (
                "Xbox 360 Controller (STANDARD GAMEPAD Vendor: 045e Product: 028e)",
                Retail,
            ),
            ("045e-028e-Microsoft X-Box 360 pad", Retail),
            // No ids: XInput, a bare name, and an id a browser withholds.
            ("Xbox 360 Controller (XInput STANDARD GAMEPAD)", Retail),
            ("xinput", Retail),
            ("Xbox Wireless Controller Extended Gamepad", Retail),
            (
                "DualSense Wireless Controller Extended Gamepad",
                PlayStation,
            ),
            ("Joy-Con (L)", Nintendo),
            ("", Retail),
            ("standard", Retail),
            ("a-b", Retail),
            ("Bad-Pad-Controller", Retail),
        ];
        for (id, want) in cases {
            assert_eq!(identify_browser_id(id), want, "{id:?}");
        }
    }

    #[test]
    fn the_players_choice_wins() {
        for pad in [Retail, Xbox, PlayStation, Nintendo] {
            assert_eq!(ButtonPictures::Automatic.resolve(pad), pad);
            assert_eq!(ButtonPictures::Xbox.resolve(pad), Xbox);
            assert_eq!(ButtonPictures::Nintendo.resolve(pad), Nintendo);
            let ps = ButtonPictures::PlayStation.resolve(pad);
            assert_eq!(ps.standard_label(3), "Triangle");
        }
        for c in ButtonPictures::ALL {
            assert_eq!(c.resolve(Touch), Touch);
            assert_eq!(ButtonPictures::from_label(c.label()), Some(c));
            assert_eq!(c.stepped(1).stepped(-1), c);
        }
    }
}
