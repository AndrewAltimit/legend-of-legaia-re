//! What each connected controller is, which of its buttons mean what, and
//! what the log and the Controls page say about it.
//!
//! gilrs names a controller's buttons from a row of the SDL controller
//! database it carries, or, without a row, from the driver's own codes. This
//! module decides per controller whether those names can be believed
//! ([`Layout`]) and reads the controller accordingly ([`PadWatch::read`]):
//!
//! - **Known**: a database row, or a driver that names the buttons itself
//!   (`Windows.Gaming.Input`'s gamepad class, a Linux gamepad driver). The
//!   buttons are W3C standard indices.
//! - **Guessed**: neither. The driver only numbers the buttons, so they
//!   arrive as [`ButtonSpace::Raw`] indices and fold through the player's
//!   table for unknown pads (`GamepadMapping::raw_buttons`), which Key Config
//!   and the launcher's Controls page rebind. gilrs' own names are not used:
//!   on Linux it has none for a joystick-class device and drops the buttons,
//!   and on Windows it reads the right stick of many pads as L2 and R2. The
//!   d-pad (a hat) and the first two axes are read as on any other pad.
//!
//! Two kinds of rows and names are put right on the way:
//!
//! - A database row can put the d-pad on the two halves of an axis
//!   (`dpup:-a1,dpdown:+a1`, most pads without a stick). gilrs ignores the
//!   sign and keeps one of the two directions, so the axis is split here
//!   ([`split_axis`]).
//! - Linux gives code `0x133` two names, `BTN_NORTH` and `BTN_X`. Sony's and
//!   Nintendo's drivers mean the top button by it, all others the X on the
//!   left; gilrs always reads it as the top one ([`west_is_north`]). A
//!   database row settles it, so this concerns pads without one.
//!
//! - The analog triggers of a Linux pad without a row are on `ABS_Z` and
//!   `ABS_RZ`, or `ABS_BRAKE` and `ABS_GAS`; gilrs looks for them on the
//!   second hat alone and loses L2 and R2 ([`trigger_of`]).
//!
//! - A row can put both triggers on one axis (`lefttrigger:+a2,
//!   righttrigger:-a2`), or one on a falling or inverted axis. gilrs keeps one
//!   name per axis and no sign, so the signs of those rows are repeated here
//!   ([`trigger_parts`]).
//!
//! The log lines carry ids, names and button numbers, never a serial number
//! or a Bluetooth address ([`clean_name`]).

use legaia_engine_system::gamepad::{ButtonSpace, GlyphSet, RAW_BUTTON_COUNT};

/// How a controller's buttons got their names.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Layout {
    /// The controller database, or a driver that names the buttons.
    #[default]
    Known,
    /// Nobody names them: the driver's numbers, through the table for
    /// unknown pads.
    Guessed,
}

/// One connected controller as the Controls page shows it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct ControllerStatus {
    pub name: String,
    pub layout: Layout,
    pub glyphs: GlyphSet,
    /// The buttons held now.
    pub held: Vec<(ButtonSpace, usize)>,
    /// The d-pad bits its left stick holds.
    pub stick: u16,
    /// Vendor, product and how it is read, for the copied report.
    pub detail: String,
}

impl ControllerStatus {
    /// What is held now, in words (`"Cross, D-Up"`), or nothing.
    pub fn held_words(
        &self,
        pictures: legaia_engine_system::pad_identity::ButtonPictures,
    ) -> String {
        use legaia_engine_system::pad::PadButton;
        let glyphs = pictures.resolve(self.glyphs);
        let mut words: Vec<String> = (self.held.iter())
            .map(|(space, i)| glyphs.label(*space, *i))
            .collect();
        for (b, word) in [
            (PadButton::Up, "Stick up"),
            (PadButton::Down, "Stick down"),
            (PadButton::Left, "Stick left"),
            (PadButton::Right, "Stick right"),
        ] {
            if self.stick & b.mask() != 0 {
                words.push(word.to_string());
            }
        }
        words.join(", ")
    }
}

/// The system a driver code comes from. Every rule takes it as a value, so
/// the tests cover each system on any of them.
#[cfg_attr(not(gilrs), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Os {
    Windows,
    Linux,
    Mac,
}

#[cfg(gilrs)]
const OS: Os = if cfg!(target_os = "windows") {
    Os::Windows
} else if cfg!(target_os = "macos") {
    Os::Mac
} else {
    Os::Linux
};

/// A driver code (`gilrs::ev::Code::into_u32`), taken apart.
#[cfg_attr(not(gilrs), allow(dead_code))]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Element {
    /// The driver's button number, from 0.
    Button(usize),
    Axis(u32),
    /// A hat, a d-pad button or anything else.
    Other,
}

#[cfg_attr(not(gilrs), allow(dead_code))]
fn element(os: Os, code: u32) -> Element {
    let (kind, low) = (code >> 16, code & 0xFFFF);
    match os {
        // Button, axis, switch. The four d-pad buttons gilrs makes from a
        // hat are the last numbers of 32 bits, which reach into the kind.
        Os::Windows => match kind {
            0 => Element::Button(low as usize),
            1 => Element::Axis(low),
            _ => Element::Other,
        },
        // `EV_KEY` / `EV_ABS`. A driver without names numbers the buttons
        // up from BTN_JOYSTICK (0x120) or BTN_GAMEPAD (0x130), and the 17th
        // on from BTN_TRIGGER_HAPPY (0x2c0).
        Os::Linux => match (kind, low) {
            (1, 0x100..=0x10F) => Element::Button(low as usize - 0x100),
            (1, 0x120..=0x12F) => Element::Button(low as usize - 0x120),
            (1, 0x130..=0x13F) => Element::Button(low as usize - 0x130),
            (1, 0x2C0..=0x2FF) => Element::Button(low as usize - 0x2C0 + 16),
            (3, 0x10..=0x17) => Element::Other,
            (3, _) => Element::Axis(low),
            _ => Element::Other,
        },
        // HID usage page and usage: page 9 numbers its buttons from 1.
        Os::Mac => match (kind, low) {
            (9, 1..) => Element::Button(low as usize - 1),
            (1, 0x30..=0x38) => Element::Axis(low),
            _ => Element::Other,
        },
    }
}

/// The raw table's slot of a driver code.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn raw_slot(os: Os, code: u32) -> Option<usize> {
    match element(os, code) {
        Element::Button(i) if i < RAW_BUTTON_COUNT => Some(i),
        _ => None,
    }
}

/// Whether the driver's "north" is the left face button (see the module
/// docs).
#[cfg_attr(not(gilrs), allow(dead_code))]
fn west_is_north(os: Os, has_row: bool, vendor: Option<u16>) -> bool {
    const SONY: u16 = 0x054C;
    const NINTENDO: u16 = 0x057E;
    os == Os::Linux && !has_row && !matches!(vendor, Some(SONY | NINTENDO))
}

/// Whether Windows offers a Microsoft controller as a plain joystick, which
/// it should not: `nil_id` as for [`layout_of`].
#[cfg_attr(not(gilrs), allow(dead_code))]
fn misread(os: Os, nil_id: bool, vendor: Option<u16>) -> bool {
    os == Os::Windows && !nil_id && vendor == Some(0x045E)
}

/// The layout of a controller, from what its library entry tells.
///
/// `nil_id`: the id is all zeros, which on Windows marks the gamepad class
/// of `Windows.Gaming.Input`, whose buttons have names. `names_south`: the
/// device has the driver code of the bottom face button.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn layout_of(os: Os, has_row: bool, nil_id: bool, names_south: bool) -> Layout {
    let known = has_row
        || match os {
            Os::Windows => nil_id,
            Os::Linux => names_south,
            Os::Mac => false,
        };
    if known {
        Layout::Known
    } else {
        Layout::Guessed
    }
}

/// The trigger (standard index 6 or 7) an axis of an unlisted Linux gamepad
/// is. `ABS_Z` and `ABS_RZ` are triggers when the right stick has axes of
/// its own (`right_stick`), and the right stick otherwise.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn trigger_of(code: u32, right_stick: bool) -> Option<usize> {
    match element(Os::Linux, code) {
        Element::Axis(0x0A) => Some(6),
        Element::Axis(0x09) => Some(7),
        Element::Axis(0x02) if right_stick => Some(6),
        Element::Axis(0x05) if right_stick => Some(7),
        _ => None,
    }
}

/// Which part of its axis a trigger is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Part {
    Whole,
    /// All of it, pulled at the low end (`a3~`).
    Inverted,
    /// From the middle up (`+a2`), or down (`-a2`).
    Rising,
    Falling,
}

impl Part {
    /// The trigger's value on an axis that reads `0` to `1`.
    pub(crate) fn value(self, axis: f32) -> f32 {
        match self {
            Self::Whole => axis,
            Self::Inverted => 1.0 - axis,
            Self::Rising => axis * 2.0 - 1.0,
            Self::Falling => 1.0 - axis * 2.0,
        }
        .clamp(0.0, 1.0)
    }
}

/// The left and the right trigger's axis and [`Part`], by the id gilrs gives
/// the pad:
/// the rows of its controller database that put both on one axis, or one on a
/// falling or inverted axis. Where a row has the same axis twice and no sign,
/// the pad is an Xbox 360 one, and the parts are those of the other rows of
/// that driver. The desktop has the axis from gilrs; a browser numbers a
/// pad's axes as the rows do.
#[rustfmt::skip]
const TRIGGER_ROWS: [(&str, [(usize, Part); 2]); 27] = {
    use Part::*;
    [
        // Windows.
        ("03000000ab1200000103000000000000", [(2, Rising), (2, Falling)]), // Afterglow Xbox Controller (no signs in the row)
        ("030000003807000002cb000000000000", [(2, Rising), (2, Falling)]), // Cyborg (no signs in the row)
        ("03000000a306000022f6000000000000", [(3, Rising), (3, Falling)]), // Cyborg V.3 Rumble
        ("030000000d0f00006401000000000000", [(2, Rising), (2, Falling)]), // Hori Fighting Commander Octa
        ("030000006d0400000bc2000000000000", [(5, Inverted), (2, Inverted)]), // Logitech WingMan Action Pad
        ("0300000038070000efbe000000000000", [(2, Rising), (2, Falling)]), // NEO SE (no signs in the row)
        ("030000005509000000b4000000000000", [(2, Rising), (2, Falling)]), // NVIDIA Virtual
        ("0300000009120000072f000000000000", [(2, Falling), (5, Falling)]), // OrangeFox86 DreamPicoPort
        ("030000004c0500006802000000000000", [(3, Inverted), (4, Inverted)]), // PS3 Controller
        ("0300000032150000a602000000000000", [(2, Rising), (2, Falling)]), // Razer Huntsman V3 Pro
        ("030000006f0e00001f01000000000000", [(2, Rising), (2, Falling)]), // Rock Candy (no signs in the row)
        ("03000000341a00000208000000000000", [(4, Falling), (4, Whole)]), // Speedlink 6555
        ("03000000de280000ff11000000000000", [(2, Rising), (2, Falling)]), // Steam Virtual Gamepad
        ("030000004f04000003d0000000000000", [(3, Falling), (4, Falling)]), // Thrustmaster Run N Drive PlayStation Controller
        ("030000004f04000008d0000000000000", [(3, Inverted), (4, Inverted)]), // Thrustmaster Run N Drive PlayStation Controller
        ("030000004f04000087b6000000000000", [(5, Falling), (5, Rising)]), // TWCS Throttle
        ("030000005e0400008e02000000000000", [(2, Rising), (2, Falling)]), // Xbox 360 Controller
        ("03000000ad1b00008e02000000000000", [(2, Rising), (2, Falling)]), // Xbox 360 Controller (no signs in the row)
        ("030000005e040000a102000000000000", [(2, Rising), (2, Falling)]), // Xbox 360 Receiver
        ("030000005e0400000a0b000000000000", [(2, Rising), (2, Falling)]), // Xbox Adaptive Controller
        ("03000000120c00001088000000000000", [(2, Inverted), (5, Inverted)]), // Xbox Controller
        ("030000005e040000ea02000000000000", [(2, Rising), (2, Falling)]), // Xbox One Controller
        ("030000002c3600000100000000000000", [(4, Falling), (4, Rising)]), // Yawman Arrow
        // Mac OS X.
        ("03000000a306000022f6000001030000", [(3, Rising), (3, Falling)]), // Cyborg V3 Rumble Pad PlayStation Controller
        // Linux.
        ("05000000503200000210000047010000", [(5, Rising), (4, Falling)]), // Atari VCS Modern Controller
        ("03000000a306000022f6000011010000", [(3, Rising), (3, Falling)]), // Cyborg V3 Rumble
        ("03000000401700007f05000001010000", [(4, Falling), (5, Falling)]), // Raphnet GC and N64 Adapter
    ]
};

/// The triggers' [`TRIGGER_ROWS`] parts of the pad with gilrs' id `id`.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn trigger_parts(id: &str) -> Option<[Part; 2]> {
    let (_, triggers) = TRIGGER_ROWS.iter().find(|(row, _)| *row == id)?;
    Some(triggers.map(|(_, part)| part))
}

/// The triggers of the pad with these USB ids, as [`TRIGGER_ROWS`] has them
/// for `os`. A Windows row's id ends in zeros where the others have the
/// pad's version.
pub(crate) fn triggers_by_ids(os: Os, vendor: u16, product: u16) -> Option<[(usize, Part); 2]> {
    let le = |v: u16| format!("{:04x}", v.swap_bytes());
    let ids = format!("{}0000{}0000", le(vendor), le(product));
    (TRIGGER_ROWS.iter())
        .find(|(row, _)| row[8..24] == ids && row.ends_with("00000000") == (os == Os::Windows))
        .map(|(_, triggers)| *triggers)
}

/// The two directions of an axis read as one button's value, `0` to `1` with
/// the rest near the middle: `(low, high)`.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn split_axis(value: f32) -> (bool, bool) {
    (value < 0.2, value > 0.7)
}

/// A device name fit for a log or a report: control characters out, and a
/// Bluetooth address in it hidden.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn clean_name(name: &str) -> String {
    let address = |w: &str| {
        [':', '-', '_'].iter().any(|sep| {
            let parts: Vec<&str> = w.split(*sep).collect();
            parts.len() == 6
                && (parts.iter()).all(|p| p.len() == 2 && p.bytes().all(|b| b.is_ascii_hexdigit()))
        })
    };
    name.split(|c: char| c.is_whitespace() || c.is_control())
        .filter(|w| !w.is_empty())
        .map(|w| {
            let bare = w.trim_matches(|c: char| !c.is_ascii_hexdigit());
            if address(bare) { "(address)" } else { w }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// The connection's name from a Linux or macOS id's bus byte.
#[cfg_attr(not(gilrs), allow(dead_code))]
fn bus_name(bus: u8) -> &'static str {
    match bus {
        3 => "USB",
        5 => "Bluetooth",
        6 => "virtual device",
        _ => "other bus",
    }
}

/// The W3C standard-mapping index of a gilrs button, or `None` for one the
/// standard layout has no slot for (`Mode`, `C`, `Z`, `Unknown`).
#[cfg(gilrs)]
pub(crate) fn standard_index(button: gilrs::Button) -> Option<usize> {
    use gilrs::Button::*;
    Some(match button {
        South => 0,
        East => 1,
        West => 2,
        North => 3,
        LeftTrigger => 4,
        RightTrigger => 5,
        LeftTrigger2 => 6,
        RightTrigger2 => 7,
        Select => 8,
        Start => 9,
        LeftThumb => 10,
        RightThumb => 11,
        DPadUp => 12,
        DPadDown => 13,
        DPadLeft => 14,
        DPadRight => 15,
        _ => return None,
    })
}

/// Every gilrs button with a standard-mapping slot, for the per-poll fold.
#[cfg(gilrs)]
pub(crate) const MAPPED_BUTTONS: [gilrs::Button; 16] = {
    use gilrs::Button::*;
    [
        South,
        East,
        West,
        North,
        LeftTrigger,
        RightTrigger,
        LeftTrigger2,
        RightTrigger2,
        Select,
        Start,
        LeftThumb,
        RightThumb,
        DPadUp,
        DPadDown,
        DPadLeft,
        DPadRight,
    ]
};

/// A controller's name as the notices and the Controls page show it: without
/// the maker's company name, and short enough for a line.
pub fn shown_name(name: &str) -> String {
    const MAKERS: [&str; 3] = [
        "Sony Interactive Entertainment ",
        "Sony Computer Entertainment ",
        "Microsoft Corporation ",
    ];
    const LONGEST: usize = 30;
    let short = (MAKERS.iter())
        .find_map(|m| name.strip_prefix(m))
        .unwrap_or(name)
        .trim();
    if short.chars().count() <= LONGEST {
        return short.to_string();
    }
    let cut: String = short.chars().take(LONGEST - 3).collect();
    format!("{}...", cut.trim_end())
}

/// The maker's labels of a controller.
#[cfg(gilrs)]
pub(crate) fn glyphs_of(pad: &gilrs::Gamepad<'_>) -> GlyphSet {
    legaia_engine_system::pad_identity::identify(pad.vendor_id(), pad.product_id(), pad.name())
}

#[cfg(gilrs)]
pub use backend::PadState;
#[cfg(gilrs)]
pub(crate) use backend::PadWatch;

#[cfg(gilrs)]
mod backend {
    use super::*;
    use gilrs::{Axis, Button, EventType, Gamepad, GamepadId, PowerInfo};
    use legaia_engine_system::gamepad::{BUTTON_PRESS_THRESHOLD, stick_dpad_with};
    use std::collections::{BTreeMap, BTreeSet};
    use std::time::{Duration, Instant};

    /// How many different buttons and axes of a controller the log names.
    const LOGGED_BUTTONS: usize = 12;
    const LOGGED_AXES: usize = 8;
    /// A controller that sent nothing for this long is worth a line.
    const SILENT_AFTER: Duration = Duration::from_secs(30);

    const TRIGGERS: [Button; 2] = [Button::LeftTrigger2, Button::RightTrigger2];

    /// One controller's state at a poll.
    #[derive(Debug, Clone, Default)]
    pub struct PadState {
        /// `(standard index, value)`.
        pub standard: Vec<(usize, f32)>,
        /// Raw indices held.
        pub raw: Vec<usize>,
        /// The left stick, down-positive.
        pub stick: (f32, f32),
        /// The right stick up or down, down-positive; still on a controller
        /// whose buttons are guessed, where it can be any axis.
        pub right_y: f32,
        pub glyphs: GlyphSet,
        /// Standard indices held that send no press event of their own: read
        /// off a shared axis, or one gilrs knows as no button.
        pub(crate) quiet: Vec<usize>,
    }

    impl PadState {
        /// The buttons held, without the stick.
        pub fn held(&self) -> Vec<(ButtonSpace, usize)> {
            let standard = (self.standard.iter())
                .filter(|(_, v)| *v > BUTTON_PRESS_THRESHOLD)
                .map(|(i, _)| (ButtonSpace::Standard, *i));
            let raw = self.raw.iter().map(|i| (ButtonSpace::Raw, *i));
            let mut held: Vec<_> = standard.chain(raw).collect();
            held.sort_unstable_by_key(|(space, i)| (*space == ButtonSpace::Raw, *i));
            held.dedup();
            held
        }
    }

    struct Seen {
        layout: Layout,
        swap_faces: bool,
        /// A Linux gamepad with no database row ([`trigger_of`]).
        unlisted_linux: bool,
        /// Where a database row put the triggers, if gilrs cannot say.
        parts: Option<[Part; 2]>,
        since: Instant,
        silence_told: bool,
        buttons: BTreeSet<u32>,
        axes: BTreeSet<u32>,
        detail: String,
        /// [`PadState::quiet`] at the last poll.
        quiet: Vec<usize>,
    }

    /// What the host knows of each controller, by gilrs id.
    #[derive(Default)]
    pub(crate) struct PadWatch {
        seen: BTreeMap<usize, Seen>,
    }

    impl PadWatch {
        pub(crate) fn knows(&self, id: GamepadId) -> bool {
            self.seen.contains_key(&id.into())
        }

        /// A controller came: work out its layout and log what it is.
        pub(crate) fn connected(&mut self, id: GamepadId, gp: &Gamepad<'_>) -> Layout {
            let has_row = gp.map_name().is_some();
            let uuid = gp.uuid();
            let nil_id = uuid == [0; 16];
            let names_south = gp.button_code(Button::South).is_some();
            let layout = layout_of(OS, has_row, nil_id, names_south);
            let reader = match OS {
                Os::Windows if nil_id => "Windows.Gaming.Input gamepad",
                Os::Windows => "Windows.Gaming.Input raw controller",
                Os::Linux => "evdev",
                Os::Mac => "IOKit",
            };
            // The Windows id always says USB; whether the device is wireless
            // is known apart from it.
            let connection = match (OS, gp.power_info()) {
                (Os::Windows, PowerInfo::Wired) => "cable or its own receiver",
                (Os::Windows, PowerInfo::Unknown) => "connection unknown",
                (Os::Windows, _) => "wireless",
                _ => bus_name(uuid[0]),
            };
            let ids = match (gp.vendor_id(), gp.product_id()) {
                (Some(v), Some(p)) => format!("{v:04x}:{p:04x}"),
                _ => "no ids".to_string(),
            };
            let row = match gp.map_name() {
                Some(name) => format!("database row \"{name}\""),
                None if layout == Layout::Known => "named by the driver".to_string(),
                None => "no database row, buttons guessed".to_string(),
            };
            let id_text: String = uuid.iter().map(|b| format!("{b:02x}")).collect();
            let detail = format!(
                "\"{}\" {ids}, {connection}, {reader}, {row}, id {id_text}, rumble {}",
                clean_name(gp.os_name()),
                if gp.is_ff_supported() { "yes" } else { "no" },
            );
            log::info!("gamepad {id}: connected: {detail}");
            if misread(OS, nil_id, gp.vendor_id()) {
                log::warn!(
                    "gamepad {id}: a Microsoft controller that Windows does not offer as a \
                     gamepad; its buttons may be read wrongly"
                );
            }
            self.seen.insert(
                id.into(),
                Seen {
                    layout,
                    unlisted_linux: OS == Os::Linux && !has_row && layout == Layout::Known,
                    parts: trigger_parts(&id_text).filter(|_| has_row),
                    swap_faces: west_is_north(OS, has_row, gp.vendor_id()),
                    since: Instant::now(),
                    silence_told: false,
                    buttons: BTreeSet::new(),
                    axes: BTreeSet::new(),
                    detail,
                    quiet: Vec::new(),
                },
            );
            layout
        }

        /// Whether a controller is one the library classed too early.
        pub(crate) fn misread(gp: &Gamepad<'_>) -> bool {
            misread(OS, gp.uuid() == [0; 16], gp.vendor_id())
        }

        /// A controller left.
        pub(crate) fn disconnected(&mut self, id: GamepadId) {
            let Some(s) = self.seen.remove(&id.into()) else {
                return;
            };
            log::info!(
                "gamepad {id}: disconnected after {} s, {} buttons and {} axes used",
                s.since.elapsed().as_secs(),
                s.buttons.len(),
                s.axes.len(),
            );
        }

        /// Log an element the first time it moves.
        pub(crate) fn note(&mut self, id: GamepadId, event: &EventType) {
            let Some(s) = self.seen.get_mut(&id.into()) else {
                return;
            };
            match event {
                EventType::ButtonPressed(name, code)
                    if s.buttons.len() < LOGGED_BUTTONS && s.buttons.insert(code.into_u32()) =>
                {
                    log::info!("gamepad {id}: first press of {code}, read as {name:?}");
                }
                EventType::AxisChanged(name, value, code)
                    if s.axes.len() < LOGGED_AXES && s.axes.insert(code.into_u32()) =>
                {
                    log::info!(
                        "gamepad {id}: first move of {code} to {value:.2}, read as {name:?}"
                    );
                }
                _ => {}
            }
        }

        /// Say once that a connected controller has sent nothing.
        pub(crate) fn tell_silence(&mut self) {
            for (id, s) in &mut self.seen {
                if !s.silence_told && s.since.elapsed() >= SILENT_AFTER {
                    s.silence_told = true;
                    if s.buttons.is_empty() && s.axes.is_empty() {
                        log::info!(
                            "gamepad {id}: nothing pressed or moved in its first {} s",
                            SILENT_AFTER.as_secs()
                        );
                    }
                }
            }
        }

        pub(crate) fn layout(&self, id: GamepadId) -> Layout {
            self.seen
                .get(&id.into())
                .map_or_else(Default::default, |s| s.layout)
        }

        fn swaps(&self, id: GamepadId) -> bool {
            self.seen.get(&id.into()).is_some_and(|s| s.swap_faces)
        }

        fn parts(&self, id: GamepadId) -> Option<[Part; 2]> {
            self.seen.get(&id.into()).and_then(|s| s.parts)
        }

        /// What a press event stands for.
        pub(crate) fn press(
            &self,
            id: GamepadId,
            button: Button,
            code: gilrs::ev::Code,
        ) -> Option<(ButtonSpace, usize)> {
            let index = standard_index(button);
            let dpad = index.filter(|i| (12..16).contains(i));
            if let Some(i) = dpad {
                // The upper half of a split axis is Down or Right.
                let half = matches!(element(OS, code.into_u32()), Element::Axis(_));
                return Some((ButtonSpace::Standard, if half { i | 1 } else { i }));
            }
            // Read off the axis with the other trigger's name on it.
            if matches!(index, Some(6 | 7))
                && self.parts(id).is_some()
                && matches!(element(OS, code.into_u32()), Element::Axis(_))
            {
                return None;
            }
            match self.layout(id) {
                Layout::Guessed => raw_slot(OS, code.into_u32()).map(|i| (ButtonSpace::Raw, i)),
                Layout::Known => index
                    .map(|i| swap_faces(i, self.swaps(id)))
                    .map(|i| (ButtonSpace::Standard, i)),
            }
        }

        /// A button of [`PadState::quiet`] that was not held at the last call.
        pub(crate) fn quiet_press(&mut self, id: GamepadId, now: &PadState) -> Option<usize> {
            let s = self.seen.get_mut(&id.into())?;
            let new = now.quiet.iter().find(|i| !s.quiet.contains(i)).copied();
            s.quiet.clone_from(&now.quiet);
            new
        }

        /// What `gp` holds now.
        pub(crate) fn read(&self, id: GamepadId, gp: &Gamepad<'_>) -> PadState {
            let mut now = PadState {
                // gilrs' stick Y is up-positive; the layout reads the W3C
                // down-positive axis.
                stick: (gp.value(Axis::LeftStickX), -gp.value(Axis::LeftStickY)),
                right_y: if self.layout(id) == Layout::Known {
                    -gp.value(Axis::RightStickY)
                } else {
                    0.0
                },
                glyphs: glyphs_of(gp),
                ..Default::default()
            };
            let guessed = self.layout(id) == Layout::Guessed;
            let swap = self.swaps(id);
            // A d-pad on the halves of an axis: `(low, high)` of the axis
            // that carries either direction of the pair.
            let halves = |a: Button, b: Button| {
                let code = [a, b]
                    .into_iter()
                    .filter_map(|b| gp.button_code(b))
                    .find(|c| matches!(element(OS, c.into_u32()), Element::Axis(_)))?;
                let value = gp.state().button_data(code).map(|d| d.value());
                Some(value.map_or((false, false), split_axis))
            };
            let pairs = [
                (12, halves(Button::DPadUp, Button::DPadDown)),
                (14, halves(Button::DPadLeft, Button::DPadRight)),
            ];
            // Triggers on parts of an axis, which may carry one's name for
            // both.
            let axis_of = |b: Button| {
                (gp.button_code(b))
                    .filter(|c| matches!(element(OS, c.into_u32()), Element::Axis(_)))
            };
            let axes = TRIGGERS.map(axis_of);
            let mut parted = [false; 2];
            for (i, part) in self.parts(id).into_iter().flatten().enumerate() {
                let Some(code) = axes[i].or(axes[1 - i]) else {
                    continue;
                };
                parted[i] = true;
                let axis = gp.state().button_data(code).map(|d| d.value());
                let value = axis.map_or(0.0, |v| part.value(v));
                now.standard.push((6 + i, value));
                if value > BUTTON_PRESS_THRESHOLD {
                    now.quiet.push(6 + i);
                }
            }
            for (i, b) in MAPPED_BUTTONS.iter().enumerate() {
                if matches!(i, 6 | 7) && parted[i - 6] {
                    continue;
                }
                let split = pairs.iter().find(|(at, _)| i & !1 == *at);
                if let Some((_, Some((low, high)))) = split {
                    let held = if i & 1 == 0 { *low } else { *high };
                    now.standard.push((i, f32::from(u8::from(held))));
                    // The high half presses as a button.
                    if held && i & 1 == 0 {
                        now.quiet.push(i);
                    }
                    continue;
                }
                if guessed && i < 12 {
                    continue;
                }
                let value = if gp.is_pressed(*b) {
                    1.0
                } else {
                    gp.button_data(*b).map_or(0.0, |d| d.value())
                };
                now.standard.push((swap_faces(i, swap), value));
            }
            if self.seen.get(&id.into()).is_some_and(|s| s.unlisted_linux) {
                let right_stick = gp.axis_code(Axis::RightStickX).is_some();
                for (code, d) in gp.state().axes() {
                    let Some(i) = trigger_of(code.into_u32(), right_stick) else {
                        continue;
                    };
                    // From -1 at rest to 1.
                    let value = (d.value() + 1.0) / 2.0;
                    now.standard.push((i, value));
                    // A pad with a trigger button too presses that.
                    let button = gp.button_code(TRIGGERS[i - 6]);
                    if value > BUTTON_PRESS_THRESHOLD && button.is_none() {
                        now.quiet.push(i);
                    }
                }
            }
            if guessed {
                now.raw = (gp.state().buttons())
                    .filter(|(_, d)| d.is_pressed())
                    .filter_map(|(code, _)| raw_slot(OS, code.into_u32()))
                    .collect();
                now.raw.sort_unstable();
            }
            now
        }

        /// One controller, for the Controls page.
        pub(crate) fn status(
            &self,
            id: GamepadId,
            gp: &Gamepad<'_>,
            now: &PadState,
            dead_zone: f32,
        ) -> ControllerStatus {
            ControllerStatus {
                name: shown_name(&clean_name(gp.name())),
                layout: self.layout(id),
                glyphs: now.glyphs,
                held: now.held(),
                stick: stick_dpad_with(now.stick.0, now.stick.1, dead_zone),
                detail: self
                    .seen
                    .get(&id.into())
                    .map_or_else(String::new, |s| s.detail.clone()),
            }
        }
    }

    fn swap_faces(index: usize, swap: bool) -> usize {
        match index {
            2 if swap => 3,
            3 if swap => 2,
            i => i,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The codes each system's driver gives a button, against the slot of
    /// the table for unknown pads.
    #[test]
    fn a_drivers_button_number_is_found_on_every_system() {
        // Windows: buttons, axis 3, a switch, and the d-pad gilrs makes.
        assert_eq!(raw_slot(Os::Windows, 0), Some(0));
        assert_eq!(raw_slot(Os::Windows, 13), Some(13));
        assert_eq!(raw_slot(Os::Windows, 1 << 16 | 3), None);
        assert_eq!(element(Os::Windows, 1 << 16 | 3), Element::Axis(3));
        assert_eq!(element(Os::Windows, 2 << 16), Element::Other);
        for code in u32::MAX - 3..=u32::MAX {
            assert_eq!(element(Os::Windows, code), Element::Other);
        }
        // Linux: a joystick (BTN_TRIGGER up), a gamepad, the 17th button.
        assert_eq!(raw_slot(Os::Linux, 1 << 16 | 0x120), Some(0));
        assert_eq!(raw_slot(Os::Linux, 1 << 16 | 0x12B), Some(11));
        assert_eq!(raw_slot(Os::Linux, 1 << 16 | 0x133), Some(3));
        assert_eq!(raw_slot(Os::Linux, 1 << 16 | 0x2C0), Some(16));
        assert_eq!(raw_slot(Os::Linux, 1 << 16 | 0x2E0), None, "past the table");
        assert_eq!(element(Os::Linux, 3 << 16 | 1), Element::Axis(1));
        assert_eq!(element(Os::Linux, 3 << 16 | 0x10), Element::Other, "hat");
        assert_eq!(element(Os::Linux, 1 << 16 | 0x220), Element::Other, "d-pad");
        // macOS: HID usages count from 1.
        assert_eq!(raw_slot(Os::Mac, 9 << 16 | 1), Some(0));
        assert_eq!(element(Os::Mac, 1 << 16 | 0x39), Element::Other, "hat");
    }

    /// `(what, system, row, nil id, bottom face button named, layout)`.
    #[test]
    fn only_a_pad_nobody_names_is_guessed() {
        use Layout::*;
        for (what, os, row, nil, south, want) in [
            ("Xbox pad", Os::Windows, false, true, true, Known),
            ("DualSense", Os::Windows, true, false, true, Known),
            ("unlisted USB pad", Os::Windows, false, false, true, Guessed),
            ("DualSense", Os::Linux, true, false, true, Known),
            ("unlisted gamepad", Os::Linux, false, false, true, Known),
            ("unlisted joystick", Os::Linux, false, false, false, Guessed),
            ("unlisted pad", Os::Mac, false, false, true, Guessed),
        ] {
            assert_eq!(layout_of(os, row, nil, south), want, "{what} on {os:?}");
        }
    }

    #[test]
    fn the_x_button_of_an_unlisted_linux_pad_is_on_the_left() {
        assert!(west_is_north(Os::Linux, false, Some(0x045E)));
        assert!(west_is_north(Os::Linux, false, Some(0x2DC8)));
        assert!(!west_is_north(Os::Linux, false, Some(0x054C)));
        assert!(!west_is_north(Os::Linux, false, Some(0x057E)));
        assert!(!west_is_north(Os::Linux, true, Some(0x045E)), "listed");
        assert!(!west_is_north(Os::Windows, false, Some(0x045E)));
    }

    #[test]
    fn an_unlisted_linux_pads_triggers_are_found() {
        let abs = |c: u32| 3 << 16 | c;
        assert_eq!(trigger_of(abs(2), true), Some(6));
        assert_eq!(trigger_of(abs(5), true), Some(7));
        assert_eq!(trigger_of(abs(2), false), None, "the right stick");
        assert_eq!(trigger_of(abs(0x0A), false), Some(6));
        assert_eq!(trigger_of(abs(0x09), false), Some(7));
        assert_eq!(trigger_of(abs(3), true), None);
    }

    #[test]
    fn two_triggers_on_one_axis_are_both_read() {
        // An Xbox 360 pad as Windows' joystick interface shows it.
        let parts = trigger_parts("030000005e0400008e02000000000000").unwrap();
        let read = |v: f32| parts.map(|p| p.value(v));
        assert_eq!(read(1.0), [1.0, 0.0]);
        assert_eq!(read(0.0), [0.0, 1.0]);
        for rest in [0.5, 0.444] {
            assert!(read(rest).iter().all(|v| *v < 0.2), "{rest}");
        }
        // A trigger that reads its axis backwards rests at the top.
        let parts = trigger_parts("030000004c0500006802000000000000").unwrap();
        assert_eq!(parts.map(|p| p.value(1.0)), [0.0; 2]);
        assert_eq!(parts.map(|p| p.value(0.0)), [1.0; 2]);
        assert_eq!(trigger_parts("030000004c050000e60c000000000000"), None);
    }

    #[test]
    fn a_microsoft_pad_windows_calls_a_joystick_is_misread() {
        assert!(misread(Os::Windows, false, Some(0x045E)));
        assert!(!misread(Os::Windows, true, Some(0x045E)), "as it should be");
        assert!(!misread(Os::Windows, false, Some(0x054C)), "a DualSense");
        assert!(!misread(Os::Linux, false, Some(0x045E)));
    }

    /// gilrs' dead zone moves the middle of the axis from 0.5 to 0.44.
    #[test]
    fn a_dpad_on_an_axis_has_two_directions() {
        assert_eq!(split_axis(0.0), (true, false));
        assert_eq!(split_axis(0.444), (false, false));
        assert_eq!(split_axis(0.5), (false, false));
        assert_eq!(split_axis(1.0), (false, true));
    }

    #[test]
    fn a_logged_name_holds_no_address() {
        assert_eq!(
            clean_name("Wireless\u{0} Controller  (a0:AB:51:00:11:22)"),
            "Wireless Controller (address)"
        );
        assert_eq!(clean_name("Pad a0-ab-51-00-11-22"), "Pad (address)");
        assert_eq!(clean_name("8BitDo SN30 Pro+"), "8BitDo SN30 Pro+");
    }

    #[test]
    fn held_buttons_are_named_as_on_the_pad() {
        use legaia_engine_system::pad_identity::ButtonPictures;
        let mut s = ControllerStatus {
            glyphs: GlyphSet::Xbox,
            held: vec![(ButtonSpace::Standard, 0), (ButtonSpace::Raw, 6)],
            stick: legaia_engine_system::pad::PadButton::Up.mask(),
            ..Default::default()
        };
        assert_eq!(
            s.held_words(ButtonPictures::Automatic),
            "A, Btn 7, Stick up"
        );
        s.held.clear();
        s.stick = 0;
        assert_eq!(s.held_words(ButtonPictures::Automatic), "");
    }

    #[test]
    fn a_long_controller_name_fits_its_line() {
        assert_eq!(shown_name("Xbox 360 Controller"), "Xbox 360 Controller");
        assert_eq!(
            shown_name("Sony Interactive Entertainment DualSense Wireless Controller"),
            "DualSense Wireless Controller"
        );
        let long = shown_name("Generic Maker   USB  Joystick With Twelve Buttons");
        assert!(long.len() <= 30 && long.ends_with("..."), "{long}");
    }

    #[cfg(gilrs)]
    #[test]
    fn gilrs_buttons_land_on_the_shared_layout_by_position() {
        for (i, b) in MAPPED_BUTTONS.iter().enumerate() {
            assert_eq!(standard_index(*b), Some(i), "{b:?}");
        }
        assert_eq!(MAPPED_BUTTONS.len(), STANDARD_BUTTONS.len());
        use legaia_engine_system::gamepad::{STANDARD_BUTTONS, standard_button};
        use legaia_engine_system::pad::PadButton;
        // A PlayStation pad through gilrs: South is Cross, East Circle,
        // West Square, North Triangle.
        let psx = |b| standard_index(b).and_then(standard_button);
        assert_eq!(psx(gilrs::Button::South), Some(PadButton::Cross));
        assert_eq!(psx(gilrs::Button::East), Some(PadButton::Circle));
        assert_eq!(psx(gilrs::Button::West), Some(PadButton::Square));
        assert_eq!(psx(gilrs::Button::North), Some(PadButton::Triangle));
        assert_eq!(psx(gilrs::Button::Mode), None);
    }
}
