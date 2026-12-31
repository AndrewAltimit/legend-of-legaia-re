//! Android's input devices, keys and axes as the play window's controllers.
//!
//! Android names a controller's buttons by key code and its d-pad by a hat
//! (`AXIS_HAT_X` / `AXIS_HAT_Y`) or by `KEYCODE_DPAD_*`; its triggers are
//! axes (`AXIS_LTRIGGER` / `AXIS_BRAKE`), keys (`KEYCODE_BUTTON_L2`) or both
//! ([Android's controller guide][guide]). Every form folds into the W3C
//! standard index by position, so the table every host shares reads a south
//! button as Cross whatever it is labelled.
//!
//! What counts as a controller follows Android's guide and SDL's
//! `isDeviceSDLJoystick`: a real device with gamepad or joystick sources. Two
//! guards on top: it must have face buttons or a stick (a remote's d-pad is
//! not a controller), and it is not one of the sensors that report gamepad
//! buttons, such as the Pixel fingerprint reader SDL leaves out
//! (`uinput-fpc`). A device that sends a gamepad key without being
//! classified - a handheld whose buttons come up as a keyboard - becomes one
//! at that first press.
//!
//! [guide]: https://developer.android.com/develop/ui/views/touch-and-input/game-controllers/controller-input

use crate::wire::Device;
use legaia_engine_system::gamepad::GlyphSet;

/// `InputDevice.SOURCE_*`.
pub const SOURCE_KEYBOARD: u32 = 0x0000_0101;
pub const SOURCE_DPAD: u32 = 0x0000_0201;
pub const SOURCE_GAMEPAD: u32 = 0x0000_0401;
pub const SOURCE_TOUCHSCREEN: u32 = 0x0000_1002;
pub const SOURCE_JOYSTICK: u32 = 0x0100_0010;
const CLASS_JOYSTICK: u32 = 0x0000_0010;

/// `KeyEvent.KEYCODE_*` the app reads.
pub mod key {
    pub const BACK: i32 = 4;
    pub const DPAD_UP: i32 = 19;
    pub const DPAD_DOWN: i32 = 20;
    pub const DPAD_LEFT: i32 = 21;
    pub const DPAD_RIGHT: i32 = 22;
    pub const DPAD_CENTER: i32 = 23;
    pub const VOLUME_UP: i32 = 24;
    pub const VOLUME_DOWN: i32 = 25;
    pub const MENU: i32 = 82;
    pub const BUTTON_A: i32 = 96;
    pub const BUTTON_B: i32 = 97;
    pub const BUTTON_C: i32 = 98;
    pub const BUTTON_X: i32 = 99;
    pub const BUTTON_Y: i32 = 100;
    pub const BUTTON_Z: i32 = 101;
    pub const BUTTON_L1: i32 = 102;
    pub const BUTTON_R1: i32 = 103;
    pub const BUTTON_L2: i32 = 104;
    pub const BUTTON_R2: i32 = 105;
    pub const BUTTON_THUMBL: i32 = 106;
    pub const BUTTON_THUMBR: i32 = 107;
    pub const BUTTON_START: i32 = 108;
    pub const BUTTON_SELECT: i32 = 109;
    pub const BUTTON_MODE: i32 = 110;
    pub const VOLUME_MUTE: i32 = 164;
    pub const BUTTON_1: i32 = 188;
    pub const BUTTON_16: i32 = 203;
}

/// Device names that report gamepad sources without being controllers.
const NOT_CONTROLLERS: [&str; 4] = ["uinput-fpc", "uinput-goodix", "uinput-fp", "fingerprint"];

/// Whether a device is a controller by what it says of itself.
pub fn is_controller(d: &Device) -> bool {
    let name = d.name.to_ascii_lowercase();
    let sourced = d.sources & SOURCE_GAMEPAD == SOURCE_GAMEPAD
        || d.sources & SOURCE_JOYSTICK == SOURCE_JOYSTICK
        || d.sources & CLASS_JOYSTICK != 0;
    !d.is_virtual
        && sourced
        && (d.face_buttons || d.stick)
        && !NOT_CONTROLLERS.iter().any(|n| name.starts_with(n))
}

/// Handhelds whose default mode sends `BUTTON_A` from the east button and
/// `BUTTON_X` from the north, the Nintendo positions, with the labels to
/// match. Read off the community input databases (RetroArch's Android
/// autoconfig profiles and SDL's `gamecontrollerdb`), which agree; none is
/// confirmed on a device here. Their Xbox mode reports Xbox positions under
/// the same labels.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Family {
    /// Retroid (vendor `0x2020` / `0x2022`), AYN Odin.
    NintendoPositions,
    /// The same handhelds in Xbox mode: positions as Android expects, the
    /// labels still Nintendo's.
    NintendoLabels,
    Other,
}

/// The family of a device.
pub fn family(d: &Device) -> Family {
    let handheld_vendor = matches!(d.vendor, 0x2020 | 0x2022);
    let n = d.name.as_str();
    let nintendo_mode = matches!(
        n,
        "Retroid Pocket Controller" | "Retro Station Controller" | "Odin Handheld"
    ) || (n == "Odin Controller" && !handheld_vendor);
    if nintendo_mode {
        Family::NintendoPositions
    } else if handheld_vendor {
        Family::NintendoLabels
    } else {
        Family::Other
    }
}

/// The labels on a device's buttons.
pub fn glyphs(d: &Device) -> GlyphSet {
    match family(d) {
        Family::Other => {
            legaia_engine_system::pad_identity::identify(Some(d.vendor), Some(d.product), &d.name)
        }
        _ => GlyphSet::Nintendo,
    }
}

/// Where a key lands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Slot {
    /// A W3C standard index.
    Standard(usize),
    /// A numbered button: `Raw16` and up, free for a rebind, for one the
    /// standard layout has no place for, and from `Raw0` on a controller all
    /// of whose buttons are numbered ([`numbered`]).
    Raw(usize),
}

/// Whether nobody names a controller's buttons: Android then sends
/// `BUTTON_1` and up, the driver's numbers, which the table for unknown pads
/// has a guess for (`GamepadMapping::raw_buttons`).
pub fn numbered(d: &Device) -> bool {
    d.stick && !d.face_buttons
}

/// The first raw index the Android buttons outside the standard layout take:
/// the ones below it carry the guess for a pad with numbered buttons.
pub const RAW_BASE: usize = 16;

/// The slot of a gamepad key code from `d`, or `None` for a key that is no
/// gamepad button.
pub fn button_slot(code: i32, d: &Device) -> Option<Slot> {
    use key::*;
    if numbered(d) && (BUTTON_1..=BUTTON_16).contains(&code) {
        return Some(Slot::Raw((code - BUTTON_1) as usize));
    }
    let family = family(d);
    let swap = family == Family::NintendoPositions;
    Some(Slot::Standard(match code {
        BUTTON_A if swap => 1,
        BUTTON_B if swap => 0,
        BUTTON_X if swap => 3,
        BUTTON_Y if swap => 2,
        BUTTON_A => 0,
        BUTTON_B => 1,
        BUTTON_X => 2,
        BUTTON_Y => 3,
        BUTTON_L1 => 4,
        BUTTON_R1 => 5,
        BUTTON_L2 => 6,
        BUTTON_R2 => 7,
        BUTTON_SELECT => 8,
        BUTTON_START => 9,
        BUTTON_THUMBL => 10,
        BUTTON_THUMBR => 11,
        BUTTON_MODE => 16,
        BUTTON_C => return Some(Slot::Raw(RAW_BASE)),
        BUTTON_Z => return Some(Slot::Raw(RAW_BASE + 1)),
        BUTTON_1..=BUTTON_16 => {
            let i = RAW_BASE + 2 + (code - BUTTON_1) as usize;
            return (i < legaia_engine_system::gamepad::RAW_BUTTON_COUNT).then_some(Slot::Raw(i));
        }
        _ => return None,
    }))
}

/// The d-pad index of a `KEYCODE_DPAD_*`.
pub fn dpad_slot(code: i32) -> Option<usize> {
    match code {
        key::DPAD_UP => Some(12),
        key::DPAD_DOWN => Some(13),
        key::DPAD_LEFT => Some(14),
        key::DPAD_RIGHT => Some(15),
        _ => None,
    }
}

/// The keys the system keeps: the volume.
pub fn system_key(code: i32) -> bool {
    matches!(code, key::VOLUME_UP | key::VOLUME_DOWN | key::VOLUME_MUTE)
}

/// One controller's state.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct PadState {
    pub device: Device,
    /// Standard indices held by keys, and by the axes.
    pub keys: u32,
    pub axes_held: u32,
    pub raw: u32,
    pub stick: (f32, f32),
}

impl PadState {
    pub fn held(&self) -> u32 {
        self.keys | self.axes_held
    }

    /// Let go of everything: the system does not tell an app that is not in
    /// front what is let go.
    pub fn release(&mut self) {
        *self = Self {
            device: std::mem::take(&mut self.device),
            ..Self::default()
        };
    }

    /// Take a joystick's axes. The hat holds the d-pad; a trigger past half
    /// holds L2 / R2 beside its key. Returns the indices newly held.
    pub fn set_axes(&mut self, [x, y, hx, hy, lt, rt]: [f32; 6]) -> u32 {
        let mut held = 0;
        let mut on = |cond: bool, i: usize| {
            if cond {
                held |= 1 << i;
            }
        };
        on(hy < -0.5, 12);
        on(hy > 0.5, 13);
        on(hx < -0.5, 14);
        on(hx > 0.5, 15);
        on(lt > 0.5, 6);
        on(rt > 0.5, 7);
        let new = held & !self.held();
        self.axes_held = held;
        self.stick = (x, y);
        new
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The devices the research names, as Android would describe them. Each
    /// is a hypothesis from the sources in the module docs, not a capture.
    pub(crate) fn devices() -> Vec<(&'static str, Device, bool)> {
        let pad = |name: &str, vendor, product, sources| Device {
            name: name.into(),
            vendor,
            product,
            sources,
            face_buttons: true,
            stick: true,
            ..Default::default()
        };
        let gp = SOURCE_GAMEPAD | SOURCE_JOYSTICK | SOURCE_KEYBOARD | SOURCE_DPAD;
        vec![
            (
                "Retroid Pocket 5, default",
                pad("Retroid Pocket Controller", 0x2022, 0x3001, gp),
                true,
            ),
            (
                "Retroid Pocket 5, Xbox mode",
                pad("Xbox Wireless Controller", 0x2022, 0x3002, gp),
                true,
            ),
            (
                "Xbox, Bluetooth",
                pad("Xbox Wireless Controller", 0x045e, 0x0b13, gp),
                true,
            ),
            (
                "DualSense",
                pad("DualSense Wireless Controller", 0x054c, 0x0ce6, gp),
                true,
            ),
            (
                "Pixel fingerprint reader",
                Device {
                    name: "uinput-fpc".into(),
                    sources: SOURCE_GAMEPAD | SOURCE_KEYBOARD,
                    face_buttons: true,
                    ..Default::default()
                },
                false,
            ),
            (
                "TV remote",
                Device {
                    name: "Remote".into(),
                    sources: SOURCE_DPAD | SOURCE_KEYBOARD,
                    ..Default::default()
                },
                false,
            ),
            (
                "the emulator's virtual keyboard",
                Device {
                    name: "Virtual".into(),
                    sources: gp,
                    is_virtual: true,
                    face_buttons: true,
                    ..Default::default()
                },
                false,
            ),
            (
                "a keyboard",
                Device {
                    name: "USB Keyboard".into(),
                    sources: SOURCE_KEYBOARD,
                    keyboard_type: 2,
                    external: true,
                    ..Default::default()
                },
                false,
            ),
        ]
    }

    #[test]
    fn controllers_are_told_from_the_rest() {
        for (what, d, want) in devices() {
            assert_eq!(is_controller(&d), want, "{what}");
        }
    }

    #[test]
    fn the_south_button_is_cross_in_either_handheld_mode() {
        let d = devices();
        let rp5 = &d[0].1;
        let xbox_mode = &d[1].1;
        assert_eq!(family(rp5), Family::NintendoPositions);
        // In its own mode the south button sends BUTTON_B.
        assert_eq!(button_slot(key::BUTTON_B, rp5), Some(Slot::Standard(0)));
        assert_eq!(
            button_slot(key::BUTTON_X, rp5),
            Some(Slot::Standard(3)),
            "north"
        );
        assert_eq!(
            button_slot(key::BUTTON_A, xbox_mode),
            Some(Slot::Standard(0))
        );
        assert_eq!(glyphs(rp5), GlyphSet::Nintendo);
        assert_eq!(glyphs(xbox_mode), GlyphSet::Nintendo);
        assert_eq!(glyphs(&d[2].1), GlyphSet::Xbox);
        assert_eq!(glyphs(&d[3].1), GlyphSet::PlayStation);
    }

    #[test]
    fn extra_buttons_go_where_a_rebind_finds_them() {
        let named = Device {
            face_buttons: true,
            ..Default::default()
        };
        let slot = |code| button_slot(code, &named);
        assert_eq!(slot(key::BUTTON_C), Some(Slot::Raw(16)));
        assert_eq!(slot(key::BUTTON_1 + 5), Some(Slot::Raw(23)));
        assert_eq!(slot(key::BUTTON_1 + 6), None);
        assert_eq!(slot(key::DPAD_UP), None);
        assert_eq!(dpad_slot(key::DPAD_LEFT), Some(14));
        // A pad with numbers alone gets the guess for them.
        let joystick = Device {
            stick: true,
            ..Default::default()
        };
        let numbered = |code| button_slot(code, &joystick);
        assert_eq!(numbered(key::BUTTON_1), Some(Slot::Raw(0)));
        assert_eq!(numbered(key::BUTTON_16), Some(Slot::Raw(15)));
    }

    #[test]
    fn a_pad_out_of_sight_holds_nothing() {
        let mut p = PadState {
            keys: 1,
            raw: 2,
            ..Default::default()
        };
        p.device.name = "Pad".into();
        p.set_axes([1.0, 0.0, 0.0, 1.0, 0.8, 0.0]);
        p.release();
        assert_eq!((p.held(), p.raw, p.stick), (0, 0, (0.0, 0.0)));
        assert_eq!(p.device.name, "Pad");
    }

    #[test]
    fn the_hat_and_the_triggers_hold_buttons() {
        let mut p = PadState::default();
        let new = p.set_axes([0.0, 0.0, -1.0, 1.0, 0.8, 0.1]);
        assert_eq!(new, 1 << 14 | 1 << 13 | 1 << 6);
        p.keys = 1 << 6;
        assert_eq!(
            p.set_axes([0.0, 0.0, 0.0, 0.0, 0.8, 0.0]),
            0,
            "already held by its key"
        );
        p.set_axes([0.0; 6]);
        assert_eq!(p.held(), 1 << 6);
    }
}
